//! Monthly money cycle, taxes and public debt. Runs only when the scenario
//! has a `[budget]` table. Every posting moves money between accounts that
//! already exist, so the map's total never changes.
use crate::{
    Nation, PermitFee, PermitRules, Simulation,
    economy::AdministrationPayment,
    population::POPULATION_INTERVAL,
    roads::{PerKind, RoadLengths, quoted},
};
use game_core::{
    NationId, Tick,
    commands::{Fact, Rejection, RequestId, Sector, Tax},
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

const PPM: u64 = 1_000_000;
const MONTHS: usize = 12;

/// The budget cycle shares the population month.
pub const BUDGET_INTERVAL: std::num::NonZeroU64 = POPULATION_INTERVAL;

#[derive(Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BudgetRules {
    /// Monthly wage per regular employed worker, paid by employers.
    pub wage_minor: u64,
    /// The same for work in offices, which is at least as much. As above without.
    #[serde(default)]
    pub office_wage_minor: Option<u64>,
    /// Monthly rent per occupied slot in a developer building.
    pub rent_per_slot_minor: u64,
    /// Share of the household balance spent at employers each month.
    pub consumption_ppm: u64,
    /// Monthly upkeep per road cell, paid to households as maintenance wages.
    pub road_upkeep_minor: PerKind<u64>,
    /// The same for a cell of a bridge. Only where bridges can be built.
    pub bridge_upkeep_minor: Option<PerKind<u64>>,
    /// Yearly interest on debt.
    pub interest_ppm: u64,
    /// Debt ceiling: this base plus a multiple of the last 12 months of taxes.
    pub debt_base_minor: u64,
    pub debt_revenue_multiple: u64,
    /// Consecutive months with unpaid obligations that end a nation's term.
    pub crisis_months: u32,
    pub income_tax: RateRules,
    pub property_tax: RateRules,
}

/// A rate changed like the permit fee: bounds, delay, cooldown and a cost.
#[derive(Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RateRules {
    pub initial_ppm: u64,
    pub min_ppm: u64,
    pub max_ppm: u64,
    pub administration_minor: u64,
    pub delay_ticks: u64,
    pub cooldown_ticks: u64,
}

impl RateRules {
    /// The permit fee mechanism, in parts per million.
    pub fn schedule_rules(&self) -> PermitRules {
        PermitRules {
            initial_minor: self.initial_ppm,
            min_minor: self.min_ppm,
            max_minor: self.max_ppm,
            administration_minor: self.administration_minor,
            delay_ticks: self.delay_ticks,
            cooldown_ticks: self.cooldown_ticks,
        }
    }
}

impl BudgetRules {
    pub(crate) fn validate(&self) -> Result<(), String> {
        for (name, rate) in [
            ("income_tax", &self.income_tax),
            ("property_tax", &self.property_tax),
        ] {
            rate.schedule_rules()
                .validate()
                .map_err(|e| e.replace("permit_fee", &format!("budget.{name}")))?;
            if rate.max_ppm > PPM {
                return Err(format!("budget.{name}: max_ppm is at most 1000000"));
            }
        }
        if self.consumption_ppm > PPM || self.interest_ppm > PPM {
            return Err("budget: consumption_ppm and interest_ppm are at most 1000000".into());
        }
        if self.crisis_months == 0 {
            return Err("budget: crisis_months must be positive".into());
        }
        if self.office_wage() < self.wage_minor {
            return Err("budget: office_wage_minor must be at least wage_minor".into());
        }
        Ok(())
    }

    pub fn office_wage(&self) -> u64 {
        self.office_wage_minor.unwrap_or(self.wage_minor)
    }

    fn rate(&self, tax: Tax) -> &RateRules {
        match tax {
            Tax::Income => &self.income_tax,
            Tax::Property => &self.property_tax,
        }
    }
}

/// One month of postings, for the governor's panel. Due amounts are what the
/// rules asked for; paid amounts are what the payer could cover.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Month {
    pub wages_due: u64,
    pub wages_paid: u64,
    pub income_tax: u64,
    pub rent: u64,
    pub consumption: u64,
    pub property_tax: u64,
    pub interest_due: u64,
    pub interest_paid: u64,
    pub upkeep_due: u64,
    pub upkeep_paid: u64,
    /// Clinic and hospital staff.
    #[serde(default)]
    pub staff_due: u64,
    #[serde(default)]
    pub staff_paid: u64,
    /// The industrial share of the wages above, paid from the supplier.
    #[serde(default)]
    pub industry_wages_due: u64,
    #[serde(default)]
    pub industry_wages_paid: u64,
    /// Material made by industry, and material and sales used since the last month.
    #[serde(default)]
    pub produced: u64,
    #[serde(default)]
    pub used: u64,
    #[serde(default)]
    pub material_sales: u64,
    /// Units bought from and sold to other nations.
    #[serde(default)]
    pub imported: u64,
    #[serde(default)]
    pub exported: u64,
    /// Relocation grants paid to households that moved in.
    #[serde(default)]
    pub grants: u64,
}

impl Month {
    pub fn taxes(&self) -> u64 {
        self.income_tax + self.property_tax
    }

    /// Interest, upkeep or staff left unpaid.
    pub fn shortfall(&self) -> u64 {
        (self.interest_due - self.interest_paid)
            + (self.upkeep_due - self.upkeep_paid)
            + (self.staff_due - self.staff_paid)
    }
}

/// A nation's fiscal state. The economy owns every field.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Budget {
    /// Stand-in for firms until companies exist.
    pub employers_minor: u64,
    /// Lenders outside the map.
    pub creditors_minor: u64,
    /// Scheduled like the permit fee. `active_minor` holds parts per million.
    pub income_tax: PermitFee,
    pub property_tax: PermitFee,
    pub debt_minor: u64,
    pub crisis_months: u32,
    pub ended_at: Option<Tick>,
    /// Taxes collected in each of the last 12 months, oldest first.
    pub revenue: [u64; MONTHS],
    pub last_month: Month,
    /// Remainders of yearly rates applied monthly, in millionths of a unit.
    carries: [u64; 2],
    /// Property tax remainders for commerce and industry.
    #[serde(default)]
    firm_carries: [u64; 2],
    /// Material used in each of the last 12 months, oldest first.
    #[serde(default)]
    pub material_use: [u64; MONTHS],
    #[serde(default)]
    pub used_this_month: u64,
    #[serde(default)]
    pub sales_this_month: u64,
    #[serde(default)]
    pub imported_this_month: u64,
    #[serde(default)]
    pub exported_this_month: u64,
    #[serde(default)]
    pub grants_this_month: u64,
    /// The nation's material price, present with trade.
    #[serde(default)]
    pub posted_price_minor: Option<u64>,
}

impl Budget {
    pub(crate) fn opening(rules: &BudgetRules, n: &Nation) -> Self {
        Self {
            employers_minor: n.employers_minor,
            creditors_minor: n.creditors_minor,
            income_tax: PermitFee::initial(&rules.income_tax.schedule_rules()),
            property_tax: PermitFee::initial(&rules.property_tax.schedule_rules()),
            debt_minor: 0,
            crisis_months: 0,
            ended_at: None,
            revenue: [0; MONTHS],
            last_month: Month::default(),
            carries: [0; 2],
            firm_carries: [0; 2],
            material_use: [0; MONTHS],
            used_this_month: 0,
            sales_this_month: 0,
            imported_this_month: 0,
            exported_this_month: 0,
            grants_this_month: 0,
            posted_price_minor: None,
        }
    }

    pub fn rate(&self, tax: Tax) -> &PermitFee {
        match tax {
            Tax::Income => &self.income_tax,
            Tax::Property => &self.property_tax,
        }
    }

    fn rate_mut(&mut self, tax: Tax) -> &mut PermitFee {
        match tax {
            Tax::Income => &mut self.income_tax,
            Tax::Property => &mut self.property_tax,
        }
    }

    pub fn debt_ceiling(&self, rules: &BudgetRules) -> u64 {
        let yearly: u64 = self.revenue.iter().sum();
        rules
            .debt_base_minor
            .saturating_add(yearly.saturating_mul(rules.debt_revenue_multiple))
    }
}

/// A yearly rate applied for one month, carrying the remainder.
fn monthly(carry: &mut u64, base: u64, ppm: u64) -> u64 {
    let scaled = u128::from(base) * u128::from(ppm) + u128::from(*carry);
    let divisor = u128::from(PPM) * MONTHS as u128;
    *carry = (scaled % divisor) as u64;
    (scaled / divisor) as u64
}

fn share(base: u64, ppm: u64) -> u64 {
    (u128::from(base) * u128::from(ppm) / u128::from(PPM)) as u64
}

impl BudgetRules {
    /// One nation's month, in the order of the budget contract.
    fn month(
        &self,
        n: &mut Nation,
        [roads, bridges]: RoadLengths,
        opening_slots: u32,
        staff_due: u64,
        units_per_worker: u32,
    ) {
        let mut b = n.budget.expect("enabled with the rules");
        let mut m = Month::default();

        // Workers fill industrial jobs first. Each makes material before pay.
        let regular = n.employment().regular;
        let industrial = n.industry_jobs().min(regular);
        m.produced = u64::from(industrial) * u64::from(units_per_worker);
        n.stock.units = n
            .stock
            .units
            .saturating_add(u32::try_from(m.produced).unwrap_or(u32::MAX));

        m.industry_wages_due = u64::from(industrial).saturating_mul(self.wage_minor);
        m.industry_wages_paid = m.industry_wages_due.min(n.supplier_minor);
        n.supplier_minor -= m.industry_wages_paid;
        // Of the rest, people take work in offices before any other.
        let offices = n.office_jobs().min(regular - industrial);
        let other = u64::from(regular - industrial - offices).saturating_mul(self.wage_minor);
        let commerce_due =
            (u64::from(offices).saturating_mul(self.office_wage())).saturating_add(other);
        let commerce_paid = commerce_due.min(b.employers_minor);
        b.employers_minor -= commerce_paid;
        m.wages_due = commerce_due + m.industry_wages_due;
        m.wages_paid = commerce_paid + m.industry_wages_paid;
        m.income_tax = share(m.wages_paid, b.income_tax.active_minor);
        n.households_minor += m.wages_paid - m.income_tax;
        n.treasury_minor += m.income_tax;

        // Opening homes are owner-occupied and fill first.
        let built_slots = n.housing_slots.saturating_sub(opening_slots);
        let renting = n.households.saturating_sub(opening_slots).min(built_slots);
        m.rent =
            (u64::from(renting).saturating_mul(self.rent_per_slot_minor)).min(n.households_minor);
        n.households_minor -= m.rent;
        n.developer_minor += m.rent;

        m.consumption = share(n.households_minor, self.consumption_ppm);
        n.households_minor -= m.consumption;
        b.employers_minor += m.consumption;

        let value: u64 = n.buildings.iter().map(|b| b.output_minor).sum();
        let due = monthly(&mut b.carries[0], value, b.property_tax.active_minor);
        m.property_tax = due.min(n.developer_minor);
        n.developer_minor -= m.property_tax;
        n.treasury_minor += m.property_tax;
        // Firms pay on their own workplaces from their own accounts.
        for (k, sector) in [Sector::Commerce, Sector::Industry].into_iter().enumerate() {
            let value: u64 = n
                .workplaces
                .iter()
                .filter(|w| w.sector == sector)
                .map(|w| w.output_minor)
                .sum();
            let due = monthly(&mut b.firm_carries[k], value, b.property_tax.active_minor);
            let account = match sector {
                Sector::Commerce => &mut b.employers_minor,
                Sector::Industry => &mut n.supplier_minor,
            };
            let paid = due.min(*account);
            *account -= paid;
            n.treasury_minor += paid;
            m.property_tax += paid;
        }

        // Creditors first. Unpaid interest is added to the debt.
        m.interest_due = monthly(&mut b.carries[1], b.debt_minor, self.interest_ppm);
        m.interest_paid = m.interest_due.min(n.treasury_minor);
        n.treasury_minor -= m.interest_paid;
        b.creditors_minor += m.interest_paid;
        b.debt_minor += m.interest_due - m.interest_paid;

        // Unpaid upkeep is maintenance not done. No money moves for it.
        let bridge = self.bridge_upkeep_minor.unwrap_or(self.road_upkeep_minor);
        m.upkeep_due = [(roads, self.road_upkeep_minor), (bridges, bridge)]
            .iter()
            .flat_map(|(lengths, each)| {
                let each = [each.lane, each.street, each.avenue];
                std::iter::zip(each, lengths).map(|(each, &long)| quoted(each, long))
            })
            .fold(0, u64::saturating_add);
        m.upkeep_paid = m.upkeep_due.min(n.treasury_minor);
        n.treasury_minor -= m.upkeep_paid;
        n.households_minor += m.upkeep_paid;

        // Unpaid staff is service not given. No money moves for it.
        m.staff_due = staff_due;
        m.staff_paid = m.staff_due.min(n.treasury_minor);
        n.treasury_minor -= m.staff_paid;
        n.households_minor += m.staff_paid;

        b.revenue.rotate_left(1);
        b.revenue[MONTHS - 1] = m.taxes();
        b.material_use.rotate_left(1);
        b.material_use[MONTHS - 1] = b.used_this_month;
        m.used = b.used_this_month;
        m.material_sales = b.sales_this_month;
        m.imported = b.imported_this_month;
        m.exported = b.exported_this_month;
        m.grants = b.grants_this_month;
        b.used_this_month = 0;
        b.sales_this_month = 0;
        b.imported_this_month = 0;
        b.exported_this_month = 0;
        b.grants_this_month = 0;
        b.crisis_months = if m.shortfall() > 0 {
            b.crisis_months + 1
        } else {
            0
        };
        b.last_month = m;
        n.budget = Some(b);
    }
}

impl Simulation {
    pub(super) fn advance_budget(&mut self, tick: Tick) {
        if !tick.is_due(BUDGET_INTERVAL) {
            return;
        }
        let Some(rules) = &self.scenario.budget else {
            return;
        };
        let road_lengths = &self.road_lengths;
        let towns = &self.scenario.towns;
        let works = self.scenario.public_works.as_ref();
        let units = self
            .scenario
            .business
            .as_ref()
            .map_or(0, |b| b.units_per_worker);
        let nations = Arc::make_mut(&mut self.nations);
        for (i, n) in nations.iter_mut().enumerate() {
            let staff = works.map_or(0, |w| w.staff_due(n));
            let opening = towns[i].slots() as u32 - n.cleared.slots;
            rules.month(n, road_lengths[i], opening, staff, units);
            let b = n.budget.as_mut().expect("enabled with the rules");
            if b.ended_at.is_none() && b.crisis_months >= rules.crisis_months {
                b.ended_at = Some(tick);
            }
        }
    }

    /// Activate due tax rates at the start of a tick, like permit fees.
    pub(super) fn activate_taxes(&mut self, tick: Tick) {
        for i in 0..self.nations.len() {
            let Some(mut b) = self.nations[i].budget else {
                continue;
            };
            for tax in [Tax::Income, Tax::Property] {
                if let Some((id, old_ppm)) = b.rate_mut(tax).activate(tick) {
                    let new_ppm = b.rate(tax).active_minor;
                    Arc::make_mut(&mut self.nations)[i].budget = Some(b);
                    let nation = self.nations[i].id;
                    self.emit(
                        tick,
                        id,
                        nation,
                        Fact::TaxRateActivated {
                            tax,
                            old_ppm,
                            new_ppm,
                        },
                    );
                }
            }
        }
    }

    fn budget_rules(&self) -> Result<&BudgetRules, Rejection> {
        self.scenario.budget.as_ref().ok_or(Rejection::Unauthorized)
    }

    pub(super) fn set_tax_rate(
        &mut self,
        tick: Tick,
        id: RequestId,
        nation: NationId,
        tax: Tax,
        rate_ppm: u64,
    ) -> Result<(), Rejection> {
        let i = self.governor_slot(id.actor, nation)?;
        let rules = self.budget_rules()?.rate(tax).schedule_rules();
        let current = &self.nations[i];
        let mut b = current.budget.ok_or(Rejection::Unauthorized)?;
        let rate = b.rate_mut(tax);
        let old_ppm = rate.active_minor;
        let (pending, next_change) = rate.plan(&rules, id, tick, rate_ppm)?;
        let amount_minor = rules.administration_minor;
        let payment = AdministrationPayment::plan(current, amount_minor)?;

        rate.schedule(pending, next_change);
        let target = &mut Arc::make_mut(&mut self.nations)[i];
        payment.commit(target);
        target.budget = Some(b);
        self.emit(tick, id, nation, Fact::AdministrationPaid { amount_minor });
        self.emit(
            tick,
            id,
            nation,
            Fact::TaxRateScheduled {
                tax,
                old_ppm,
                new_ppm: rate_ppm,
                effective_at: pending.effective_at,
            },
        );
        Ok(())
    }

    pub(super) fn borrow(
        &mut self,
        tick: Tick,
        id: RequestId,
        nation: NationId,
        amount_minor: u64,
    ) -> Result<(), Rejection> {
        let i = self.governor_slot(id.actor, nation)?;
        let rules = self.budget_rules()?;
        let n = &self.nations[i];
        let mut b = n.budget.ok_or(Rejection::Unauthorized)?;
        if amount_minor == 0 {
            return Err(Rejection::Unchanged);
        }
        if b.crisis_months > 0 {
            return Err(Rejection::FiscalCrisis);
        }
        let debt = b
            .debt_minor
            .checked_add(amount_minor)
            .ok_or(Rejection::Overflow)?;
        if debt > b.debt_ceiling(rules) {
            return Err(Rejection::DebtLimit);
        }
        if b.creditors_minor < amount_minor {
            return Err(Rejection::InsufficientFunds);
        }
        b.creditors_minor -= amount_minor;
        b.debt_minor = debt;
        let target = &mut Arc::make_mut(&mut self.nations)[i];
        // The validated map total bounds every balance.
        target.treasury_minor += amount_minor;
        target.budget = Some(b);
        self.emit(
            tick,
            id,
            nation,
            Fact::Borrowed {
                amount_minor,
                debt_minor: debt,
            },
        );
        Ok(())
    }

    pub(super) fn repay(
        &mut self,
        tick: Tick,
        id: RequestId,
        nation: NationId,
        amount_minor: u64,
    ) -> Result<(), Rejection> {
        let i = self.governor_slot(id.actor, nation)?;
        self.budget_rules()?;
        let n = &self.nations[i];
        let mut b = n.budget.ok_or(Rejection::Unauthorized)?;
        let amount_minor = amount_minor.min(b.debt_minor);
        if amount_minor == 0 {
            return Err(Rejection::Unchanged);
        }
        if n.treasury_minor < amount_minor {
            return Err(Rejection::InsufficientFunds);
        }
        b.debt_minor -= amount_minor;
        b.creditors_minor += amount_minor;
        let target = &mut Arc::make_mut(&mut self.nations)[i];
        target.treasury_minor -= amount_minor;
        target.budget = Some(b);
        self.emit(
            tick,
            id,
            nation,
            Fact::Repaid {
                amount_minor,
                debt_minor: b.debt_minor,
            },
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monthly_rates_carry_remainders_into_exact_yearly_totals() {
        let mut carry = 0;
        let year: u64 = (0..12)
            .map(|_| monthly(&mut carry, 1_000_001, 50_000))
            .sum();
        assert_eq!(year, 50_000, "5% of 1,000,001 rounded down over the year");
        assert_eq!(share(999, 500_000), 499);
    }
}
