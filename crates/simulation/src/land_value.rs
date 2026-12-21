//! Land value of home lots. Jobs within commuting distance and a clinic
//! nearby raise it; an industrial workplace next door lowers it. It scales
//! the housing developer's expected proceeds and ranks its sites. Present only
//! with a `[land_value]` table: without one every lot is worth the scenario
//! price and sites rank by distance to the town centre, as before.
use crate::{Nation, Simulation, town::Use};
use game_core::{commands::Sector, grid::Cell};
use serde::Deserialize;

const PPM: u64 = 1_000_000;
/// The longest reach of any influence, in cells: 1.9 km.
pub const MAX_RADIUS_CELLS: u32 = 120;

#[derive(Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LandValueRules {
    /// Value with nothing near, in millionths of the scenario's price per home.
    pub base_ppm: u64,
    /// Each job counts fully at the lot and not at all from this distance.
    pub jobs_radius_cells: u32,
    /// Weighted jobs nearby that earn the whole jobs bonus.
    pub jobs_for_full: u32,
    pub jobs_ppm: u64,
    /// A working clinic within this distance adds its bonus.
    pub clinic_radius_cells: u32,
    pub clinic_ppm: u64,
    /// An industrial workplace within this distance takes off its penalty.
    pub industry_radius_cells: u32,
    pub industry_ppm: u64,
}

/// A home lot's value and what made it.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct LandValue {
    /// Jobs nearby, each weighted by closeness.
    pub jobs: u32,
    pub clinic: bool,
    pub industry: bool,
    /// Millionths of the scenario's price per home.
    pub value_ppm: u64,
}

impl LandValueRules {
    pub(crate) fn validate(&self) -> Result<(), String> {
        let radii = [
            self.jobs_radius_cells,
            self.clinic_radius_cells,
            self.industry_radius_cells,
        ];
        if radii.iter().any(|r| !(1..=MAX_RADIUS_CELLS).contains(r)) {
            return Err(format!(
                "land_value: radii must be 1 to {MAX_RADIUS_CELLS} cells"
            ));
        }
        if self.jobs_for_full == 0 {
            return Err("land_value: jobs_for_full must be positive".into());
        }
        if self.base_ppm + self.jobs_ppm + self.clinic_ppm > 4 * PPM
            || self.industry_ppm > self.base_ppm
        {
            return Err(
                "land_value: values must stay within 0 and 4,000,000 ppm of the price".into(),
            );
        }
        Ok(())
    }

    /// The farthest a new workplace or clinic changes a lot's value.
    pub(crate) fn reach(&self) -> u32 {
        self.jobs_radius_cells
            .max(self.clinic_radius_cells)
            .max(self.industry_radius_cells)
    }
}

fn distance_sq(a: Cell, b: Cell) -> u64 {
    let ((ax, az), (bx, bz)) = (a.coordinates(), b.coordinates());
    u64::from(ax.abs_diff(bx)).pow(2) + u64::from(az.abs_diff(bz)).pow(2)
}

pub(crate) fn within(a: Cell, b: Cell, radius: u32) -> bool {
    distance_sq(a, b) < u64::from(radius).pow(2)
}

impl crate::Scenario {
    /// The value of a home lot on nation slot `i`'s land. Only the nation's
    /// own opening workplaces, firms and clinics count.
    pub(crate) fn land_value(&self, i: usize, n: &Nation, cell: Cell) -> LandValue {
        let Some(r) = &self.land_value else {
            return LandValue {
                value_ppm: PPM,
                ..LandValue::default()
            };
        };
        let r2 = u64::from(r.jobs_radius_cells).pow(2);
        let weigh =
            |at: Cell, jobs: u32| r2.saturating_sub(distance_sq(at, cell)) * u64::from(jobs);
        let opening: u64 = self.towns[i]
            .iter()
            .map(|o| match o.use_ {
                Use::Work { jobs } => weigh(o.cell, jobs),
                Use::Housing { .. } => 0,
            })
            .sum();
        let firms: u64 = n.workplaces.iter().map(|w| weigh(w.cell, w.jobs)).sum();
        let jobs = ((opening + firms) / r2).min(u32::MAX.into()) as u32;
        let clinic = n
            .clinics
            .iter()
            .any(|c| within(c.cell, cell, r.clinic_radius_cells));
        let industry = n
            .workplaces
            .iter()
            .any(|w| w.sector == Sector::Industry && within(w.cell, cell, r.industry_radius_cells));
        let value_ppm = r.base_ppm
            + r.jobs_ppm * u64::from(jobs.min(r.jobs_for_full)) / u64::from(r.jobs_for_full)
            + if clinic { r.clinic_ppm } else { 0 }
            - if industry { r.industry_ppm } else { 0 };
        LandValue {
            jobs,
            clinic,
            industry,
            value_ppm,
        }
    }
}

impl Simulation {
    /// Re-rank the nation's home lots that a workplace or clinic at `cell` reaches.
    pub(super) fn revalue_near(&mut self, i: usize, cell: Cell) {
        let Some(reach) = self.scenario.land_value.as_ref().map(LandValueRules::reach) else {
            return;
        };
        let near: Vec<Cell> = self.home_ranks[i]
            .keys()
            .map(|&(x, z)| Cell::new(x, z).expect("indexed cell"))
            .filter(|&c| within(c, cell, reach))
            .collect();
        for c in near {
            self.refresh_candidate(c);
        }
    }
}

impl crate::Snapshot {
    /// The value of a home lot, with a `[land_value]` table.
    pub fn land_value(&self, cell: Cell) -> Option<LandValue> {
        self.scenario.land_value.as_ref()?;
        let owner = self.scenario.map.land(cell).owner;
        let i = self.scenario.map.slot(owner);
        Some(self.scenario.land_value(i, &self.nations[i], cell))
    }

    pub fn land_value_rules(&self) -> Option<&LandValueRules> {
        self.scenario.land_value.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use crate::{Simulation, TERM_SCENARIO};
    use game_core::grid::Cell;

    /// Workplaces and clinics re-rank every home lot they reach, so the
    /// developer's order always follows current values.
    #[test]
    fn home_ranks_follow_current_values() {
        let mut sim = Simulation::from_toml(TERM_SCENARIO, None).unwrap();
        while sim.snapshot().tick().get() < 3 * 3653 {
            sim.step().unwrap();
        }
        let n = &sim.nations[0];
        assert!(n.workplaces.len() > 5, "{}", n.workplaces.len());
        for i in 0..4 {
            let homes = &sim.candidates[i][0];
            assert_eq!(homes.len(), sim.home_ranks[i].len());
            for &(rank, _, z, x) in homes {
                let cell = Cell::new(x, z).unwrap();
                let value = sim.scenario.land_value(i, &sim.nations[i], cell);
                assert_eq!(rank, u64::MAX - value.value_ppm, "({x}, {z})");
                assert_eq!(sim.home_ranks[i][&(x, z)], rank);
            }
        }
    }
}
