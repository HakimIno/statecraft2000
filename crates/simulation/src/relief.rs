//! Real ground: heights, water and borders, baked by `examples/bake_map.rs`.
//! What can be built on follows from the heights here, in whole decimetres, so
//! the rules and the picture never disagree about where the sea begins.
use game_core::grid::{CELLS_PER_SIDE, Cell};
use std::sync::LazyLock;

/// What the ground of a cell allows.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Ground {
    /// Dry and level enough to build on.
    Open,
    /// Sea, a lake or a river covers some of it.
    Water,
    /// Dry, but too steep for a road or a building.
    Steep,
    /// Kept free by the scenario.
    Reserved,
}

/// The most decimetres that the ground of a cell may rise from its lowest
/// corner to its highest and still be built on: one metre in five.
const STEEPEST: i16 = 32;
/// Decimetres that every corner must stand above the water beside it.
const FREEBOARD: i16 = 3;

/// The map of `map = "four_seas"`.
pub static FOUR_SEAS: LazyLock<Relief> = LazyLock::new(|| {
    Relief::read(include_bytes!("../../../content/maps/four_seas.bin")).expect("a baked map")
});

pub struct Relief {
    heights: Vec<i16>,
    water: Vec<i16>,
    ground: Vec<Ground>,
    owners: Vec<u8>,
}

impl Relief {
    /// Points along a side, 16 m apart: the corners of the cells.
    pub const SIDE: usize = CELLS_PER_SIDE as usize + 1;

    /// Two grids of heights, then the owner of every cell in runs.
    fn read(bytes: &[u8]) -> Option<Self> {
        let (cells, points) = (CELLS_PER_SIDE as usize, Self::SIDE * Self::SIDE);
        let grid = |bytes: &[u8]| -> Vec<i16> {
            let pairs = bytes.as_chunks::<2>().0;
            pairs.iter().map(|&b| i16::from_le_bytes(b)).collect()
        };
        let heights = grid(bytes.get(..points * 2)?);
        let water = grid(bytes.get(points * 2..points * 4)?);
        let mut owners = Vec::with_capacity(cells * cells);
        let (runs, rest) = bytes[points * 4..].as_chunks::<3>();
        for &[low, high, owner] in runs {
            let count = usize::from(u16::from_le_bytes([low, high]));
            owners.resize(owners.len() + count, owner);
        }
        if !rest.is_empty() || owners.len() != cells * cells {
            return None;
        }
        let ground = (0..cells * cells)
            .map(|i| {
                let a = i / cells * Self::SIDE + i % cells;
                let corners = [a, a + 1, a + Self::SIDE, a + Self::SIDE + 1];
                let high = corners.map(|k| heights[k]).into_iter().max()?;
                let low = corners.map(|k| heights[k]).into_iter().min()?;
                Some(
                    if corners.iter().any(|&k| heights[k] < water[k] + FREEBOARD) {
                        Ground::Water
                    } else if high - low > STEEPEST {
                        Ground::Steep
                    } else {
                        Ground::Open
                    },
                )
            })
            .collect::<Option<_>>()?;
        Some(Self {
            heights,
            water,
            ground,
            owners,
        })
    }

    /// The map that a scenario names.
    pub(crate) fn named(name: &str) -> Option<&'static Self> {
        (name == "four_seas").then(|| &*FOUR_SEAS)
    }

    /// Decimetres above the sea, row by row from the north-west. The bottom
    /// where there is water.
    pub fn heights(&self) -> &[i16] {
        &self.heights
    }

    /// Decimetres above the sea at which water stands or would stand. Well
    /// below the ground where there is none.
    pub fn water(&self) -> &[i16] {
        &self.water
    }

    pub fn ground(&self, cell: Cell) -> Ground {
        self.ground[Self::index(cell)]
    }

    /// The number of the nation that the cell belongs to. Waters belong to the
    /// nearest coast.
    pub(crate) fn owner(&self, cell: Cell) -> u8 {
        self.owners[Self::index(cell)]
    }

    fn index(cell: Cell) -> usize {
        let (x, z) = cell.coordinates();
        z as usize * CELLS_PER_SIDE as usize + x as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sea_goes_round_and_slopes_stay_within_reach_of_the_camera() {
        let map = &*FOUR_SEAS;
        let side = Relief::SIDE;
        for (i, (&h, &w)) in map.heights.iter().zip(&map.water).enumerate() {
            let (x, z) = (i % side, i / side);
            if x == 0 || z == 0 || x == side - 1 || z == side - 1 {
                assert!(w == 0 && h < 0, "({x}, {z}) {h} {w}");
            }
            // Where it is dry. The bottom may fall away faster.
            for k in [(x > 0).then(|| i - 1), (z > 0).then(|| i - side)] {
                let Some(k) = k else { continue };
                let rise = (h.max(w) - map.heights[k].max(map.water[k])).abs();
                assert!(rise <= 96, "({x}, {z}) rises {rise}");
            }
        }
        // Mountains, plains and deep water.
        let high = map.heights.iter().max().unwrap();
        assert!((3500..6500).contains(high), "{high}");
        assert!(map.heights.iter().any(|&h| h < -400));
    }

    #[test]
    fn a_damaged_file_is_refused() {
        let bytes = include_bytes!("../../../content/maps/four_seas.bin");
        assert!(Relief::read(&bytes[..bytes.len() - 3]).is_none());
        assert!(Relief::read(&bytes[..bytes.len() - 1]).is_none());
        assert!(Relief::read(&bytes[..100]).is_none());
        assert!(Relief::named("atlantis").is_none());
    }
}
