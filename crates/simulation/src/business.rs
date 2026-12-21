//! Firms: commerce and industry build workplaces through the housing
//! lifecycle, and industry produces construction material. Runs only when the
//! scenario has a `[business]` table.
use crate::{DeveloperDecision, Escrow, Nation, Simulation};
use game_core::{
    NationId, Tick,
    commands::{ActorId, Fact, Rejection, RequestId, Sector},
    grid::{Cell, CellUse},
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
    pub commerce: WorkplaceRules,
    pub industry: WorkplaceRules,
    developers: [BusinessDeveloper; 4],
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
    pub(crate) fn validate(
        &self,
        nations: &[Nation; 4],
        housing_actors: &[NonZeroU32],
        price: u64,
    ) -> Result<(), String> {
        self.commerce.validate("commerce", price)?;
        self.industry.validate("industry", price)?;
        if self.units_per_worker == 0 || self.target_cover_months == 0 || self.cooldown_ticks == 0 {
            return Err(
                "business: units_per_worker, target_cover_months and cooldown_ticks must be positive"
                    .into(),
            );
        }
        if self.sales_cover_ppm > PPM {
            return Err("business: sales_cover_ppm is at most 1000000".into());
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

    pub fn sector(&self, sector: Sector) -> &WorkplaceRules {
        match sector {
            Sector::Commerce => &self.commerce,
            Sector::Industry => &self.industry,
        }
    }
}

/// The business developer's one live project.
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

    /// The sector's account: employers for commerce, supplier for industry.
    pub fn sector_minor(&self, sector: Sector) -> u64 {
        match sector {
            Sector::Commerce => self.budget.map_or(0, |b| b.employers_minor),
            Sector::Industry => self.supplier_minor,
        }
    }

    fn sector_minor_mut(&mut self, sector: Sector) -> &mut u64 {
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

pub(super) struct WorkplacePlan {
    quote: crate::trade::MaterialQuote,
    pub cell: Cell,
    pub margin_minor: u64,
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

    fn zone_of(sector: Sector) -> CellUse {
        match sector {
            Sector::Commerce => CellUse::Commercial,
            Sector::Industry => CellUse::Industrial,
        }
    }

    /// Quote again at execution against live demand, inventory and labour.
    pub(super) fn workplace_plan(
        &self,
        i: usize,
        start: Tick,
        sector: Sector,
    ) -> Result<WorkplacePlan, Rejection> {
        let rules = self
            .scenario
            .business
            .as_ref()
            .ok_or(Rejection::Unauthorized)?;
        let w = rules.sector(sector);
        let n = &self.nations[i];
        if n.term_ended() {
            return Err(Rejection::TermEnded);
        }
        if n.business_project.is_some() {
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
        let b = n.budget.as_ref().ok_or(Rejection::Unauthorized)?;
        let m = &b.last_month;
        let demand = match sector {
            // Short of stock, and what industry makes falls short of use.
            Sector::Industry => {
                let used: u64 = b.material_use.iter().sum();
                let capacity = u64::from(n.industry_jobs()) * u64::from(rules.units_per_worker);
                n.short_of_material(rules.target_cover_months)
                    && u128::from(capacity) * 12 < u128::from(used)
            }
            Sector::Commerce => {
                let wages = m.wages_paid - m.industry_wages_paid;
                u128::from(m.consumption) * u128::from(PPM)
                    >= u128::from(wages) * u128::from(rules.sales_cover_ppm)
            }
        };
        if !demand {
            return Err(Rejection::NoDemand);
        }
        // Demand comes first, so a missing site means demand without land.
        let cell = self
            .first_candidate(i, Self::zone_of(sector))
            .ok_or(Rejection::NoEligibleSite)?;
        self.scenario.check_site(i, n, cell)?;
        let construction = n.employment().construction;
        if n.workers - construction < w.workers {
            return Err(Rejection::InsufficientWorkers);
        }
        // Workers take industrial jobs first, so any worker outside them can
        // fill a new one. Commerce only fills from idle workers.
        let fillable = match sector {
            Sector::Industry => (n.workers - construction).saturating_sub(n.industry_jobs()),
            Sector::Commerce => n.employment().available,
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
        Ok(WorkplacePlan {
            quote,
            cell,
            margin_minor,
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
        let plan = self.workplace_plan(i, tick, sector)?;
        if plan.cell != cell {
            return Err(Rejection::NoEligibleSite);
        }
        let rules = self.scenario.business.as_ref().expect("planned");
        let w = rules.sector(sector);
        let project = WorkplaceProject {
            id,
            cell,
            sector,
            started_at: tick,
            finish_at: plan.finish_at,
            jobs: w.jobs,
            workers: w.workers,
            fee_minor: plan.fee,
            materials_minor: plan.materials,
            escrow: plan.escrow,
        };
        let n = &mut Arc::make_mut(&mut self.nations)[i];
        // The validated map total bounds every recipient.
        *n.sector_minor_mut(sector) -= plan.total;
        n.treasury_minor += plan.fee;
        n.business_project = Some(project);
        self.commit_material(i, &plan.quote);
        self.refresh_candidate(cell);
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

    /// Due workplaces open in request ID order, after housing.
    pub(super) fn advance_workplaces(&mut self, tick: Tick) {
        if !self
            .nations
            .iter()
            .any(|n| n.business_project.is_some_and(|p| p.finish_at == tick))
        {
            return;
        }
        let mut order = [0, 1, 2, 3];
        order.sort_unstable_by_key(|&i| self.nations[i].business_project.map(|p| p.id));
        for i in order {
            let Some(p) = self.nations[i].business_project else {
                continue;
            };
            if p.finish_at != tick {
                continue;
            }
            let n = &mut Arc::make_mut(&mut self.nations)[i];
            n.business_project = None;
            p.escrow.settle(n);
            Arc::make_mut(&mut n.workplaces).push(Workplace {
                id: p.id,
                cell: p.cell,
                sector: p.sector,
                completed_at: tick,
                jobs: p.jobs,
                output_minor: p.materials_minor + p.escrow.wages_minor,
            });
            n.jobs += p.jobs;
            let nation = n.id;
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
                let decision = match self.workplace_plan(i, at, sector) {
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
                                margin_minor: plan.margin_minor,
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
