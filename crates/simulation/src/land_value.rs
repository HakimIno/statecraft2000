//! Land value of home lots. Jobs within commuting distance and a clinic
//! nearby raise it, and so do a view of water and green areas; an industrial
//! workplace next door lowers it. It scales
//! the housing developer's expected proceeds and ranks its sites. Present only
//! with a `[land_value]` table: without one every lot is worth the scenario
//! price and sites rank by distance to the town centre, as before.
use crate::{LandUse, Nation, Simulation, WorldMap, town::Use};
use game_core::{
    commands::Sector,
    grid::{Area, Cell},
};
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
    /// The least share of the nation's jobs, in millionths, that weighted jobs
    /// nearby must reach for the whole bonus. It keeps a town that adds jobs
    /// from growing dear out to its edges. Zero leaves `jobs_for_full` alone.
    #[serde(default)]
    pub jobs_full_ppm: u64,
    pub jobs_ppm: u64,
    /// A working clinic within this distance adds its bonus.
    pub clinic_radius_cells: u32,
    pub clinic_ppm: u64,
    /// An industrial workplace within this distance takes off its penalty.
    pub industry_radius_cells: u32,
    pub industry_ppm: u64,
    /// Homes this close to a sea, a lake or a river have a view. Zero without.
    #[serde(default)]
    pub water_radius_cells: u32,
    #[serde(default)]
    pub water_ppm: u64,
    /// Green areas this close add to homes, the whole bonus from as many
    /// squares of 64 m². Zero without.
    #[serde(default)]
    pub park_radius_cells: u32,
    #[serde(default)]
    pub park_squares: u32,
    #[serde(default)]
    pub park_ppm: u64,
}

/// A home lot's value and what made it.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct LandValue {
    /// Jobs nearby, each weighted by closeness.
    pub jobs: u32,
    pub clinic: bool,
    pub industry: bool,
    /// Water nearby adds to the value.
    pub water: bool,
    /// Green areas nearby do.
    pub park: bool,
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
        if self.jobs_full_ppm > PPM {
            return Err("land_value: jobs_full_ppm must be at most 1,000,000".into());
        }
        if self.water_radius_cells > 80 || (self.water_radius_cells == 0) != (self.water_ppm == 0) {
            return Err("land_value: water_radius_cells must be 1 to 80, with water_ppm".into());
        }
        let parks = [
            u64::from(self.park_radius_cells),
            u64::from(self.park_squares),
            self.park_ppm,
        ];
        if self.park_radius_cells > 40 || parks.contains(&0) != parks.iter().all(|&v| v == 0) {
            return Err(
                "land_value: park_radius_cells must be 1 to 40, with park_squares and park_ppm"
                    .into(),
            );
        }
        let good = self.clinic_ppm + self.water_ppm + self.park_ppm;
        if self.base_ppm + self.jobs_ppm + good > 4 * PPM || self.industry_ppm > self.base_ppm {
            return Err(
                "land_value: values must stay within 0 and 4,000,000 ppm of the price".into(),
            );
        }
        Ok(())
    }

    /// Weighted jobs that earn the whole bonus in a nation with `total` jobs.
    fn full(&self, total: u64) -> u64 {
        let share = u128::from(total) * u128::from(self.jobs_full_ppm) / u128::from(PPM);
        u64::from(self.jobs_for_full).max(share as u64)
    }

    /// The farthest a workplace or clinic counts toward a lot's value.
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

/// The structures that can reach some lot in an area, for one nation.
struct Sources {
    /// Workplace cells and their jobs, opening and firm.
    jobs: Vec<(Cell, u32)>,
    clinics: Vec<Cell>,
    industry: Vec<Cell>,
    /// Weighted jobs that earn the whole jobs bonus.
    full: u64,
}

impl crate::Scenario {
    /// Nation slot `i`'s structures within reach of the rectangle `min..=max`.
    fn sources(&self, r: &LandValueRules, i: usize, n: &Nation, min: Cell, max: Cell) -> Sources {
        let ((x0, z0), (x1, z1)) = (min.coordinates(), max.coordinates());
        let near = |c: Cell, radius: u32| {
            let (x, z) = c.coordinates();
            x + radius > x0 && x < x1 + radius && z + radius > z0 && z < z1 + radius
        };
        let opening = self.towns[i].iter().filter(|o| !n.cleared.has(o.cell));
        let opening = opening.filter_map(|o| match o.use_ {
            Use::Work { jobs } => Some((o.cell, jobs)),
            Use::Housing { .. } => None,
        });
        let firms = n.workplaces.iter().map(|w| (w.cell, w.jobs));
        Sources {
            jobs: opening
                .chain(firms)
                .filter(|&(c, _)| near(c, r.jobs_radius_cells))
                .collect(),
            clinics: n
                .clinics
                .iter()
                .map(|c| c.cell)
                .filter(|&c| near(c, r.clinic_radius_cells))
                .collect(),
            industry: n
                .workplaces
                .iter()
                .filter(|w| w.sector == Sector::Industry)
                .map(|w| w.cell)
                .filter(|&c| near(c, r.industry_radius_cells))
                .collect(),
            full: r.full(n.jobs.into()),
        }
    }

    /// The value of a home lot on nation slot `i`'s land. Only the nation's
    /// own opening workplaces, firms and clinics count.
    pub(crate) fn land_value(&self, i: usize, n: &Nation, land: &LandUse, cell: Cell) -> LandValue {
        let Some(r) = &self.land_value else {
            return LandValue {
                value_ppm: PPM,
                ..LandValue::default()
            };
        };
        r.value(&self.map, &self.sources(r, i, n, cell, cell), land, cell)
    }
}

impl LandValueRules {
    fn value(&self, map: &WorldMap, s: &Sources, land: &LandUse, cell: Cell) -> LandValue {
        let r2 = u64::from(self.jobs_radius_cells).pow(2);
        let weighted: u64 = s
            .jobs
            .iter()
            .map(|&(at, jobs)| r2.saturating_sub(distance_sq(at, cell)) * u64::from(jobs))
            .sum();
        let jobs = (weighted / r2).min(u32::MAX.into()) as u32;
        let clinic = s
            .clinics
            .iter()
            .any(|&c| within(c, cell, self.clinic_radius_cells));
        let industry = s
            .industry
            .iter()
            .any(|&c| within(c, cell, self.industry_radius_cells));
        let water = self.water_ppm > 0 && map.water_within(cell, self.water_radius_cells);
        let green = if self.park_ppm > 0 {
            land.green_near(cell, self.park_radius_cells)
        } else {
            0
        };
        let value_ppm = self.base_ppm
            + self.park_ppm * u64::from(green.min(self.park_squares))
                / u64::from(self.park_squares.max(1))
            + if water { self.water_ppm } else { 0 }
            + self.jobs_ppm * u64::from(jobs).min(s.full) / s.full
            + if clinic { self.clinic_ppm } else { 0 }
            - if industry { self.industry_ppm } else { 0 };
        LandValue {
            jobs,
            clinic,
            industry,
            water,
            park: green > 0,
            value_ppm,
        }
    }
}

impl Simulation {
    /// Re-rank the nation's home lots that a workplace or clinic at `cell`
    /// changes: those it reaches, or all when a share of all jobs counts.
    pub(super) fn revalue_near(&mut self, i: usize, cell: Cell) {
        let Some(rules) = &self.scenario.land_value else {
            return;
        };
        let (reach, all) = (rules.reach(), rules.jobs_full_ppm > 0);
        let near: Vec<Cell> = self.home_ranks[i]
            .keys()
            .map(|&(x, z)| Cell::new(x, z).expect("indexed cell"))
            .filter(|&c| all || within(c, cell, reach))
            .collect();
        for c in near {
            self.refresh_candidate(c);
        }
    }
}

impl Simulation {
    /// Re-rank the home lots near ground that became green, or no longer is.
    pub(super) fn revalue_by_parks(&mut self, i: usize, [min, max]: [Cell; 2]) {
        let radius = match &self.scenario.land_value {
            Some(rules) if rules.park_ppm > 0 => rules.park_radius_cells,
            _ => return,
        };
        let ((x0, z0), (x1, z1)) = (min.coordinates(), max.coordinates());
        let near = |&&(x, z): &&(u32, u32)| {
            x + radius >= x0 && x <= x1 + radius && z + radius >= z0 && z <= z1 + radius
        };
        let near: Vec<Cell> = self.home_ranks[i]
            .keys()
            .filter(near)
            .map(|&(x, z)| Cell::new(x, z).expect("indexed cell"))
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
        let n = &self.nations[i];
        Some(self.scenario.land_value(i, n, &self.land_use, cell))
    }

    pub fn land_value_rules(&self) -> Option<&LandValueRules> {
        self.scenario.land_value.as_ref()
    }

    /// Home value of every cell of `area`, row-major, each for its owner.
    /// Equal to `land_value` per cell, with sources gathered once per nation.
    pub fn land_value_field(&self, area: Area) -> Option<Vec<LandValue>> {
        let r = self.scenario.land_value.as_ref()?;
        let map = &self.scenario.map;
        let mut sources: Vec<Option<Sources>> = Vec::new();
        sources.resize_with(self.nations.len(), || None);
        Some(
            area.cells()
                .map(|cell| {
                    let i = map.slot(map.land(cell).owner);
                    let s = sources[i].get_or_insert_with(|| {
                        self.scenario
                            .sources(r, i, &self.nations[i], area.min(), area.max())
                    });
                    r.value(map, s, &self.land_use, cell)
                })
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use crate::{GRID_SCENARIO, Simulation, TERM_SCENARIO};
    use game_core::grid::Cell;

    /// Workplaces and clinics re-rank every home lot they change, so the
    /// developer's order always follows current values.
    #[test]
    fn home_ranks_follow_current_values() {
        ranks_follow_values(GRID_SCENARIO);
    }

    /// With a share of all jobs, a workplace changes lots beyond its reach.
    #[test]
    fn home_ranks_follow_the_share_of_jobs() {
        assert!(TERM_SCENARIO.contains("jobs_full_ppm"));
        ranks_follow_values(TERM_SCENARIO);
    }

    fn ranks_follow_values(text: &str) {
        let mut sim = Simulation::from_toml(text, None).unwrap();
        while sim.snapshot().tick().get() < 3 * 3653 {
            sim.step().unwrap();
        }
        let n = &sim.nations[0];
        assert!(n.workplaces.len() > 5, "{}", n.workplaces.len());
        for i in 0..4 {
            let homes = &sim.candidates[i][2];
            assert_eq!(homes.len(), sim.home_ranks[i].len());
            for &(rank, _, z, x) in homes {
                let cell = Cell::new(x, z).unwrap();
                let n = &sim.nations[i];
                let value = sim.scenario.land_value(i, n, &sim.land_use, cell);
                assert_eq!(rank, u64::MAX - value.value_ppm, "({x}, {z})");
                assert_eq!(sim.home_ranks[i][&(x, z)], rank);
            }
        }
    }
}
