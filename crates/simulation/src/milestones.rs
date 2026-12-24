//! Population milestones ([ADR 0027](../../../docs/adr/0027-goals-and-rivals.md)).
//! A nation reaches each once, in order, and keeps what it unlocks.
use crate::{Nation, Scenario, Simulation, Snapshot};
use game_core::{NationId, Tick, commands::Zone, grid::Density};
use serde::Deserialize;

const PPM: u64 = 1_000_000;
const MAX_MILESTONES: usize = 8;
/// A hundred times the opening residents keeps every threshold in range.
const MAX_RESIDENTS_PPM: u64 = 100 * PPM;

/// What a milestone makes available. Anything no milestone lists is available
/// from the start.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unlock {
    Hospital,
    RelocationGrant,
    /// Zones for homes of medium density, with or without shops among them, for
    /// homes of high density and for offices.
    MediumHomes,
    HighHomes,
    Offices,
}

impl Unlock {
    /// What a nation needs before it can lay out a zone.
    pub fn of(zone: Zone) -> Option<Self> {
        match zone {
            Zone::Residential(Density::Medium) | Zone::Mixed => Some(Self::MediumHomes),
            Zone::Residential(Density::High) => Some(Self::HighHomes),
            Zone::Offices => Some(Self::Offices),
            _ => None,
        }
    }
}

#[derive(Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Milestone {
    pub name: String,
    /// Residents needed, in millionths of the nation's opening residents.
    #[serde(default)]
    pub residents_ppm: Option<u64>,
    /// Residents needed, whatever the opening. Instead of the share above.
    #[serde(default)]
    pub residents: Option<u32>,
    pub unlocks: Option<Unlock>,
}

impl Milestone {
    fn residents(&self, opening: u64) -> u64 {
        match (self.residents, self.residents_ppm) {
            (Some(residents), _) => residents.into(),
            (None, ppm) => (opening * ppm.unwrap_or(PPM)).div_ceil(PPM),
        }
    }
}

/// One milestone from one nation's side.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Goal<'a> {
    pub name: &'a str,
    pub residents: u64,
    pub unlocks: Option<Unlock>,
    pub reached_at: Option<Tick>,
}

/// How many milestones a nation must have reached to use `what`.
pub fn milestones_needed(milestones: &[Milestone], what: Unlock) -> usize {
    milestones
        .iter()
        .position(|m| m.unlocks == Some(what))
        .map_or(0, |k| k + 1)
}

impl Scenario {
    pub(crate) fn validate_milestones(&self, nations: &[Nation; 4]) -> Result<(), String> {
        let list = &self.milestones;
        if list.is_empty() {
            return Ok(());
        }
        if self.population.is_none() {
            return Err("milestones require [population]".into());
        }
        if list.len() > MAX_MILESTONES {
            return Err(format!("milestones: at most {MAX_MILESTONES}"));
        }
        let (mut last, mut last_count) = (PPM, 0);
        let counted = list[0].residents.is_some();
        for (k, m) in list.iter().enumerate() {
            if m.name.trim().is_empty() {
                return Err("milestones: expected a name".into());
            }
            match (m.residents_ppm, m.residents) {
                (Some(ppm), None) if !counted => {
                    if ppm <= last || ppm > MAX_RESIDENTS_PPM {
                        return Err(
                            "milestones: residents_ppm must rise from above 1,000,000 to at most \
                             100,000,000"
                                .into(),
                        );
                    }
                    last = ppm;
                }
                (None, Some(count)) if counted => {
                    if count <= last_count || nations.iter().any(|n| count <= n.residents) {
                        return Err(
                            "milestones: residents must rise from above every opening".into()
                        );
                    }
                    last_count = count;
                }
                _ => {
                    return Err(
                        "milestones: give all of them residents_ppm or all of them residents"
                            .into(),
                    );
                }
            }
            let Some(what) = m.unlocks else { continue };
            if list[..k].iter().any(|o| o.unlocks == Some(what)) {
                return Err(format!("milestones: {what:?} is unlocked twice"));
            }
            let exists = match what {
                Unlock::Hospital => self
                    .public_works
                    .as_ref()
                    .is_some_and(|w| w.hospital.is_some()),
                Unlock::RelocationGrant => self.migration.is_some(),
                Unlock::MediumHomes | Unlock::HighHomes => {
                    self.zoning.is_some() && self.housing.is_some()
                }
                Unlock::Offices => self.zoning.is_some() && self.business.is_some(),
            };
            if !exists {
                return Err(format!("milestones: {what:?} has no rules in the scenario"));
            }
        }
        Ok(())
    }

    pub(crate) fn unlocked(&self, n: &Nation, what: Unlock) -> bool {
        n.milestones.len() >= milestones_needed(&self.milestones, what)
    }
}

impl Simulation {
    /// After the month's migration. Losing residents later takes nothing back.
    pub(super) fn reach_milestones(&mut self, tick: Tick) {
        for i in 0..self.nations.len() {
            let opening = self.scenario.opening[i].residents;
            let n = &self.nations[i];
            let reached = self
                .scenario
                .milestones
                .iter()
                .skip(n.milestones.len())
                .take_while(|m| u64::from(n.residents) >= m.residents(opening))
                .count();
            if reached > 0 {
                std::sync::Arc::make_mut(&mut self.nations)[i]
                    .milestones
                    .extend(std::iter::repeat_n(tick, reached));
            }
        }
    }
}

impl Snapshot {
    pub fn milestones(&self) -> &[Milestone] {
        &self.scenario.milestones
    }

    /// Every milestone with this nation's threshold, in order.
    pub fn goals(&self, id: NationId) -> Vec<Goal<'_>> {
        let Some(i) = self.nations.iter().position(|n| n.id == id) else {
            return Vec::new();
        };
        let opening = self.scenario.opening[i].residents;
        let reached = &self.nations[i].milestones;
        self.scenario
            .milestones
            .iter()
            .enumerate()
            .map(|(k, m)| Goal {
                name: &m.name,
                residents: m.residents(opening),
                unlocks: m.unlocks,
                reached_at: reached.get(k).copied(),
            })
            .collect()
    }

    pub fn unlocked(&self, id: NationId, what: Unlock) -> bool {
        self.nation(id)
            .is_some_and(|n| self.scenario.unlocked(n, what))
    }
}
