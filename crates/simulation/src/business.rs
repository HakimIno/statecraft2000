//! Firms: commerce and industry build workplaces through the housing
//! lifecycle, and industry produces construction material. Runs only when the
//! scenario has a `[business]` table.
use crate::{DeveloperDecision, Escrow, Nation, Simulation, land_use::is_lot};
use game_core::{
    NationId, Tick,
    commands::{ActorId, Fact, Rejection, RequestId, Sector, Store},
    grid::{Cell, CellUse},
    plot::Plot,
};
use serde::{Deserialize, Serialize};
use std::{num::NonZeroU32, sync::Arc};

const PPM: u64 = 1_000_000;

#[derive(Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BusinessRules {
    /// Material each employed industrial worker makes in a month.
    pub units_per_worker: u32,
    /// Industry builds while stock covers fewer months of use than this and
    /// its monthly output is below average monthly use.
    pub target_cover_months: u64,
    /// Commerce builds while last month's sales covered this share of its wages.
    pub sales_cover_ppm: u64,
    /// After a workplace completes, before the next may start.
    pub cooldown_ticks: u64,
    /// Live projects the business developer may hold at once. One by default.
    #[serde(default = "crate::developer::one_project")]
    pub max_projects: u32,
    /// Commerce counts on migrants to fill new jobs while vacant jobs, with
    /// commercial jobs under way, stay below this share of workers. Zero by
    /// default: only idle workers count.
    #[serde(default)]
    pub vacancy_ppm: u64,
    /// The allowance is never fewer jobs than this, so that a small town gets
    /// work before people. Zero by default.
    #[serde(default)]
    pub vacancy_jobs: u32,
    /// What commerce builds on land for shops.
    pub commerce: WorkplaceRules,
    /// Large stores, which take the ground of several shops. None by default.
    #[serde(default)]
    stores: Option<StoreRules>,
    /// What it builds on land for offices. The same as shops by default.
    #[serde(default)]
    offices: Option<WorkplaceRules>,
    pub industry: WorkplaceRules,
    developers: Vec<BusinessDeveloper>,
}

#[derive(Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkplaceRules {
    pub jobs: u32,
    pub material_units: u32,
    pub workers: u32,
    pub wage_per_worker_minor: u64,
    pub duration_ticks: u64,
    pub expected_per_job_minor: u64,
    pub minimum_margin_minor: u64,
}

/// Large stores. A town keeps only so many of them.
#[derive(Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoreRules {
    /// Squares that they take, along the road and away from it: each the next of these
    /// that there is room for.
    lots: Vec<[u8; 2]>,
    /// Residents that keep one of their jobs.
    residents_per_job: u32,
    /// How long a shop stands before it makes way for a store. Forever by default.
    #[serde(default)]
    shops_stay_ticks: Option<u64>,
    terms: WorkplaceRules,
}

#[derive(Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct BusinessDeveloper {
    nation_id: u32,
    actor: NonZeroU32,
}

impl WorkplaceRules {
    fn validate(&self, name: &str, price: u64) -> Result<(), String> {
        if self.jobs == 0
            || self.material_units == 0
            || self.workers == 0
            || self.wage_per_worker_minor == 0
            || self.duration_ticks == 0
            || self.expected_per_job_minor == 0
            || self.minimum_margin_minor == 0
        {
            return Err(format!("business.{name}: every value must be positive"));
        }
        let cost = price
            .checked_mul(u64::from(self.material_units))
            .zip(
                self.wage_per_worker_minor
                    .checked_mul(u64::from(self.workers)),
            )
            .and_then(|(m, w)| m.checked_add(w));
        let expected = self
            .expected_per_job_minor
            .checked_mul(u64::from(self.jobs));
        if cost.is_none() || expected.is_none() {
            return Err(format!(
                "business.{name}: cost or expected proceeds overflow"
            ));
        }
        Ok(())
    }
}

impl BusinessRules {
    /// Commerce builds something else on land for offices than on land for shops.
    pub fn has_offices(&self) -> bool {
        self.offices.is_some()
    }

    pub(crate) fn validate(
        &self,
        nations: &[Nation],
        housing_actors: &[NonZeroU32],
        price: u64,
    ) -> Result<(), String> {
        self.commerce.validate("commerce", price)?;
        self.industry.validate("industry", price)?;
        if let Some(offices) = &self.offices {
            offices.validate("offices", price)?;
        }
        if let Some(stores) = &self.stores {
            stores.terms.validate("stores", price)?;
            if stores.lots.is_empty() || !stores.lots.iter().all(|&size| is_lot(size)) {
                return Err("business.stores: expected sizes of lots".into());
            }
            if stores.residents_per_job == 0 {
                return Err("business.stores: every value must be positive".into());
            }
            if stores.terms.jobs <= self.commerce.jobs {
                return Err("business.stores: a store has more jobs than a shop".into());
            }
        }
        if self.units_per_worker == 0 || self.target_cover_months == 0 || self.cooldown_ticks == 0 {
            return Err(
                "business: units_per_worker, target_cover_months and cooldown_ticks must be positive"
                    .into(),
            );
        }
        if !(1..=crate::developer::MAX_PROJECTS).contains(&self.max_projects) {
            return Err(format!(
                "business.max_projects must be 1 to {}",
                crate::developer::MAX_PROJECTS
            ));
        }
        if self.vacancy_ppm > PPM {
            return Err("business: vacancy_ppm is at most 1000000".into());
        }
        if self.sales_cover_ppm > PPM {
            return Err("business: sales_cover_ppm is at most 1000000".into());
        }
        if self.developers.len() != nations.len() {
            return Err("business.developers: one per nation, in nation order".into());
        }
        for (d, n) in self.developers.iter().zip(nations) {
            if d.nation_id != n.id.get() {
                return Err("business.developers: one per nation, in nation order".into());
            }
            if nations.iter().any(|o| o.governor == Some(d.actor))
                || housing_actors.contains(&d.actor)
                || self
                    .developers
                    .iter()
                    .filter(|o| o.actor == d.actor)
                    .count()
                    > 1
            {
                return Err("business: duplicate developer or governor actor".into());
            }
        }
        Ok(())
    }

    /// The usual workplace of a sector.
    pub fn sector(&self, sector: Sector) -> &WorkplaceRules {
        match sector {
            Sector::Commerce => &self.commerce,
            Sector::Industry => &self.industry,
        }
    }

    /// Whether firms build large stores.
    pub fn has_stores(&self) -> bool {
        self.stores.is_some()
    }

    /// Whatever sells and has more jobs than a shop is a store, also one that a governor
    /// chose.
    fn is_store(&self, sector: Sector, offices: bool, jobs: u32) -> bool {
        sector == Sector::Commerce && !offices && jobs > self.commerce.jobs
    }

    /// The workplace that a sector builds in one of its zones.
    pub fn in_zone(&self, sector: Sector, zone: CellUse) -> &WorkplaceRules {
        match (&self.offices, zone) {
            (Some(offices), CellUse::Offices) => offices,
            _ => self.sector(sector),
        }
    }
}

/// A business developer's live project.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkplaceProject {
    pub id: RequestId,
    pub cell: Cell,
    pub sector: Sector,
    pub started_at: Tick,
    pub finish_at: Tick,
    pub jobs: u32,
    pub workers: u32,
    pub fee_minor: u64,
    pub materials_minor: u64,
    pub escrow: Escrow,
    /// On land for offices, by the rules for offices.
    #[serde(default)]
    pub offices: bool,
}

/// A workplace a firm built. The opening ones belong to the town.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Workplace {
    pub id: RequestId,
    pub cell: Cell,
    pub sector: Sector,
    pub completed_at: Tick,
    pub jobs: u32,
    pub output_minor: u64,
    /// Its people work at desks, and earn the wage of an office.
    #[serde(default)]
    pub offices: bool,
    /// The building that a governor chose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub store: Option<Store>,
}

impl Nation {
    pub fn workplace_at(&self, cell: Cell) -> Option<&Workplace> {
        self.workplaces.iter().find(|w| w.cell == cell)
    }

    /// Jobs in industrial workplaces. Workers fill these first.
    pub fn industry_jobs(&self) -> u32 {
        self.workplaces
            .iter()
            .filter(|w| w.sector == Sector::Industry)
            .map(|w| w.jobs)
            .sum()
    }

    /// Jobs in offices, which pay more than others.
    pub fn office_jobs(&self) -> u32 {
        let offices = self.workplaces.iter().filter(|w| w.offices);
        offices.map(|w| w.jobs).sum()
    }

    /// The sector's account: employers for commerce, supplier for industry.
    pub fn sector_minor(&self, sector: Sector) -> u64 {
        match sector {
            Sector::Commerce => self.budget.map_or(0, |b| b.employers_minor),
            Sector::Industry => self.supplier_minor,
        }
    }

    pub(crate) fn sector_minor_mut(&mut self, sector: Sector) -> &mut u64 {
        match sector {
            Sector::Commerce => {
                &mut self
                    .budget
                    .as_mut()
                    .expect("business requires a budget")
                    .employers_minor
            }
            Sector::Industry => &mut self.supplier_minor,
        }
    }

    /// Material leaves stock and its price goes to industry. The month
    /// records the use and the sale.
    pub(crate) fn sell_material(&mut self, units: u32, amount: u64) {
        self.stock.units -= units;
        self.supplier_minor += amount;
        if let Some(b) = &mut self.budget {
            b.used_this_month += u64::from(units);
            b.sales_this_month += amount;
        }
    }

    /// Stock is below `months` of trailing use. With no use yet it is not.
    pub fn short_of_material(&self, months: u64) -> bool {
        let Some(b) = &self.budget else { return false };
        let used: u64 = b.material_use.iter().sum();
        used > 0 && u128::from(self.stock.units) * 12 < u128::from(months) * u128::from(used)
    }
}

/// What a sector's developer reads before land, labour and money.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SectorDemand {
    /// The developer would build now.
    pub builds: bool,
    /// Jobs the sector's sales or material use would pay for beyond its
    /// workplaces and those under way. Zero unless it builds.
    pub jobs: u32,
}

impl crate::Scenario {
    /// Jobs that a sector's projects will open, with those in stores that the governor
    /// ordered.
    fn jobs_under_way(&self, n: &Nation, sector: Sector) -> u32 {
        let own = n.business_projects.iter().filter(|p| p.sector == sector);
        let own: u32 = own.map(|p| p.jobs).sum();
        match sector {
            Sector::Industry => own,
            Sector::Commerce => own + self.jobs_ordered(n).sum::<u32>(),
        }
    }

    /// The jobs of each store that the governor ordered and the crew has yet to finish.
    fn jobs_ordered(&self, n: &Nation) -> impl Iterator<Item = u32> {
        let works = self.public_works.as_ref();
        let terms = move |(_, store, _)| works?.store(store);
        n.store_works().filter_map(terms).map(|t| t.jobs)
    }

    /// Whether the residents keep one more large store.
    fn wants_store(&self, n: &Nation, rules: &BusinessRules, stores: &StoreRules) -> bool {
        let built = n.workplaces.iter();
        let built = built.filter(|w| rules.is_store(w.sector, w.offices, w.jobs));
        let going_up = n.business_projects.iter();
        let mut going_up = going_up.filter(|p| rules.is_store(p.sector, p.offices, p.jobs));
        // They go up one at a time, and shops between them.
        if going_up.next().is_some() {
            return false;
        }
        let ordered = (self.jobs_ordered(n)).filter(|&jobs| jobs > rules.commerce.jobs);
        let jobs: u64 = built.map(|w| w.jobs).chain(ordered).map(u64::from).sum();
        let kept = u64::from(stores.residents_per_job);
        (jobs + u64::from(stores.terms.jobs)).saturating_mul(kept) <= n.residents.into()
    }

    /// Industry builds while stock is short and output, counting workplaces
    /// under way, falls short of use. Commerce builds while last month's
    /// sales covered its share of wages, counting the wages of jobs under way.
    pub(crate) fn sector_demand(&self, n: &Nation, sector: Sector) -> SectorDemand {
        let (Some(rules), Some(b)) = (&self.business, &n.budget) else {
            return SectorDemand::default();
        };
        let building = self.jobs_under_way(n, sector);
        let jobs = |n: u128| n.min(u32::MAX.into()) as u32;
        match sector {
            Sector::Industry => {
                let used = u128::from(b.material_use.iter().sum::<u64>());
                let per_job = u128::from(rules.units_per_worker) * 12;
                let capacity = u128::from(n.industry_jobs() + building) * per_job;
                let builds = n.short_of_material(rules.target_cover_months) && capacity < used;
                SectorDemand {
                    builds,
                    jobs: if builds {
                        jobs((used - capacity).div_ceil(per_job))
                    } else {
                        0
                    },
                }
            }
            Sector::Commerce => {
                let m = &b.last_month;
                let wages = self.budget.as_ref();
                let wage = u128::from(wages.map_or(0, |r| r.wage_minor));
                let office = u128::from(wages.map_or(0, |r| r.office_wage()));
                let under_way = n.business_projects.iter();
                let desks: u32 = under_way.filter(|p| p.offices).map(|p| p.jobs).sum();
                let committed = u128::from(m.wages_paid - m.industry_wages_paid)
                    + u128::from(building - desks) * wage
                    + u128::from(desks) * office;
                let sales = u128::from(m.consumption) * u128::from(PPM);
                let room = sales
                    .checked_div(rules.sales_cover_ppm.into())
                    .unwrap_or(u128::MAX);
                let builds = room >= committed;
                SectorDemand {
                    builds,
                    jobs: if builds {
                        jobs((room - committed).checked_div(wage).unwrap_or(0))
                    } else {
                        0
                    },
                }
            }
        }
    }
}

pub(super) struct WorkplacePlan {
    pub cell: Cell,
    /// The ground that a large store takes, where it is not one of the lots there are.
    ground: Option<Plot>,
    offices: bool,
    bill: WorkplaceBill,
}

/// What a workplace takes and brings, wherever it stands.
struct WorkplaceBill {
    quote: crate::trade::MaterialQuote,
    margin_minor: u64,
    jobs: u32,
    workers: u32,
    fee: u64,
    materials: u64,
    total: u64,
    escrow: Escrow,
    finish_at: Tick,
}

impl Simulation {
    pub(super) fn business_slot(
        &self,
        actor: ActorId,
        nation: NationId,
    ) -> Result<usize, Rejection> {
        self.scenario
            .business
            .as_ref()
            .and_then(|rules| {
                rules
                    .developers
                    .iter()
                    .position(|d| d.actor == actor.0 && d.nation_id == nation.get())
            })
            .ok_or(Rejection::Unauthorized)
    }

    fn zones_of(sector: Sector) -> &'static [CellUse] {
        match sector {
            Sector::Commerce => &[CellUse::Commercial, CellUse::Offices, CellUse::Mixed],
            Sector::Industry => &[CellUse::Industrial],
        }
    }

    /// Quote again at execution against live demand, inventory and labour. Of
    /// the best lots of a sector's zones, the one with the fewest workplaces of
    /// its kind under way that can be built on. An order names the lot.
    fn workplace_plan(
        &self,
        i: usize,
        start: Tick,
        sector: Sector,
        named: Option<Cell>,
    ) -> Result<WorkplacePlan, Rejection> {
        let rules = self
            .scenario
            .business
            .as_ref()
            .ok_or(Rejection::Unauthorized)?;
        let n = &self.nations[i];
        if n.term_ended() {
            return Err(Rejection::TermEnded);
        }
        if n.business_projects.len() >= rules.max_projects as usize {
            return Err(Rejection::AlreadyPending);
        }
        if let Some(last) = n.workplaces.last()
            && start
                < last
                    .completed_at
                    .checked_add(rules.cooldown_ticks)
                    .ok_or(Rejection::Overflow)?
        {
            return Err(Rejection::Cooldown);
        }
        n.budget.as_ref().ok_or(Rejection::Unauthorized)?;
        let demand = self.scenario.sector_demand(n, sector).builds;
        if !demand {
            return Err(Rejection::NoDemand);
        }
        if sector == Sector::Commerce
            && let Some(plan) = self.store_plan(i, start, rules, named)
        {
            return Ok(plan);
        }
        // Demand comes first, so a missing site means demand without land.
        let live = |zone| {
            let projects = n.business_projects.iter();
            projects
                .filter(|p| self.land_use.at(p.cell) == zone)
                .count()
        };
        let mut sites: Vec<_> = Self::zones_of(sector)
            .iter()
            .filter_map(|&zone| Some((live(zone), zone, self.first_work(i, zone)?)))
            .filter(|&(_, _, cell)| named.is_none_or(|n| n == cell))
            .collect();
        sites.sort_by_key(|&(live, _, _)| live);
        let mut refused = Rejection::NoEligibleSite;
        for (k, &(_, zone, cell)) in sites.iter().enumerate() {
            match self.workplace_on(i, start, sector, zone, cell) {
                Ok(plan) => return Ok(plan),
                Err(why) if k == 0 => refused = why,
                Err(_) => {}
            }
        }
        Err(refused)
    }

    /// A large store, where the town keeps one more and there is room for it. It takes
    /// the ground of empty lots and of shops that stood long enough.
    fn store_plan(
        &self,
        i: usize,
        start: Tick,
        rules: &BusinessRules,
        named: Option<Cell>,
    ) -> Option<WorkplacePlan> {
        let (stores, n) = (rules.stores.as_ref()?, &self.nations[i]);
        if !self.scenario.wants_store(n, rules, stores) {
            return None;
        }
        // Most are refused for want of people or money, which takes no search.
        let bill = self.workplace_bill(i, start, Sector::Commerce, &stores.terms);
        let bill = bill.ok()?;
        let long = stores.shops_stay_ticks;
        let may_go = |cell| {
            let shop = n.workplace_at(cell).zip(long);
            shop.is_some_and(|(w, long)| {
                self.land_use.at(cell) == CellUse::Commercial
                    && w.store.is_none()
                    && !rules.is_store(w.sector, w.offices, w.jobs)
                    && start.get().saturating_sub(w.completed_at.get()) >= long
            })
        };
        let built = n.workplaces.iter();
        let built = built.filter(|w| rules.is_store(w.sector, w.offices, w.jobs));
        let sizes = stores
            .lots
            .iter()
            .cycle()
            .skip(built.count() % stores.lots.len());
        let sizes = sizes.take(stores.lots.len()).copied();
        let (cell, ground) = self.ground_for_store(i, sizes, may_go)?;
        named.is_none_or(|n| n == cell).then_some(WorkplacePlan {
            cell,
            ground: Some(ground),
            offices: false,
            bill,
        })
    }

    fn workplace_on(
        &self,
        i: usize,
        start: Tick,
        sector: Sector,
        zone: CellUse,
        cell: Cell,
    ) -> Result<WorkplacePlan, Rejection> {
        let rules = self.scenario.business.as_ref().expect("checked");
        self.scenario.check_site(i, &self.nations[i], cell)?;
        Ok(WorkplacePlan {
            cell,
            ground: None,
            offices: rules.has_offices() && zone == CellUse::Offices,
            bill: self.workplace_bill(i, start, sector, rules.in_zone(sector, zone))?,
        })
    }

    /// Against the people, the stock and the money there are now.
    fn workplace_bill(
        &self,
        i: usize,
        start: Tick,
        sector: Sector,
        w: &WorkplaceRules,
    ) -> Result<WorkplaceBill, Rejection> {
        let rules = self.scenario.business.as_ref().expect("checked");
        let n = &self.nations[i];
        let construction = n.employment().construction;
        if n.workers - construction < w.workers {
            return Err(Rejection::InsufficientWorkers);
        }
        // Workers take industrial jobs first, so any worker outside them can
        // fill a new one. Commerce fills from idle workers and, within its
        // vacancy allowance, from migrants that vacant jobs will draw.
        let fillable = match sector {
            Sector::Industry => (n.workers - construction).saturating_sub(n.industry_jobs()),
            Sector::Commerce => {
                let building = self.scenario.jobs_under_way(n, sector);
                let allowance = (u64::from(n.workers) * rules.vacancy_ppm / PPM) as u32;
                let allowance = allowance.max(rules.vacancy_jobs);
                n.employment().available.saturating_add(
                    allowance
                        .saturating_sub(n.vacant_jobs())
                        .saturating_sub(building),
                )
            }
        };
        n.jobs.checked_add(w.jobs).ok_or(Rejection::Overflow)?;
        let quote = self.quote_material(i, w.material_units)?;
        let fee = n.permit_fee.ok_or(Rejection::Unauthorized)?.active_minor;
        // Bounded at load by the highest price the rules allow.
        let materials = quote.total;
        let wages_minor = w.wage_per_worker_minor * u64::from(w.workers);
        let total = (materials + wages_minor)
            .checked_add(fee)
            .ok_or(Rejection::Overflow)?;
        if n.sector_minor(sector) < total {
            return Err(Rejection::InsufficientFunds);
        }
        let risk = self.scenario.zoning.as_ref().map_or(0, |z| z.risk_minor);
        let expected = u64::from(fillable.min(w.jobs)) * w.expected_per_job_minor;
        let margin_minor = expected
            .checked_sub(total)
            .and_then(|m| m.checked_sub(risk))
            .filter(|m| *m >= w.minimum_margin_minor)
            .ok_or(Rejection::BelowMargin)?;
        let finish_at = start
            .checked_add(w.duration_ticks)
            .ok_or(Rejection::Overflow)?;
        finish_at
            .checked_add(rules.cooldown_ticks)
            .ok_or(Rejection::Overflow)?;
        Ok(WorkplaceBill {
            quote,
            margin_minor,
            jobs: w.jobs,
            workers: w.workers,
            fee,
            materials,
            total,
            escrow: Escrow {
                material_units: w.material_units,
                wages_minor,
            },
            finish_at,
        })
    }

    pub(super) fn start_workplace(
        &mut self,
        tick: Tick,
        id: RequestId,
        nation: NationId,
        cell: Cell,
        sector: Sector,
    ) -> Result<(), Rejection> {
        let i = self.business_slot(id.actor, nation)?;
        let WorkplacePlan {
            ground,
            offices,
            bill: plan,
            ..
        } = self.workplace_plan(i, tick, sector, Some(cell))?;
        let project = WorkplaceProject {
            id,
            cell,
            sector,
            started_at: tick,
            finish_at: plan.finish_at,
            jobs: plan.jobs,
            workers: plan.workers,
            fee_minor: plan.fee,
            materials_minor: plan.materials,
            escrow: plan.escrow,
            offices,
        };
        if let Some(ground) = ground {
            self.clear_shops(tick, id, i, (cell, &ground));
        }
        let n = &mut Arc::make_mut(&mut self.nations)[i];
        // The validated map total bounds every recipient.
        *n.sector_minor_mut(sector) -= plan.total;
        n.treasury_minor += plan.fee;
        n.business_projects.push(project);
        self.commit_material(i, &plan.quote);
        match ground {
            Some(ground) => self.take_lot(i, (cell, ground)),
            None => self.refresh_candidate(cell),
        }
        self.emit(
            tick,
            id,
            nation,
            Fact::WorkplaceStarted {
                cell,
                sector,
                fee_minor: plan.fee,
                materials_minor: plan.materials,
                wages_minor: plan.escrow.wages_minor,
                workers: project.workers,
                finish_at: plan.finish_at,
            },
        );
        self.emit_imports(tick, id, nation, &plan.quote);
        Ok(())
    }

    /// Shops make way for a store on their ground. Trade owns both, so nobody is paid.
    fn clear_shops(&mut self, tick: Tick, id: RequestId, i: usize, (store, ground): (Cell, &Plot)) {
        let under: Vec<Cell> = self.land_use.plots().under(ground).collect();
        let n = &self.nations[i];
        let gone = n.workplaces.iter().filter(|w| under.contains(&w.cell));
        let gone: Vec<(Cell, u32)> = gone.map(|w| (w.cell, w.jobs)).collect();
        if gone.is_empty() {
            return;
        }
        let n = &mut Arc::make_mut(&mut self.nations)[i];
        Arc::make_mut(&mut n.workplaces).retain(|w| !under.contains(&w.cell));
        let jobs = gone.iter().map(|&(_, jobs)| jobs).sum();
        n.jobs -= jobs;
        let nation = n.id;
        for &(cell, _) in &gone {
            self.revalue_near(i, cell);
        }
        let fact = Fact::ShopsReplaced {
            cell: store,
            shops: gone.len() as u32,
            jobs,
        };
        self.emit(tick, id, nation, fact);
    }

    /// Due workplaces open in request ID order, after housing.
    pub(super) fn advance_workplaces(&mut self, tick: Tick) {
        let mut due: Vec<(RequestId, usize)> = self
            .nations
            .iter()
            .enumerate()
            .flat_map(|(i, n)| {
                n.business_projects
                    .iter()
                    .filter(|p| p.finish_at == tick)
                    .map(move |p| (p.id, i))
            })
            .collect();
        if due.is_empty() {
            return;
        }
        due.sort_unstable();
        for (id, i) in due {
            let n = &mut Arc::make_mut(&mut self.nations)[i];
            let k = n
                .business_projects
                .iter()
                .position(|p| p.id == id)
                .expect("collected above");
            let p = n.business_projects.remove(k);
            p.escrow.settle(n);
            Arc::make_mut(&mut n.workplaces).push(Workplace {
                id: p.id,
                cell: p.cell,
                sector: p.sector,
                completed_at: tick,
                jobs: p.jobs,
                output_minor: p.materials_minor + p.escrow.wages_minor,
                offices: p.offices,
                store: None,
            });
            n.jobs += p.jobs;
            let nation = n.id;
            self.revalue_near(i, p.cell);
            self.emit(
                tick,
                p.id,
                nation,
                Fact::WorkplaceCompleted {
                    cell: p.cell,
                    sector: p.sector,
                    jobs: p.jobs,
                    wages_paid_minor: p.escrow.wages_minor,
                },
            );
        }
    }

    /// Industry first, then commerce. Both are recorded; at most one is proposed.
    pub(super) fn decide_business(&mut self) {
        let Some(at) = self.tick.next() else { return };
        for i in 0..self.nations.len() {
            let Some(rules) = &self.scenario.business else {
                return;
            };
            let actor = ActorId(rules.developers[i].actor);
            let nation = self.nations[i].id;
            let mut proposed = false;
            for (k, sector) in [Sector::Industry, Sector::Commerce].into_iter().enumerate() {
                let decision = match self.workplace_plan(i, at, sector, None) {
                    Ok(_) if proposed => Err(Rejection::AlreadyPending),
                    Ok(plan) => self
                        .queue_command(
                            actor,
                            at,
                            game_core::commands::Command::ProposeWorkplace {
                                nation,
                                cell: plan.cell,
                                sector,
                            },
                        )
                        .map(|_| {
                            proposed = true;
                            DeveloperDecision::Propose {
                                cell: plan.cell,
                                margin_minor: plan.bill.margin_minor,
                                execute_at: at,
                            }
                        }),
                    Err(reason) => Err(reason),
                };
                self.business_decisions[i][k] =
                    Some(decision.unwrap_or_else(DeveloperDecision::Wait));
            }
        }
    }
}
