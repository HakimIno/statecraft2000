//! Roads, clinics and hospitals built by the treasury through the construction
//! lifecycle: funded and staffed at start, held in escrow, finished on a due
//! tick. Runs only when the scenario has a `[public_works]` table.
use crate::{Escrow, Nation, Simulation, Snapshot, land_use::MAX_ROAD_CELLS, roads::PerKind};
use game_core::{
    NationId, Tick,
    commands::{Fact, Rejection, RequestId, Service, Work},
    grid::Cell,
    road::RoadKind,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

const PPM: u64 = 1_000_000;
/// Orders each crew takes, the one under way included.
pub const LONGEST_QUEUE: usize = 8;

#[derive(Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublicWorksRules {
    /// The road crew, and the crew for clinics and hospitals. Each is hired
    /// while it has orders, away from regular jobs if needed.
    pub workers: u32,
    pub roads: PerKind<RoadTerms>,
    /// Absent where nobody can build bridges.
    pub bridges: Option<PerKind<RoadTerms>>,
    pub clinic: ClinicRules,
    /// A larger clinic, cheaper per resident. Absent when the scenario has none.
    pub hospital: Option<ServiceTerms>,
}

/// What one cell of a road or a bridge costs and takes, new or made wider.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoadTerms {
    pub material_units: u32,
    pub wage_minor: u64,
    pub ticks: u64,
}

impl RoadTerms {
    fn validate(&self, price: u64) -> Result<(), String> {
        if self.material_units == 0 || self.wage_minor == 0 || self.ticks == 0 {
            return Err("public_works.roads: units, wages and ticks must be positive".into());
        }
        let units = u64::from(self.material_units).checked_mul(MAX_ROAD_CELLS);
        let cost = price
            .checked_mul(u64::from(self.material_units))
            .and_then(|m| m.checked_add(self.wage_minor))
            .and_then(|c| c.checked_mul(MAX_ROAD_CELLS));
        let queue = MAX_ROAD_CELLS * LONGEST_QUEUE as u64;
        if units.is_none_or(|u| u32::try_from(u).is_err())
            || cost.is_none()
            || self.ticks.checked_mul(queue).is_none()
        {
            return Err("public_works: cost or duration overflow".into());
        }
        Ok(())
    }

    /// For a whole road. Bounded at load for the longest one.
    pub fn of(&self, cells: u32) -> Bill {
        Bill {
            units: self.material_units * cells,
            wages: self.wage_minor * u64::from(cells),
            ticks: self.ticks * u64::from(cells),
        }
    }
}

/// What a project takes: material, wages and time.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Bill {
    pub units: u32,
    pub wages: u64,
    pub ticks: u64,
}

impl std::ops::Add for Bill {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self {
            units: self.units + other.units,
            wages: self.wages + other.wages,
            ticks: self.ticks + other.ticks,
        }
    }
}

/// What one public health building costs, takes and serves.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServiceTerms {
    pub material_units: u32,
    pub wage_minor: u64,
    pub duration_ticks: u64,
    /// Residents it serves.
    pub capacity: u32,
    /// Monthly staff cost, paid by the treasury to households.
    pub staff_minor: u64,
}

impl ServiceTerms {
    fn validate(&self, price: u64) -> Result<(), String> {
        if self.material_units == 0
            || self.wage_minor == 0
            || self.duration_ticks == 0
            || self.capacity == 0
            || self.staff_minor == 0
        {
            return Err("public_works: quantities, wages and durations must be positive".into());
        }
        price
            .checked_mul(u64::from(self.material_units))
            .and_then(|m| m.checked_add(self.wage_minor))
            .map(|_| ())
            .ok_or_else(|| "public_works: cost or duration overflow".into())
    }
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
    /// None when the scenario has no such building.
    pub fn service(&self, service: Service) -> Option<ServiceTerms> {
        let c = &self.clinic;
        match service {
            Service::Clinic => Some(ServiceTerms {
                material_units: c.material_units,
                wage_minor: c.wage_minor,
                duration_ticks: c.duration_ticks,
                capacity: c.capacity,
                staff_minor: c.staff_minor,
            }),
            Service::Hospital => self.hospital,
        }
    }

    /// Monthly staff cost of every clinic and hospital a nation runs.
    pub(crate) fn staff_due(&self, n: &Nation) -> u64 {
        n.clinics
            .iter()
            .filter_map(|c| self.service(c.service))
            .fold(0, |sum, t| sum.saturating_add(t.staff_minor))
    }

    pub(crate) fn validate(&self, price: u64) -> Result<(), String> {
        if self.workers == 0 {
            return Err("public_works: quantities, wages and durations must be positive".into());
        }
        for service in [Service::Clinic, Service::Hospital] {
            if let Some(terms) = self.service(service) {
                terms.validate(price)?;
            }
        }
        if self.clinic.death_reduction_ppm > PPM {
            return Err("public_works.clinic: death_reduction_ppm is at most 1000000".into());
        }
        for terms in [Some(self.roads), self.bridges].into_iter().flatten() {
            for kind in RoadKind::ALL {
                terms.of(kind).validate(price)?;
            }
        }
        Ok(())
    }
}

/// A project of the treasury. Each crew works on its orders one after another.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublicProject {
    pub id: RequestId,
    pub work: Work,
    /// When the crew gets to it. Later than now while it waits its turn.
    pub started_at: Tick,
    pub finish_at: Tick,
    pub workers: u32,
    pub materials_minor: u64,
    pub escrow: Escrow,
}

impl PublicProject {
    fn crew(&self) -> Crew {
        match self.work {
            Work::Road { .. } => Crew::Roads,
            Work::Service { .. } => Crew::Services,
        }
    }
}

/// Roads do not wait for a hospital, nor a clinic for a long road.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Crew {
    Roads,
    Services,
}

/// A completed clinic or hospital.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clinic {
    pub id: RequestId,
    pub service: Service,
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

    /// Clinics and hospitals under construction or waiting for the crew, each
    /// with its cell.
    pub fn clinic_works(&self) -> impl Iterator<Item = (PublicProject, Cell)> + '_ {
        self.public_projects.iter().filter_map(|&p| match p.work {
            Work::Service { cell, .. } => Some((p, cell)),
            Work::Road { .. } => None,
        })
    }

    fn crew_orders(&self, crew: Crew) -> impl Iterator<Item = &PublicProject> + '_ {
        self.public_projects
            .iter()
            .filter(move |p| p.crew() == crew)
    }

    /// People in the public crews that have work.
    pub(crate) fn public_crews(&self) -> u32 {
        [Crew::Roads, Crew::Services]
            .into_iter()
            .filter_map(|crew| self.crew_orders(crew).next())
            .map(|p| p.workers)
            .sum()
    }

    /// No structure or project of this nation stands on the cell.
    pub(crate) fn vacant(&self, cell: Cell) -> bool {
        self.buildings.at(cell).is_none()
            && self.projects.iter().all(|p| p.cell != cell)
            && self.workplace_at(cell).is_none()
            && self.business_projects.iter().all(|p| p.cell != cell)
            && self.clinic_at(cell).is_none()
            && self.clinic_works().all(|(_, c)| c != cell)
    }
}

pub(crate) struct Plan {
    quote: crate::trade::MaterialQuote,
    total: u64,
    bill: Bill,
    started_at: Tick,
    finish_at: Tick,
}

impl Snapshot {
    /// Check the crew, the stock and the treasury for a project ordered now.
    /// It is paid in full, also when it waits for the orders before it.
    pub(crate) fn plan_works(
        &self,
        i: usize,
        now: Tick,
        crew: Crew,
        bill: Bill,
    ) -> Result<Plan, Rejection> {
        let rules = self.scenario.public_works.as_ref();
        let rules = rules.ok_or(Rejection::Unauthorized)?;
        let n = &self.nations[i];
        let orders = n.crew_orders(crew).count();
        if orders >= LONGEST_QUEUE {
            return Err(Rejection::QueueFull);
        }
        if orders == 0 && n.workers - n.employment().construction < rules.workers {
            return Err(Rejection::InsufficientWorkers);
        }
        let quote = crate::trade::quote(&self.scenario, &self.nations, i, bill.units)?;
        // Bounded at load for the longest road and for a clinic at the highest price.
        let total = quote.total + bill.wages;
        if n.treasury_minor < total {
            return Err(Rejection::InsufficientFunds);
        }
        let free_at = n.crew_orders(crew).map(|p| p.finish_at).max();
        let started_at = free_at.map_or(now, |at| at.max(now));
        let finish_at = started_at.checked_add(bill.ticks);
        Ok(Plan {
            quote,
            total,
            bill,
            started_at,
            finish_at: finish_at.ok_or(Rejection::Overflow)?,
        })
    }

    /// What the treasury would pay now. Material that nobody sells counts at
    /// the nation's own price.
    pub(crate) fn works_cost(&self, i: usize, bill: Bill) -> u64 {
        let quote = crate::trade::quote(&self.scenario, &self.nations, i, bill.units);
        let price = crate::trade::material_price(&self.scenario, &self.nations, i);
        bill.wages + quote.map_or(price * u64::from(bill.units), |q| q.total)
    }
}

impl Simulation {
    fn works_rules(&self) -> Result<&PublicWorksRules, Rejection> {
        self.scenario
            .public_works
            .as_ref()
            .ok_or(Rejection::Unauthorized)
    }

    pub(crate) fn start_works(
        &mut self,
        tick: Tick,
        i: usize,
        id: RequestId,
        work: Work,
        plan: Plan,
    ) {
        let workers = self.works_rules().expect("planned").workers;
        let n = &mut Arc::make_mut(&mut self.nations)[i];
        // The validated map total bounds every recipient.
        n.treasury_minor -= plan.total;
        n.public_projects.push(PublicProject {
            id,
            work,
            started_at: plan.started_at,
            finish_at: plan.finish_at,
            workers,
            materials_minor: plan.quote.total,
            escrow: Escrow {
                material_units: plan.bill.units,
                wages_minor: plan.bill.wages,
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
                materials_minor: plan.quote.total,
                wages_minor: plan.bill.wages,
                workers,
                finish_at: plan.finish_at,
            },
        );
        self.emit_imports(tick, id, nation, &plan.quote);
    }

    pub(super) fn build_service(
        &mut self,
        tick: Tick,
        id: RequestId,
        nation: NationId,
        service: Service,
        cell: Cell,
    ) -> Result<(), Rejection> {
        let i = self.governor_slot(id.actor, nation)?;
        let terms = self
            .works_rules()?
            .service(service)
            .ok_or(Rejection::Unauthorized)?;
        if service == Service::Hospital
            && !self
                .scenario
                .unlocked(&self.nations[i], crate::Unlock::Hospital)
        {
            return Err(Rejection::Locked);
        }
        let map = &self.scenario.map;
        let land = map.land(cell);
        if land.owner != nation || !land.buildable {
            return Err(Rejection::NoEligibleSite);
        }
        if self.land_use.at(cell).is_public()
            || self.scenario.towns[i].at(cell).is_some()
            || !self.nations[i].vacant(cell)
        {
            return Err(Rejection::Occupied);
        }
        if !self.land_use.reachable(map, cell) {
            return Err(Rejection::NotConnected);
        }
        let bill = Bill {
            units: terms.material_units,
            wages: terms.wage_minor,
            ticks: terms.duration_ticks,
        };
        let plan = self.snapshot().plan_works(i, tick, Crew::Services, bill)?;
        self.start_works(tick, i, id, Work::Service { service, cell }, plan);
        self.refresh_candidate(cell);
        Ok(())
    }

    /// Due projects settle in request ID order, after housing.
    pub(super) fn advance_public_works(&mut self, tick: Tick) {
        let mut due: Vec<(PublicProject, usize)> = Vec::new();
        for (i, n) in self.nations.iter().enumerate() {
            let done = n.public_projects.iter().filter(|p| p.finish_at == tick);
            due.extend(done.map(|&p| (p, i)));
        }
        due.sort_unstable_by_key(|(p, _)| p.id);
        for (p, i) in due {
            let capacity = match p.work {
                Work::Service { service, .. } => self
                    .works_rules()
                    .ok()
                    .and_then(|r| r.service(service))
                    .map_or(0, |t| t.capacity),
                Work::Road { .. } => 0,
            };
            let n = &mut Arc::make_mut(&mut self.nations)[i];
            n.public_projects.retain(|q| q.id != p.id);
            p.escrow.settle(n);
            let nation = n.id;
            match p.work {
                Work::Service { service, cell } => {
                    n.clinics.push(Clinic {
                        id: p.id,
                        service,
                        cell,
                        completed_at: tick,
                        capacity,
                    });
                    self.revalue_near(i, cell);
                }
                Work::Road { path, kind, .. } => self.finish_road(i, &path, kind),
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
