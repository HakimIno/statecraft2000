//! Client-only heights in metres. Both picking and drawing use the same
//! southwest-to-northeast diagonal in each cell.
use crate::camera::Vec3;
use game_core::grid::{CELL_METRES, CELLS_PER_SIDE};
use std::sync::LazyLock;

const SIDE: usize = CELLS_PER_SIDE as usize + 1;
const CELL: f32 = CELL_METRES as f32;
const HEIGHTS: &[u8; SIDE * SIDE * 2] =
    include_bytes!("../../../assets/runtime/terrain/valley.r16");

pub static GRID: LazyLock<Vec<f32>> = LazyLock::new(|| {
    HEIGHTS
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&b| f32::from(u16::from_le_bytes(b)) * 0.1)
        .collect()
});

fn axis(v: f32) -> (usize, f32) {
    let t = (v / CELL).clamp(0.0, CELLS_PER_SIDE as f32);
    let k = (t as usize).min(SIDE - 2);
    (k, t - k as f32)
}

fn corners(x: usize, z: usize) -> [f32; 4] {
    let i = z * SIDE + x;
    [GRID[i], GRID[i + 1], GRID[i + SIDE], GRID[i + SIDE + 1]]
}

pub fn height(x: f32, z: f32) -> f32 {
    let (i, u) = axis(x);
    let (j, v) = axis(z);
    let [a, b, c, d] = corners(i, j);
    if u + v <= 1.0 {
        a + u * (b - a) + v * (c - a)
    } else {
        d + (1.0 - u) * (c - d) + (1.0 - v) * (b - d)
    }
}

pub fn point(x: f32, z: f32) -> Vec3 {
    [x, height(x, z), z]
}

/// Level building pad with the foot of the lowest slab sunk into the hillside.
pub fn pad(x: f32, z: f32) -> (f32, f32) {
    let heights = corners(axis(x).0, axis(z).0);
    let low = heights.into_iter().fold(f32::INFINITY, f32::min);
    let high = heights.into_iter().fold(f32::NEG_INFINITY, f32::max);
    (low, high)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valley_is_continuous_and_pickable_from_the_southeast() {
        assert!(GRID.iter().any(|&h| h > 600.0));
        for (i, &h) in GRID.iter().enumerate() {
            assert!((0.0..1200.0).contains(&h));
            if i % SIDE != 0 {
                assert!((GRID[i - 1] - h).abs() < CELL * 0.33);
            }
            if i >= SIDE {
                assert!((GRID[i - SIDE] - h).abs() < CELL * 0.33);
            }
        }
        assert_eq!(height(16000.0, 16000.0), GRID[SIDE * SIDE - 1]);
        assert_eq!(height(8000.0, 7920.0), 0.0);
    }
}
