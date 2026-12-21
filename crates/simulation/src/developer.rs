use crate::{Nation, Simulation, TICKS_PER_SECOND, WorldMap};
use game_core::{
    Tick,
    commands::{ActorId, Rejection},
    grid::Cell,
};
use serde::Deserialize;
use std::num::{NonZeroU32, NonZeroU64};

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
    pub sites: Vec<Site>,
}

#[derive(Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Site {
    #[serde(deserialize_with = "site_cell")]
    pub cell: Cell,
    pub risk_minor: u64,
}

fn site_cell<'de, D: serde::Deserializer<'de>>(input: D) -> Result<Cell, D::Error> {
    let [x, z] = <[u32; 2]>::deserialize(input)?;
    Cell::new(x, z).ok_or_else(|| serde::de::Error::custom("housing site outside map"))
}

impl HousingRules {
    pub fn validate(
        &mut self,
        nations: &[Nation; 4],
        map: &WorldMap,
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
            }
        }
        Ok(())
    }
}

#[derive(Debug, Eq, PartialEq, Clone, Copy)]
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
        if !self.tick.is_due(NonZeroU64::new(TICKS_PER_SECOND).unwrap()) {
            return;
        }
        let Some(at) = self.tick.next() else { return };
        for i in 0..self.nations.len() {
            let Some(rules) = &self.scenario.housing else {
                return;
            };
            let dev = &rules.developers[i];
            let actor = ActorId(dev.actor);
            let mut best = None;
            let mut reason = Rejection::NoEligibleSite;
            for site in &dev.sites {
                match self.housing_plan(i, at, site) {
                    Ok(plan) => {
                        // Highest margin first, then a stable row-major cell tie break.
                        let (x, z) = site.cell.coordinates();
                        let key = (plan.margin_minor, std::cmp::Reverse((z, x)));
                        if best.is_none_or(|(old, _)| key > old) {
                            best = Some((key, site.cell));
                        }
                    }
                    Err(Rejection::NoEligibleSite | Rejection::Occupied) => {}
                    Err(other) => reason = other,
                }
            }
            self.decisions[i] = Some(match best {
                Some(((margin_minor, _), cell)) => {
                    match self.queue_development(actor, self.nations[i].id, cell, at) {
                        Ok(_) => DeveloperDecision::Propose {
                            cell,
                            margin_minor,
                            execute_at: at,
                        },
                        Err(error) => DeveloperDecision::Wait(error),
                    }
                }
                None => DeveloperDecision::Wait(reason),
            });
        }
    }
}
