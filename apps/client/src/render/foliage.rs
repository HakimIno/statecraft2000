//! Trees and people as meshes in the vertex format of buildings. Trees use unit
//! coordinates and stand at zero. Near crowns are twigs cut out of a texture
//! around a dark heart, and far ones plain shapes.
use crate::models::ModelVertex;
use std::f32::consts::{PI, TAU};

/// What a corner of a tree belongs to. Matches `boxes.wgsl`.
const BARK: u8 = 0;
const HEART: u8 = 1;
const TWIG: u8 = 2;

/// Trees are about this much wider than high in unit coordinates, so what
/// should look round in them is made flatter by it.
const SQUAT: f32 = 0.36;

/// Shapes of trees that do not grow at the water.
pub(super) const SPECIES: usize = 3;

pub(super) type Shape = (Vec<ModelVertex>, Vec<u16>);

#[derive(Default)]
struct Plant {
    vertices: Vec<ModelVertex>,
    indices: Vec<u16>,
}

fn unit(v: [f32; 3]) -> [f32; 3] {
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-6);
    v.map(|c| c / length)
}

/// A stable number in 0..1 for the `i`th thing of some kind.
fn pick(i: usize, kind: u32) -> f32 {
    let a = (i as u32)
        .wrapping_mul(0x9e37_79b9)
        .wrapping_add(kind.wrapping_mul(0x85eb_ca6b));
    let b = (a ^ (a >> 15)).wrapping_mul(0x2c1b_3c6d);
    let c = (b ^ (b >> 12)).wrapping_mul(0x297a_2d39);
    ((c ^ (c >> 15)) >> 8) as f32 / 16_777_216.0
}

/// Evenly spread directions.
fn around(i: usize, count: usize) -> [f32; 3] {
    let y = 1.0 - 2.0 * (i as f32 + 0.5) / count as f32;
    let (s, c) = (i as f32 * 2.399_963).sin_cos();
    let r = (1.0 - y * y).sqrt();
    [c * r, y, s * r]
}

impl Plant {
    fn corner(&mut self, position: [f32; 3], normal: [f32; 3], open: f32, uv: [f32; 2], part: u8) {
        let [x, y, z] = unit(normal).map(|c| (c * 127.0) as i8);
        self.vertices.push(ModelVertex {
            position,
            normal: [x, y, z, 0],
            color: [255, 255, 255, (open.clamp(0.0, 1.0) * 255.0) as u8],
            uv,
            finish: [part, 0, 0, 0],
        });
    }

    /// A ring of a tube, joined to the ring before it.
    fn ring(
        &mut self,
        center: [f32; 3],
        [wide, deep]: [f32; 2],
        lean: f32,
        open: f32,
        part: u8,
        first: bool,
    ) {
        const SIDES: u16 = 7;
        let start = self.vertices.len() as u16;
        for j in 0..SIDES {
            let theta = f32::from(j) * TAU / f32::from(SIDES);
            let (s, c) = theta.sin_cos();
            let position = [center[0] + wide * c, center[1], center[2] + deep * s];
            let uv = [f32::from(j) / f32::from(SIDES), center[1]];
            self.corner(position, [c, lean, s], open, uv, part);
            if !first {
                let a = start - SIDES + j;
                let b = start - SIDES + (j + 1) % SIDES;
                self.indices
                    .extend([a, a + SIDES, b, b, a + SIDES, b + SIDES]);
            }
        }
    }

    fn trunk(&mut self, height: f32, radius: f32) {
        self.ring([0., -0.08, 0.], [radius * 1.5; 2], 0., 0.7, BARK, true);
        self.ring([0., 0.05, 0.], [radius; 2], 0., 0.8, BARK, false);
        self.ring([0., height, 0.], [radius * 0.5; 2], 0., 0.5, BARK, false);
    }

    /// A plain rounded lump of leaves.
    fn lump(&mut self, center: [f32; 3], [r, h]: [f32; 2], open: f32) {
        for (i, (y, w)) in [
            (-1.0, 0.0),
            (-0.55, 0.8),
            (0.1, 1.0),
            (0.65, 0.74),
            (1.0, 0.0),
        ]
        .into_iter()
        .enumerate()
        {
            let at = [center[0], center[1] + y * h, center[2]];
            let own = open * (0.62 + 0.38 * (y * 0.5 + 0.5));
            self.ring(at, [w * r; 2], y * 1.3, own, HEART, i == 0);
        }
    }

    /// One picture of the texture's four on a square that faces about `out`.
    fn twig(&mut self, i: usize, at: [f32; 3], out: [f32; 3], size: f32, light: ([f32; 3], f32)) {
        let toss = [0, 1, 2].map(|a| out[a] + 0.9 * (pick(i, a as u32) - 0.5));
        let n = unit(toss);
        let side = unit(if n[1].abs() > 0.9 {
            [1., 0., 0.]
        } else {
            [n[2], 0., -n[0]]
        });
        let up = [
            n[1] * side[2] - n[2] * side[1],
            n[2] * side[0] - n[0] * side[2],
            n[0] * side[1] - n[1] * side[0],
        ];
        let (s, c) = (pick(i, 5) * TAU).sin_cos();
        let picture = [0.5 * f32::from(u8::from(pick(i, 6) > 0.5)), 0.0];
        self.square(at, side, up, [c * size, s * size], picture, light);
    }

    fn square(
        &mut self,
        at: [f32; 3],
        side: [f32; 3],
        up: [f32; 3],
        [c, s]: [f32; 2],
        picture: [f32; 2],
        (normal, open): ([f32; 3], f32),
    ) {
        let start = self.vertices.len() as u16;
        for (u, v) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let (a, b) = (u * c - v * s, u * s + v * c);
            let way = [0, 1, 2].map(|k| side[k] * a + up[k] * b);
            let position = [at[0] + way[0], at[1] + way[1] * SQUAT, at[2] + way[2]];
            let uv = [picture[0] + 0.25 + 0.246 * u, picture[1] + 0.25 + 0.246 * v];
            self.corner(position, normal, open, uv, TWIG);
        }
        self.indices
            .extend([0, 1, 2, 0, 2, 3].map(|k: u16| start + k));
    }

    fn done(self) -> Shape {
        (self.vertices, self.indices)
    }
}

/// Lumps that make up a crown: centre, width and height.
fn lumps(species: usize) -> Vec<([f32; 3], [f32; 2])> {
    // How many, how far out, how high, and how large.
    let (count, reach, low, high, size) = match species {
        0 => (10, 0.70, 0.60, 1.04, 0.50),
        _ => (11, 0.44, 0.44, 1.10, 0.54),
    };
    (0..count)
        .map(|i| {
            let t = i as f32 / (count - 1) as f32;
            let (s, c) = (i as f32 * 2.4).sin_cos();
            // Widest a little below the middle, and closed at the top.
            let out = reach * (PI * (0.18 + 0.82 * t)).sin().max(0.0).powf(0.7);
            let own = size * (1.0 - 0.28 * t) * (0.88 + 0.24 * pick(i, 9));
            let y = low + (high - low) * t;
            ([c * out, y, s * out], [own, own * 0.40])
        })
        .collect()
}

/// A tree to look at from close by.
pub(super) fn tree(species: usize) -> Shape {
    let mut p = Plant::default();
    if species == 2 {
        return needles(true);
    }
    p.trunk(0.8, 0.055);
    let mut n = species * 1000;
    for (center, [r, h]) in lumps(species) {
        // The heart stops the view through the crown.
        p.lump(center, [r * 0.66, h * 0.66], 0.32);
        for k in 0..18 {
            let out = around(k, 18);
            let at = [
                center[0] + out[0] * r * 0.74,
                center[1] + out[1] * h * 0.80,
                center[2] + out[2] * r * 0.74,
            ];
            // Light falls on the crown as on one round body.
            let body = [
                at[0] + out[0] * 0.35,
                (at[1] - 0.70) * 1.5 + out[1] * 0.35,
                at[2] + out[2] * 0.35,
            ];
            let open = 0.50 + 0.38 * (at[1] - 0.45) + 0.20 * out[1];
            n += 1;
            p.twig(n, at, out, r * (0.56 + 0.26 * pick(n, 7)), (body, open));
        }
    }
    p.done()
}

/// The same tree from afar.
pub(super) fn plain_tree(species: usize) -> Shape {
    let mut p = Plant::default();
    if species == 2 {
        return needles(false);
    }
    p.trunk(0.7, 0.05);
    for (center, [r, h]) in lumps(species).into_iter().step_by(2) {
        p.lump(center, [r * 1.12, h * 1.25], 0.55 + 0.4 * (center[1] - 0.4));
    }
    p.done()
}

/// A tree of a few pixels.
pub(super) fn speck(species: usize) -> Shape {
    let mut p = Plant::default();
    let rings: &[(f32, f32)] = match species {
        0 => &[(0.30, 0.0), (0.55, 0.95), (0.90, 0.85), (1.18, 0.0)],
        1 => &[(0.22, 0.0), (0.45, 0.66), (0.90, 0.60), (1.25, 0.0)],
        _ => &[(0.10, 0.0), (0.16, 0.58), (0.70, 0.28), (1.28, 0.0)],
    };
    for (i, &(y, r)) in rings.iter().enumerate() {
        let lean = (y - 0.6) * 1.6;
        p.ring(
            [0., y, 0.],
            [r; 2],
            lean,
            0.55 + 0.45 * y.min(1.0),
            HEART,
            i == 0,
        );
    }
    p.done()
}

/// A fir: whorls of boughs that grow shorter toward the tip.
fn needles(near: bool) -> Shape {
    let mut p = Plant::default();
    p.trunk(1.0, 0.045);
    let whorls = if near { 9 } else { 4 };
    for k in 0..whorls {
        let t = k as f32 / whorls as f32;
        let (y, r) = (0.20 + 1.02 * t, 0.62 * (1.0 - t).powf(0.85) + 0.05);
        let drop = 0.55 * r + 0.06;
        let dark = 0.5 + 0.45 * t;
        let w = if near { 0.62 } else { 1.05 };
        p.ring(
            [0., y - drop * 0.6, 0.],
            [r * w; 2],
            0.2,
            dark * 0.5,
            HEART,
            true,
        );
        p.ring([0., y + drop * 0.9, 0.], [0.0; 2], 0.9, dark, HEART, false);
        if !near {
            continue;
        }
        let boughs = 5 + (r * 7.0) as usize;
        for j in 0..boughs {
            let theta = TAU * (j as f32 + pick(k, 3)) / boughs as f32;
            let (s, c) = theta.sin_cos();
            let at = [c * r * 0.62, y - 0.10 * r, s * r * 0.62];
            let side = [-s, 0., c];
            let up = unit([c, -0.40 / SQUAT, s]);
            let size = 0.42 * r + 0.07;
            let light = ([c, 0.75, s], dark);
            p.square(at, side, up, [size, 0.0], [0.0, 0.5], light);
        }
    }
    if near {
        p.square(
            [0., 1.24, 0.],
            [1., 0., 0.],
            [0., 1., 0.],
            [0.12, 0.],
            [0.0, 0.5],
            ([0., 1., 0.], 1.),
        );
    }
    p.done()
}

pub(super) fn palm() -> Shape {
    let mut p = Plant::default();
    for j in 0..=6 {
        let t = j as f32 / 6.;
        let center = [0.12 * t * t, t * 0.79, 0.];
        p.ring(center, [0.061 - 0.031 * t; 2], 0., 0.8, BARK, j == 0);
    }
    const LEAVES: usize = 17;
    const JOINTS: usize = 6;
    for k in 0..LEAVES {
        let (s, c) = (k as f32 * 2.4).sin_cos();
        let rank = k as f32 / LEAVES as f32;
        let start = p.vertices.len() as u16;
        for j in 0..=JOINTS {
            let t = j as f32 / JOINTS as f32;
            let dist = t * (0.60 + 0.50 * rank);
            let height = 0.79 + t * (0.77 - 0.36 * rank) - t * t * 0.68;
            for side in [-1.0_f32, 0., 1.] {
                // The two halves of a frond hang from its rib.
                let u = 0.26 * side;
                let position = [
                    0.12 + dist * c - u * s,
                    height - 0.40 * u.abs(),
                    dist * s + u * c,
                ];
                let normal = [
                    c * t - s * side * 0.7,
                    1.1 - rank * 0.6,
                    s * t + c * side * 0.7,
                ];
                let uv = [0.504 + 0.492 * t, 0.75 + 0.246 * side];
                p.corner(position, normal, 1.0 - 0.45 * rank, uv, TWIG);
            }
            if j > 0 {
                for edge in 0..2 {
                    let a = start + 3 * (j as u16 - 1) + edge;
                    p.indices.extend([a, a + 1, a + 3, a + 3, a + 1, a + 4]);
                }
            }
        }
    }
    p.done()
}

/// Someone who walks toward +X, in metres. The first byte of the finish is what
/// a corner wears and the second the limb it swings with. Matches `boxes.wgsl`.
pub(super) fn person() -> Shape {
    const SKIN: u8 = 0;
    const SHIRT: u8 = 1;
    const TROUSERS: u8 = 2;
    const SHOES: u8 = 3;
    const HAIR: u8 = 4;
    let mut p = Plant::default();
    // Each ring: forward, up, side, half depth, half width.
    let mut limb = |wears: u8, limb: u8, rings: &[[f32; 5]]| {
        let start = p.vertices.len();
        for (i, &[x, y, z, deep, wide]) in rings.iter().enumerate() {
            p.ring([x, y, z], [deep, wide], 0.15, 1.0, wears, i == 0);
        }
        for v in &mut p.vertices[start..] {
            v.finish[1] = limb;
        }
    };
    for (side, leg, arm) in [(0.09, 1, 4), (-0.09, 2, 3)] {
        limb(
            TROUSERS,
            leg,
            &[
                [-0.01, 0.07, side, 0.0, 0.0],
                [-0.01, 0.07, side, 0.055, 0.05],
                [0.01, 0.48, side, 0.065, 0.06],
                [0.0, 0.90, side, 0.10, 0.095],
            ],
        );
        limb(
            SHOES,
            leg,
            &[
                [0.03, 0.0, side, 0.13, 0.048],
                [0.03, 0.05, side, 0.13, 0.05],
                [-0.02, 0.10, side, 0.06, 0.045],
                [-0.02, 0.10, side, 0.0, 0.0],
            ],
        );
        let out = side * 2.65;
        limb(
            SHIRT,
            arm,
            &[
                [0.0, 1.43, out * 0.86, 0.0, 0.0],
                [0.0, 1.41, out * 0.92, 0.055, 0.05],
                [-0.01, 1.12, out, 0.045, 0.042],
                [0.03, 0.90, out, 0.036, 0.034],
            ],
        );
        limb(
            SKIN,
            arm,
            &[
                [0.03, 0.90, out, 0.032, 0.028],
                [0.05, 0.82, out, 0.040, 0.024],
                [0.06, 0.75, out, 0.0, 0.0],
            ],
        );
    }
    limb(
        SHIRT,
        0,
        &[
            [0.0, 0.84, 0.0, 0.105, 0.165],
            [0.0, 1.05, 0.0, 0.10, 0.15],
            [0.01, 1.30, 0.0, 0.12, 0.19],
            [0.0, 1.43, 0.0, 0.085, 0.17],
            [0.0, 1.47, 0.0, 0.05, 0.06],
        ],
    );
    limb(
        SKIN,
        0,
        &[
            [0.0, 1.44, 0.0, 0.05, 0.05],
            [0.01, 1.51, 0.0, 0.055, 0.052],
            [0.03, 1.54, 0.0, 0.08, 0.065],
            [0.025, 1.62, 0.0, 0.092, 0.075],
            [0.01, 1.70, 0.0, 0.08, 0.07],
        ],
    );
    limb(
        HAIR,
        0,
        &[
            [-0.055, 1.52, 0.0, 0.04, 0.06],
            [-0.03, 1.62, 0.0, 0.080, 0.084],
            [0.0, 1.70, 0.0, 0.098, 0.084],
            [0.0, 1.755, 0.0, 0.065, 0.055],
            [0.0, 1.77, 0.0, 0.0, 0.0],
        ],
    );
    p.done()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plants_and_people_stay_in_the_bounds_that_views_test() {
        let near = (0..SPECIES).map(tree);
        let far = (0..SPECIES).map(plain_tree).chain((0..SPECIES).map(speck));
        for (v, i) in near.chain(far).chain([palm()]) {
            assert!(i.iter().all(|&i| usize::from(i) < v.len()));
            for v in &v {
                let [x, y, z] = v.position;
                assert!(x.abs().max(z.abs()) <= 1.4, "{:?}", v.position);
                assert!((-0.15..=1.45).contains(&y), "{:?}", v.position);
            }
        }
        let (v, _) = person();
        let top = v.iter().map(|v| v.position[1]).fold(0.0, f32::max);
        assert!((1.7..1.8).contains(&top));
        assert!(v.iter().all(|v| v.finish[0] <= 4 && v.finish[1] <= 4));
    }
}
