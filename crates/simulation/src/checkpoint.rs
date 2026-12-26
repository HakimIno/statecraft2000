//! Versioned save contract. A checkpoint is never installed as unchecked runtime state.
use crate::{
    Budget, Building, Clinic, Demography, DeveloperDecision, Nation, PermitFee, Project,
    PublicProject, Relief, Simulation, TICKS_PER_SECOND, Workplace, WorkplaceProject,
    commands::Record,
};
use game_core::{
    NationId, Tick,
    commands::Command,
    grid::Cell,
    view::{LandRow, RoadView, ZoneRow},
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// 2: nations hold lists of housing and workplace projects.
/// 3: milestones, migration between nations and hospitals.
/// 4: drawn towns and homes sized by land value.
/// 5: roads of any course and three widths, and public works that queue.
/// 6: zones for homes by density and for offices, laid out lot by lot, and
///    towns that governors found.
/// 7: roads as curves that meet anywhere, more kinds of them, and demolition.
/// 8: zones painted on squares of eight metres, lots of many sizes, and zones
///    for mixed use and for green areas.
/// 9: towns that begin at a harbour.
/// 10: one to four nations, and maps that are made for a session.
/// 11: harbours of 208 metres with a road for lorries.
/// 12: natural land, rock walls and contour relief.
/// 13: organic residential evolution (Lv.1-3) and market redevelopment.
/// 14: squares and lots that follow the bends of roads.
/// 15: raised roads that meet and cross each other anywhere.
/// 16: houses of five levels that follow the pay of their households, and offices
///     that pay more.
/// 17: large stores on large lots, and stores that governors place.
const RULESET: u32 = 17;
/// Bound work induced by a file's tick counter in the replay-validated v1 format.
pub const MAX_SAVE_TICK: u64 = 24 * 60 * 60 * TICKS_PER_SECOND;

/// Immutable inputs live in the exact scenario document. The mutable values
/// below are independent evidence for validation against the admitted inputs.
#[derive(Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checkpoint {
    ruleset: u32,
    ticks_per_second: u64,
    scenario: String,
    seed: u64,
    tick: Tick,
    /// The map of a session that was made for it. Absent for a map by name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    map: Option<String>,
    nations: Vec<SavedNation>,
    decisions: Vec<Option<DeveloperDecision>>,
    /// Absent unless the scenario has business developers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    business_decisions: crate::BusinessDecisions,
    history: Vec<Record>,
    /// Rows whose roads differ from the opening plan. Absent when none do.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    land: Vec<LandRow>,
    /// And those whose zones do.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    zones: Vec<ZoneRow>,
    /// Roads that the opening plan does not have, and numbers of those gone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    roads: Vec<RoadView>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    roads_gone: Vec<u32>,
}

#[derive(Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedNation {
    id: NationId,
    /// Absent before the nation founded its town, and without `[founding]`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    founded: Option<crate::Founding>,
    permit_fee: Option<PermitFee>,
    treasury_minor: u64,
    administration_minor: u64,
    households_minor: u64,
    developer_minor: u64,
    supplier_minor: u64,
    stock_units: u32,
    housing_slots: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    projects: Vec<Project>,
    buildings: Vec<Building>,
    /// Absent unless the scenario enables population dynamics.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    population: Option<SavedPopulation>,
    /// Absent unless the scenario has a budget.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    budget: Option<Budget>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    public_projects: Vec<PublicProject>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    clinics: Vec<Clinic>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    business_projects: Vec<WorkplaceProject>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    workplaces: Vec<Workplace>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    milestones: Vec<Tick>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    relocation_grant: Option<PermitFee>,
    /// Opening structures that were pulled down.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    cleared: Vec<Cell>,
}

#[derive(Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedPopulation {
    residents: u32,
    children: u32,
    seniors: u32,
    households: u32,
    workers: u32,
    demography: Demography,
}

impl From<&Nation> for SavedNation {
    fn from(n: &Nation) -> Self {
        Self {
            id: n.id,
            founded: n.founded,
            permit_fee: n.permit_fee,
            treasury_minor: n.treasury_minor,
            administration_minor: n.administration_minor,
            households_minor: n.households_minor,
            developer_minor: n.developer_minor,
            supplier_minor: n.supplier_minor,
            stock_units: n.stock.units,
            housing_slots: n.housing_slots,
            projects: n.projects.clone(),
            buildings: n.buildings.iter().copied().collect(),
            population: n.demography.map(|demography| SavedPopulation {
                residents: n.residents,
                children: n.children,
                seniors: n.seniors,
                households: n.households,
                workers: n.workers,
                demography,
            }),
            budget: n.budget,
            public_projects: n.public_projects.clone(),
            clinics: n.clinics.clone(),
            business_projects: n.business_projects.clone(),
            workplaces: n.workplaces.to_vec(),
            milestones: n.milestones.clone(),
            relocation_grant: n.relocation_grant,
            cleared: n.cleared.cells().collect(),
        }
    }
}

impl Checkpoint {
    /// The document that the session was opened with.
    pub fn scenario(&self) -> &str {
        &self.scenario
    }

    pub fn tick(&self) -> Tick {
        self.tick
    }
}

impl Simulation {
    /// Captures the last completed tick and all requests admitted since then.
    pub fn checkpoint(&self) -> Result<Checkpoint, String> {
        if self.tick.get() > MAX_SAVE_TICK {
            return Err("tick exceeds the v1 checkpoint replay limit".into());
        }
        let opening = self.snapshot().opening_land_use();
        let (roads, roads_gone) = self.land_use.road_views(&opening);
        Ok(Checkpoint {
            ruleset: RULESET,
            ticks_per_second: TICKS_PER_SECOND,
            scenario: self.scenario_source.to_string(),
            seed: self.seed,
            tick: self.tick,
            map: (self.scenario.own_map).then(|| self.scenario.relief.pack()),
            nations: self.nations.iter().map(SavedNation::from).collect(),
            decisions: self.decisions.clone(),
            business_decisions: if self
                .business_decisions
                .iter()
                .flatten()
                .all(Option::is_none)
            {
                Vec::new()
            } else {
                self.business_decisions.clone()
            },
            history: self.commands.history(),
            land: self.land_use.rows(&opening),
            zones: self.land_use.zone_rows(&opening),
            roads,
            roads_gone,
        })
    }

    /// Validate against trusted content. Only the original external inputs,
    /// every governor command, are submitted. The simulation must
    /// independently reproduce developer actions.
    pub fn from_checkpoint(scenario: &str, saved: &Checkpoint) -> Result<Self, String> {
        if saved.ruleset != RULESET || saved.ticks_per_second != TICKS_PER_SECOND {
            return Err("incompatible simulation rules or tick rate".into());
        }
        if saved.tick.get() > MAX_SAVE_TICK {
            return Err("tick exceeds the v1 checkpoint replay limit".into());
        }
        if saved.scenario != scenario {
            return Err("scenario mismatch: use the original scenario file".into());
        }
        let map = saved.map.as_deref().map(Relief::unpack).transpose()?;
        let mut candidate = Self::on(scenario, map.map(Arc::new), Some(saved.seed))?;
        let mut inputs: Vec<_> = saved
            .history
            .iter()
            .filter(|record| {
                !matches!(
                    record.request.command,
                    Command::ProposeHousing { .. } | Command::ProposeWorkplace { .. }
                )
            })
            .collect();
        inputs.sort_by_key(|record| (record.admitted_at, record.actor, record.request.sequence));
        for record in inputs {
            if record.admitted_at > saved.tick {
                return Err("request admitted after the checkpoint".into());
            }
            candidate.replay_until(record.admitted_at)?;
            candidate
                .submit(record.actor, record.request)
                .map_err(|reason| format!("invalid saved request: {reason:?}"))?;
        }
        candidate.replay_until(saved.tick)?;
        if candidate.checkpoint()? != *saved {
            return Err("checkpoint state or command history does not match replay".into());
        }
        Ok(candidate)
    }

    fn replay_until(&mut self, tick: Tick) -> Result<(), String> {
        while self.tick < tick {
            self.step().map_err(|err| err.to_string())?;
        }
        Ok(())
    }

    /// Leave the live session (including queued inputs) intact on any failure.
    pub fn restore(&mut self, saved: &Checkpoint) -> Result<(), String> {
        let candidate = Self::from_checkpoint(&self.scenario_source, saved)?;
        *self = candidate;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::commands::{ActorId, Request};

    #[test]
    fn failed_restore_preserves_live_state_queue_and_events() {
        let mut sim = Simulation::new(42);
        let actor = ActorId(101.try_into().unwrap());
        let change = |sequence, at, fee_minor| Request {
            sequence,
            execute_at: Tick::ZERO.checked_add(at).unwrap(),
            command: Command::SetPermitFee {
                nation: NationId::new(1).unwrap(),
                fee_minor,
            },
        };
        sim.submit(actor, change(1, 1, 2000)).unwrap();
        for _ in 0..61 {
            sim.step().unwrap();
        }
        sim.submit(actor, change(2, 141, 5000)).unwrap();
        let original = sim.checkpoint().unwrap();
        let events = sim.events().to_vec();
        let mut reject = |edit: fn(&mut Checkpoint)| {
            let mut bad = sim.checkpoint().unwrap();
            edit(&mut bad);
            assert!(sim.restore(&bad).is_err());
            assert_eq!(sim.checkpoint().unwrap(), original);
            assert_eq!(sim.events(), events);
        };
        reject(|c| c.ruleset += 1);
        reject(|c| c.ticks_per_second += 1);
        reject(|c| c.tick = Tick::ZERO.checked_add(u64::MAX).unwrap());
        reject(|c| c.nations[0].treasury_minor += 1);
        reject(|c| c.nations[0].projects[0].escrow.material_units = 0);
        reject(|c| c.nations[0].projects[0].escrow.wages_minor = 0);
        reject(|c| c.nations[0].projects[0].finish_at = Tick::ZERO);
        reject(|c| c.nations[0].projects[0].workers = 0);
        reject(|c| c.nations[0].projects.clear());
        reject(|c| c.decisions[0] = None);
        reject(|c| c.history[0].actor = ActorId(102.try_into().unwrap()));
        reject(|c| c.history.push(c.history[0]));
        reject(|c| {
            c.history.pop();
        });
        for _ in 61..141 {
            sim.step().unwrap();
        }
        assert!(sim.receipt(actor, 2).unwrap().outcome.is_ok());
        assert_eq!(sim.nations[0].buildings.len(), 1);
    }
}
