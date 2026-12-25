//! Noise, distances and running water on a square grid. Every length is in cells
//! of 16 m unless it says metres.
use game_core::grid::CELLS_PER_SIDE;
use std::{cmp::Reverse, collections::BinaryHeap};

/// Points along a side of the grid, one more than cells.
pub const N: usize = CELLS_PER_SIDE as usize + 1;
/// Metres that the ground may rise from one point to the next.
pub const STEEPEST: f32 = 8.6;

pub type V2 = [f32; 2];

/// The chance of one map. The same seed breaks every coast in the same way.
#[derive(Clone, Copy)]
pub struct Chance(pub u32);

impl Chance {
    pub fn hash(self, x: i32, z: i32, salt: u32) -> u32 {
        let mut h = (x as u32).wrapping_mul(0x85eb_ca6b)
            ^ (z as u32).wrapping_mul(0x9e37_79b9)
            ^ salt.wrapping_mul(0xc2b2_ae35)
            ^ self.0;
        h = (h ^ h >> 15).wrapping_mul(0x2c1b_3c6d);
        h = (h ^ h >> 12).wrapping_mul(0x297a_2d39);
        h ^ h >> 15
    }

    /// Gradient noise of about -1 to 1.
    fn noise(self, [x, z]: V2, salt: u32) -> f32 {
        let (i, j) = (x.floor(), z.floor());
        let (u, v) = (x - i, z - j);
        let ease = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
        let corner = |a: i32, b: i32| {
            let turn = self.hash(i as i32 + a, j as i32 + b, salt) as f32
                * (std::f32::consts::TAU / u32::MAX as f32);
            turn.cos() * (u - a as f32) + turn.sin() * (v - b as f32)
        };
        let (s, t) = (ease(u), ease(v));
        let near = corner(0, 0) * (1.0 - s) + corner(1, 0) * s;
        let far = corner(0, 1) * (1.0 - s) + corner(1, 1) * s;
        1.5 * (near * (1.0 - t) + far * t)
    }

    /// Noise in octaves, the widest `wide` cells across.
    pub fn rough(self, [x, z]: V2, wide: f32, octaves: u32, salt: u32) -> f32 {
        let (mut sum, mut share, mut step) = (0.0, 1.0, 1.0 / wide);
        for k in 0..octaves {
            sum += share * self.noise([x * step, z * step], salt + k);
            share *= 0.5;
            step *= 2.03;
        }
        sum
    }
}

pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Distance to a leg, and how far along it.
pub fn to_leg(p: V2, a: V2, b: V2) -> (f32, f32) {
    let way = [b[0] - a[0], b[1] - a[1]];
    let own = [p[0] - a[0], p[1] - a[1]];
    let long = way[0] * way[0] + way[1] * way[1];
    let t = ((own[0] * way[0] + own[1] * way[1]) / long.max(1e-9)).clamp(0.0, 1.0);
    ((own[0] - way[0] * t).hypot(own[1] - way[1] * t), t)
}

/// Cells to the coast of an outline, positive on land.
pub fn inside(p: V2, outline: &[V2]) -> f32 {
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
pub struct Grid {
    pub side: usize,
    pub v: Vec<f32>,
}

impl Grid {
    /// Rows are made side by side.
    pub fn make(side: usize, f: impl Fn(V2) -> f32 + Sync) -> Self {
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

    pub fn at(&self, p: V2) -> f32 {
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

    pub fn resize(&self, side: usize) -> Self {
        Self::make(side, |p| self.at(p))
    }

    /// Cells to the nearest point that counts, by two sweeps.
    pub fn distance(side: usize, from: impl Fn(usize) -> bool) -> Self {
        let mut v: Vec<f32> = (0..side * side)
            .map(|i| if from(i) { 0.0 } else { 1e9 })
            .collect();
        sweep(&mut v, side, |own, other, step| own.min(other + step));
        Self { side, v }
    }
}

/// Pass values on to neighbours, there and back, until they settle.
pub fn sweep(v: &mut [f32], side: usize, meet: impl Fn(f32, f32, f32) -> f32) {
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

/// No slope of soil is steeper than this. Only what stands too high comes down.
/// Walls of rock are cut into it later.
pub fn ease_slopes(h: &mut [f32]) {
    sweep(h, N, |own, other, step| {
        own.min(other.max(0.0) + STEEPEST * step * 0.92)
    });
}

/// The eight points around one, and how far each is.
pub const AROUND: [(i32, i32, f32); 8] = [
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
pub fn drain(h: &[f32], side: usize, fixed: &[bool]) -> (Vec<u32>, Vec<u32>) {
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

/// Let the ground rise and running water cut into it. The water looks for its
/// way again after `keep` steps, which is what takes the time.
pub fn erode(h: &mut Grid, rise: &Grid, fixed: &[bool], steps: u32, keep: u32) {
    let side = h.side;
    let step = (N - 1) as f32 / (side - 1) as f32;
    let (mut to, mut order) = (Vec::new(), Vec::new());
    for turn in 0..steps {
        if turn % keep == 0 {
            (to, order) = drain(&h.v, side, fixed);
        }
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
pub fn curve(points: &[V2]) -> Vec<V2> {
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
