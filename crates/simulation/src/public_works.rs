//! Clinics, hospitals and stores built by the treasury through the construction
//! lifecycle: funded and staffed at start, held in escrow, finished on a due
//! tick. Runs only when the scenario has a `[public_works]` table. Roads go by
//! its prices, but they need no crew and open at once.
use crate::{
    Escrow, Goal, Nation, Simulation, Snapshot, Workplace,
    land_use::{WIDE, is_lot},
    roads::{PerKind, RoadTerms},
};
use game_core::{
    NationId, Tick,
    commands::{Fact, Rejection, RequestId, Sector, Service, Store, Work, Zone},
    curve::Point,
    grid::Cell,
    plot::Plot,
    road::RoadKind,
    squares::DEEP,
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::Arc};

const PPM: u64 = 1_000_000;
/// Orders the crew takes, the one under way included.
pub const LONGEST_QUEUE: usize = 8;
/// Centimetres from where a governor points to the middle of a store, at most.
const POINTED: i64 = 6_000;

#[derive(Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublicWorksRules {
    /// The crew for clinics and hospitals. It is hired while it has orders,
    /// away from regular jobs if needed.
    pub workers: u32,
    /// Per 16 metres of road.
    pub roads: PerKind<RoadTerms>,
    /// Absent where nobody can build bridges.
    pub bridges: Option<PerKind<RoadTerms>>,
    pub clinic: ClinicRules,
    /// A larger clinic, cheaper per resident. Absent when the scenario has none.
    pub hospital: Option<ServiceTerms>,
    /// Buildings for trade that a governor may place. None where they are not listed.
    #[serde(default)]
    pub stores: BTreeMap<Store, StoreTerms>,
}

/// What a store costs and takes, and the work that it gives.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoreTerms {
    /// Squares of its lot, along the road and away from it.
    pub lot: [u8; 2],
    pub jobs: u32,
    pub material_units: u32,
    pub wage_minor: u64,
    pub duration_ticks: u64,
    /// Milestones that a nation has to reach before it may place one. All of them
    /// where there are fewer.
    #[serde(default)]
    pub milestones: usize,
}

impl StoreTerms {
    fn validate(&self, price: u64) -> Result<(), String> {
        if !is_lot(self.lot) {
            return Err(format!(
                "public_works.stores: a lot is 2 to {WIDE} squares wide and 2 to {DEEP} deep"
            ));
        }
        if self.jobs == 0
            || self.material_units == 0
            || self.wage_minor == 0
            || self.duration_ticks == 0
        {
            return Err("public_works.stores: every value must be positive".into());
        }
        price
            .checked_mul(u64::from(self.material_units))
            .and_then(|m| m.checked_add(self.wage_minor))
            .map(|_| ())
            .ok_or_else(|| "public_works.stores: cost overflow".into())
    }

    fn bill(&self) -> Bill {
        Bill {
            units: self.material_units,
            wages: self.wage_minor,
            ticks: self.duration_ticks,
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

    /// None when the scenario has no such building.
    pub fn store(&self, store: Store) -> Option<&StoreTerms> {
        self.stores.get(&store)
    }

    pub(crate) fn validate(&self, price: u64) -> Result<(), String> {
        for terms in self.stores.values() {
            terms.validate(price)?;
        }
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

/// A project of the treasury. The crew works on its orders one after another.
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
        let services = self.public_projects.iter();
        let services = services.filter(|p| matches!(p.work, Work::Service { .. }));
        services.map(|&p| (p, p.work.cell()))
    }

    /// Stores that the governor ordered and the crew has yet to finish, each with its
    /// lot.
    pub fn store_works(&self) -> impl Iterator<Item = (PublicProject, Store, Cell)> + '_ {
        self.public_projects.iter().filter_map(|&p| match p.work {
            Work::Store { store, cell } => Some((p, store, cell)),
            Work::Service { .. } => None,
        })
    }

    /// People in the public crew, while it has work.
    pub(crate) fn public_crews(&self) -> u32 {
        self.public_projects.first().map_or(0, |p| p.workers)
    }

    /// No structure or project of this nation stands on the cell.
    pub(crate) fn vacant(&self, cell: Cell) -> bool {
        self.buildings.at(cell).is_none()
            && self.projects.iter().all(|p| p.cell != cell)
            && self.workplace_at(cell).is_none()
            && self.business_projects.iter().all(|p| p.cell != cell)
            && self.clinic_at(cell).is_none()
            && self.public_projects.iter().all(|p| p.work.cell() != cell)
    }
}

struct Plan {
    quote: crate::trade::MaterialQuote,
    total: u64,
    bill: Bill,
    started_at: Tick,
    finish_at: Tick,
}

/// What placing a store would do.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StorePlan {
    /// Where it would stand: the free ground beside a road that is nearest to where the
    /// governor points. None when there is none so near.
    pub site: Option<(Cell, Plot)>,
    /// The price of the material now, and the wages of the crew.
    pub price_minor: u64,
    pub outcome: Result<(), Rejection>,
}

impl StoreTerms {
    /// How many of so many milestones a nation needs.
    fn needed(&self, all: usize) -> usize {
        self.milestones.min(all)
    }
}

impl Snapshot {
    /// The milestone that a nation has yet to reach before it may place a store. None once
    /// it may, and where the scenario has no such building.
    pub fn store_goal(&self, nation: NationId, store: Store) -> Option<Goal<'_>> {
        let terms = self.scenario.public_works.as_ref()?.store(store)?;
        let goals = self.goals(nation);
        let last = terms.needed(goals.len()).checked_sub(1)?;
        let goal = goals.into_iter().nth(last);
        goal.filter(|g| g.reached_at.is_none())
    }

    /// What placing a store near a point would do now.
    pub fn plan_store(&self, nation: NationId, store: Store, at: Point) -> StorePlan {
        let refused = |why| StorePlan {
            site: None,
            price_minor: 0,
            outcome: Err(why),
        };
        let rules = self.scenario.public_works.as_ref();
        let Some(terms) = rules.and_then(|r| r.store(store)) else {
            return refused(Rejection::Unauthorized);
        };
        let Some(i) = self.nations.iter().position(|n| n.id == nation) else {
            return refused(Rejection::Unauthorized);
        };
        let site = self.store_site(i, terms, at);
        let outcome = self.store_works(i, terms, site.map(|s| s.0), self.tick);
        let price = crate::trade::material_price(&self.scenario, &self.nations, i);
        StorePlan {
            site,
            price_minor: price * u64::from(terms.material_units) + terms.wage_minor,
            outcome: outcome.map(|_| ()),
        }
    }

    fn store_site(&self, i: usize, terms: &StoreTerms, at: Point) -> Option<(Cell, Plot)> {
        let (scenario, n) = (&self.scenario, &self.nations[i]);
        let built = |cell| scenario.stands(i, n, cell);
        // Ground that is kept green stays green.
        let on = |zone| zone != Zone::Park;
        let home = (&scenario.map, n.id);
        (self.land_use).room(home, (&[at], POINTED), terms.lot, on, built)
    }

    fn store_works(
        &self,
        i: usize,
        terms: &StoreTerms,
        site: Option<Cell>,
        now: Tick,
    ) -> Result<Plan, Rejection> {
        let n = &self.nations[i];
        if n.milestones.len() < terms.needed(self.scenario.milestones.len()) {
            return Err(Rejection::Locked);
        }
        if site.is_none() {
            return Err(Rejection::NoEligibleSite);
        }
        n.jobs.checked_add(terms.jobs).ok_or(Rejection::Overflow)?;
        self.plan_works(i, now, terms.bill())
    }

    /// Check the crew, the stock and the treasury for a project ordered now.
    /// It is paid in full, also when it waits for the orders before it.
    fn plan_works(&self, i: usize, now: Tick, bill: Bill) -> Result<Plan, Rejection> {
        let rules = self.scenario.public_works.as_ref();
        let rules = rules.ok_or(Rejection::Unauthorized)?;
        let n = &self.nations[i];
        let orders = n.public_projects.len();
        if orders >= LONGEST_QUEUE {
            return Err(Rejection::QueueFull);
        }
        if orders == 0 && n.workers - n.employment().construction < rules.workers {
            return Err(Rejection::InsufficientWorkers);
        }
        let quote = crate::trade::quote(&self.scenario, &self.nations, i, bill.units)?;
        // Bounded at load for a clinic at the highest price.
        let total = quote.total + bill.wages;
        if n.treasury_minor < total {
            return Err(Rejection::InsufficientFunds);
        }
        let free_at = n.public_projects.iter().map(|p| p.finish_at).max();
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
}

impl Simulation {
    fn works_rules(&self) -> Result<&PublicWorksRules, Rejection> {
        self.scenario
            .public_works
            .as_ref()
            .ok_or(Rejection::Unauthorized)
    }

    fn start_works(&mut self, tick: Tick, i: usize, id: RequestId, work: Work, plan: Plan) {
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
        if self.land_use.at(cell).is_public() || self.scenario.stands(i, &self.nations[i], cell) {
            return Err(Rejection::Occupied);
        }
        if !self.land_use.reachable(cell) {
            return Err(Rejection::NotConnected);
        }
        let bill = Bill {
            units: terms.material_units,
            wages: terms.wage_minor,
            ticks: terms.duration_ticks,
        };
        let plan = self.snapshot().plan_works(i, tick, bill)?;
        self.start_works(tick, i, id, Work::Service { service, cell }, plan);
        self.refresh_candidate(cell);
        Ok(())
    }

    /// The treasury pays for a store on the free ground nearest to a point. It takes the
    /// lot at once, and the ground around it is cut into lots again.
    pub(super) fn build_store(
        &mut self,
        tick: Tick,
        id: RequestId,
        nation: NationId,
        store: Store,
        at: Point,
    ) -> Result<(), Rejection> {
        let i = self.governor_slot(id.actor, nation)?;
        let terms = *self
            .works_rules()?
            .store(store)
            .ok_or(Rejection::Unauthorized)?;
        let now = self.snapshot();
        let site = now.store_site(i, &terms, at);
        let plan = now.store_works(i, &terms, site.map(|s| s.0), tick)?;
        drop(now);
        let site = site.expect("planned");
        let work = Work::Store {
            store,
            cell: site.0,
        };
        self.start_works(tick, i, id, work, plan);
        self.take_lot(i, site);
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
            let scenario = Arc::clone(&self.scenario);
            let rules = scenario.public_works.as_ref().expect("a project of theirs");
            let n = &mut Arc::make_mut(&mut self.nations)[i];
            n.public_projects.retain(|q| q.id != p.id);
            p.escrow.settle(n);
            let nation = n.id;
            match p.work {
                Work::Service { service, cell } => n.clinics.push(Clinic {
                    id: p.id,
                    service,
                    cell,
                    completed_at: tick,
                    capacity: rules.service(service).map_or(0, |t| t.capacity),
                }),
                // Traders run it from here on: they pay the wages and the tax.
                Work::Store { store, cell } => {
                    let jobs = rules.store(store).map_or(0, |t| t.jobs);
                    Arc::make_mut(&mut n.workplaces).push(Workplace {
                        id: p.id,
                        cell,
                        sector: Sector::Commerce,
                        completed_at: tick,
                        jobs,
                        output_minor: p.materials_minor + p.escrow.wages_minor,
                        offices: false,
                        store: Some(store),
                    });
                    n.jobs += jobs;
                }
            }
            self.revalue_near(i, p.work.cell());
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
