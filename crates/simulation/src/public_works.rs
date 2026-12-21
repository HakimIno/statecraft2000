//! Roads and clinics built by the treasury through the construction
//! lifecycle: funded and staffed at start, held in escrow, finished on a due
//! tick. Runs only when the scenario has a `[public_works]` table.
use crate::{Escrow, Nation, Simulation, land_use::MAX_ROAD_CELLS};
use game_core::{
    NationId, Tick,
    commands::{Fact, Rejection, RequestId, Work},
    grid::{Area, Cell, CellUse},
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

const PPM: u64 = 1_000_000;

#[derive(Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublicWorksRules {
    /// Crew for any public project, hired away from regular jobs if needed.
    pub workers: u32,
    pub road_ticks_per_cell: u64,
    pub road_material_per_cell: u32,
    pub road_wage_per_cell_minor: u64,
    pub clinic: ClinicRules,
}

#[derive(Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClinicRules {
    pub material_units: u32,
    pub wage_minor: u64,
    pub duration_ticks: u64,
    /// Residents one clinic serves.
    pub capacity: u32,
    /// Monthly staff cost, paid by the treasury to households.
    pub staff_minor: u64,
    /// Full coverage lowers every death rate by this share.
    pub death_reduction_ppm: u64,
}

impl PublicWorksRules {
    pub(crate) fn validate(&self, price: u64) -> Result<(), String> {
        let c = &self.clinic;
        if self.workers == 0
            || self.road_ticks_per_cell == 0
            || self.road_material_per_cell == 0
            || self.road_wage_per_cell_minor == 0
            || c.material_units == 0
            || c.wage_minor == 0
            || c.duration_ticks == 0
            || c.capacity == 0
            || c.staff_minor == 0
        {
            return Err("public_works: quantities, wages and durations must be positive".into());
        }
        if c.death_reduction_ppm > PPM {
            return Err("public_works.clinic: death_reduction_ppm is at most 1000000".into());
        }
        let road = price
            .checked_mul(u64::from(self.road_material_per_cell))
            .and_then(|m| m.checked_add(self.road_wage_per_cell_minor))
            .and_then(|c| c.checked_mul(MAX_ROAD_CELLS));
        let clinic = price
            .checked_mul(u64::from(c.material_units))
            .and_then(|m| m.checked_add(c.wage_minor));
        let ticks = self.road_ticks_per_cell.checked_mul(MAX_ROAD_CELLS);
        if road.is_none() || clinic.is_none() || ticks.is_none() {
            return Err("public_works: cost or duration overflow".into());
        }
        Ok(())
    }
}

/// The one public project a nation may have at a time.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublicProject {
    pub id: RequestId,
    pub work: Work,
    pub started_at: Tick,
    pub finish_at: Tick,
    pub workers: u32,
    pub materials_minor: u64,
    pub escrow: Escrow,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clinic {
    pub id: RequestId,
    pub cell: Cell,
    pub completed_at: Tick,
    pub capacity: u32,
}

impl Nation {
    /// Residents served by working clinics, over all residents, in millionths.
    /// Clinics stop serving during a fiscal crisis.
    pub fn coverage_ppm(&self) -> u64 {
        if self.budget.is_some_and(|b| b.crisis_months > 0) || self.residents == 0 {
            return 0;
        }
        let served: u64 = self.clinics.iter().map(|c| u64::from(c.capacity)).sum();
        (served * PPM / u64::from(self.residents)).min(PPM)
    }

    pub fn clinic_at(&self, cell: Cell) -> Option<&Clinic> {
        self.clinics.iter().find(|c| c.cell == cell)
    }

    /// The cell of a clinic under construction.
    pub fn clinic_works(&self) -> Option<(PublicProject, Cell)> {
        self.public_project.and_then(|p| match p.work {
            Work::Clinic { cell } => Some((p, cell)),
            Work::Road { .. } => None,
        })
    }

    /// No structure or project of this nation stands on the cell.
    pub(crate) fn vacant(&self, cell: Cell) -> bool {
        self.buildings.at(cell).is_none()
            && self.projects.iter().all(|p| p.cell != cell)
            && self.workplace_at(cell).is_none()
            && self.business_projects.iter().all(|p| p.cell != cell)
            && self.clinic_at(cell).is_none()
            && self.clinic_works().is_none_or(|(_, c)| c != cell)
    }
}

struct Plan {
    quote: crate::trade::MaterialQuote,
    total: u64,
    materials: u64,
    units: u32,
    wages: u64,
    finish_at: Tick,
}

impl Simulation {
    fn works_rules(&self) -> Result<&PublicWorksRules, Rejection> {
        self.scenario
            .public_works
            .as_ref()
            .ok_or(Rejection::Unauthorized)
    }

    /// Check crew, stock and treasury for a project starting now.
    fn plan_works(
        &self,
        i: usize,
        tick: Tick,
        units: u32,
        wages: u64,
        duration: u64,
    ) -> Result<Plan, Rejection> {
        let rules = self.works_rules()?;
        let n = &self.nations[i];
        if n.public_project.is_some() {
            return Err(Rejection::AlreadyPending);
        }
        if n.workers - n.employment().construction < rules.workers {
            return Err(Rejection::InsufficientWorkers);
        }
        let quote = self.quote_material(i, units)?;
        // Bounded at load for the largest road and for a clinic at the highest price.
        let materials = quote.total;
        let total = materials + wages;
        if n.treasury_minor < total {
            return Err(Rejection::InsufficientFunds);
        }
        let finish_at = tick.checked_add(duration).ok_or(Rejection::Overflow)?;
        Ok(Plan {
            quote,
            total,
            materials,
            units,
            wages,
            finish_at,
        })
    }

    fn start_works(&mut self, tick: Tick, i: usize, id: RequestId, work: Work, plan: Plan) {
        let workers = self.works_rules().expect("planned").workers;
        let n = &mut Arc::make_mut(&mut self.nations)[i];
        // The validated map total bounds every recipient.
        n.treasury_minor -= plan.total;
        n.public_project = Some(PublicProject {
            id,
            work,
            started_at: tick,
            finish_at: plan.finish_at,
            workers,
            materials_minor: plan.materials,
            escrow: Escrow {
                material_units: plan.units,
                wages_minor: plan.wages,
            },
        });
        let nation = n.id;
        self.commit_material(i, &plan.quote);
        self.emit(
            tick,
            id,
            nation,
            Fact::WorksStarted {
                work,
                materials_minor: plan.materials,
                wages_minor: plan.wages,
                workers,
                finish_at: plan.finish_at,
            },
        );
        self.emit_imports(tick, id, nation, &plan.quote);
    }

    /// `new` cells of the validated area become road works.
    pub(super) fn start_road_works(
        &mut self,
        tick: Tick,
        id: RequestId,
        i: usize,
        area: Area,
        new: u32,
    ) -> Result<(), Rejection> {
        let rules = self.works_rules()?;
        let units = rules.road_material_per_cell * new;
        let wages = rules.road_wage_per_cell_minor * u64::from(new);
        let duration = rules.road_ticks_per_cell * u64::from(new);
        let plan = self.plan_works(i, tick, units, wages, duration)?;
        for cell in area.cells() {
            if self.land_use.at(cell) != CellUse::Road {
                self.land_use.set(cell, CellUse::RoadWorks);
                self.refresh_candidate(cell);
            }
        }
        let work = Work::Road {
            min: area.min(),
            max: area.max(),
        };
        self.start_works(tick, i, id, work, plan);
        Ok(())
    }

    pub(super) fn build_service(
        &mut self,
        tick: Tick,
        id: RequestId,
        nation: NationId,
        cell: Cell,
    ) -> Result<(), Rejection> {
        let i = self.governor_slot(id.actor, nation)?;
        let rules = self.works_rules()?;
        let map = &self.scenario.map;
        let land = map.land(cell);
        if land.owner != nation || !land.buildable {
            return Err(Rejection::NoEligibleSite);
        }
        if matches!(self.land_use.at(cell), CellUse::Road | CellUse::RoadWorks)
            || self.scenario.towns[i].at(cell).is_some()
            || !self.nations[i].vacant(cell)
        {
            return Err(Rejection::Occupied);
        }
        if !self.land_use.reachable(map, cell) {
            return Err(Rejection::NotConnected);
        }
        let c = &rules.clinic;
        let plan = self.plan_works(i, tick, c.material_units, c.wage_minor, c.duration_ticks)?;
        self.start_works(tick, i, id, Work::Clinic { cell }, plan);
        self.refresh_candidate(cell);
        Ok(())
    }

    /// Due projects settle in request ID order, after housing.
    pub(super) fn advance_public_works(&mut self, tick: Tick) {
        if !self
            .nations
            .iter()
            .any(|n| n.public_project.is_some_and(|p| p.finish_at == tick))
        {
            return;
        }
        let mut order = [0, 1, 2, 3];
        order.sort_unstable_by_key(|&i| self.nations[i].public_project.map(|p| p.id));
        for i in order {
            let Some(p) = self.nations[i].public_project else {
                continue;
            };
            if p.finish_at != tick {
                continue;
            }
            let capacity = self.works_rules().expect("project exists").clinic.capacity;
            let n = &mut Arc::make_mut(&mut self.nations)[i];
            n.public_project = None;
            p.escrow.settle(n);
            let nation = n.id;
            match p.work {
                Work::Clinic { cell } => {
                    n.clinics.push(Clinic {
                        id: p.id,
                        cell,
                        completed_at: tick,
                        capacity,
                    });
                    self.revalue_near(i, cell);
                }
                Work::Road { min, max } => {
                    let area = Area::new(min, max).expect("validated at start");
                    for cell in area.cells() {
                        if self.land_use.at(cell) == CellUse::RoadWorks {
                            self.land_use.set(cell, CellUse::Road);
                            self.road_cells[i] += 1;
                        }
                    }
                    for cell in area.cells().chain(area.ring()) {
                        self.refresh_candidate(cell);
                    }
                }
            }
            self.emit(
                tick,
                p.id,
                nation,
                Fact::WorksCompleted {
                    work: p.work,
                    wages_paid_minor: p.escrow.wages_minor,
                },
            );
        }
    }
}
