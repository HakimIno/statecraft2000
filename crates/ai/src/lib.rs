//! Rule-based governors ([ADR 0019](../../../docs/adr/0019-ai-governors.md)).
//! A governor reads what every client knows, the scenario's static data, and
//! the view its nation's governor is shown. It returns ordinary commands that
//! go through `Simulation::submit` like a player's. It keeps no memory.
mod governor;
mod land;

pub use governor::decide;

use game_core::{
    NationId, Tick,
    calendar::TERM_END,
    commands::{ActorId, Command, Request, Service},
    grid::{Cell, CellUse},
};
use simulation::{
    BUDGET_INTERVAL, LandUse, ServiceTerms, Simulation, Snapshot, Town, Unlock, milestones_needed,
};

/// What the scenario says, independent of the tick: opening land, the lots
/// left empty at the start and the rule bounds the governors use.
pub struct Static {
    opening: LandUse,
    /// Only for its map and opening towns, which no tick changes.
    places: Snapshot,
    nations: Vec<NationStatic>,
    fee: Option<Bounds>,
    income_tax: Option<Bounds>,
    clinic: Option<ServiceTerms>,
    /// With the milestones a nation must have reached to use it.
    hospital: Option<(ServiceTerms, usize)>,
    grant: Option<(Bounds, usize)>,
    zone_minor: Option<u64>,
    /// Material units and wages per cell of road, with public works.
    road: Option<(u32, u64)>,
    /// Material price without trade.
    price_minor: u64,
}

struct NationStatic {
    id: NationId,
    governor: Option<ActorId>,
    centre: (u64, u64),
    /// A block grid's empty blocks, nearest the town centre first. Empty for a
    /// drawn town, which grows along its streets instead.
    blocks: Vec<Patch>,
}

/// A rectangle one zoning command covers and the lots it is for.
#[derive(Clone)]
struct Patch {
    min: Cell,
    max: Cell,
    lots: Vec<Cell>,
}

impl Patch {
    /// Twice the distance between the centres, squared to stay integral, then
    /// row-major.
    fn distance(&self, centre: (u64, u64)) -> (u64, u32, u32) {
        let ((x0, z0), (x1, z1)) = (self.min.coordinates(), self.max.coordinates());
        let dx = (u64::from(x0 + x1)).abs_diff(2 * centre.0);
        let dz = (u64::from(z0 + z1)).abs_diff(2 * centre.1);
        (dx * dx + dz * dz, z0, x0)
    }
}

#[derive(Clone, Copy)]
struct Bounds {
    initial: u64,
    min: u64,
    max: u64,
    administration_minor: u64,
}

impl Static {
    /// Reads only the static parts of `snapshot`, so any tick gives the same result.
    pub fn new(snapshot: &Snapshot) -> Self {
        let opening = snapshot.opening_land_use();
        let map = snapshot.map();
        let nations = snapshot
            .nations()
            .iter()
            .map(|&id| {
                let n = snapshot.nation(id).expect("listed nation");
                let town = snapshot.town(id);
                let centre = town.map_or((0, 0), Town::centre);
                let open = |c: Cell| {
                    let land = map.land(c);
                    land.owner == id
                        && land.buildable
                        && town.is_none_or(|t| t.at(c).is_none())
                        && opening.at(c) == CellUse::Unzoned
                };
                let mut blocks: Vec<_> = town
                    .into_iter()
                    .flat_map(Town::blocks)
                    .filter(|&(min, max)| cells(min, max).all(open))
                    .map(|(min, max)| Patch {
                        min,
                        max,
                        lots: cells(min, max).collect(),
                    })
                    .collect();
                blocks.sort_by_key(|b| b.distance(centre));
                NationStatic {
                    id,
                    governor: n.governor.map(ActorId),
                    centre,
                    blocks,
                }
            })
            .collect();
        let bounds = |r: &simulation::PermitRules| Bounds {
            initial: r.initial_minor,
            min: r.min_minor,
            max: r.max_minor,
            administration_minor: r.administration_minor,
        };
        let needed = |what| milestones_needed(snapshot.milestones(), what);
        let service = |s| snapshot.public_works_rules().and_then(|p| p.service(s));
        Self {
            opening,
            places: snapshot.clone(),
            nations,
            fee: snapshot.permit_rules().map(bounds),
            income_tax: snapshot
                .budget_rules()
                .map(|b| bounds(&b.income_tax.schedule_rules())),
            clinic: service(Service::Clinic),
            hospital: service(Service::Hospital).map(|t| (t, needed(Unlock::Hospital))),
            grant: snapshot
                .migration_rules()
                .map(|m| (bounds(&m.grant), needed(Unlock::RelocationGrant))),
            zone_minor: snapshot.zoning_costs().map(|(_, zone)| zone),
            road: snapshot
                .public_works_rules()
                .map(|p| (p.roads.street.material_units, p.roads.street.wage_minor)),
            price_minor: snapshot.material().price_minor,
        }
    }

    /// From the scenario document every client receives.
    pub fn from_scenario(text: &str) -> Result<Self, String> {
        Ok(Self::new(&Simulation::from_toml(text, None)?.snapshot()))
    }

    fn nation(&self, id: NationId) -> Option<&NationStatic> {
        self.nations.iter().find(|n| n.id == id)
    }
}

/// Every cell of an inclusive rectangle, row-major.
fn cells(min: Cell, max: Cell) -> impl Iterator<Item = Cell> {
    let ((x0, z0), (x1, z1)) = (min.coordinates(), max.coordinates());
    (z0..=z1).flat_map(move |z| (x0..=x1).filter_map(move |x| Cell::new(x, z)))
}

/// Seats AI governors in a session and submits their commands once a month.
pub struct Driver {
    rules: Static,
    seats: Vec<(NationId, ActorId)>,
    refused: u64,
}

impl Driver {
    /// `nations` are the AI-governed nations. A nation without a governor is skipped.
    pub fn new(rules: Static, nations: &[NationId]) -> Self {
        let seats = rules
            .nations
            .iter()
            .filter(|n| nations.contains(&n.id))
            .filter_map(|n| Some((n.id, n.governor?)))
            .collect();
        Self {
            rules,
            seats,
            refused: 0,
        }
    }

    /// AI governors for every nation of the session.
    pub fn all(sim: &Simulation) -> Self {
        let snapshot = sim.snapshot();
        let rules = Static::new(&snapshot);
        Self::new(rules, snapshot.nations())
    }

    pub fn seats(&self) -> &[(NationId, ActorId)] {
        &self.seats
    }

    /// Stop deciding for `actor`'s nation, as when a player claims the seat.
    /// The driver holds no per-seat state, so nothing is handed over.
    pub fn release(&mut self, actor: ActorId) -> Option<NationId> {
        let i = self.seats.iter().position(|&(_, a)| a == actor)?;
        Some(self.seats.remove(i).0)
    }

    /// Requests the simulation refused at admission. Rules avoid these.
    pub fn refused(&self) -> u64 {
        self.refused
    }

    /// Call after every step. When a budget month has just closed, each seat
    /// decides in nation order and submits for the next tick.
    pub fn after_step(&mut self, sim: &mut Simulation) {
        let tick = sim.snapshot().tick();
        if tick == Tick::ZERO || !tick.is_due(BUDGET_INTERVAL) {
            return;
        }
        let Some(execute_at) = tick.next() else {
            return;
        };
        let snapshot = sim.snapshot();
        for &(nation, actor) in &self.seats {
            let view = snapshot.view_for(Some(actor));
            for command in decide(&self.rules, &view, nation) {
                if !submit(sim, actor, execute_at, command) {
                    self.refused += 1;
                }
            }
        }
    }
}

fn submit(sim: &mut Simulation, actor: ActorId, execute_at: Tick, command: Command) -> bool {
    let Some(sequence) = sim.next_sequence(actor) else {
        return false;
    };
    let request = Request {
        sequence,
        execute_at,
        command,
    };
    sim.submit(actor, request).is_ok()
}

/// A full term with every nation AI governed.
pub fn run_term(scenario: &str, seed: Option<u64>) -> Result<(Simulation, Driver), String> {
    let mut sim = Simulation::from_toml(scenario, seed)?;
    let mut driver = Driver::all(&sim);
    finish_term(&mut sim, &mut driver)?;
    Ok((sim, driver))
}

/// Step to the end of the term, letting `driver` decide after each step.
pub fn finish_term(sim: &mut Simulation, driver: &mut Driver) -> Result<(), String> {
    while sim.snapshot().tick() < TERM_END {
        sim.step().map_err(|e| e.to_string())?;
        driver.after_step(sim);
    }
    Ok(())
}
