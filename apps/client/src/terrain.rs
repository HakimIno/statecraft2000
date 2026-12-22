//! The ground and its water in metres, from the map that the simulation plays
//! on. Both picking and drawing use the same southwest-to-northeast diagonal
//! in each cell.
use crate::camera::Vec3;
use game_core::grid::{CELL_METRES, CELLS_PER_SIDE, CHUNK_SIDE, CHUNKS_PER_SIDE, Cell};
use std::sync::LazyLock;

const SIDE: usize = CELLS_PER_SIDE as usize + 1;
const CELL: f32 = CELL_METRES as f32;

/// At each corner of a cell the ground, and the level at which water stands or
/// would stand. The ground is the bottom where it is lower than the water.
pub static GRID: LazyLock<Vec<[f32; 2]>> = LazyLock::new(|| {
    let map = &*simulation::FOUR_SEAS;
    let both = map.heights().iter().zip(map.water());
    both.map(|(&h, &w)| [h, w].map(|v| f32::from(v) * 0.1))
        .collect()
});

fn axis(v: f32) -> (usize, f32) {
    let t = (v / CELL).clamp(0.0, CELLS_PER_SIDE as f32);
    let k = (t as usize).min(SIDE - 2);
    (k, t - k as f32)
}

fn corners(x: usize, z: usize) -> [[f32; 2]; 4] {
    let i = z * SIDE + x;
    [GRID[i], GRID[i + 1], GRID[i + SIDE], GRID[i + SIDE + 1]]
}

/// The ground and the water at a point.
fn levels(x: f32, z: f32) -> [f32; 2] {
    let (i, u) = axis(x);
    let (j, v) = axis(z);
    let [a, b, c, d] = corners(i, j);
    [0, 1].map(|k| {
        if u + v <= 1.0 {
            a[k] + u * (b[k] - a[k]) + v * (c[k] - a[k])
        } else {
            d[k] + (1.0 - u) * (c[k] - d[k]) + (1.0 - v) * (b[k] - d[k])
        }
    })
}

/// What the eye meets from above: the ground, or the water over it.
pub fn height(x: f32, z: f32) -> f32 {
    let [ground, water] = levels(x, z);
    ground.max(water)
}

/// Metres that the ground stands above the water near it, negative below it.
/// Large where there is no water.
pub fn freeboard(x: f32, z: f32) -> f32 {
    let [ground, water] = levels(x, z);
    ground - water
}

/// Whether water hides the ground of a whole cell, with a margin.
pub fn sunk(cell: Cell) -> bool {
    let (x, z) = cell.coordinates();
    let corners = corners(x as usize, z as usize);
    corners.iter().all(|[ground, water]| water - ground > 1.0)
}

/// What each chunk holds, row-major.
struct Range {
    /// The lowest and the highest that the eye can meet. Used for culling.
    low: f32,
    high: f32,
    /// Whether any water stands in it.
    wet: bool,
}

static CHUNK_RANGES: LazyLock<Vec<Range>> = LazyLock::new(|| {
    let (per_side, side) = (CHUNKS_PER_SIDE as usize, CHUNK_SIDE as usize);
    (0..per_side * per_side)
        .map(|chunk| {
            let (cx, cz) = ((chunk % per_side) * side, (chunk / per_side) * side);
            let mut range = Range {
                low: f32::INFINITY,
                high: f32::NEG_INFINITY,
                wet: false,
            };
            for z in cz..=cz + side {
                for &[ground, water] in &GRID[z * SIDE + cx..=z * SIDE + cx + side] {
                    let top = ground.max(water);
                    range.low = range.low.min(top);
                    range.high = range.high.max(top);
                    range.wet |= water > ground;
                }
            }
            range
        })
        .collect()
});

pub fn chunk_range(chunk: usize) -> (f32, f32) {
    let Range { low, high, .. } = CHUNK_RANGES[chunk];
    (low, high)
}

/// Whether any water stands in a chunk.
pub fn wet(chunk: usize) -> bool {
    CHUNK_RANGES[chunk].wet
}

pub fn point(x: f32, z: f32) -> Vec3 {
    [x, height(x, z), z]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ground_and_water_are_continuous_and_agree_with_the_rules() {
        use simulation::{FOUR_SEAS, Ground};
        for (i, [ground, water]) in GRID.iter().enumerate() {
            let top = ground.max(*water);
            assert!((0.0..700.0).contains(&top), "{i} {top}");
            for k in [(i % SIDE != 0).then(|| i - 1), i.checked_sub(SIDE)] {
                let Some([g, w]) = k.map(|k| GRID[k]) else {
                    continue;
                };
                assert!((g.max(w) - top).abs() < CELL * 0.61, "{i}");
            }
        }
        // What can be built on is dry all over, and what is sunk is water.
        for z in (0..CELLS_PER_SIDE).step_by(3) {
            for x in 0..CELLS_PER_SIDE {
                let cell = Cell::new(x, z).unwrap();
                let at = |u: f32, v: f32| freeboard((x as f32 + u) * CELL, (z as f32 + v) * CELL);
                if FOUR_SEAS.ground(cell) == Ground::Open {
                    let dry = [0.0, 0.5, 1.0]
                        .iter()
                        .all(|&u| at(u, 0.3) > 0.2 && at(0.6, u) > 0.2);
                    assert!(dry && !sunk(cell), "{cell:?}");
                }
                if sunk(cell) {
                    assert_eq!(FOUR_SEAS.ground(cell), Ground::Water);
                    assert!(at(0.4, 0.4) < -0.9);
                }
            }
        }
        // The sea lies at zero all the way to the edge.
        assert_eq!(height(16_000.0, 16_000.0), 0.0);
        assert_eq!(height(-50.0, 8000.0), 0.0);
        assert!(freeboard(13_000.0, 15_000.0) < -20.0);
        assert!(wet(624) && !CHUNK_RANGES.iter().all(|r| r.wet));
    }

    #[test]
    fn chunk_ranges_bound_the_ground() {
        let side = (CHUNK_SIDE * CELL_METRES) as f32;
        for (chunk, x, z) in [
            (0, 10.0, 10.0),
            (52, 1608.0, 1608.0),
            (624, 15_990.0, 15_990.0),
        ] {
            let (low, high) = chunk_range(chunk);
            let h = height(x, z);
            assert!(low <= h && h <= high, "{chunk}: {low} {h} {high}");
            assert!(x < side * 25.0);
        }
        assert!(CHUNK_RANGES.iter().any(|r| r.high - r.low > 100.0));
    }
}
