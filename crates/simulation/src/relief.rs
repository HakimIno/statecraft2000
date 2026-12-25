//! Real ground: heights, water and borders. `worldgen` makes such maps, and has
//! baked the one that comes with the program.
//! What can be built on follows from the heights here, in whole decimetres, so
//! the rules and the picture never disagree about where the sea begins.
use game_core::grid::{CELLS_PER_SIDE, Cell};
use std::sync::{Arc, LazyLock};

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

/// What the sea makes of a cell, for harbours.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Coast {
    /// Too high above the sea, or too steep.
    Inland,
    /// A quay can stand over it: dry ground or water.
    Low,
    /// Open sea in which ships lie.
    Deep,
}

/// The most decimetres that the ground of a cell may rise from its lowest
/// corner to its highest and still be built on: one metre in five.
const STEEPEST: i16 = 32;
/// Decimetres that every corner must stand above the water beside it.
pub(crate) const FREEBOARD: i16 = 3;
/// The most decimetres that ground under a quay rises above the sea, and the
/// least that a ship needs below it.
const QUAY: i16 = 30;
const DRAUGHT: i16 = 10;

/// The map of `map = "four_seas"`.
pub static FOUR_SEAS: LazyLock<Arc<Relief>> = LazyLock::new(|| {
    let map = Relief::read(include_bytes!("../../../content/maps/four_seas.bin"));
    Arc::new(map.expect("a baked map"))
});

/// Decimetres that water would stand below dry ground, by which a map says that
/// there is none.
const DRY: i32 = 120;

#[derive(Eq, PartialEq)]
pub struct Relief {
    heights: Vec<i16>,
    water: Vec<i16>,
    ground: Vec<Ground>,
    owners: Vec<u8>,
    shore: Vec<u8>,
    coast: Vec<Coast>,
}

impl std::fmt::Debug for Relief {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Relief")
    }
}

impl Relief {
    /// Points along a side, 16 m apart: the corners of the cells.
    pub const SIDE: usize = CELLS_PER_SIDE as usize + 1;

    /// Two grids of heights, then the owner of every cell in runs.
    pub fn read(bytes: &[u8]) -> Option<Self> {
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
        if !rest.is_empty() {
            return None;
        }
        Self::of(heights, water, owners)
    }

    /// Work out what the rules need to know of a map.
    fn of(heights: Vec<i16>, water: Vec<i16>, owners: Vec<u8>) -> Option<Self> {
        let (cells, points) = (CELLS_PER_SIDE as usize, Self::SIDE * Self::SIDE);
        if heights.len() != points || water.len() != points || owners.len() != cells * cells {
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
            .collect::<Option<Vec<Ground>>>()?;
        let shore = distances(ground.iter().map(|&g| g == Ground::Water), cells);
        let coast = (0..cells * cells)
            .map(|i| {
                let a = i / cells * Self::SIDE + i % cells;
                let corners = [a, a + 1, a + Self::SIDE, a + Self::SIDE + 1];
                if corners
                    .iter()
                    .all(|&k| water[k] == 0 && heights[k] <= -DRAUGHT)
                {
                    Coast::Deep
                } else if ground[i] != Ground::Steep && corners.iter().all(|&k| heights[k] <= QUAY)
                {
                    Coast::Low
                } else {
                    Coast::Inland
                }
            })
            .collect();
        Some(Self {
            heights,
            water,
            ground,
            owners,
            shore,
            coast,
        })
    }

    /// The map that a scenario names.
    pub(crate) fn named(name: &str) -> Option<Arc<Self>> {
        (name == "four_seas").then(|| FOUR_SEAS.clone())
    }

    /// What a neighbour says about the ground and the water at a point.
    fn guess(heights: &[i16], water: &[i16], i: usize) -> [i32; 2] {
        let at = |k: usize| i32::from(heights[k]);
        let ground = match (i % Self::SIDE, i / Self::SIDE) {
            (0, 0) => 0,
            (0, _) => at(i - Self::SIDE),
            (_, 0) => at(i - 1),
            _ => at(i - 1) + at(i - Self::SIDE) - at(i - Self::SIDE - 1),
        };
        // Water stands level. `ground` stays a guess, so water is asked later.
        let level = i.checked_sub(1).map(|k| i32::from(water[k]));
        let dry = i
            .checked_sub(1)
            .is_none_or(|k| i32::from(water[k]) == at(k) - DRY);
        [ground, level.filter(|_| !dry).unwrap_or(i32::MIN)]
    }

    /// The map as text for a save, a quarter of the size that it has in memory.
    pub(crate) fn pack(&self) -> String {
        let mut out = Packer::default();
        for i in 0..self.heights.len() {
            let [ground, level] = Self::guess(&self.heights, &self.water, i);
            let own = i32::from(self.heights[i]);
            out.put(own - ground);
            let level = if level == i32::MIN { own - DRY } else { level };
            out.put(i32::from(self.water[i]) - level);
        }
        let mut before = 0;
        for &own in &self.owners {
            out.put(i32::from(own) - before);
            before = i32::from(own);
        }
        out.text()
    }

    pub(crate) fn unpack(text: &str) -> Result<Self, String> {
        let points = Self::SIDE * Self::SIDE;
        let read = || -> Option<Self> {
            let mut from = Unpacker::of(text)?;
            let (mut heights, mut water) = (vec![0; points], vec![0; points]);
            for i in 0..points {
                let [ground, level] = Self::guess(&heights, &water, i);
                let own = ground.checked_add(from.take()?)?;
                heights[i] = i16::try_from(own).ok()?;
                let level = if level == i32::MIN { own - DRY } else { level };
                water[i] = i16::try_from(level.checked_add(from.take()?)?).ok()?;
            }
            let mut before = 0_i32;
            let owners = (0..(CELLS_PER_SIDE * CELLS_PER_SIDE)).map(|_| {
                before = before.checked_add(from.take()?)?;
                u8::try_from(before).ok()
            });
            let owners = owners.collect::<Option<Vec<u8>>>()?;
            from.done().then(|| Self::of(heights, water, owners))?
        };
        read().ok_or_else(|| "map: damaged".into())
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
    pub fn owner(&self, cell: Cell) -> u8 {
        self.owners[Self::index(cell)]
    }

    /// How far every cell lies from water, row by row, in thirds of a cell and
    /// no more than 255.
    pub(crate) fn shore(&self) -> &[u8] {
        &self.shore
    }

    /// What the sea makes of every cell, row by row.
    pub(crate) fn coast(&self) -> &[Coast] {
        &self.coast
    }

    fn index(cell: Cell) -> usize {
        let (x, z) = cell.coordinates();
        z as usize * CELLS_PER_SIDE as usize + x as usize
    }
}

const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Writes numbers that are mostly small and often zero. Each takes one digit of
/// 64 for every five bits; a zero is followed by how many more there are.
#[derive(Default)]
struct Packer {
    out: String,
    zeros: u32,
}

impl Packer {
    fn put(&mut self, v: i32) {
        if v == 0 {
            self.zeros += 1;
            return;
        }
        self.flush();
        self.write(((v << 1) ^ (v >> 31)) as u32);
    }

    fn flush(&mut self) {
        if self.zeros > 0 {
            self.write(0);
            self.write(self.zeros - 1);
            self.zeros = 0;
        }
    }

    fn write(&mut self, mut v: u32) {
        loop {
            let more = u32::from(v > 31) << 5;
            self.out.push(char::from(DIGITS[(v & 31 | more) as usize]));
            v >>= 5;
            if more == 0 {
                break;
            }
        }
    }

    fn text(mut self) -> String {
        self.flush();
        self.out
    }
}

struct Unpacker {
    digits: std::vec::IntoIter<u8>,
    zeros: u32,
}

impl Unpacker {
    fn of(text: &str) -> Option<Self> {
        let value = |b: u8| DIGITS.iter().position(|&d| d == b).map(|v| v as u8);
        let values: [Option<u8>; 256] = std::array::from_fn(|b| value(b as u8));
        let digits = text.bytes().map(|b| values[usize::from(b)]);
        Some(Self {
            digits: digits.collect::<Option<Vec<u8>>>()?.into_iter(),
            zeros: 0,
        })
    }

    fn read(&mut self) -> Option<u32> {
        let (mut v, mut shift) = (0_u32, 0);
        loop {
            let digit = u32::from(self.digits.next()?);
            v |= (digit & 31).checked_shl(shift)?;
            shift += 5;
            if digit < 32 {
                return Some(v);
            }
        }
    }

    fn take(&mut self) -> Option<i32> {
        if self.zeros > 0 {
            self.zeros -= 1;
            return Some(0);
        }
        match self.read()? {
            0 => {
                self.zeros = self.read()?;
                Some(0)
            }
            v => Some((v >> 1) as i32 ^ -((v & 1) as i32)),
        }
    }

    fn done(&self) -> bool {
        self.zeros == 0 && self.digits.len() == 0
    }
}

/// Distances to the nearest place of a kind by a sweep down a square grid and one
/// back up: 3 for a step to the side and 4 for a slanting one, which is right to a
/// twelfth.
pub fn distances(from: impl Iterator<Item = bool>, side: usize) -> Vec<u8> {
    let mut far: Vec<u8> = from.map(|here| if here { 0 } else { u8::MAX }).collect();
    let last = side - 1;
    for i in 0..far.len() {
        let (x, z) = (i % side, i / side);
        for (there, k, step) in [
            (x > 0, 1, 3),
            (z > 0, side, 3),
            (z > 0 && x > 0, side + 1, 4),
            (z > 0 && x < last, side - 1, 4),
        ] {
            if there {
                far[i] = far[i].min(far[i - k].saturating_add(step));
            }
        }
    }
    for i in (0..far.len()).rev() {
        let (x, z) = (i % side, i / side);
        for (there, k, step) in [
            (x < last, 1, 3),
            (z < last, side, 3),
            (z < last && x < last, side + 1, 4),
            (z < last && x > 0, side - 1, 4),
        ] {
            if there {
                far[i] = far[i].min(far[i + k].saturating_add(step));
            }
        }
    }
    far
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sea_goes_round_and_walls_of_rock_stand_here_and_there() {
        let map = &*FOUR_SEAS;
        let side = Relief::SIDE;
        let (mut steps, mut cliffs) = ([0_u32; 2], 0);
        for (i, (&h, &w)) in map.heights.iter().zip(&map.water).enumerate() {
            let (x, z) = (i % side, i / side);
            if x == 0 || z == 0 || x == side - 1 || z == side - 1 {
                assert!(w == 0 && h < 0, "({x}, {z}) {h} {w}");
            }
            // Where it is dry. The bottom may fall away faster.
            for k in [(x > 0).then(|| i - 1), (z > 0).then(|| i - side)] {
                let Some(k) = k else { continue };
                let rise = (h.max(w) - map.heights[k].max(map.water[k])).abs();
                assert!(rise <= 400, "({x}, {z}) rises {rise}");
                steps[usize::from(rise > 96)] += 1;
                // A wall that stands in the sea.
                let foot = map.heights[k].min(h);
                cliffs += u32::from(rise > 96 && foot <= 20 && h.max(w) >= 0);
            }
        }
        // Walls of rock are there, at the sea too, and most of the land has none.
        assert!(cliffs > 200, "{cliffs}");
        assert!(steps[1] > 2_000 && steps[1] * 50 < steps[0], "{steps:?}");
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
