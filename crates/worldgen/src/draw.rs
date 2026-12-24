//! Drawings by chance: outlines, mountains and lakes for one kind of map, with a
//! place by the sea for every country. Every length is in cells of 16 m.
use crate::{
    carve::{Drawing, Land, Oval, Range, Volcano},
    tools::{N, V2, inside, to_leg},
};
use simulation::Strength;
use std::f32::consts::{PI, TAU};

/// How land and sea lie on a map.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Form {
    /// One land that all share.
    Continent,
    /// A group of islands for each.
    Islands,
    /// Land all around a sea with a way out.
    InlandSea,
    /// A coast from which every country reaches into the sea.
    Peninsulas,
}

impl Form {
    pub const ALL: [Self; 4] = [
        Self::Continent,
        Self::Islands,
        Self::InlandSea,
        Self::Peninsulas,
    ];
}

/// A drawing, and where the countries lie on it.
pub struct Plan {
    pub drawing: Drawing,
    /// The coast at which each country looks for a harbour.
    pub shores: Vec<V2>,
    /// Places from which countries spread, by their number from 1 on.
    pub cores: Vec<(u8, V2)>,
}

/// Numbers by chance, the same for the same seed.
pub struct Dice(pub u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    pub fn between(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * (self.next() >> 40) as f32 / (1_u32 << 24) as f32
    }

    /// One time in so many of a hundred.
    fn chance(&mut self, percent: f32) -> bool {
        self.between(0.0, 100.0) < percent
    }
}

/// How strongly the mountains of a country are pushed up, and how wide they are.
fn mountains(strength: Strength) -> [f32; 2] {
    match strength {
        Strength::Mixed => [0.62, 30.0],
        Strength::Mines => [0.98, 38.0],
        Strength::Farms => [0.26, 22.0],
        Strength::Fishing => [0.40, 22.0],
        Strength::Woods => [0.55, 34.0],
    }
}

/// How much land a country gets beside others.
pub fn size(strength: Strength) -> f32 {
    match strength {
        Strength::Mixed => 1.0,
        Strength::Mines => 0.95,
        Strength::Farms => 1.1,
        Strength::Fishing => 0.68,
        Strength::Woods => 1.05,
    }
}

fn toward(from: V2, angle: f32, far: f32) -> V2 {
    [from[0] + far * angle.cos(), from[1] + far * angle.sin()]
}

fn between(a: V2, b: V2, t: f32) -> V2 {
    [0, 1].map(|k| a[k] + (b[k] - a[k]) * t)
}

fn far(a: V2, b: V2) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// A round land with capes and gulfs.
struct Blob {
    middle: V2,
    radii: V2,
    turn: f32,
    /// Waves around the edge: how many, how high and where they begin.
    waves: Vec<[f32; 3]>,
    /// Gulfs: direction, half width and depth.
    gulfs: Vec<[f32; 3]>,
}

impl Blob {
    fn new(dice: &mut Dice, middle: V2, radii: V2, rough: f32) -> Self {
        let turn = dice.between(0.0, PI);
        let waves = (2..6)
            .map(|k| [k as f32, rough / k as f32, dice.between(0.0, TAU)])
            .collect();
        Self {
            middle,
            radii,
            turn,
            waves,
            gulfs: Vec::new(),
        }
    }

    /// How far the edge is in a direction.
    fn edge(&self, angle: f32) -> f32 {
        let own = angle - self.turn;
        let [a, b] = self.radii;
        let oval = a * b / (b * own.cos()).hypot(a * own.sin());
        let waves = self
            .waves
            .iter()
            .map(|&[k, high, from]| high * (k * own + from).cos());
        let gulfs = self.gulfs.iter().map(|&[at, wide, deep]| {
            let off = (angle - at + PI).rem_euclid(TAU) - PI;
            1.0 - deep * (-(off / wide).powi(2)).exp()
        });
        oval * (1.0 + waves.sum::<f32>()) * gulfs.product::<f32>()
    }

    fn coast(&self, angle: f32) -> V2 {
        toward(self.middle, angle, self.edge(angle))
    }

    fn outline(&self, corners: usize) -> Vec<V2> {
        (0..corners)
            .map(|i| self.coast(i as f32 / corners as f32 * TAU))
            .collect()
    }
}

/// A mountain range that winds from one place to another.
fn range(dice: &mut Dice, a: V2, b: V2, [strong, wide]: [f32; 2]) -> Range {
    let long = far(a, b);
    let side = [(a[1] - b[1]) / long.max(1.0), (b[0] - a[0]) / long.max(1.0)];
    let count = (long / 55.0).ceil().max(2.0) as usize;
    let line = (0..=count).map(|i| {
        let t = i as f32 / count as f32;
        let out = dice.between(-0.13, 0.13) * long.min(260.0);
        let at = between(a, b, t);
        [0, 1].map(|k| at[k] + side[k] * out)
    });
    Range {
        line: line.collect(),
        wide: wide * dice.between(0.88, 1.12),
        strong: strong * dice.between(0.88, 1.1),
    }
}

const MIDDLE: f32 = (N - 1) as f32 / 2.0;

pub fn draw(form: Form, countries: &[Strength], seed: u64) -> Plan {
    let dice = &mut Dice(seed ^ (form as u64 + 1) << 56);
    let mut plan = Plan {
        drawing: Drawing {
            seed: dice.next() as u32,
            ..Drawing::default()
        },
        shores: Vec::new(),
        cores: Vec::new(),
    };
    match form {
        Form::Continent => continent(&mut plan, dice, countries),
        Form::Islands => islands(&mut plan, dice, countries),
        Form::InlandSea => inland_sea(&mut plan, dice, countries),
        Form::Peninsulas => peninsulas(&mut plan, dice, countries),
    }
    scatter(&mut plan, dice);
    plan
}

fn continent(plan: &mut Plan, dice: &mut Dice, countries: &[Strength]) {
    let n = countries.len() as f32;
    // A country alone does not need the whole map.
    let grown = 0.70 + 0.075 * n;
    let radii = [dice.between(415.0, 455.0), dice.between(335.0, 375.0)].map(|r| r * grown);
    let mut blob = Blob::new(dice, [MIDDLE, MIDDLE], radii, 0.17);
    let first = dice.between(0.0, TAU);
    let share = TAU / n;
    // Gulfs reach in where two countries meet, or anywhere on a land for one.
    for i in 0..countries.len().max(3) {
        let step = TAU / countries.len().max(3) as f32;
        if dice.chance(70.0) {
            let at = first + (i as f32 + 0.5 + dice.between(-0.12, 0.12)) * step;
            let wide = dice.between(0.11, 0.2);
            blob.gulfs.push([at, wide, dice.between(0.25, 0.5)]);
        }
    }
    let middle = blob.middle;
    for (i, &own) in countries.iter().enumerate() {
        let angle = first + (i as f32 + dice.between(-0.1, 0.1)) * share;
        let shore = blob.coast(angle);
        plan.shores.push(shore);
        plan.cores.push((i as u8 + 1, between(middle, shore, 0.72)));
        // Mountains across the country, behind its coast.
        let [strong, wide] = mountains(own);
        let half = (share * 0.3).min(0.75);
        let [a, b] = [-half, half].map(|off| {
            let at = angle + off + dice.between(-0.08, 0.08);
            toward(middle, at, blob.edge(at) * dice.between(0.38, 0.56))
        });
        plan.drawing.ranges.push(range(dice, a, b, [strong, wide]));
        if own == Strength::Mines {
            let end = toward(middle, angle + half, blob.edge(angle + half) * 0.68);
            let arm = range(dice, a, end, [0.7 * strong, 0.8 * wide]);
            plan.drawing.ranges.push(arm);
        }
        // Some borders run along a ridge from the heart of the land.
        if countries.len() > 1 && dice.chance(55.0) {
            let at = angle + 0.5 * share;
            let end = toward(middle, at, blob.edge(at) * 0.72);
            plan.drawing
                .ranges
                .push(range(dice, middle, end, [0.6, 24.0]));
        }
    }
    plan.drawing.lands.push(Land {
        nation: 0,
        outline: blob.outline(56),
        ragged: 24.0,
    });
}

fn islands(plan: &mut Plan, dice: &mut Dice, countries: &[Strength]) {
    let n = countries.len();
    let first = dice.between(0.0, TAU);
    // The corners of the map leave room for four, its middle for one.
    let out = [0.0, 222.0, 256.0, 284.0][n - 1];
    let reach = [255.0, 176.0, 152.0, 137.0][n - 1];
    let turn = if n == 4 { PI / 4.0 } else { first };
    let middles: Vec<V2> = (0..n)
        .map(|i| {
            let angle = turn + i as f32 / n as f32 * TAU + dice.between(-0.1, 0.1);
            toward([MIDDLE, MIDDLE], angle, out * dice.between(0.94, 1.06))
        })
        .collect();
    // Deep enough in the middle for ships.
    plan.drawing.straits = Some([9.0, 15.0]);
    let mut taken: Vec<(V2, f32)> = Vec::new();
    let mut later: Vec<(u8, Blob, Strength)> = Vec::new();
    for (i, &own) in countries.iter().enumerate() {
        let r = reach * size(own).sqrt();
        let radii = [r * dice.between(1.05, 1.3), r * dice.between(0.64, 0.84)];
        let mut blob = Blob::new(dice, middles[i], radii, 0.27);
        // A bay bites into it.
        let bay = [
            dice.between(0.0, TAU),
            dice.between(0.16, 0.3),
            dice.between(0.2, 0.5),
        ];
        blob.gulfs.push(bay);
        taken.push((middles[i], radii[0]));
        later.push((i as u8 + 1, blob, own));
    }
    // Two or three smaller ones beside each, where there is room.
    for (i, &own) in countries.iter().enumerate() {
        let wanted = 3 + usize::from(dice.chance(50.0)) + 2 * usize::from(n == 1);
        let mut found = 0;
        for _ in 0..60 {
            if found == wanted {
                break;
            }
            let r = reach * dice.between(0.26, 0.5);
            let away = 0.86 * taken[i].1 + r + dice.between(16.0, 46.0);
            let at = toward(middles[i], dice.between(0.0, TAU), away);
            let edge = at[0].min(at[1]).min((N - 1) as f32 - at[0].max(at[1]));
            if edge < r + 40.0 || taken.iter().any(|&(p, q)| far(p, at) < q * 0.86 + r + 14.0) {
                continue;
            }
            found += 1;
            taken.push((at, r));
            let radii = [r, r * dice.between(0.62, 0.9)];
            let blob = Blob::new(dice, at, radii, 0.22);
            if dice.chance(28.0) {
                plan.drawing.volcanoes.push(Volcano {
                    at,
                    wide: r * 0.72,
                    tall: dice.between(190.0, 330.0),
                });
            }
            later.push((i as u8 + 1, blob, own));
        }
    }
    for (k, (nation, blob, own)) in later.into_iter().enumerate() {
        let ([strong, wide], long) = (mountains(own), blob.radii[0]);
        let shrink = if k < n { 1.0 } else { 0.62 };
        let [a, b] = [0.0, PI].map(|side| toward(blob.middle, blob.turn + side, 0.56 * long));
        let own = [strong * (0.5 + 0.5 * shrink), wide * shrink];
        plan.drawing.ranges.push(range(dice, a, b, own));
        if k < n {
            // The harbour lies on a long side of the main island.
            let side = if dice.chance(50.0) {
                0.5 * PI
            } else {
                -0.5 * PI
            };
            let angle = blob.turn + side + dice.between(-0.4, 0.4);
            plan.shores.push(blob.coast(angle));
        }
        plan.cores.push((nation, blob.middle));
        plan.drawing.lands.push(Land {
            nation,
            outline: blob.outline(26),
            ragged: if k < n { 18.0 } else { 11.0 },
        });
    }
}

fn inland_sea(plan: &mut Plan, dice: &mut Dice, countries: &[Strength]) {
    let n = countries.len();
    let first = dice.between(0.0, TAU);
    // The way out to the ocean. A second one parts the ring into two lands.
    let straits = if n >= 2 && dice.chance(55.0) { 2 } else { 1 };
    let gap = 0.13;
    let total: f32 = countries.iter().map(|&c| size(c)).sum();
    let thick = 0.72 + 0.07 * n as f32;
    let [near, wide] = [
        dice.between(215.0, 240.0),
        dice.between(222.0, 246.0) * thick,
    ];
    let mut waves =
        |high: f32| [2.0, 3.0, 5.0].map(|k: f32| [k, high / k.sqrt(), dice.between(0.0, TAU)]);
    let (inner, outer) = (waves(40.0), waves(26.0));
    let at = |angle: f32, base: f32, waves: &[[f32; 3]; 3]| {
        let sum: f32 = waves
            .iter()
            .map(|w| w[1] * (w[0] * angle + w[2]).cos())
            .sum();
        // The map is a square, and a ring may fill its corners.
        let square = 1.0 / angle.cos().abs().max(angle.sin().abs());
        toward(
            [MIDDLE, MIDDLE],
            angle,
            (base + sum) * (1.0 + 0.2 * (square - 1.0)),
        )
    };
    // Straits run aslant, each in its own way.
    let slants: Vec<f32> = (0..=n).map(|_| dice.between(-0.16, 0.16)).collect();
    let mut from = first;
    for (i, &own) in countries.iter().enumerate() {
        let to = from + TAU * size(own) / total;
        let open = |border: usize| border.is_multiple_of(n) || straits == 2 && border == n / 2;
        // Neighbours overlap a little where no strait parts them.
        let a = from + if open(i) { gap } else { -0.05 };
        let b = to - if open(i + 1) { gap } else { -0.05 };
        let steps = (((b - a) / 0.16).ceil() as usize).max(4);
        let angles: Vec<f32> = (0..=steps)
            .map(|k| a + (b - a) * k as f32 / steps as f32)
            .collect();
        let slant = |border: usize| {
            if open(border) {
                slants[border % n]
            } else {
                0.0
            }
        };
        let ends = [slant(i), slant(i + 1)];
        // The slant fades from a strait to the middle of the country.
        let aslant = |t: f32| {
            let k = (t - a) / (b - a);
            t + ends[0] * (1.0 - 2.0 * k).max(0.0) + ends[1] * (2.0 * k - 1.0).max(0.0)
        };
        let far_side = angles.iter().map(|&t| at(aslant(t), near + wide, &outer));
        let near_side = angles
            .iter()
            .rev()
            .map(|&t| at(2.0 * t - aslant(t), near, &inner));
        plan.drawing.lands.push(Land {
            nation: i as u8 + 1,
            outline: far_side.chain(near_side).collect(),
            ragged: 27.0,
        });
        // Mountains stand toward the ocean, and plains open to the inland sea.
        let back = near + 0.62 * wide;
        let (p, q) = (a + 0.16 * (b - a), b - 0.16 * (b - a));
        let count = ((q - p) / 0.5).ceil().max(1.0) as usize;
        for k in 0..count {
            let [s, e] = [k, k + 1].map(|k| p + (q - p) * k as f32 / count as f32);
            // Passes lead through between the ranges.
            let e = if k + 1 < count { e - 0.07 } else { e };
            let ends = [s, e].map(|t| at(t, back + dice.between(-34.0, 26.0), &outer));
            let own = range(dice, ends[0], ends[1], mountains(own));
            plan.drawing.ranges.push(own);
        }
        let middle = 0.5 * (a + b) + dice.between(-0.12, 0.12) * (b - a);
        plan.shores.push(at(middle, near, &inner));
        for t in [0.3, 0.5, 0.7] {
            let core = at(a + (b - a) * t, near + 0.4 * wide, &inner);
            plan.cores.push((i as u8 + 1, core));
        }
        from = to;
    }
    // An island in the middle of it.
    if dice.chance(70.0) {
        let at = toward([MIDDLE, MIDDLE], dice.between(0.0, TAU), 40.0);
        let r = dice.between(16.0, 30.0);
        let radii = [r, r * dice.between(0.6, 0.9)];
        plan.drawing.islets.push((0, Oval { at, radii }));
    }
}

fn peninsulas(plan: &mut Plan, dice: &mut Dice, countries: &[Strength]) {
    let n = countries.len();
    // Drawn with the mainland in the north, then turned, mirrored and slanted.
    let turn = (dice.next() % 4) as f32 * 0.5 * PI + dice.between(-0.24, 0.24);
    let mirror = if dice.chance(50.0) { -1.0 } else { 1.0 };
    let (sin, cos) = turn.sin_cos();
    let place = |[x, z]: V2| {
        let (dx, dz) = (mirror * (x - MIDDLE), z - MIDDLE);
        [
            0.97 * (dx * cos - dz * sin) + MIDDLE,
            0.97 * (dx * sin + dz * cos) + MIDDLE,
        ]
    };
    let total: f32 = countries.iter().map(|&c| size(c)).sum();
    // One country has a smaller mainland behind its peninsula.
    let side = [205.0, 110.0, 70.0, 48.0][n - 1];
    let span = (N - 1) as f32 - 2.0 * side;
    let root = dice.between(275.0, 325.0);
    // All peninsulas lean one way, some more than others.
    let lean = dice.between(-0.32, 0.32);
    let mut far_ends = dice.chance(50.0);
    let mut x = side;
    // The gulfs between them, whose heads differ.
    let mut heads = Vec::new();
    for (i, &own) in countries.iter().enumerate() {
        let wide = span * size(own) / total;
        let middle = x + 0.5 * wide;
        let half = (0.36 * wide).clamp(56.0, 135.0);
        let long = if far_ends {
            dice.between(800.0, 900.0)
        } else {
            dice.between(620.0, 730.0)
        };
        far_ends = !far_ends;
        let slant = (lean + dice.between(-0.12, 0.12)) * (long - root);
        let sway = dice.between(0.5, 1.0) * 0.3 * wide * if dice.chance(50.0) { 1.0 } else { -1.0 };
        let phase = dice.between(0.0, 0.8);
        // Down one side, around the cape and up the other.
        let spine = |t: f32| {
            let wave = ((1.15 * t + 0.25 * phase) * PI).sin() - (0.25 * phase * PI).sin();
            let z = root - 70.0 + (long - root + 70.0) * t;
            [middle + slant * t * t + sway * wave, z]
        };
        // It narrows, and may grow wide again before its cape.
        let head = dice.between(0.0, 0.45);
        let width = |t: f32| half * (1.05 - 0.75 * t + head * (-((t - 0.8) / 0.16).powi(2)).exp());
        let (mut left, mut right) = (Vec::new(), Vec::new());
        for k in 0..9 {
            let t = k as f32 / 9.0;
            let [a, z] = spine(t);
            let [p, q] = [(); 2].map(|()| width(t) * dice.between(0.74, 1.26));
            left.push([a - p, z + dice.between(-14.0, 14.0)]);
            right.push([a + q, z + dice.between(-14.0, 14.0)]);
        }
        let around = left.iter().copied().chain([spine(1.0)]);
        plan.drawing.lands.push(Land {
            nation: 0,
            outline: (around.chain(right.iter().rev().copied()))
                .map(place)
                .collect(),
            ragged: 24.0,
        });
        let [strong, broad] = mountains(own);
        let broad = broad.min(0.42 * half);
        let mut from = 0.1;
        for part in [dice.between(0.38, 0.5), dice.between(0.78, 0.9)] {
            let ridge = range(dice, spine(from), spine(part), [strong, broad]);
            plan.drawing.ranges.push(ridge);
            // A pass from one side to the other.
            from = part + 0.09;
        }
        if own != Strength::Farms {
            let [a, b] = [0.12, 0.88].map(|t| [x + t * wide, dice.between(110.0, 190.0)]);
            let back = range(dice, a, b, [0.9 * strong, broad]);
            plan.drawing.ranges.push(back);
        }
        // The harbour looks at a neighbour across the gulf.
        let shore = if i > 0 && (i + 1 == n || dice.chance(50.0)) {
            left[4]
        } else {
            right[4]
        };
        plan.shores.push(shore);
        for p in [[middle, root - 130.0], spine(0.3), spine(0.7)] {
            plan.cores.push((i as u8 + 1, p));
        }
        x += wide;
        heads.push([x, root + dice.between(-85.0, 30.0)]);
        heads.push([x + 0.2 * wide, root + dice.between(-30.0, 20.0)]);
    }
    heads.truncate(2 * n - 2);
    let mut mainland: Vec<V2> = vec![[side - 10.0, 0.5 * root], [side + 34.0, 74.0]];
    let north = (1..8).map(|k| [side + span * k as f32 / 8.0, dice.between(28.0, 104.0)]);
    mainland.extend(north);
    mainland.push([side + span - 30.0, 72.0]);
    mainland.push([side + span + 8.0, 0.55 * root]);
    mainland.push([side + span - 24.0, root - 16.0]);
    mainland.extend(heads.into_iter().rev());
    mainland.push([side + 26.0, root - 20.0]);
    plan.drawing.lands.push(Land {
        nation: 0,
        outline: mainland.into_iter().map(place).collect(),
        ragged: 26.0,
    });
    for r in &mut plan.drawing.ranges {
        r.line.iter_mut().for_each(|p| *p = place(*p));
    }
    plan.shores.iter_mut().for_each(|p| *p = place(*p));
    plan.cores.iter_mut().for_each(|(_, p)| *p = place(*p));
}

/// Islets off the coasts, and lakes on level land.
fn scatter(plan: &mut Plan, dice: &mut Dice) {
    let drawing = &mut plan.drawing;
    let deep = |p: V2, lands: &[Land]| {
        let own = lands.iter().map(|l| inside(p, &l.outline));
        own.fold(f32::NEG_INFINITY, f32::max)
    };
    let wanted = 9 + (dice.next() % 7) as usize;
    let mut placed: Vec<V2> = Vec::new();
    for _ in 0..600 {
        if placed.len() == wanted {
            break;
        }
        let at = [dice.between(55.0, 945.0), dice.between(55.0, 945.0)];
        let off = -deep(at, &drawing.lands);
        if !(16.0..64.0).contains(&off) || placed.iter().any(|&p| far(p, at) < 48.0) {
            continue;
        }
        let r = dice.between(5.0, 15.0).min(off - 8.0);
        let radii = [r, r * dice.between(0.6, 1.0)];
        drawing.islets.push((0, Oval { at, radii }));
        placed.push(at);
    }
    let wanted = 2 + (dice.next() % 4) as usize;
    let mut lakes: Vec<V2> = Vec::new();
    for _ in 0..600 {
        if lakes.len() == wanted {
            break;
        }
        let at = [dice.between(100.0, 900.0), dice.between(100.0, 900.0)];
        let high = drawing.ranges.iter().any(|r| {
            let legs = r.line.windows(2).map(|l| to_leg(at, l[0], l[1]).0);
            legs.fold(f32::INFINITY, f32::min) < 1.25 * r.wide
        });
        // Harbours keep their land.
        let taken = plan.shores.iter().any(|&p| far(p, at) < 80.0);
        if high
            || taken
            || deep(at, &drawing.lands) < 42.0
            || lakes.iter().any(|&p| far(p, at) < 110.0)
        {
            continue;
        }
        let radii = [dice.between(6.0, 17.0), dice.between(6.0, 13.0)];
        drawing.lakes.push(Oval { at, radii });
        lakes.push(at);
    }
}
