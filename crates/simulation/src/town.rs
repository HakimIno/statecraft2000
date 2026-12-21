//! Opening city. Homes and workplaces that exist at tick zero are generated
//! once from the scenario and never change, so they live beside the map.
use crate::{Nation, WorldMap};
use game_core::{
    NationId,
    grid::{CELLS_PER_SIDE, Cell},
};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TownRules {
    home_slots: u32,
    workplace_jobs: u32,
    block_cells: u32,
    districts: [District; 4],
}

#[derive(Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct District {
    nation_id: u32,
    min: [u32; 2],
    end: [u32; 2],
}

/// Scenario identity of an opening structure: its nation and placement order.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct OpeningId {
    pub nation: NationId,
    pub index: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Use {
    Housing { slots: u32 },
    Work { jobs: u32 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Opening {
    pub id: OpeningId,
    pub cell: Cell,
    pub use_: Use,
}

/// One nation's opening structures in placement order, indexed by chunk.
#[derive(Default, Debug, Eq, PartialEq)]
pub struct Town {
    structures: Vec<Opening>,
    chunks: BTreeMap<usize, BTreeMap<usize, usize>>,
    /// District bounds and block size, for the gaps kept open between blocks.
    layout: Option<([u32; 2], [u32; 2], u32)>,
}

impl Town {
    pub fn len(&self) -> usize {
        self.structures.len()
    }

    pub fn is_empty(&self) -> bool {
        self.structures.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Opening> {
        self.structures.iter()
    }

    pub fn at(&self, cell: Cell) -> Option<&Opening> {
        let (chunk, offset) = cell.chunk_address();
        let index = *self.chunks.get(&chunk)?.get(&offset)?;
        Some(&self.structures[index])
    }

    /// Local row-major order.
    pub fn in_chunk(&self, chunk: usize) -> impl Iterator<Item = &Opening> {
        self.chunks
            .get(&chunk)
            .into_iter()
            .flat_map(|entries| entries.values())
            .map(|&index| &self.structures[index])
    }

    /// A cell in the one-cell gaps between the district's blocks. Gaps stay
    /// open for future roads, so development areas skip them.
    pub fn is_gap(&self, cell: Cell) -> bool {
        let Some(([x0, z0], [x1, z1], block)) = self.layout else {
            return false;
        };
        let (x, z) = cell.coordinates();
        (x0..x1).contains(&x)
            && (z0..z1).contains(&z)
            && ((x - x0) % (block + 1) == block || (z - z0) % (block + 1) == block)
    }

    /// Every gap cell of the district, row-major.
    pub fn gaps(&self) -> impl Iterator<Item = Cell> + '_ {
        let ([x0, z0], [x1, z1], _) = self.layout.unwrap_or_default();
        (z0..z1)
            .flat_map(move |z| (x0..x1).map(move |x| (x, z)))
            .filter_map(|(x, z)| Cell::new(x, z))
            .filter(|&c| self.is_gap(c))
    }

    /// Every block of the district as inclusive corners, row-major.
    pub fn blocks(&self) -> impl Iterator<Item = (Cell, Cell)> + '_ {
        let ([x0, z0], [x1, z1], block) = self.layout.unwrap_or_default();
        let period = block + 1;
        (z0..z1)
            .step_by(period as usize)
            .flat_map(move |z| (x0..x1).step_by(period as usize).map(move |x| (x, z)))
            .filter(move |&(x, z)| x + block <= x1 && z + block <= z1)
            .filter_map(move |(x, z)| {
                Some((Cell::new(x, z)?, Cell::new(x + block - 1, z + block - 1)?))
            })
    }

    /// Mean cell of the opening structures, rounded down. Zero for no town.
    pub fn centre(&self) -> (u64, u64) {
        let (sx, sz) = self.structures.iter().fold((0_u64, 0_u64), |(sx, sz), o| {
            let (x, z) = o.cell.coordinates();
            (sx + u64::from(x), sz + u64::from(z))
        });
        let n = self.structures.len().max(1) as u64;
        (sx / n, sz / n)
    }

    pub fn slots(&self) -> u64 {
        self.sum(|u| match u {
            Use::Housing { slots } => slots,
            Use::Work { .. } => 0,
        })
    }

    pub fn jobs(&self) -> u64 {
        self.sum(|u| match u {
            Use::Work { jobs } => jobs,
            Use::Housing { .. } => 0,
        })
    }

    fn sum(&self, f: impl Fn(Use) -> u32) -> u64 {
        self.structures.iter().map(|s| u64::from(f(s.use_))).sum()
    }

    fn push(&mut self, opening: Opening) {
        let (chunk, offset) = opening.cell.chunk_address();
        self.chunks
            .entry(chunk)
            .or_default()
            .insert(offset, self.structures.len());
        self.structures.push(opening);
    }
}

impl TownRules {
    /// Without a `[town]` table, capacities stay as scenario totals with no structures.
    pub fn build(
        rules: Option<&mut Self>,
        nations: &[Nation; 4],
        map: &WorldMap,
    ) -> Result<[Town; 4], String> {
        let Some(rules) = rules else {
            return Ok(Default::default());
        };
        if rules.home_slots == 0 || rules.workplace_jobs == 0 || rules.block_cells == 0 {
            return Err("town: home_slots, workplace_jobs and block_cells must be positive".into());
        }
        rules.districts.sort_by_key(|d| d.nation_id);
        let mut towns: [Town; 4] = Default::default();
        for (i, (d, n)) in rules.districts.iter().zip(nations).enumerate() {
            if d.nation_id != n.id.get() {
                return Err("town: expected exactly one district per nation".into());
            }
            let [x0, z0] = d.min;
            let [x1, z1] = d.end;
            if x0 >= x1 || z0 >= z1 || x1 > CELLS_PER_SIDE || z1 > CELLS_PER_SIDE {
                return Err(format!("town.districts[{i}]: invalid min/end cell bounds"));
            }
            for (total, unit, name) in [
                (n.housing_slots, rules.home_slots, "housing_slots"),
                (n.jobs, rules.workplace_jobs, "jobs"),
            ] {
                if !total.is_multiple_of(unit) {
                    return Err(format!(
                        "nation {}: {name} {total} is not a multiple of {unit}",
                        n.id.get()
                    ));
                }
            }
            let homes = n.housing_slots / rules.home_slots;
            let workplaces = n.jobs / rules.workplace_jobs;
            let needed = homes + workplaces;
            // Every (block + 1)th row and column stays open between blocks.
            let period = rules.block_cells + 1;
            let lots = (z0..z1)
                .flat_map(|z| (x0..x1).map(move |x| (x, z)))
                .filter(|&(x, z)| {
                    (x - x0) % period != rules.block_cells && (z - z0) % period != rules.block_cells
                })
                .map(|(x, z)| Cell::new(x, z).expect("validated district"))
                .filter(|&cell| {
                    map.land(cell)
                        == crate::Land {
                            owner: n.id,
                            buildable: true,
                        }
                });
            let town = &mut towns[i];
            town.layout = Some((d.min, d.end, rules.block_cells));
            for (index, cell) in (0..needed).zip(lots) {
                let use_ = if index < homes {
                    Use::Housing {
                        slots: rules.home_slots,
                    }
                } else {
                    Use::Work {
                        jobs: rules.workplace_jobs,
                    }
                };
                town.push(Opening {
                    id: OpeningId {
                        nation: n.id,
                        index,
                    },
                    cell,
                    use_,
                });
            }
            if town.len() != needed as usize {
                return Err(format!(
                    "town.districts[{i}]: room for {} buildable lots, {needed} needed",
                    town.len()
                ));
            }
        }
        Ok(towns)
    }
}

#[cfg(test)]
mod tests {
    use crate::{DEFAULT_SCENARIO, Simulation, Use};
    use game_core::grid::Cell;

    #[test]
    fn fixture_town_realizes_every_opening_slot_and_job() {
        let snapshot = Simulation::new(42).snapshot();
        for &id in snapshot.nations() {
            let n = snapshot.nation(id).unwrap();
            let town = snapshot.town(id).unwrap();
            assert_eq!(town.slots(), u64::from(n.housing_slots));
            assert_eq!(town.jobs(), u64::from(n.jobs));
            let homes = town
                .iter()
                .filter(|o| matches!(o.use_, Use::Housing { .. }));
            assert_eq!(homes.count() as u32, n.housing_slots / 10);
            for (i, o) in town.iter().enumerate() {
                assert_eq!((o.id.nation, o.id.index), (id, i as u32));
                assert_eq!(snapshot.map().land(o.cell).owner, id);
                assert_eq!(town.at(o.cell), Some(o));
            }
        }
        let first = snapshot.town(snapshot.nations()[0]).unwrap();
        let cells: Vec<_> = first.iter().take(5).map(|o| o.cell.coordinates()).collect();
        assert_eq!(cells, [(60, 80), (61, 80), (62, 80), (63, 80), (65, 80)]);
        for gap in [(64, 80), (60, 84), (99, 119)] {
            let cell = Cell::new(gap.0, gap.1).unwrap();
            assert!(first.at(cell).is_none() && first.is_gap(cell), "{gap:?}");
        }
        assert!(!first.is_gap(Cell::new(60, 80).unwrap()));
        assert!(
            !first.is_gap(Cell::new(104, 84).unwrap()),
            "outside the district"
        );
        assert!(
            first.at(Cell::new(98, 118).unwrap()).is_none(),
            "unused lot"
        );
        assert!(!first.is_gap(Cell::new(98, 118).unwrap()));
    }

    #[test]
    fn chunk_index_matches_a_full_scan() {
        let snapshot = Simulation::new(42).snapshot();
        let town = snapshot.town(snapshot.nations()[0]).unwrap();
        let mut seen = 0;
        for chunk in 0..game_core::grid::CHUNK_COUNT {
            let local: Vec<_> = town.in_chunk(chunk).collect();
            let mut keys: Vec<_> = local.iter().map(|o| o.cell.chunk_address().1).collect();
            assert!(keys.is_sorted(), "row-major within chunk {chunk}");
            keys.dedup();
            assert_eq!(keys.len(), local.len());
            assert!(local.iter().all(|o| o.cell.chunk_address().0 == chunk));
            seen += local.len();
        }
        assert_eq!(seen, town.len());
    }

    fn load(edit: (&str, &str)) -> Result<Simulation, String> {
        assert!(DEFAULT_SCENARIO.contains(edit.0), "{}", edit.0);
        Simulation::from_toml(&DEFAULT_SCENARIO.replacen(edit.0, edit.1, 1), None)
    }

    #[test]
    fn invalid_towns_are_rejected_before_the_session_starts() {
        for (edit, reason) in [
            (("home_slots = 10", "home_slots = 0"), "must be positive"),
            (
                ("housing_slots = 3800", "housing_slots = 3805"),
                "not a multiple of 10",
            ),
            (("jobs = 6800", "jobs = 6810"), "not a multiple of 50"),
            (
                (
                    "min = [60, 80]\nend = [100, 120]",
                    "min = [60, 80]\nend = [100, 90]",
                ),
                "room for",
            ),
            (
                (
                    "min = [60, 80]\nend = [100, 120]",
                    "min = [60, 480]\nend = [100, 520]",
                ),
                "room for",
            ),
            (
                (
                    "min = [60, 80]\nend = [100, 120]",
                    "min = [60, 80]\nend = [60, 120]",
                ),
                "bounds",
            ),
            (
                ("nation_id = 1\nmin", "nation_id = 9\nmin"),
                "one district per nation",
            ),
            (
                ("sites = [{ cell = [110, 100]", "sites = [{ cell = [60, 80]"),
                "opening",
            ),
        ] {
            let err = load(edit).err().unwrap_or_default();
            assert!(err.contains(reason), "{edit:?}: {err}");
        }
    }

    #[test]
    fn scenarios_without_a_town_keep_capacity_totals_and_no_structures() {
        let start = DEFAULT_SCENARIO.find("[town]").unwrap();
        let end = DEFAULT_SCENARIO.find("# Stocks are whole units").unwrap();
        let mut legacy = DEFAULT_SCENARIO.to_string();
        legacy.replace_range(start..end, "");
        let snapshot = Simulation::from_toml(&legacy, None).unwrap().snapshot();
        let id = snapshot.nations()[0];
        assert!(snapshot.town(id).unwrap().is_empty());
        assert_eq!(snapshot.nation(id).unwrap().housing_slots, 3800);
    }
}
