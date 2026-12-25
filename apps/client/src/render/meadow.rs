//! Long grass: a mesh of blades for a square of a meadow, drawn once for each
//! square that the scene lists. `meadow.wgsl` stands the blades on the ground,
//! gives them the colour of the place, bends them in the wind and lets them end
//! where somebody mows. With distance fewer and wider blades are left, so that
//! they cover the ground as well as before.
use super::Quality;
use crate::models::ModelVertex;
use bytemuck::Zeroable;
use std::ops::Range;

/// Metres along a side of a square, and of the parts that can be left out of it.
pub const SIDE: f32 = 8.0;
pub const PARTS: u32 = 4;
/// Metres above the ground that the longest blades reach.
pub const TALLEST: f32 = 1.1;
const BLADES: u32 = 7168;
/// Metres per pixel up to which every blade is drawn. Matches `meadow.wgsl`.
const FULL: f32 = 0.016;
/// How fast they get fewer from there on. More than 1 leaves blades that grow wider
/// than a pixel with distance, so that each still shows. Matches `meadow.wgsl`.
const FEWER: f32 = 1.35;
/// Up to how many metres per pixel, and how many joints a blade has there.
const LEVELS: [(f32, u16); 4] = [(0.020, 3), (0.032, 2), (0.055, 2), (f32::INFINITY, 1)];
/// Corners of a blade: two at each of these shares of its length, and its tip.
const RINGS: [f32; 3] = [0.0, 0.42, 0.78];
const CORNERS: u16 = 2 * RINGS.len() as u16 + 1;

/// How many of the blades are left at a scale.
fn share(scale: f32) -> f32 {
    (FULL / scale.max(FULL)).powf(FEWER)
}

/// Metres per pixel at which all of it has sunk into the ground, which has the same
/// colours. At `Light` that is sooner: blades cost a slow card more than they show.
pub fn sunk(quality: Quality) -> f32 {
    match quality {
        Quality::High => 0.098,
        Quality::Light => 0.062,
    }
}

/// How finely a square is drawn whose nearest point is this many metres per pixel.
pub fn level(scale: f32) -> usize {
    LEVELS.partition_point(|&(most, _)| most < scale)
}

pub struct Meadow {
    pub vertices: Vec<ModelVertex>,
    pub indices: Vec<u16>,
    /// The indices of each level.
    pub levels: [Range<u32>; LEVELS.len()],
}

impl Meadow {
    pub fn new() -> Self {
        let mut vertices = Vec::with_capacity(usize::from(CORNERS) * BLADES as usize);
        for i in 0..BLADES {
            let mut seed = u64::from(i + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
            let mut any = || {
                seed = (seed ^ (seed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
                seed ^= seed >> 27;
                (seed & 0xffff) as f32 / 65535.0
            };
            // However many of the first are drawn, they spread evenly.
            let near = 0.9 / (i as f32 + 1.0).sqrt();
            let mut place = |step: f32| {
                let at = 0.5 + i as f32 * step + near * (any() - 0.5);
                at.rem_euclid(1.0) * 2.0 - 1.0
            };
            let [x, z] = [place(0.754_877_7), place(0.569_840_3)];
            let (s, c) = (any() * std::f32::consts::TAU).sin_cos();
            let own = [any(), any(), any(), any()].map(|v| (v * 255.0) as u8);
            let rank = i as f32 / BLADES as f32;
            let corner = |t: f32, side: f32| ModelVertex {
                position: [x, t, z],
                // The way it leans.
                normal: [(c * 127.0) as i8, 0, (s * 127.0) as i8, 0],
                color: own,
                uv: [side, rank],
                ..ModelVertex::zeroed()
            };
            vertices.extend(
                RINGS
                    .iter()
                    .flat_map(|&t| [corner(t, -1.0), corner(t, 1.0)]),
            );
            vertices.push(corner(1.0, 0.0));
        }
        let mut indices = Vec::new();
        let mut from = 0.0;
        let levels = LEVELS.map(|(most, joints)| {
            let first = indices.len() as u32;
            let count = (share(from) * BLADES as f32).ceil() as u16;
            for blade in 0..count {
                let at = |k: u16| blade * CORNERS + k;
                for ring in 0..joints - 1 {
                    let k = 2 * ring;
                    indices.extend([k, k + 1, k + 2, k + 2, k + 1, k + 3].map(at));
                }
                let last = 2 * (joints - 1);
                indices.extend([last, last + 1, CORNERS - 1].map(at));
            }
            from = most;
            first..indices.len() as u32
        });
        Self {
            vertices,
            indices,
            levels,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_square_of_grass_is_even_and_fits_its_numbers() {
        let own = Meadow::new();
        assert!(own.vertices.len() <= usize::from(u16::MAX) + 1);
        let most = own.indices.iter().copied().max().unwrap();
        assert!(usize::from(most) < own.vertices.len());
        // Each level draws fewer corners than the one before.
        assert!(own.levels.is_sorted_by_key(|r| std::cmp::Reverse(r.len())));
        // The first tenth of the blades covers the square as evenly as all do.
        for some in [BLADES as usize / 10, BLADES as usize] {
            let mut parts = [0_usize; 16];
            for blade in own.vertices.chunks(usize::from(CORNERS)).take(some) {
                let [x, _, z] = blade[0].position;
                let part = |v: f32| (((v + 1.0) * 2.0) as usize).min(3);
                parts[part(z) * 4 + part(x)] += 1;
            }
            let even = some as f32 / 16.0;
            for n in parts {
                assert!((n as f32 - even).abs() < 0.2 * even, "{n} of {even}");
            }
        }
    }

    #[test]
    fn the_shader_knows_the_same_numbers() {
        let shader = include_str!("meadow.wgsl");
        assert!(shader.contains(&format!("const FULL_GRASS: f32 = {FULL};")));
        assert!(shader.contains(&format!("const FEWER_GRASS: f32 = {FEWER};")));
        assert!(shader.contains(&format!("const GRASS_SIDE: f32 = {SIDE:.1};")));
        assert!(shader.contains(&format!("const GRASS_PARTS: f32 = {PARTS}.;")));
        assert_eq!(level(0.0), 0);
        assert_eq!(level(1.0), LEVELS.len() - 1);
    }
}
