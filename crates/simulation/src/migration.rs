//! Migration between nations by living standard, and the relocation grant
//! ([ADR 0027](../../../docs/adr/0027-goals-and-rivals.md)). Runs inside the
//! monthly population update when the scenario has a `[migration]` table.
use crate::{
    MAX_NATIONS, Nation, PermitFee, PermitRules, Scenario, Simulation,
    economy::AdministrationPayment,
};
use game_core::{
    NationId, Tick,
    commands::{Fact, Rejection, RequestId},
};
use serde::Deserialize;
use std::{cmp::Reverse, sync::Arc};

const PPM: u64 = 1_000_000;

#[derive(Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MigrationRules {
    /// Yearly share of households that would leave for a nation with twice
    /// the living standard. A smaller lead draws in proportion.
    pub relocation_ppm: u64,
    /// At this lead of the best nation, nobody arrives from abroad. A
    /// smaller lead turns away in proportion.
    pub abroad_lead_ppm: u64,
    /// Full health coverage raises the living standard by this share.
    pub service_ppm: u64,
    /// A grant counts toward the monthly living standard over this many months.
    pub grant_months: u64,
    /// The relocation grant, scheduled like the permit fee.
    pub grant: PermitRules,
}

impl MigrationRules {
    pub(crate) fn validate(&self) -> Result<(), String> {
        if self.relocation_ppm > PPM || self.service_ppm > PPM {
            return Err("migration: relocation_ppm and service_ppm are at most 1000000".into());
        }
        if self.grant_months == 0 || self.abroad_lead_ppm == 0 {
            return Err("migration: grant_months and abroad_lead_ppm must be positive".into());
        }
        // Bounds what one month of grants can cost a treasury.
        if self.grant.max_minor > u64::from(u32::MAX) {
            return Err("migration.grant: max_minor is too large".into());
        }
        self.grant
            .validate()
            .map_err(|e| e.replace("permit_fee", "migration.grant"))
    }
}

impl Scenario {
    /// The grant the treasury can pay to every household the nation has room
    /// for, or nothing this month.
    pub(crate) fn offered_grant(&self, n: &Nation) -> u64 {
        let (Some(grant), Some(people)) = (n.relocation_grant, &self.population) else {
            return 0;
        };
        let cost = grant.active_minor * u64::from(people.room(n));
        if n.treasury_minor >= cost && !n.term_ended() {
            grant.active_minor
        } else {
            0
        }
    }

    /// Last month's pay after income tax per household, raised by health
    /// coverage and the grant on offer. Zero until the first month closes.
    pub(crate) fn living_standard(&self, n: &Nation) -> Option<u64> {
        let rules = self.migration.as_ref()?;
        let m = n.budget?.last_month;
        let pay = (m.wages_paid - m.income_tax)
            .checked_div(u64::from(n.households))
            .unwrap_or(0);
        if pay == 0 {
            return Some(0);
        }
        let care = u128::from(pay) * u128::from(n.coverage_ppm()) * u128::from(rules.service_ppm)
            / u128::from(PPM).pow(2);
        Some(pay + care as u64 + self.offered_grant(n) / rules.grant_months)
    }
}

/// How far `best` is ahead of `own`, in millionths of `own`.
fn lead_ppm(best: u64, own: u64) -> u64 {
    let ahead = u128::from(best.saturating_sub(own)) * u128::from(PPM);
    ahead
        .checked_div(u128::from(own))
        .map_or(0, |l| l.min(u128::from(PPM)) as u64)
}

impl Simulation {
    /// Households leave each nation for the one that lives best among those
    /// with room. Origins go in nation order, on standards fixed beforehand.
    /// Returns the share of arrivals from abroad each nation keeps.
    pub(super) fn relocate_households(&mut self) -> Vec<u64> {
        let scenario = &self.scenario;
        let (Some(rules), Some(people)) = (&scenario.migration, &scenario.population) else {
            return vec![PPM; self.nations.len()];
        };
        let nations = Arc::make_mut(&mut self.nations);
        let standards: Vec<u64> = (nations.iter())
            .map(|n| scenario.living_standard(n).unwrap_or(0))
            .collect();
        let grants: Vec<u64> = nations.iter().map(|n| scenario.offered_grant(n)).collect();
        for origin in 0..nations.len() {
            let own = standards[origin];
            let best = (0..nations.len())
                .filter(|&j| standards[j] > own && people.room(&nations[j]) > 0)
                .max_by_key(|&j| (standards[j], Reverse(j)));
            let Some(dest) = best.filter(|_| own > 0) else {
                continue;
            };
            let share = lead_ppm(standards[dest], own) * rules.relocation_ppm / PPM;
            let moving = people
                .relocating(&mut nations[origin], share)
                .min(people.room(&nations[dest]));
            if moving == 0 {
                continue;
            }
            people.remove(origin, &mut nations[origin], moving);
            people.settle(nations, origin, dest, moving);
            // Covered by the treasury for the whole room when it was offered.
            let paid = grants[dest] * u64::from(moving);
            let n = &mut nations[dest];
            n.treasury_minor -= paid;
            n.households_minor += paid;
            if let Some(b) = &mut n.budget {
                b.grants_this_month += paid;
            }
        }
        let best = standards.iter().copied().max().unwrap_or(0);
        let kept = standards.into_iter().map(|own| {
            let lead = lead_ppm(best, own).min(rules.abroad_lead_ppm);
            PPM - lead * PPM / rules.abroad_lead_ppm
        });
        kept.collect()
    }

    pub(super) fn activate_grants(&mut self, tick: Tick) {
        for i in 0..self.nations.len() {
            let Some(mut grant) = self.nations[i].relocation_grant else {
                continue;
            };
            if let Some((id, old_minor)) = grant.activate(tick) {
                Arc::make_mut(&mut self.nations)[i].relocation_grant = Some(grant);
                self.emit(
                    tick,
                    id,
                    self.nations[i].id,
                    Fact::RelocationGrantActivated {
                        old_minor,
                        new_minor: grant.active_minor,
                    },
                );
            }
        }
    }

    pub(super) fn set_relocation_grant(
        &mut self,
        tick: Tick,
        id: RequestId,
        nation: NationId,
        grant_minor: u64,
    ) -> Result<(), Rejection> {
        let i = self.governor_slot(id.actor, nation)?;
        let rules = &self
            .scenario
            .migration
            .as_ref()
            .ok_or(Rejection::Unauthorized)?
            .grant;
        let current = &self.nations[i];
        if !self
            .scenario
            .unlocked(current, crate::Unlock::RelocationGrant)
        {
            return Err(Rejection::Locked);
        }
        let mut grant: PermitFee = current.relocation_grant.ok_or(Rejection::Unauthorized)?;
        let (pending, next_change) = grant.plan(rules, id, tick, grant_minor)?;
        let amount_minor = rules.administration_minor;
        let payment = AdministrationPayment::plan(current, amount_minor)?;

        grant.schedule(pending, next_change);
        let target = &mut Arc::make_mut(&mut self.nations)[i];
        payment.commit(target);
        target.relocation_grant = Some(grant);
        self.emit(tick, id, nation, Fact::AdministrationPaid { amount_minor });
        self.emit(
            tick,
            id,
            nation,
            Fact::RelocationGrantScheduled {
                old_minor: grant.active_minor,
                new_minor: grant_minor,
                effective_at: pending.effective_at,
            },
        );
        Ok(())
    }
}

impl crate::Snapshot {
    pub fn migration_rules(&self) -> Option<&MigrationRules> {
        self.scenario.migration.as_ref()
    }

    /// What households compare between nations, with a `[migration]` table.
    pub fn living_standard(&self, id: NationId) -> Option<u64> {
        self.scenario.living_standard(self.nation(id)?)
    }

    /// Residents who moved to `id` from each nation, in nation order, over
    /// the last 12 months.
    pub fn moved_in(&self, id: NationId) -> [u32; MAX_NATIONS] {
        self.nation(id)
            .and_then(|n| n.demography)
            .map_or([0; MAX_NATIONS], |d| d.moved_in_last_year())
    }
}
