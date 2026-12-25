//! How close buildings stand around each place: between towers the ground is paved,
//! around houses it is mown, and grass grows wild where neither is near. The ground
//! in `land.wgsl` and what [grows](crate::woods) there go by it. Presentation only.
use game_core::grid::{CELLS_PER_SIDE, CHUNK_SIDE, Cell};
use simulation::{Snapshot, Structure, StructureState};
use std::collections::HashMap;
use std::sync::Arc;

const SIDE: usize = CELLS_PER_SIDE as usize;
const CHUNKS: usize = SIDE / CHUNK_SIDE as usize;
/// Cells that a building counts for, to each side.
const REACH: i32 = 5;
/// The share of the lots around a place that must hold towers for half the ground to
/// be paved, and buildings of any kind for it to be mown, doubled.
const PAVED: f32 = 0.26;
const KEPT: f32 = 0.10;

/// For each cell four bits for how paved it is, and above them four for how well kept.
#[derive(Clone, PartialEq)]
pub struct Town {
    cells: Arc<Vec<u8>>,
    /// What each chunk was worked out from, and which of its cells are paved.
    from: HashMap<usize, (u64, u64)>,
}

impl Default for Town {
    fn default() -> Self {
        Self {
            cells: Arc::new(vec![0; SIDE * SIDE]),
            from: HashMap::new(),
        }
    }
}

/// Whether a building stands among towers rather than in a garden.
fn is_tall(s: &Structure) -> bool {
    match s.state {
        StructureState::Completed { slots, .. } => slots > 7,
        StructureState::Workplace { jobs } => jobs > 20,
        StructureState::Firm { jobs, .. } => jobs > 20,
        StructureState::Clinic { .. } | StructureState::UnderConstruction { .. } => false,
    }
}

/// The chunk and those around it.
fn around(chunk: usize) -> impl Iterator<Item = usize> {
    let (x, z) = (chunk % CHUNKS, chunk / CHUNKS);
    let side = |a: usize| a.saturating_sub(1)..=(a + 1).min(CHUNKS - 1);
    side(z).flat_map(move |z| side(x).map(move |x| z * CHUNKS + x))
}

impl Town {
    /// The numbers of all cells, row by row, as `town_at` in `boxes.wgsl` reads them.
    pub fn cells(&self) -> &Arc<Vec<u8>> {
        &self.cells
    }

    /// Whether most of the ground of a cell is paved.
    pub fn is_paved(&self, cell: Cell) -> bool {
        let (x, z) = cell.coordinates();
        self.cells[z as usize * SIDE + x as usize] & 15 >= 8
    }

    /// Whether some grass of a cell grows wild. The shader evens the numbers out from
    /// one cell to the next, so its neighbours count too.
    pub fn is_wild(&self, cell: Cell) -> bool {
        let (x, z) = cell.coordinates();
        let side = |v: u32| (v as usize).saturating_sub(1)..=(v as usize + 1).min(SIDE - 1);
        side(z).any(|z| side(x).any(|x| self.cells[z * SIDE + x] >> 4 < 11))
    }

    /// A number that changes when other cells of a chunk are paved or mown.
    pub fn plan(&self, chunk: usize) -> u64 {
        self.from.get(&chunk).map_or(0, |own| own.1)
    }

    /// Work out some chunks again where something was built or torn down near them.
    pub fn survey(&mut self, snapshot: &Snapshot, chunks: impl Iterator<Item = usize>) -> bool {
        let world = snapshot.world_view();
        let mut known: HashMap<usize, u64> = HashMap::new();
        let mut changed = false;
        for chunk in chunks {
            let mut sum = 1_u64;
            for near in around(chunk) {
                sum = sum.rotate_left(7).wrapping_mul(0x9e37_79b9_7f4a_7c15)
                    ^ *known.entry(near).or_insert_with(|| {
                        world.structures_in_chunk(near).fold(0, |sum, s| {
                            let (x, z) = s.cell.coordinates();
                            let own =
                                u64::from(z) << 20 | u64::from(x) << 1 | u64::from(is_tall(&s));
                            // In whatever order they come.
                            sum ^ (own + 1).wrapping_mul(0xbf58_476d_1ce4_e5b9)
                        })
                    });
            }
            if self.from.get(&chunk).is_some_and(|own| own.0 == sum) {
                continue;
            }
            let all: Vec<Structure> = around(chunk)
                .flat_map(|c| world.structures_in_chunk(c))
                .collect();
            let plan = self.weigh(chunk, &all);
            self.from.insert(chunk, (sum, plan));
            changed = true;
        }
        changed
    }

    fn weigh(&mut self, chunk: usize, all: &[Structure]) -> u64 {
        const WIDE: usize = CHUNK_SIDE as usize;
        let [ox, oz] = [chunk % CHUNKS, chunk / CHUNKS].map(|v| (v * WIDE) as i32);
        let mut sums = vec![[0.0_f32; 2]; WIDE * WIDE];
        // A bell around each building. The weights of all cells add up to one.
        const BROAD: f32 = 2.0;
        let share = 1.0 / (std::f32::consts::TAU * BROAD * BROAD);
        let bell: Vec<f32> = (0..=REACH)
            .map(|d| (-0.5 * (d * d) as f32 / (BROAD * BROAD)).exp())
            .collect();
        for s in all {
            let (x, z) = s.cell.coordinates();
            let (x, z) = (x as i32 - ox, z as i32 - oz);
            let tall = is_tall(s);
            let side = |v: i32| (v - REACH).max(0)..=(v + REACH).min(WIDE as i32 - 1);
            for at_z in side(z) {
                for at_x in side(x) {
                    let [i, k] = [at_x - x, at_z - z].map(|d| bell[d.unsigned_abs() as usize]);
                    let own = &mut sums[at_z as usize * WIDE + at_x as usize];
                    own[1] += i * k * share;
                    own[0] += if tall { i * k * share } else { 0.0 };
                }
            }
        }
        let cells = Arc::make_mut(&mut self.cells);
        let mut plan = 0_u64;
        for (i, [paved, kept]) in sums.into_iter().enumerate() {
            let (x, z) = (i % WIDE + ox as usize, i / WIDE + oz as usize);
            let level = |sum: f32, full: f32| (sum / full * 15.0).round().min(15.0) as u8;
            let own = level(paved, PAVED) | level(kept, KEPT) << 4;
            cells[z * SIDE + x] = own;
            let what = u64::from(own & 15 >= 8) | u64::from(own >> 4 >= 7) << 1;
            plan ^= (i as u64 * 4 + what).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 3;
        }
        plan
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use simulation::Simulation;

    #[test]
    fn towns_are_paved_between_towers_and_mown_around_houses() {
        let sim = Simulation::from_toml(simulation::TERM_SCENARIO, None).unwrap();
        let s = sim.snapshot();
        let mut town = Town::default();
        assert!(town.survey(&s, 0..CHUNKS * CHUNKS));
        let share = |f: fn(u8) -> bool| {
            let cells = town.cells().iter().filter(|c| f(**c)).count();
            cells as f32 / (SIDE * SIDE) as f32
        };
        let (paved, kept) = (share(|c| c & 15 > 7), share(|c| c >> 4 > 7));
        assert!(paved > 0.0005 && kept > 2.0 * paved, "{paved} {kept}");
        assert!(kept < 0.2, "the country stays wild: {kept}");
        // Nothing new, nothing to do. A town seen in parts is the same town.
        let before = town.cells().clone();
        assert!(!town.survey(&s, 0..CHUNKS * CHUNKS));
        assert!(Arc::ptr_eq(&before, town.cells()));
        let mut parts = Town::default();
        for chunk in (0..CHUNKS * CHUNKS).rev() {
            parts.survey(&s, std::iter::once(chunk));
        }
        assert!(parts.cells() == town.cells());
    }
}
