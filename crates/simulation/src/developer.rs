use crate::{Nation, Simulation, WorldMap, town::Town};
use game_core::{
    Tick,
    commands::{ActorId, Rejection},
    grid::Cell,
};
use serde::Deserialize;
use std::num::NonZeroU32;

#[derive(Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct HousingRules {
    pub slots: u32,
    pub material_units: u32,
    pub workers: u32,
    pub wage_per_worker_minor: u64,
    pub duration_ticks: u64,
    pub cooldown_ticks: u64,
    pub expected_per_slot_minor: u64,
    pub minimum_margin_minor: u64,
    pub developers: [Developer; 4],
}

#[derive(Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Developer {
    pub nation_id: u32,
    pub actor: NonZeroU32,
    sites: Vec<Site>,
    #[serde(skip)]
    priority: Vec<usize>,
}

impl Developer {
    pub(super) fn ranked_site(&self, rank: usize) -> Option<&Site> {
        self.priority.get(rank).map(|&index| &self.sites[index])
    }
}

#[derive(Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Site {
    pub cell: Cell,
    pub risk_minor: u64,
}

impl HousingRules {
    pub fn validate(
        &mut self,
        nations: &[Nation; 4],
        map: &WorldMap,
        towns: &[Town; 4],
        price: u64,
    ) -> Result<(), String> {
        if self.slots == 0
            || self.material_units == 0
            || self.workers == 0
            || self.wage_per_worker_minor == 0
            || self.duration_ticks == 0
            || self.cooldown_ticks == 0
            || self.expected_per_slot_minor == 0
            || self.minimum_margin_minor == 0
        {
            return Err("housing: quantities, terms and periods must be positive".into());
        }
        let wages = self
            .wage_per_worker_minor
            .checked_mul(u64::from(self.workers));
        let materials = price.checked_mul(u64::from(self.material_units));
        if wages
            .zip(materials)
            .and_then(|(w, m)| w.checked_add(m))
            .is_none()
            || self
                .expected_per_slot_minor
                .checked_mul(u64::from(self.slots))
                .is_none()
        {
            return Err("housing: cost or expected proceeds overflow".into());
        }
        self.developers.sort_by_key(|d| d.nation_id);
        for (i, d) in self.developers.iter().enumerate() {
            let n = &nations[i];
            if d.nation_id == 0 {
                return Err("housing.nation_id must be positive".into());
            }
            if d.nation_id != n.id.get() || n.permit_fee.is_none() {
                return Err(
                    "housing: missing or duplicate nation grant or missing fee policy".into(),
                );
            }
            if nations.iter().any(|other| other.governor == Some(d.actor))
                || self.developers[..i]
                    .iter()
                    .any(|other| other.actor == d.actor)
            {
                return Err("housing: duplicate developer or governor actor".into());
            }
            let mut seen = std::collections::BTreeSet::new();
            for site in &d.sites {
                if map.land(site.cell).owner != n.id || !seen.insert(site.cell.coordinates()) {
                    return Err(format!(
                        "housing.developers[{i}]: foreign or duplicate site"
                    ));
                }
                if towns[i].at(site.cell).is_some() {
                    return Err(format!(
                        "housing.developers[{i}]: site is an opening building lot"
                    ));
                }
            }
        }
        // Only risk and coordinates distinguish sites under the v1 rules.
        // Land eligibility is immutable. Validate the entire grant before filtering.
        for developer in &mut self.developers {
            developer.sites.retain(|site| map.land(site.cell).buildable);
            developer.priority = (0..developer.sites.len()).collect();
            developer.priority.sort_unstable_by_key(|&index| {
                let site = &developer.sites[index];
                let (x, z) = site.cell.coordinates();
                (site.risk_minor, z, x)
            });
        }
        Ok(())
    }
}

#[derive(Debug, Eq, PartialEq, Clone, Copy, serde::Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum DeveloperDecision {
    Wait(Rejection),
    Propose {
        cell: Cell,
        margin_minor: u64,
        execute_at: Tick,
    },
}

impl Simulation {
    pub(super) fn decide_housing(&mut self) {
        let Some(at) = self.tick.next() else { return };
        for i in 0..self.nations.len() {
            let Some(rules) = &self.scenario.housing else {
                return;
            };
            let dev = &rules.developers[i];
            let nation = &self.nations[i];
            let cursor = &mut self.site_cursors[i];
            // Completed sites stay occupied. Skip each at most once per session.
            while dev
                .ranked_site(*cursor)
                .is_some_and(|s| nation.buildings.at(s.cell).is_some())
            {
                *cursor += 1;
            }
            let site = dev.ranked_site(*cursor);
            let actor = ActorId(dev.actor);
            let mut quote = self.housing_plan(i, at, site);
            // A deadline overflow is checked after margin. Even the best site
            // cannot start, but v1 records the last eligible site's refusal.
            if matches!(quote, Err(Rejection::Overflow)) {
                let last = dev
                    .sites
                    .iter()
                    .rfind(|s| nation.buildings.at(s.cell).is_none());
                quote = self.housing_plan(i, at, last);
            }
            let decision = quote.and_then(|plan| {
                let cell = plan.cell;
                self.queue_development(actor, self.nations[i].id, cell, at)?;
                Ok(DeveloperDecision::Propose {
                    cell,
                    margin_minor: plan.margin_minor,
                    execute_at: at,
                })
            });
            self.decisions[i] = Some(decision.unwrap_or_else(DeveloperDecision::Wait));
        }
    }
}
