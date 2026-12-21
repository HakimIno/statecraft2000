//! Headless authority for a single Statecraft session.

use game_core::{NationId, Tick};
use std::{fmt, sync::Arc};

mod checkpoint;
mod commands;
mod construction;
mod developer;
mod economy;
mod policy;
mod population;
mod scenario;
mod world;
pub use checkpoint::{Checkpoint, MAX_SAVE_TICK};
pub use commands::COMMAND_WINDOW;
pub use construction::Project;
pub use developer::DeveloperDecision;
pub use economy::Escrow;
pub use policy::{PendingFee, PermitFee, PermitRules};
pub use population::Employment;
use scenario::Scenario;
pub use scenario::{Material, Nation, Stock};
pub use world::{Building, Land, LandCounts, WorldMap};

pub const TICKS_PER_SECOND: u64 = 20;

pub const DEFAULT_SCENARIO: &str = include_str!("../../../content/scenarios/four_nations.toml");

pub struct Simulation {
    scenario_source: Box<str>,
    seed: u64,
    tick: Tick,
    scenario: Arc<Scenario>,
    nations: Arc<[Nation; 4]>,
    commands: commands::Commands,
    decisions: [Option<DeveloperDecision>; 4],
}

impl Simulation {
    /// Initialize the four-nation fixture at tick zero.
    pub fn new(seed: u64) -> Self {
        Self::from_toml(DEFAULT_SCENARIO, Some(seed)).expect("invalid bundled scenario")
    }

    /// Validate the entire document before publishing a session.
    pub fn from_toml(input: &str, seed_override: Option<u64>) -> Result<Self, String> {
        let (scenario, nations, seed) = Scenario::load(input)?;
        Ok(Self {
            scenario_source: input.into(),
            seed: seed_override.unwrap_or(seed),
            tick: Tick::ZERO,
            scenario: Arc::new(scenario),
            nations: Arc::new(nations),
            commands: commands::Commands::default(),
            decisions: [None; 4],
        })
    }

    /// Advance one fixed step. Exhaustion leaves the session unchanged.
    pub fn step(&mut self) -> Result<Tick, TickOverflow> {
        let next = self.tick.next().ok_or(TickOverflow)?;
        self.process_commands(next);
        self.advance_housing(next);
        self.tick = next;
        self.decide_housing();
        Ok(next)
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            seed: self.seed,
            tick: self.tick,
            scenario: Arc::clone(&self.scenario),
            nations: Arc::clone(&self.nations),
            decisions: self.decisions,
        }
    }
}

/// An owned, read-only view that stays valid as the simulation advances.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Snapshot {
    seed: u64,
    tick: Tick,
    scenario: Arc<Scenario>,
    nations: Arc<[Nation; 4]>,
    decisions: [Option<DeveloperDecision>; 4],
}

impl Snapshot {
    pub fn seed(&self) -> u64 {
        self.seed
    }

    pub fn tick(&self) -> Tick {
        self.tick
    }

    pub fn nations(&self) -> &[NationId] {
        &self.scenario.map.ids
    }

    pub fn nation(&self, id: NationId) -> Option<&Nation> {
        self.nations.iter().find(|n| n.id == id)
    }

    pub fn permit_rules(&self) -> Option<&PermitRules> {
        self.scenario.permit_fee.as_ref()
    }

    /// Last periodic evaluation. A proposal still needs an execution receipt.
    pub fn developer_decision(&self, id: NationId) -> Option<DeveloperDecision> {
        self.nations()
            .iter()
            .position(|&n| n == id)
            .and_then(|i| self.decisions[i])
    }

    pub fn map(&self) -> &WorldMap {
        &self.scenario.map
    }

    pub fn material(&self) -> &Material {
        &self.scenario.material
    }
}

#[derive(Debug, Eq, PartialEq)]
pub struct TickOverflow;

impl fmt::Display for TickOverflow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("simulation tick counter exhausted")
    }
}

impl std::error::Error for TickOverflow {}
