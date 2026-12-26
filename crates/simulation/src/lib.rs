//! Headless authority for a single Statecraft session.

use game_core::{NationId, Tick, grid::Density};
use std::num::NonZeroU64;
use std::{fmt, sync::Arc};

mod budget;
mod buildings;
mod business;
mod checkpoint;
mod commands;
mod construction;
mod demolition;
mod developer;
mod economy;
mod export;
mod founding;
mod households;
mod land_use;
mod land_value;
mod migration;
mod milestones;
mod nature;
mod policy;
mod population;
mod public_works;
mod relief;
mod resources;
mod roads;
mod scenario;
mod score;
mod town;
mod trade;
mod world;
mod world_view;
pub use budget::{BUDGET_INTERVAL, Budget, BudgetRules, Month, RateRules};
pub use buildings::Buildings;
pub use business::{BusinessRules, StoreRules, Workplace, WorkplaceProject, WorkplaceRules};
pub use checkpoint::{Checkpoint, MAX_SAVE_TICK};
pub use commands::COMMAND_WINDOW;
pub use construction::Project;
pub use demolition::{Cleared, Razed};
pub use developer::{DeveloperDecision, EvolutionRules, HousingType, LevelStep};
pub use economy::Escrow;
pub use founding::{
    BERTH, Facing, Founding, FoundingRules, HALF_QUAY, Harbour, QUAY, Survey, YARD_GATE,
};
pub use households::{Lack, Living, MOST_IN_A_HOUSE, Outlook, TOP_LEVEL};
pub use land_use::{LandChunk, LandUse, PaintChunk, Painted};
pub use land_value::{LandValue, LandValueRules};
pub use migration::MigrationRules;
pub use milestones::{Goal, Milestone, Unlock, milestones_needed};
pub use nature::{Deposit, Nature, Riches, Strength, Wealth};
pub use policy::{PendingFee, PermitFee, PermitRules};
pub use population::{Carries, Demography, Employment, POPULATION_INTERVAL, Vital};
pub use public_works::{
    Bill, Clinic, ClinicRules, LONGEST_QUEUE, PublicProject, PublicWorksRules, ServiceTerms,
    StorePlan, StoreTerms,
};
pub use relief::{FOUR_SEAS, Ground, Relief, distances};
pub use resources::{Category, RESOURCES, Registry, Resource, Unit};
pub use roads::{LONGEST_BRIDGE, LONGEST_ROAD, PerKind, RoadPlan, RoadTerms};
use scenario::Scenario;
pub use scenario::{Material, Nation, Stock};
pub use score::{ComponentResult, NationResult, TermReport, points};
pub use town::{Opening, OpeningId, Town, Use};
pub use trade::TradeRules;
pub use world::{Building, Land, LandCounts, WorldMap};
pub use world_view::{Parcel, Structure, StructureId, StructureState, WorldView};

pub const TICKS_PER_SECOND: u64 = 20;
const DEVELOPER_INTERVAL: NonZeroU64 = NonZeroU64::new(TICKS_PER_SECOND).unwrap();

pub const DEFAULT_SCENARIO: &str = include_str!("../../../content/scenarios/four_nations.toml");
/// The 20-year term with calendar-scaled durations and population dynamics.
pub const TERM_SCENARIO: &str = include_str!("../../../content/scenarios/term_2000.toml");
/// The term as it is played: four nations found their towns on open land.
pub const NEW_CITY_SCENARIO: &str = include_str!("../../../content/scenarios/new_city.toml");
/// The step 20 term on a block grid with one size of home. Rule tests name its
/// cells and amounts, so it does not follow the tuning of the played term.
pub const GRID_SCENARIO: &str = include_str!("../../../content/scenarios/term_grid.toml");

/// The most nations that a session can have.
pub const MAX_NATIONS: usize = 4;

/// Per nation: industry, then commerce.
pub type BusinessDecisions = Vec<[Option<DeveloperDecision>; 2]>;

pub struct Simulation {
    scenario_source: Box<str>,
    seed: u64,
    tick: Tick,
    scenario: Arc<Scenario>,
    nations: Arc<Vec<Nation>>,
    commands: commands::Commands,
    // Derived from permanently occupied sites. Rebuilt by validated replay.
    site_cursors: Vec<usize>,
    decisions: Vec<Option<DeveloperDecision>>,
    /// Each business developer's last decision for industry, then commerce.
    business_decisions: BusinessDecisions,
    /// Roads and zones. Only governor commands write it.
    land_use: LandUse,
    // Zoned parcels the developer may use, in its order. Derived from land
    // use and occupancy. Rebuilt by validated replay.
    candidates: land_use::Candidates,
    // Each home candidate's current rank, so a revalued lot can move.
    // Derived like the candidates.
    home_ranks: Vec<std::collections::BTreeMap<(u32, u32), u64>>,
    /// The roads that each nation keeps up. Derived from land use.
    road_lengths: Vec<roads::RoadLengths>,
    nature: Surveyed,
}

/// What the land holds, worked out when someone first asks. It follows from the
/// scenario and the seed, which are compared for themselves.
#[derive(Clone, Default)]
struct Surveyed(Arc<std::sync::OnceLock<Nature>>);

impl PartialEq for Surveyed {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Surveyed {}

impl fmt::Debug for Surveyed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Surveyed")
    }
}

impl Simulation {
    /// Initialize the four-nation fixture at tick zero.
    pub fn new(seed: u64) -> Self {
        Self::from_toml(DEFAULT_SCENARIO, Some(seed)).expect("invalid bundled scenario")
    }

    /// Validate the entire document before publishing a session.
    pub fn from_toml(input: &str, seed_override: Option<u64>) -> Result<Self, String> {
        Self::on(input, None, seed_override)
    }

    /// The same on a map of its own, for a document that says `map = "own"`.
    pub fn on(
        input: &str,
        map: Option<Arc<Relief>>,
        seed_override: Option<u64>,
    ) -> Result<Self, String> {
        let (mut scenario, nations, seed) = Scenario::load(input, map)?;
        let count = nations.len();
        scenario.opening = (nations.iter())
            .map(|n| score::Opening::of(n, scenario.budget.as_ref()))
            .collect();
        let land_use = scenario
            .zoning
            .as_ref()
            .map(|z| z.opening.clone())
            .unwrap_or_default();
        let mut sim = Self {
            scenario_source: input.into(),
            seed: seed_override.unwrap_or(seed),
            tick: Tick::ZERO,
            scenario: Arc::new(scenario),
            nations: Arc::new(nations),
            commands: commands::Commands::default(),
            site_cursors: vec![0; count],
            decisions: vec![None; count],
            business_decisions: vec![[None; 2]; count],
            land_use,
            candidates: (0..count).map(|_| Default::default()).collect(),
            home_ranks: vec![Default::default(); count],
            road_lengths: vec![Default::default(); count],
            nature: Default::default(),
        };
        sim.index_candidates();
        (0..count).for_each(|i| sim.measure_roads(i));
        Ok(sim)
    }

    /// The same session at tick zero.
    pub fn again(&self) -> Self {
        let own = self.scenario.own_map.then(|| self.scenario.relief.clone());
        Self::on(&self.scenario_source, own, Some(self.seed)).expect("admitted before")
    }

    /// Advance one fixed step. Exhaustion leaves the session unchanged.
    pub fn step(&mut self) -> Result<Tick, TickOverflow> {
        let next = self.tick.next().ok_or(TickOverflow)?;
        self.begin_tick(next);
        self.activate_taxes(next);
        self.activate_grants(next);
        self.process_commands(next);
        self.advance_housing(next);
        self.advance_workplaces(next);
        self.advance_public_works(next);
        self.advance_population(next);
        self.advance_budget(next);
        if next.is_due(BUDGET_INTERVAL) {
            self.advance_households(next);
            self.post_prices();
        }
        self.tick = next;
        if next.is_due(DEVELOPER_INTERVAL) {
            self.decide_housing();
            self.decide_business();
        }
        Ok(next)
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            seed: self.seed,
            tick: self.tick,
            scenario: Arc::clone(&self.scenario),
            nations: Arc::clone(&self.nations),
            decisions: self.decisions.clone(),
            business_decisions: self.business_decisions.clone(),
            land_use: self.land_use.clone(),
            nature: self.nature.clone(),
        }
    }
}

/// An owned, read-only view that stays valid as the simulation advances.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Snapshot {
    seed: u64,
    tick: Tick,
    scenario: Arc<Scenario>,
    nations: Arc<Vec<Nation>>,
    decisions: Vec<Option<DeveloperDecision>>,
    business_decisions: BusinessDecisions,
    land_use: LandUse,
    nature: Surveyed,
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
    /// The business developer's last decision for one sector.
    pub fn business_decision(
        &self,
        id: NationId,
        sector: game_core::commands::Sector,
    ) -> Option<DeveloperDecision> {
        let k = match sector {
            game_core::commands::Sector::Industry => 0,
            game_core::commands::Sector::Commerce => 1,
        };
        self.nations()
            .iter()
            .position(|&n| n == id)
            .and_then(|i| self.business_decisions[i][k])
    }

    pub fn trade_rules(&self) -> Option<&TradeRules> {
        self.scenario.trade.as_ref()
    }

    /// The nation's posted material price, or the scenario price.
    pub fn material_price(&self, id: NationId) -> u64 {
        match self.nations().iter().position(|&n| n == id) {
            Some(i) => trade::material_price(&self.scenario, &self.nations, i),
            None => self.scenario.material.price_minor,
        }
    }

    pub fn business_rules(&self) -> Option<&BusinessRules> {
        self.scenario.business.as_ref()
    }

    pub fn developer_decision(&self, id: NationId) -> Option<DeveloperDecision> {
        self.nations()
            .iter()
            .position(|&n| n == id)
            .and_then(|i| self.decisions[i])
    }

    /// Opening homes and workplaces. Empty for scenarios without a town.
    pub fn town(&self, id: NationId) -> Option<&Town> {
        self.nations()
            .iter()
            .position(|&n| n == id)
            .map(|i| &self.scenario.towns[i])
    }

    /// Current roads and zones.
    pub fn land_use(&self) -> &LandUse {
        &self.land_use
    }

    /// Roads and zones at tick zero. Empty without a `[zoning]` table.
    pub fn opening_land_use(&self) -> LandUse {
        self.scenario
            .zoning
            .as_ref()
            .map(|z| z.opening.clone())
            .unwrap_or_default()
    }

    /// Budget rules, when the scenario has a `[budget]` table.
    pub fn budget_rules(&self) -> Option<&BudgetRules> {
        self.scenario.budget.as_ref()
    }

    /// Households the standard housing project adds, with private housing.
    pub fn housing_project_slots(&self) -> Option<u32> {
        self.scenario.housing.as_ref().map(|h| h.slots)
    }

    /// The housing that would go up on a lot now: by its zone and its land
    /// value. `None` where the land is worth too little for the zone.
    pub fn housing_at(&self, cell: game_core::grid::Cell) -> Option<HousingType> {
        let i = self.scenario.map.slot(self.scenario.map.land(cell).owner);
        let n = &self.nations[i];
        let value = self.scenario.land_value(i, n, &self.land_use, cell);
        let value = value.value_ppm;
        let density = land_use::density_in(self.land_use.at(cell)).unwrap_or(Density::High);
        self.scenario.housing.as_ref()?.type_at(value, density)
    }

    /// What houses need for each level, when the scenario has levels.
    pub fn evolution_rules(&self) -> Option<&EvolutionRules> {
        self.scenario.housing.as_ref()?.evolution.as_ref()
    }

    /// Homes are built by the density of their zone, not on any zone.
    pub fn homes_by_density(&self) -> bool {
        let rules = self.scenario.housing.as_ref();
        rules.is_some_and(crate::developer::HousingRules::by_density)
    }

    /// Public works rules, when the scenario has them.
    pub fn public_works_rules(&self) -> Option<&PublicWorksRules> {
        self.scenario.public_works.as_ref()
    }

    /// Debt the nation may reach by borrowing now.
    pub fn debt_ceiling(&self, id: NationId) -> Option<u64> {
        let rules = self.scenario.budget.as_ref()?;
        Some(self.nation(id)?.budget?.debt_ceiling(rules))
    }

    /// Cost per 16 metres of new street without public works, and per zoning
    /// command, when zoning is enabled.
    pub fn zoning_costs(&self) -> Option<(u64, u64)> {
        self.scenario
            .zoning
            .as_ref()
            .map(|z| (z.road_cell_minor, z.zone_minor))
    }

    pub fn map(&self) -> &WorldMap {
        &self.scenario.map
    }

    pub fn material(&self) -> &Material {
        &self.scenario.material
    }

    /// The ground that the session plays on.
    pub fn relief(&self) -> &Arc<Relief> {
        &self.scenario.relief
    }

    /// Whether both sessions play on the same ground, with the same borders and the
    /// same goods in it. Snapshots of one session always do.
    pub fn same_land(&self, other: &Self) -> bool {
        let strengths = |s: &Self| -> Vec<_> { s.nations.iter().map(|n| n.strength).collect() };
        let (own, there) = (&self.scenario, &other.scenario);
        Arc::ptr_eq(&self.nature.0, &other.nature.0)
            || self.seed == other.seed
                && own.riches == there.riches
                && strengths(self) == strengths(other)
                && own.map == there.map
                && (Arc::ptr_eq(&own.relief, &there.relief) || own.relief == there.relief)
    }

    /// What the land holds by nature. The first call surveys the whole map.
    pub fn nature(&self) -> &Nature {
        let terms = nature::Terms {
            riches: self.scenario.riches,
            strengths: self.nations.iter().map(|n| n.strength).collect(),
        };
        let survey = || Nature::of(&self.scenario.relief, &self.scenario.map, self.seed, &terms);
        self.nature.0.get_or_init(survey)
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
