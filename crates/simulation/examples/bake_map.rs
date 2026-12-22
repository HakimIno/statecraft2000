//! Makes the map of the game: relief, water and borders.
//!
//! ```sh
//! cargo run --release -p simulation --example bake_map -- [PREVIEW.ppm]
//! ```
//!
//! It writes `content/maps/four_seas.bin`, which the game embeds. Coasts and
//! mountain ranges are drawn here by hand; noise breaks them up, and running
//! water carves the valleys. Every length is in cells of 16 m unless it says
//! metres. See `docs/adr/0038-a-world-with-seas.md`.
use std::{cmp::Reverse, collections::BinaryHeap, path::Path};

/// Points along a side of the grid, one more than cells.
const N: usize = 1001;
/// Metres that the ground may rise from one point to the next.
const STEEPEST: f32 = 8.6;
const SEED: u32 = 2000;
/// Cells from a river or a lake within which its banks shape the ground.
const VALE: f32 = 13.0;
/// Points beside water that know its level, so that a beach can fade out.
const REACH: f32 = 6.0;
/// The least half width of a stream. Any less, and it breaks up on the grid.
const THIN: f32 = 0.8;
/// Metres that a bank rises for each cell away from the water.
const BANK: f32 = 1.2;
/// Water lies this far below the ground where there is none, in metres.
const DRY: f32 = 12.0;

type V2 = [f32; 2];

// ---------------------------------------------------------------- the design

/// One coast, drawn as the corners of an outline.
struct Land {
    nation: u8,
    outline: &'static [V2],
    /// How far bays and capes reach.
    ragged: f32,
}

const LANDS: &[Land] = &[
    // The mainland, by far the largest.
    Land {
        nation: 1,
        ragged: 21.0,
        outline: &[
            [30.0, 58.0],
            [62.0, 24.0],
            [118.0, 34.0],
            [160.0, 14.0],
            [214.0, 34.0],
            [262.0, 16.0],
            [330.0, 28.0],
            [372.0, 56.0],
            [430.0, 70.0],
            [452.0, 118.0],
            [420.0, 160.0],
            [440.0, 204.0],
            [480.0, 238.0],
            [492.0, 292.0],
            [470.0, 348.0],
            [478.0, 392.0],
            [438.0, 424.0],
            [432.0, 470.0],
            [384.0, 498.0],
            [352.0, 536.0],
            [300.0, 530.0],
            [272.0, 508.0],
            [240.0, 500.0],
            [130.0, 500.0],
            [40.0, 500.0],
            [34.0, 470.0],
            [52.0, 440.0],
            [96.0, 424.0],
            [118.0, 398.0],
            [92.0, 372.0],
            [48.0, 356.0],
            [16.0, 318.0],
            [26.0, 268.0],
            [54.0, 232.0],
            [58.0, 200.0],
            [26.0, 178.0],
            [16.0, 140.0],
            [36.0, 104.0],
        ],
    },
    // A peninsula south of it.
    Land {
        nation: 3,
        ragged: 20.0,
        outline: &[
            [36.0, 492.0],
            [130.0, 488.0],
            [282.0, 500.0],
            [304.0, 530.0],
            [276.0, 580.0],
            [250.0, 640.0],
            [270.0, 700.0],
            [284.0, 760.0],
            [262.0, 826.0],
            [212.0, 862.0],
            [190.0, 900.0],
            [140.0, 884.0],
            [100.0, 912.0],
            [62.0, 884.0],
            [70.0, 838.0],
            [40.0, 806.0],
            [78.0, 768.0],
            [44.0, 730.0],
            [24.0, 690.0],
            [56.0, 668.0],
            [30.0, 640.0],
            [12.0, 600.0],
            [20.0, 548.0],
            [44.0, 520.0],
        ],
    },
    // The islands of an arc in the east, from north to south.
    Land {
        nation: 2,
        ragged: 17.0,
        outline: &[
            [514.0, 44.0],
            [560.0, 20.0],
            [612.0, 30.0],
            [656.0, 52.0],
            [700.0, 86.0],
            [694.0, 146.0],
            [736.0, 186.0],
            [792.0, 222.0],
            [830.0, 276.0],
            [866.0, 320.0],
            [896.0, 384.0],
            [884.0, 446.0],
            [836.0, 452.0],
            [802.0, 404.0],
            [760.0, 392.0],
            [716.0, 372.0],
            [690.0, 336.0],
            [640.0, 318.0],
            [612.0, 262.0],
            [596.0, 208.0],
            [548.0, 180.0],
            [500.0, 140.0],
            [496.0, 84.0],
        ],
    },
    Land {
        nation: 2,
        ragged: 15.0,
        outline: &[
            [742.0, 62.0],
            [796.0, 26.0],
            [868.0, 38.0],
            [924.0, 74.0],
            [946.0, 128.0],
            [902.0, 158.0],
            [846.0, 150.0],
            [806.0, 184.0],
            [764.0, 160.0],
            [738.0, 112.0],
        ],
    },
    Land {
        nation: 2,
        ragged: 12.0,
        outline: &[
            [854.0, 498.0],
            [906.0, 484.0],
            [944.0, 524.0],
            [940.0, 584.0],
            [912.0, 636.0],
            [872.0, 640.0],
            [846.0, 592.0],
            [838.0, 540.0],
        ],
    },
    Land {
        nation: 2,
        ragged: 12.0,
        outline: &[
            [752.0, 432.0],
            [796.0, 452.0],
            [812.0, 490.0],
            [780.0, 512.0],
            [738.0, 494.0],
            [724.0, 456.0],
        ],
    },
    // A city on an island of its own, the smallest.
    Land {
        nation: 4,
        ragged: 12.0,
        outline: &[
            [484.0, 604.0],
            [512.0, 574.0],
            [540.0, 548.0],
            [576.0, 538.0],
            [614.0, 528.0],
            [648.0, 546.0],
            [690.0, 560.0],
            [702.0, 592.0],
            [676.0, 622.0],
            [640.0, 652.0],
            [596.0, 664.0],
            [548.0, 654.0],
            [508.0, 636.0],
        ],
    },
];

/// Small round islands: nation, middle, radii.
const ISLETS: &[(u8, V2, V2)] = &[
    (1, [480.0, 196.0], [10.0, 14.0]),
    (1, [22.0, 22.0], [9.0, 7.0]),
    (1, [430.0, 520.0], [30.0, 22.0]),
    (1, [470.0, 470.0], [8.0, 10.0]),
    (3, [112.0, 950.0], [30.0, 17.0]),
    (3, [38.0, 900.0], [9.0, 12.0]),
    (3, [22.0, 862.0], [6.0, 9.0]),
    (3, [18.0, 806.0], [8.0, 7.0]),
    (3, [208.0, 922.0], [11.0, 8.0]),
    (3, [300.0, 640.0], [7.0, 6.0]),
    (2, [700.0, 30.0], [10.0, 8.0]),
    (2, [706.0, 408.0], [9.0, 7.0]),
    (2, [890.0, 690.0], [12.0, 18.0]),
    (2, [862.0, 744.0], [9.0, 14.0]),
    (2, [838.0, 800.0], [13.0, 19.0]),
    (2, [800.0, 862.0], [16.0, 11.0]),
    (2, [750.0, 902.0], [12.0, 9.0]),
    (2, [698.0, 934.0], [15.0, 9.0]),
    (4, [574.0, 684.0], [12.0, 7.0]),
    (4, [620.0, 694.0], [7.0, 5.0]),
    (4, [686.0, 640.0], [9.0, 7.0]),
    (4, [498.0, 652.0], [6.0, 8.0]),
];

/// Mountains: a line, its width, and how strongly it is pushed up.
const RANGES: &[(&[V2], f32, f32)] = &[
    // The spine of the mainland, and its arms.
    (
        &[
            [150.0, 236.0],
            [214.0, 214.0],
            [286.0, 226.0],
            [338.0, 278.0],
            [352.0, 344.0],
        ],
        42.0,
        1.0,
    ),
    (
        &[[286.0, 226.0], [324.0, 160.0], [346.0, 104.0]],
        32.0,
        0.62,
    ),
    (&[[352.0, 344.0], [318.0, 410.0], [286.0, 462.0]], 34.0, 0.6),
    (
        &[[120.0, 336.0], [160.0, 362.0], [212.0, 376.0]],
        26.0,
        0.42,
    ),
    (&[[196.0, 74.0], [236.0, 104.0]], 24.0, 0.34),
    // The east side of the peninsula.
    (
        &[
            [236.0, 520.0],
            [222.0, 596.0],
            [212.0, 662.0],
            [226.0, 730.0],
            [204.0, 800.0],
        ],
        30.0,
        0.72,
    ),
    (
        &[[212.0, 662.0], [166.0, 714.0], [122.0, 760.0]],
        24.0,
        0.40,
    ),
    (&[[136.0, 846.0], [168.0, 850.0]], 18.0, 0.36),
    // The arc.
    (
        &[
            [636.0, 84.0],
            [654.0, 160.0],
            [690.0, 226.0],
            [742.0, 286.0],
            [800.0, 334.0],
            [838.0, 392.0],
        ],
        26.0,
        0.74,
    ),
    (&[[800.0, 78.0], [848.0, 98.0], [888.0, 100.0]], 32.0, 0.62),
    (&[[880.0, 536.0], [898.0, 590.0]], 26.0, 0.58),
    (&[[752.0, 470.0], [786.0, 480.0]], 20.0, 0.5),
    // Low hills on the city island.
    (&[[664.0, 574.0], [660.0, 606.0]], 9.0, 0.09),
];

/// Volcanoes: middle, radius, height in metres.
const VOLCANOES: &[(V2, f32, f32)] = &[
    ([728.0, 284.0], 84.0, 540.0),
    ([904.0, 612.0], 34.0, 260.0),
    ([112.0, 950.0], 27.0, 250.0),
    ([804.0, 146.0], 34.0, 300.0),
];

/// Rivers from the mountains to the sea: points, half width at the mouth, and
/// metres above the sea at the source.
const RIVERS: &[(&[V2], f32, f32)] = &[
    // West, past the first town.
    (
        &[
            [236.0, 176.0],
            [206.0, 150.0],
            [176.0, 166.0],
            [142.0, 152.0],
            [108.0, 160.0],
            [74.0, 150.0],
            [44.0, 162.0],
            [8.0, 158.0],
        ],
        3.6,
        26.0,
    ),
    // The great river to the eastern sea.
    (
        &[
            [214.0, 282.0],
            [246.0, 300.0],
            [262.0, 336.0],
            [300.0, 330.0],
            [326.0, 306.0],
            [372.0, 318.0],
            [400.0, 292.0],
            [436.0, 300.0],
            [500.0, 290.0],
        ],
        5.2,
        30.0,
    ),
    (&[[250.0, 402.0], [236.0, 366.0], [258.0, 336.0]], 2.0, 34.0),
    // North.
    (
        &[
            [272.0, 150.0],
            [280.0, 112.0],
            [262.0, 78.0],
            [274.0, 44.0],
            [270.0, 6.0],
        ],
        3.0,
        24.0,
    ),
    // West, from the southern hills.
    (
        &[
            [226.0, 330.0],
            [190.0, 306.0],
            [148.0, 300.0],
            [104.0, 284.0],
            [66.0, 292.0],
            [6.0, 286.0],
        ],
        3.4,
        26.0,
    ),
    // The border of the mainland and the peninsula, both ways from a pass.
    (
        &[
            [240.0, 474.0],
            [206.0, 486.0],
            [168.0, 480.0],
            [132.0, 497.0],
            [98.0, 496.0],
            [60.0, 496.0],
            [30.0, 497.0],
            [2.0, 500.0],
        ],
        3.4,
        22.0,
    ),
    (
        &[
            [252.0, 480.0],
            [270.0, 500.0],
            [286.0, 512.0],
            [314.0, 536.0],
            [330.0, 562.0],
        ],
        1.8,
        16.0,
    ),
    // The peninsula.
    (
        &[
            [196.0, 610.0],
            [184.0, 646.0],
            [150.0, 664.0],
            [116.0, 656.0],
            [82.0, 668.0],
            [50.0, 660.0],
            [4.0, 664.0],
        ],
        3.8,
        22.0,
    ),
    (
        &[
            [184.0, 740.0],
            [168.0, 780.0],
            [138.0, 800.0],
            [150.0, 838.0],
            [116.0, 868.0],
            [112.0, 920.0],
        ],
        2.8,
        22.0,
    ),
    // The arc.
    (
        &[
            [666.0, 236.0],
            [640.0, 222.0],
            [622.0, 196.0],
            [600.0, 188.0],
            [584.0, 204.0],
            [552.0, 232.0],
        ],
        2.4,
        18.0,
    ),
    (
        &[
            [776.0, 346.0],
            [768.0, 376.0],
            [782.0, 408.0],
            [776.0, 440.0],
        ],
        2.0,
        14.0,
    ),
    (
        &[
            [846.0, 112.0],
            [836.0, 134.0],
            [852.0, 158.0],
            [848.0, 190.0],
        ],
        2.2,
        14.0,
    ),
];

/// Lakes: middle, radii.
const LAKES: &[(V2, V2)] = &[
    ([164.0, 262.0], [15.0, 9.0]),
    ([304.0, 372.0], [10.0, 16.0]),
    ([690.0, 318.0], [9.0, 5.0]),
    ([646.0, 592.0], [5.0, 8.0]),
    ([186.0, 696.0], [7.0, 10.0]),
];

// ----------------------------------------------------------------- the tools

fn hash(x: i32, z: i32, salt: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x85eb_ca6b)
        ^ (z as u32).wrapping_mul(0x9e37_79b9)
        ^ salt.wrapping_mul(0xc2b2_ae35)
        ^ SEED;
    h = (h ^ h >> 15).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ h >> 12).wrapping_mul(0x297a_2d39);
    h ^ h >> 15
}

/// Gradient noise of about -1 to 1.
fn noise([x, z]: V2, salt: u32) -> f32 {
    let (i, j) = (x.floor(), z.floor());
    let (u, v) = (x - i, z - j);
    let ease = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let corner = |a: i32, b: i32| {
        let turn = hash(i as i32 + a, j as i32 + b, salt) as f32
            * (std::f32::consts::TAU / u32::MAX as f32);
        turn.cos() * (u - a as f32) + turn.sin() * (v - b as f32)
    };
    let (s, t) = (ease(u), ease(v));
    let near = corner(0, 0) * (1.0 - s) + corner(1, 0) * s;
    let far = corner(0, 1) * (1.0 - s) + corner(1, 1) * s;
    1.5 * (near * (1.0 - t) + far * t)
}

/// Noise in octaves, the widest `wide` cells across.
fn rough([x, z]: V2, wide: f32, octaves: u32, salt: u32) -> f32 {
    let (mut sum, mut share, mut step) = (0.0, 1.0, 1.0 / wide);
    for k in 0..octaves {
        sum += share * noise([x * step, z * step], salt + k);
        share *= 0.5;
        step *= 2.03;
    }
    sum
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Distance to a leg, and how far along it.
fn to_leg(p: V2, a: V2, b: V2) -> (f32, f32) {
    let way = [b[0] - a[0], b[1] - a[1]];
    let own = [p[0] - a[0], p[1] - a[1]];
    let long = way[0] * way[0] + way[1] * way[1];
    let t = ((own[0] * way[0] + own[1] * way[1]) / long.max(1e-9)).clamp(0.0, 1.0);
    ((own[0] - way[0] * t).hypot(own[1] - way[1] * t), t)
}

/// Cells to the coast of an outline, positive on land.
fn inside(p: V2, outline: &[V2]) -> f32 {
    let (mut near, mut odd) = (f32::INFINITY, false);
    for (i, &a) in outline.iter().enumerate() {
        let b = outline[(i + 1) % outline.len()];
        near = near.min(to_leg(p, a, b).0);
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            odd = !odd;
        }
    }
    if odd { near } else { -near }
}

/// A square grid of numbers.
#[derive(Clone)]
struct Grid {
    side: usize,
    v: Vec<f32>,
}

impl Grid {
    /// Rows are made side by side.
    fn make(side: usize, f: impl Fn(V2) -> f32 + Sync) -> Self {
        let mut v = vec![0.0; side * side];
        let step = (N - 1) as f32 / (side - 1) as f32;
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(8));
        let rows = side.div_ceil(threads);
        std::thread::scope(|scope| {
            for (part, out) in v.chunks_mut(rows * side).enumerate() {
                let f = &f;
                scope.spawn(move || {
                    for (i, own) in out.iter_mut().enumerate() {
                        let z = part * rows + i / side;
                        *own = f([(i % side) as f32 * step, z as f32 * step]);
                    }
                });
            }
        });
        Self { side, v }
    }

    fn at(&self, p: V2) -> f32 {
        let scale = (self.side - 1) as f32 / (N - 1) as f32;
        let last = (self.side - 2) as f32;
        let (x, z) = (p[0] * scale, p[1] * scale);
        let (i, j) = (x.floor().clamp(0.0, last), z.floor().clamp(0.0, last));
        let (u, v) = (x - i, z - j);
        let k = j as usize * self.side + i as usize;
        let near = self.v[k] * (1.0 - u) + self.v[k + 1] * u;
        let far = self.v[k + self.side] * (1.0 - u) + self.v[k + self.side + 1] * u;
        near * (1.0 - v) + far * v
    }

    fn resize(&self, side: usize) -> Self {
        Self::make(side, |p| self.at(p))
    }

    /// Cells to the nearest point that counts, by two sweeps.
    fn distance(side: usize, from: impl Fn(usize) -> bool) -> Self {
        let mut v: Vec<f32> = (0..side * side)
            .map(|i| if from(i) { 0.0 } else { 1e9 })
            .collect();
        sweep(&mut v, side, |own, other, step| own.min(other + step));
        Self { side, v }
    }
}

/// Pass values on to neighbours, there and back, until they settle.
fn sweep(v: &mut [f32], side: usize, meet: impl Fn(f32, f32, f32) -> f32) {
    const D: f32 = std::f32::consts::SQRT_2;
    const K: f32 = 2.236_068;
    let n = side as i32;
    let ahead = [
        (-1, 0, 1.0),
        (0, -1, 1.0),
        (-1, -1, D),
        (1, -1, D),
        (-2, -1, K),
        (2, -1, K),
        (-1, -2, K),
        (1, -2, K),
    ];
    for _ in 0..2 {
        for back in [false, true] {
            for i in 0..side * side {
                let i = if back { side * side - 1 - i } else { i };
                let (x, z) = ((i % side) as i32, (i / side) as i32);
                let mut own = v[i];
                for (dx, dz, step) in ahead {
                    let (dx, dz) = if back { (-dx, -dz) } else { (dx, dz) };
                    let (a, b) = (x + dx, z + dz);
                    if (0..n).contains(&a) && (0..n).contains(&b) {
                        own = meet(own, v[(b * n + a) as usize], step);
                    }
                }
                v[i] = own;
            }
        }
    }
}

/// No slope is steeper than the camera can bear. Only what stands too high
/// comes down.
fn ease_slopes(h: &mut [f32]) {
    sweep(h, N, |own, other, step| {
        own.min(other.max(0.0) + STEEPEST * step * 0.92)
    });
}

const AROUND: [(i32, i32, f32); 8] = [
    (1, 0, 1.0),
    (-1, 0, 1.0),
    (0, 1, 1.0),
    (0, -1, 1.0),
    (1, 1, std::f32::consts::SQRT_2),
    (-1, 1, std::f32::consts::SQRT_2),
    (1, -1, std::f32::consts::SQRT_2),
    (-1, -1, std::f32::consts::SQRT_2),
];

/// Where water runs from each point, and an order in which every point comes
/// after the one that it runs to. Hollows fill up until they overflow.
fn drain(h: &[f32], side: usize, fixed: &[bool]) -> (Vec<u32>, Vec<u32>) {
    let n = side as i32;
    let mut to: Vec<u32> = vec![u32::MAX; h.len()];
    let mut order = Vec::with_capacity(h.len());
    let key = |level: f32, i: usize| Reverse(((level * 1000.0) as i64, i as u32));
    let mut open = BinaryHeap::with_capacity(h.len() / 4);
    for i in 0..h.len() {
        if fixed[i] {
            to[i] = i as u32;
            open.push(key(h[i], i));
        }
    }
    while let Some(Reverse((level, i))) = open.pop() {
        order.push(i);
        let (x, z) = (i as i32 % n, i as i32 / n);
        for (dx, dz, _) in AROUND {
            let (a, b) = (x + dx, z + dz);
            if !(0..n).contains(&a) || !(0..n).contains(&b) {
                continue;
            }
            let k = (b * n + a) as usize;
            if to[k] == u32::MAX {
                to[k] = i;
                open.push(key(h[k].max(level as f32 / 1000.0 + 0.001), k));
            }
        }
    }
    // The steepest way down is better than the first one found, but only toward
    // a point that was reached earlier. Any other may lead back into a hollow.
    let mut rank = vec![0_u32; h.len()];
    for (k, &i) in order.iter().enumerate() {
        rank[i as usize] = k as u32;
    }
    for i in 0..h.len() {
        if fixed[i] {
            continue;
        }
        let (x, z) = (i as i32 % n, i as i32 / n);
        let mut best = 0.0;
        for (dx, dz, step) in AROUND {
            let (a, b) = (x + dx, z + dz);
            if (0..n).contains(&a) && (0..n).contains(&b) {
                let k = (b * n + a) as usize;
                let fall = (h[i] - h[k]) / step;
                if fall > best && rank[k] < rank[i] {
                    best = fall;
                    to[i] = k as u32;
                }
            }
        }
    }
    (to, order)
}

/// Let the ground rise and running water cut into it.
fn erode(h: &mut Grid, rise: &Grid, fixed: &[bool], steps: u32) {
    let side = h.side;
    let step = (N - 1) as f32 / (side - 1) as f32;
    for _ in 0..steps {
        let (to, order) = drain(&h.v, side, fixed);
        let mut area = vec![step * step; h.v.len()];
        for &i in order.iter().rev() {
            let r = to[i as usize] as usize;
            if r != i as usize {
                area[r] += area[i as usize];
            }
        }
        for &i in &order {
            let i = i as usize;
            let r = to[i] as usize;
            if fixed[i] || r == i {
                continue;
            }
            let (dx, dz) = (i % side != r % side, i / side != r / side);
            let long = step
                * if dx && dz {
                    std::f32::consts::SQRT_2
                } else {
                    1.0
                };
            let cut = 0.062 * area[i].powf(0.45) / long;
            let raised = h.v[i] + rise.v[i];
            h.v[i] = if raised > h.v[r] {
                (raised + cut * h.v[r]) / (1.0 + cut)
            } else {
                raised
            };
        }
        // Slopes creep, most where they are sharp.
        let old = h.v.clone();
        for z in 1..side - 1 {
            for x in 1..side - 1 {
                let i = z * side + x;
                if !fixed[i] {
                    let round = old[i - 1] + old[i + 1] + old[i - side] + old[i + side];
                    h.v[i] += 0.055 * (round - 4.0 * old[i]);
                }
            }
        }
    }
}

/// A curve through points, one for about every half cell.
fn curve(points: &[V2]) -> Vec<V2> {
    let get = |i: isize| points[i.clamp(0, points.len() as isize - 1) as usize];
    let mut out = Vec::new();
    for i in 0..points.len() as isize - 1 {
        let [a, b, c, d] = [get(i - 1), get(i), get(i + 1), get(i + 2)];
        let long = (c[0] - b[0]).hypot(c[1] - b[1]);
        let count = (long * 2.0).ceil() as usize;
        for k in 0..count {
            let t = k as f32 / count as f32;
            out.push([0, 1].map(|q| {
                0.5 * (2.0 * b[q]
                    + (c[q] - a[q]) * t
                    + (2.0 * a[q] - 5.0 * b[q] + 4.0 * c[q] - d[q]) * t * t
                    + (3.0 * b[q] - a[q] - 3.0 * c[q] + d[q]) * t * t * t)
            }));
        }
    }
    out.push(points[points.len() - 1]);
    out
}

/// A stretch of water: its middle line with half width and level at each point.
struct Stream(Vec<(V2, f32, f32)>);

/// Cells that streets, zones and the block towns of the scenarios use.
fn town_cells() -> Vec<bool> {
    let mut used = vec![false; N * N];
    let mut mark = |x0: i64, z0: i64, x1: i64, z1: i64| {
        for z in z0.min(z1)..=z0.max(z1) {
            for x in x0.min(x1)..=x0.max(x1) {
                used[z as usize * N + x as usize] = true;
            }
        }
    };
    let pair = |v: &toml::Value| {
        let at = |i: usize| v[i].as_integer().expect("a cell");
        (at(0), at(1))
    };
    for text in [
        include_str!("../../../content/scenarios/term_2000.toml"),
        include_str!("../../../content/scenarios/term_grid.toml"),
        include_str!("../../../content/scenarios/riverside.toml"),
    ] {
        let all: toml::Table = text.parse().expect("a scenario");
        let list =
            |v: Option<&toml::Value>| v.and_then(|v| v.as_array()).cloned().unwrap_or_default();
        for plan in list(all["town"].get("plans")) {
            for street in plan["streets"].as_array().expect("streets") {
                for leg in street.as_array().expect("corners").windows(2) {
                    let ((a, b), (c, d)) = (pair(&leg[0]), pair(&leg[1]));
                    // A slanting leg stays in the box of its ends.
                    mark(a, b, c, d);
                }
            }
        }
        for d in list(all["town"].get("districts")) {
            let ((a, b), (c, e)) = (pair(&d["min"]), pair(&d["end"]));
            mark(a, b, c, e);
        }
        for kind in ["residential", "commercial", "industrial"] {
            for d in list(all["zoning"].get(kind)) {
                let ((a, b), (c, e)) = (pair(&d["min"]), pair(&d["end"]));
                mark(a, b, c, e);
            }
        }
    }
    used
}

// ------------------------------------------------------------------ the bake

fn main() {
    let start = std::time::Instant::now();
    let say = |what: &str| eprintln!("{:5.1} s  {what}", start.elapsed().as_secs_f32());
    let cell_of = |i: usize| [(i % N) as f32, (i / N) as f32];

    let used = town_cells();
    let town = Grid::distance(N, |i| used[i]);

    // Coasts. A point asks for the land at a place beside it, so that bays and
    // capes appear, but a town never ends up in the sea.
    let coast = |p: V2, land: &Land| {
        let k = land.ragged;
        let bent = [
            p[0] + k * rough(p, 88.0, 5, 11),
            p[1] + k * rough(p, 88.0, 5, 23),
        ];
        inside(bent, land.outline) + 0.62 * k * rough(p, 34.0, 5, 37)
    };
    let islet = |p: V2, &(_, [x, z], [a, b]): &(u8, V2, V2)| {
        let bent = [
            p[0] + 5.0 * rough(p, 22.0, 4, 41),
            p[1] + 5.0 * rough(p, 22.0, 4, 43),
        ];
        let (dx, dz) = ((bent[0] - x) / a, (bent[1] - z) / b);
        (1.0 - dx.hypot(dz)) * a.min(b)
    };
    let nation_at = |p: V2| {
        let lands = LANDS.iter().map(|l| (coast(p, l), l.nation));
        let small = ISLETS.iter().map(|l| (islet(p, l), l.0));
        lands
            .chain(small)
            .fold((f32::NEG_INFINITY, 0), |a, b| if b.0 > a.0 { b } else { a })
    };
    let edge = |[x, z]: V2| x.min(z).min((N - 1) as f32 - x).min((N - 1) as f32 - z);
    let mut shore = Grid::make(N, |p| {
        let i = p[1] as usize * N + p[0] as usize;
        let kept = 9.0 - town.v[i];
        // The sea goes all the way round, in wide bays where no town is near.
        let bays = 34.0 * smooth(-0.35, 0.45, rough(p, 120.0, 2, 49));
        let bays = bays * smooth(10.0, 55.0, town.v[i]);
        let room = edge(p) - 19.0 - bays - 9.0 * rough(p, 46.0, 4, 47);
        nation_at(p).0.max(kept).min(room)
    });
    // What the sea does not reach is no sea: outlines that nearly meet leave
    // gaps between them.
    let mut open = vec![false; N * N];
    let mut next = vec![0];
    open[0] = true;
    while let Some(i) = next.pop() {
        let (x, z) = (i % N, i / N);
        let beside = [
            (x > 0).then(|| i - 1),
            (x < N - 1).then(|| i + 1),
            (z > 0).then(|| i - N),
            (z < N - 1).then(|| i + N),
        ];
        for k in beside.into_iter().flatten() {
            if !open[k] && shore.v[k] <= 0.0 {
                open[k] = true;
                next.push(k);
            }
        }
    }
    let gap = Grid::distance(N, |i| shore.v[i] <= 0.0 && !open[i]);
    let sea = Grid::distance(N, |i| open[i]);
    for (i, s) in shore.v.iter_mut().enumerate() {
        if gap.v[i] < 9.0 {
            *s = s.max(sea.v[i].min(9.0));
        }
    }
    let land: Vec<bool> = shore.v.iter().map(|&s| s > 0.0).collect();
    let sea_off = Grid::distance(N, |i| land[i]);
    let land_in = Grid::distance(N, |i| !land[i]);
    say("coasts");

    // Rivers wind a little, and rise faster the nearer they are to their source.
    let mut streams: Vec<Stream> = Vec::new();
    for (k, &(points, wide, source)) in RIVERS.iter().enumerate() {
        let line = curve(points);
        let last = (line.len() - 1) as f32;
        let salt = 60 + 3 * k as u32;
        let mut own: Vec<(V2, f32, f32)> = Vec::new();
        for (i, &p) in line.iter().enumerate() {
            let t = i as f32 / last;
            let loose = 5.0 * smooth(0.0, 0.1, t) * smooth(14.0, 30.0, town.at(p));
            let at = [
                p[0] + loose * rough(p, 26.0, 3, salt),
                p[1] + loose * rough(p, 26.0, 3, salt + 1),
            ];
            let half = wide * (0.32 + 0.68 * t.powf(0.8)) * smooth(-0.02, 0.05, t);
            let up = source * (1.0 - smooth(0.0, 0.86, t)).powf(1.6);
            own.push((at, half.max(THIN), up));
        }
        // One that runs into another ends at its level, not at the sea's.
        let end = own[own.len() - 1].0;
        let other = streams.iter().flat_map(|s| &s.0);
        let far = |q: &V2| (q[0] - end[0]).hypot(q[1] - end[1]);
        if let Some(&(q, _, level)) = other.min_by(|a, b| far(&a.0).total_cmp(&far(&b.0)))
            && far(&q) < 9.0
        {
            for (i, (at, _, up)) in own.iter_mut().enumerate() {
                let t = i as f32 / last;
                *up = level + *up * (1.0 - level / source).max(0.1);
                let pull = smooth(0.8, 1.0, t);
                *at = [0, 1].map(|c| at[c] + (q[c] - end[c]) * pull);
            }
        }
        streams.push(Stream(own));
    }

    // How fast the ground rises: ranges, and gentle country between them.
    let rise = |p: V2| {
        let bent = [
            p[0] + 16.0 * rough(p, 60.0, 3, 5),
            p[1] + 16.0 * rough(p, 60.0, 3, 7),
        ];
        let mut up = 0.0_f32;
        for &(line, wide, strong) in RANGES {
            let mut near = f32::INFINITY;
            for leg in line.windows(2) {
                near = near.min(to_leg(bent, leg[0], leg[1]).0);
            }
            up = up.max(strong * (-(near / wide).powi(2)).exp());
        }
        let hills = 0.016 + 0.11 * smooth(0.0, 0.9, rough(p, 80.0, 4, 83));
        let from_sea = 0.12 + 0.88 * smooth(4.0, 46.0, land_in.at(p));
        let from_town = smooth(5.0, 40.0, town.at(p));
        let broken = (1.0 + 0.9 * rough(p, 26.0, 4, 87)).max(0.12);
        (up + hills) * broken * from_sea * (0.05 + 0.95 * from_town)
    };
    let mut h = Grid::make(251, |p| 30.0 + 40.0 * rough(p, 34.0, 5, 91));
    for (side, steps, speed) in [(251, 150, 10.0), (501, 60, 7.0), (N, 34, 4.5)] {
        h = h.resize(side);
        let up = Grid::make(side, |p| speed * rise(p));
        let scale = (N - 1) / (side - 1);
        let mut fixed: Vec<bool> = (0..side * side)
            .map(|i| !land[(i / side) * scale * N + (i % side) * scale])
            .collect();
        for (i, f) in fixed.iter().enumerate() {
            if *f {
                h.v[i] = 0.0;
            }
        }
        for Stream(line) in &streams {
            for &([x, z], _, level) in line {
                let at = |v: f32| ((v / scale as f32).round().max(0.0) as usize).min(side - 1);
                let i = at(z) * side + at(x);
                if !fixed[i] {
                    fixed[i] = true;
                    h.v[i] = level;
                }
            }
        }
        erode(&mut h, &up, &fixed, steps);
        say(&format!("running water at {side}"));
    }

    // Volcanoes stand on what is there. The slope eases toward the foot.
    for (i, own) in h.v.iter_mut().enumerate() {
        let p = cell_of(i);
        for &([x, z], wide, tall) in VOLCANOES {
            let d = (p[0] - x).hypot(p[1] - z);
            if d < wide && land[i] {
                let gully = 1.0
                    + 0.06
                        * rough([p[0] * 1.0, p[1] * 1.0], 9.0, 3, 131)
                        * smooth(0.05, 0.4, d / wide);
                let t = (1.0 - d / wide).max(0.0);
                let cone = tall * (0.22 * t + 0.78 * t.powf(1.8)) * gully;
                let crater = 0.085 * tall * (1.0 - smooth(0.0, 0.055, d / wide));
                *own = own
                    .max(cone - crater)
                    .max(*own * (1.0 - t) + cone * t.min(1.0) - crater);
            }
        }
    }

    // Plains are almost flat and hills stand out from them.
    for (i, own) in h.v.iter_mut().enumerate() {
        let p = cell_of(i);
        let grain = 1.2 * rough(p, 24.0, 4, 151) + 0.085 * *own * rough(p, 15.0, 4, 157);
        *own += grain;
        // Towns stand on nearly level ground, well above the water.
        let level = 6.5 + 2.2 * rough(p, 60.0, 2, 163);
        let near = 1.0 - smooth(5.0, 34.0, town.v[i]);
        *own = *own * (1.0 - near) + level * near;
    }

    ease_slopes(&mut h.v);

    // Lakes: how far each point is from the shore, and the level, which the
    // lowest place of the shore gives.
    let lakes: Vec<(Vec<f32>, f32)> = LAKES
        .iter()
        .map(|&([cx, cz], [a, b])| {
            let off = Grid::make(N, |p| {
                let bent = [
                    p[0] + 3.0 * rough(p, 14.0, 3, 171),
                    p[1] + 3.0 * rough(p, 14.0, 3, 173),
                ];
                (((bent[0] - cx) / a).hypot((bent[1] - cz) / b) - 1.0) * a.min(b)
            });
            let rim = (0..N * N).filter(|&i| (0.0..2.0).contains(&off.v[i]));
            let low = rim.map(|i| h.v[i]).fold(f32::INFINITY, f32::min) - 0.8;
            (off.v, low.max(1.0))
        })
        .collect();
    for (off, low) in &lakes {
        for (i, &d) in off.iter().enumerate() {
            if d < VALE {
                let shore = low + 0.7 + 1.1 * d + 0.55 * d * d;
                h.v[i] = if d < 0.0 { *low } else { h.v[i].min(shore) };
            }
        }
    }
    ease_slopes(&mut h.v);

    // Brooks where enough water gathers, kept out of the towns.
    let mut raised = h.v.clone();
    for (i, r) in raised.iter_mut().enumerate() {
        let p = cell_of(i);
        *r += 40.0 * (1.0 - smooth(4.0, 14.0, town.v[i])) + 2.5 * rough(p, 12.0, 4, 139);
    }
    let mut fixed: Vec<bool> = land.iter().map(|l| !l).collect();
    for Stream(line) in &streams {
        for &([x, z], ..) in line {
            fixed[z.round().clamp(0.0, 1000.0) as usize * N
                + x.round().clamp(0.0, 1000.0) as usize] = true;
        }
    }
    for (off, low) in &lakes {
        for i in 0..N * N {
            if off[i] < 0.0 {
                fixed[i] = true;
                raised[i] = *low;
            }
        }
    }
    let (to, order) = drain(&raised, N, &fixed);
    let mut area = vec![1.0_f32; N * N];
    for &i in order.iter().rev() {
        let r = to[i as usize];
        if r != i {
            area[r as usize] += area[i as usize];
        }
    }
    const BROOK: f32 = 900.0;
    let mut heads: Vec<usize> = (0..N * N)
        .filter(|&i| area[i] >= BROOK && !fixed[i])
        .filter(|&i| {
            let (x, z) = ((i % N) as i32, (i / N) as i32);
            !AROUND.iter().any(|&(dx, dz, _)| {
                let k = (z + dz) as usize * N + (x + dx) as usize;
                to[k] as usize == i && area[k] >= BROOK
            })
        })
        .collect();
    heads.sort_by(|&a, &b| h.v[b].total_cmp(&h.v[a]));
    let mut seen = vec![false; N * N];
    let mut brooks = 0;
    for head in heads {
        let mut path = vec![head];
        let mut at = head;
        while !fixed[at] && !seen[at] && path.len() < 4000 {
            at = to[at] as usize;
            path.push(at);
        }
        if path.len() < 24 || path.iter().any(|&i| town.v[i] < 7.0) {
            continue;
        }
        // Two streams side by side would share one valley.
        let upper = &path[..path.len() - path.len().min(18)];
        let points = || streams.iter().flat_map(|s: &Stream| &s.0);
        let beside = |&i: &usize| {
            let p = cell_of(i);
            points().any(|q| (q.0[0] - p[0]).hypot(q.0[1] - p[1]) < 15.0)
        };
        if upper.iter().step_by(4).any(beside) {
            continue;
        }
        brooks += 1;
        for &i in &path {
            seen[i] = true;
        }
        let mut line: Vec<V2> = path.iter().map(|&i| cell_of(i)).collect();
        for _ in 0..6 {
            for i in 1..line.len() - 1 {
                line[i] = [0, 1]
                    .map(|q| 0.25 * line[i - 1][q] + 0.5 * line[i][q] + 0.25 * line[i + 1][q]);
            }
        }
        // It ends in the middle of what it runs into, at the level there.
        let end = line[line.len() - 1];
        let far = |q: &V2| (q[0] - end[0]).hypot(q[1] - end[1]);
        let met = points().min_by(|a, b| far(&a.0).total_cmp(&far(&b.0)));
        let met = met.filter(|q| far(&q.0) < 3.0).copied();
        let pool = lakes
            .iter()
            .find(|(off, _)| off[path[path.len() - 1]] < 0.0);
        let floor = met.map_or(pool.map_or(0.0, |l| l.1), |q| q.2);
        let mut level = f32::INFINITY;
        let own = line.iter().zip(&path).map(|(&p, &i)| {
            // Below everything beside it, or it would hang on a slope.
            let around = AROUND.iter().map(|&(dx, dz, _)| {
                h.v[(i as i32 + dz * N as i32 + dx).clamp(0, (N * N - 1) as i32) as usize]
            });
            let low = around.fold(h.v[i], f32::min).max(0.0);
            level = level.min(low - 0.6).max(floor);
            let grown = (area[i].min(30_000.0) / BROOK).powf(0.32) * THIN;
            (p, grown.max(THIN), level)
        });
        let own = own.chain(met.map(|(p, _, level)| (p, THIN, level)));
        let mut own: Vec<_> = own.collect();
        // It runs down no faster than the ground may.
        for k in (1..own.len()).rev() {
            let (a, b): (V2, V2) = (own[k - 1].0, own[k].0);
            let step = (a[0] - b[0]).hypot(a[1] - b[1]);
            own[k - 1].2 = own[k - 1].2.min(own[k].2 + 0.7 * STEEPEST * step);
        }
        streams.push(Stream(own));
    }
    say(&format!("{brooks} brooks"));

    // Water of rivers and lakes: how far a point is from it, and its level.
    let mut bank = vec![f32::INFINITY; N * N];
    let mut level = vec![0.0_f32; N * N];
    for Stream(line) in &streams {
        for leg in line.windows(2) {
            let ((a, wide, up), (b, wider, down)) = (leg[0], leg[1]);
            let reach = VALE + wide.max(wider);
            let span = |a: f32, b: f32| {
                let lo = (a.min(b) - reach).max(0.0) as usize;
                lo..=((a.max(b) + reach) as usize).min(N - 1)
            };
            for z in span(a[1], b[1]) {
                for x in span(a[0], b[0]) {
                    let (d, t) = to_leg([x as f32, z as f32], a, b);
                    let d = d - (wide + (wider - wide) * t);
                    let i = z * N + x;
                    if d < bank[i] {
                        bank[i] = d;
                        level[i] = up + (down - up) * t;
                    }
                }
            }
        }
    }
    for (off, low) in &lakes {
        for i in 0..N * N {
            if off[i] < VALE && off[i] < bank[i] {
                bank[i] = off[i];
                level[i] = *low;
            }
        }
    }

    // Beds, banks and the bottom of the sea.
    let mut water = vec![f32::NAN; N * N];
    for i in 0..N * N {
        let p = cell_of(i);
        let own = &mut h.v[i];
        let s = shore.v[i];
        if land[i] {
            // The coast runs smoothly where it was drawn, between grid points.
            let beach = 0.5 + 0.75 * s;
            let steep = smooth(0.25, 0.6, rough(p, 40.0, 2, 181));
            let up = own
                .max(0.6 + 0.45 * (land_in.v[i] - 1.0).clamp(0.0, 7.0))
                .min(beach + steep * 9.0 * (s - 0.4).max(0.0) + 0.16 * land_in.v[i].powi(2));
            let t = smooth(1.2, 4.0, s);
            *own = (0.7 * s).max(0.02) * (1.0 - t) + up * t;
        } else {
            let t = smooth(1.5, 6.0, sea_off.v[i]);
            let d = -s * (1.0 - t) + sea_off.v[i] * t;
            let shelf = 0.7 * d.min(9.0) + 1.1 * (d - 9.0).max(0.0);
            *own = -shelf.min(60.0 + 8.0 * rough(p, 50.0, 3, 191)).max(0.02);
        }
        if bank[i] < VALE {
            let d = bank[i];
            // Near its mouth a river lies as low as the sea.
            let up = level[i].max(0.3) * smooth(-2.0, 4.0, s);
            // The ground crosses the water at an even slope, so that the bank
            // runs smoothly between grid points.
            if d < 0.0 {
                *own = own.min(up + BANK * d.max(-3.0));
            } else if land[i] {
                let least = BANK * d.min(1.5) + 0.33 * (d.min(REACH) - 1.5).max(0.0);
                *own = own
                    .max(up + least * (1.0 - smooth(REACH, VALE, d)))
                    .min(up + BANK * d + 0.55 * d * d);
            }
            if d < REACH {
                water[i] = up;
            }
        }
        if s < 7.0 && water[i].is_nan() {
            water[i] = 0.0;
        }
    }
    // Banks hold their water, also where a slope came down. Farther off the
    // ground may lie below it, on the other side of the bank.
    for _ in 0..4 {
        ease_slopes(&mut h.v);
        for i in 0..N * N {
            if land[i] && !water[i].is_nan() {
                if bank[i] < 0.0 {
                    water[i] = water[i].min(h.v[i] + 4.0);
                } else if bank[i] < 1.5 {
                    h.v[i] = h.v[i].max(water[i] + BANK * bank[i]);
                } else if shore.v[i] >= 3.0 && h.v[i] < water[i] + 0.4 {
                    water[i] = f32::NAN;
                }
            }
        }
    }
    say("water");

    // Whose it is: on land by the coast that holds it, at sea by the nearest.
    let whose = Grid::make(N, |p| {
        let i = p[1] as usize * N + p[0] as usize;
        if land[i] {
            f32::from(nation_at(p).1)
        } else {
            0.0
        }
    });
    let mut owner: Vec<u8> = whose.v.iter().map(|&v| v as u8).collect();
    // The border river is the border.
    let border: Vec<V2> = RIVERS[5]
        .0
        .iter()
        .rev()
        .chain(RIVERS[6].0)
        .copied()
        .collect();
    let border = curve(&border);
    for (i, own) in owner.iter_mut().enumerate() {
        let [x, z] = cell_of(i);
        if land[i] && x < 332.0 && (450.0..590.0).contains(&z) {
            let near = border.iter().min_by(|a, b| {
                let far = |q: &V2| (q[0] - x).hypot(q[1] - z);
                far(a).total_cmp(&far(b))
            });
            if let Some(q) = near
                && *own != 0
                && ((q[0] - x).hypot(q[1] - z) < 70.0 || *own == 0)
            {
                *own = if z < q[1] { 1 } else { 3 };
            }
        }
    }
    let mut far = vec![0.0; N * N];
    for (f, l) in far.iter_mut().zip(&land) {
        *f = if *l { 0.0 } else { 1e9 };
    }
    let n = N as i32;
    for _ in 0..2 {
        for back in [false, true] {
            for i in 0..N * N {
                let i = if back { N * N - 1 - i } else { i };
                let (x, z) = ((i % N) as i32, (i / N) as i32);
                for (dx, dz, step) in AROUND {
                    let (a, b) = (x + dx, z + dz);
                    if (0..n).contains(&a) && (0..n).contains(&b) {
                        let k = (b * n + a) as usize;
                        if far[k] + step < far[i] {
                            far[i] = far[k] + step;
                            owner[i] = owner[k];
                        }
                    }
                }
            }
        }
    }
    say("borders");

    // Heights and water levels in decimetres, then owners by cell in runs.
    let mut out = Vec::new();
    let tenths = |m: f32| ((m * 10.0).round() as i16).to_le_bytes();
    for &v in &h.v {
        out.extend(tenths(v));
    }
    for (&ground, &level) in h.v.iter().zip(&water) {
        let dry = level.is_nan();
        out.extend(tenths(if dry { ground - DRY } else { level }));
    }
    let cells = (0..N - 1).flat_map(|z| (0..N - 1).map(move |x| z * N + x));
    let mut runs: Vec<(u16, u8)> = Vec::new();
    for i in cells {
        match runs.last_mut() {
            Some((count, own)) if *own == owner[i] && *count < u16::MAX => *count += 1,
            _ => runs.push((1, owner[i])),
        }
    }
    for (count, own) in &runs {
        out.extend(count.to_le_bytes());
        out.push(*own);
    }
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/maps/four_seas.bin");
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("content/maps");
    std::fs::write(&path, &out).expect("the map is written");
    say(&format!(
        "{} bytes, {} runs of owners",
        out.len(),
        runs.len()
    ));

    let mut size = [0_u32; 5];
    let mut open = [0_u32; 5];
    for z in 0..N - 1 {
        for x in 0..N - 1 {
            let i = z * N + x;
            let ends = [i, i + 1, i + N, i + N + 1];
            let dry = ends
                .iter()
                .all(|&k| water[k].is_nan() || h.v[k] > water[k] + 0.3);
            let high = ends
                .iter()
                .map(|&k| h.v[k])
                .fold(f32::NEG_INFINITY, f32::max);
            let low = ends.iter().map(|&k| h.v[k]).fold(f32::INFINITY, f32::min);
            if dry {
                size[owner[i] as usize] += 1;
                open[owner[i] as usize] += u32::from(high - low <= 3.2);
            }
        }
    }
    let surface = |i: usize| {
        if water[i].is_nan() {
            h.v[i]
        } else {
            h.v[i].max(water[i])
        }
    };
    let steep = |i: usize| {
        let near = [(!i.is_multiple_of(N)).then(|| i - 1), i.checked_sub(N)];
        near.into_iter()
            .flatten()
            .map(|k| (surface(i) - surface(k)).abs())
            .fold(0.0, f32::max)
    };
    let mut worst: Vec<(f32, usize)> = (0..N * N)
        .map(|i| (steep(i), i))
        .filter(|w| w.0 > 9.5)
        .collect();
    worst.sort_by(|a, b| b.0.total_cmp(&a.0));
    for &(up, i) in worst.iter().take(6) {
        eprintln!(
            "{} too steep: {up:.1} m at {:?}, bank {:.1}, water {}",
            worst.len(),
            cell_of(i),
            bank[i],
            water[i]
        );
    }
    let top = h.v.iter().copied().fold(0.0, f32::max);
    eprintln!("highest {top:.0} m");
    for n in 1..5 {
        let km = |c: u32| c as f32 * 0.000_256;
        eprintln!(
            "nation {n}: {:.1} km2 of land, {:.1} level enough to build",
            km(size[n]),
            km(open[n])
        );
    }
    if let Some(path) = std::env::args().nth(1) {
        std::fs::write(path, picture(&h.v, &water, &owner, &used)).expect("the preview is written");
    }
}

/// A relief map in colour, one pixel for each point.
fn picture(h: &[f32], water: &[f32], owner: &[u8], used: &[bool]) -> Vec<u8> {
    let mut out = format!("P6 {N} {N} 255\n").into_bytes();
    for z in 0..N {
        for x in 0..N {
            let i = z * N + x;
            let at = |a: usize, b: usize| h[b.min(N - 1) * N + a.min(N - 1)];
            let dx = at(x + 1, z) - at(x.saturating_sub(1), z);
            let dz = at(x, z + 1) - at(x, z.saturating_sub(1));
            let light = (0.86 + (dx + dz) * 0.022).clamp(0.42, 1.3);
            let steps = [
                (0.0, [214.0, 200.0, 150.0]),
                (3.0, [132.0, 166.0, 92.0]),
                (60.0, [104.0, 146.0, 74.0]),
                (220.0, [142.0, 134.0, 84.0]),
                (450.0, [140.0, 116.0, 92.0]),
                (640.0, [190.0, 184.0, 178.0]),
                (900.0, [248.0, 248.0, 250.0]),
            ];
            let k = steps
                .partition_point(|s| s.0 <= h[i])
                .clamp(1, steps.len() - 1);
            let (a, b) = (steps[k - 1], steps[k]);
            let t = ((h[i] - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
            let mut c = [0, 1, 2].map(|q| (a.1[q] * (1.0 - t) + b.1[q] * t) * light);
            if h[i] < water[i] {
                let deep = ((water[i] - h[i]) / 40.0).clamp(0.0, 1.0).sqrt();
                c = [0, 1, 2].map(|q| {
                    [104.0, 178.0, 190.0][q] * (1.0 - deep) + [22.0, 62.0, 104.0][q] * deep
                });
            } else {
                if used[i] {
                    c = [196.0, 96.0, 84.0];
                }
                let other = |k: usize| owner[k] != owner[i];
                if x + 1 < N && z + 1 < N && (other(i + 1) || other(i + N)) {
                    c = [230.0, 40.0, 40.0];
                }
            }
            out.extend(c.map(|v| v.clamp(0.0, 255.0) as u8));
        }
    }
    out
}
