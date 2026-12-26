//! Machines and furniture of roofs. The camera looks down on the town, so each is
//! drawn as it is seen from above: pale casings in rows, dark wells with blades under
//! their rings, ducts and pipes that lead somewhere.
use super::{DARK, GREY, PALE, Work};
use crate::{
    buildings::{
        mason::{Cover, level},
        outline::{self, Point},
    },
    camera::Vec3,
    models::Country,
};
use std::f32::consts::TAU;

/// Something on a roof that needs a free place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Thing {
    /// The top of a stair, with its door.
    Hut,
    /// One machine with one fan.
    Cooler,
    /// Upright machines side by side on one frame.
    Bank,
    /// A long casing that cools a whole floor of a store.
    Plant,
    /// Water falls through it and gives off the heat of an office.
    Tower,
    /// An air duct that leaves the roof and enters it again.
    Duct,
    Pipes,
    Vent,
    Tank,
    Dish,
    /// Slim masts with the panels of a telephone company.
    Aerials,
    /// Two rows of panels.
    Solar,
    Skylight,
    /// A cage of white steel around machines.
    Cage,
    /// A frame over a few seats, with plants.
    Pergola,
    Bed,
    /// Lines for washing.
    Lines,
}

impl Thing {
    /// Half its width and depth, with room to walk around it.
    pub(super) const fn reach(self) -> Point {
        match self {
            Self::Hut => [2.0, 1.9],
            Self::Cooler => [0.9, 0.8],
            Self::Bank => [2.8, 0.9],
            Self::Plant => [3.5, 1.4],
            Self::Tower => [1.7, 1.7],
            Self::Duct => [2.9, 0.6],
            Self::Pipes => [3.1, 0.5],
            Self::Vent => [0.5, 0.5],
            Self::Tank => [1.4, 1.4],
            Self::Dish => [1.1, 1.1],
            Self::Aerials => [0.9, 0.9],
            Self::Solar => [3.5, 2.3],
            Self::Skylight => [1.8, 1.3],
            Self::Cage => [2.6, 1.8],
            Self::Pergola => [2.4, 1.8],
            Self::Bed => [1.9, 0.8],
            Self::Lines => [2.2, 1.3],
        }
    }

    /// Whether it stands wherever it is needed, and not in a row with others.
    const fn strays(self) -> bool {
        matches!(
            self,
            Self::Vent
                | Self::Dish
                | Self::Aerials
                | Self::Tank
                | Self::Pergola
                | Self::Bed
                | Self::Lines
        )
    }
}

const STEEL: Cover = Cover::METAL.colour(0x989EA2);
const ZINC: Cover = Cover::METAL.colour(0xAEB4B6);
const PAD: Cover = Cover::SLAB.colour(0x6E7172).open(165);
const LOUVRE: Cover = Cover::GRILLE.colour(0x7C8284);
/// The dark below a fan, and its blades in that dark.
const WELL: Cover = Cover::SMOOTH.colour(0x1B1F21).open(150);
const BLADE: Cover = Cover::SMOOTH.colour(0x4A5053);
const WHITE_STEEL: Cover = Cover::METAL.colour(0xD2D4D1);

impl Work<'_> {
    /// What machines on this roof are painted in: they came from one maker.
    pub(super) fn casing(&self) -> Cover {
        let tones = [0xCDCCC4, 0xBFC4C5, 0xD6D6D1, 0xA9AFB1];
        Cover::METAL.colour(tones[self.pick(42, 4) as usize])
    }

    /// Put things where there is room. `taken` holds what stands there already, as
    /// middles and half sizes. Machines stand in rows with the first of those, side by
    /// side, and small things wherever they are needed.
    pub(super) fn furnish(
        &mut self,
        o: &[Point],
        y: f32,
        things: &[Thing],
        taken: &mut Vec<[Point; 2]>,
    ) {
        const LANE: f32 = 1.5;
        let inner = outline::grown(o, -0.8);
        let (mut low, mut high) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
        for p in &inner {
            for a in 0..2 {
                low[a] = low[a].min(p[a]);
                high[a] = high[a].max(p[a]);
            }
        }
        let first = taken.first().map_or(super::centre(&inner), |t| t[0]);
        for (n, &thing) in things.iter().enumerate() {
            // The largest buildings have spent nearly all of their corners on balconies.
            if self.m.corners() + 700 > super::CORNERS {
                break;
            }
            let half = thing.reach();
            let fits = |at: Point| {
                let free = taken
                    .iter()
                    .all(|[p, q]| (0..2).any(|a| (p[a] - at[a]).abs() > q[a] + half[a] + 0.25));
                let corners = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
                free && corners.iter().all(|c| {
                    outline::holds(&inner, [at[0] + c[0] * half[0], at[1] + c[1] * half[1]])
                })
            };
            let pick = |salt: u32, of: u32| self.pick(1000 + 40 * n as u32 + salt, of);
            let spot = if thing.strays() {
                (0..14).find_map(|k| {
                    let at = [0, 1].map(|a| {
                        let room = (high[a] - low[a] - 2.0 * half[a]).max(0.0);
                        let share = pick(2 * k + a as u32, 97) as f32 / 96.0;
                        ((low[a] + half[a] + share * room) / LANE).round() * LANE
                    });
                    fits(at).then_some(at)
                })
            } else {
                // The lane of the first thing, then the one before it and the one behind.
                let way = if pick(0, 2) == 0 { 1.0 } else { -1.0 };
                let lanes = ((high[1] - low[1]) / LANE) as u32 * 2 + 1;
                let steps = ((high[0] - low[0]) / LANE).min(9.0) as u32 * 2 + 1;
                let aside = |k: u32| (k.div_ceil(2) as f32) * if k % 2 == 1 { 1.0 } else { -1.0 };
                (0..lanes).find_map(|lane| {
                    let z = first[1] + aside(lane) * LANE;
                    let inside = z - half[1] > low[1] && z + half[1] < high[1];
                    inside.then_some(())?;
                    (0..steps).find_map(|k| {
                        let at = [first[0] + aside(k) * way * LANE, z];
                        fits(at).then_some(at)
                    })
                })
            };
            if let Some(at) = spot {
                taken.push([at, half]);
                self.thing(thing, at, y);
            }
        }
    }

    pub(super) fn thing(&mut self, thing: Thing, [x, z]: Point, y: f32) {
        match thing {
            Thing::Hut => self.house([x, z], y, [1.6, 1.5, 2.6]),
            Thing::Cooler => {
                let case = self.casing();
                self.m
                    .block([x, y + 0.09, z], [0.62, 0.09, 0.5], 0.0, false, PAD);
                self.cased([x, y + 0.18, z], [1.1, 0.95, 0.9], case);
                self.louvre([x, z + 0.47], [0.0, 1.0], [y + 0.32, y + 1.0], 0.9);
                self.fan([x, z], y + 1.13, 0.36, case);
            }
            Thing::Bank => self.bank([x, z], y),
            Thing::Plant => self.plant([x, z], y),
            Thing::Tower => self.tower([x, z], y),
            Thing::Duct => {
                let half = 2.3;
                self.m
                    .block([x, y + 0.9, z], [half, 0.30, 0.36], 0.0, true, ZINC);
                for side in [-1.0, 1.0] {
                    let foot = [x + side * half, y + 0.61, z];
                    self.m.block(foot, [0.38, 0.61, 0.38], 0.0, false, ZINC);
                }
                // Where its lengths are bolted together.
                for k in [-1.0, 0.0, 1.0] {
                    let at = [x + 1.05 * k, y + 0.9, z];
                    self.m.block(at, [0.03, 0.34, 0.40], 0.0, false, STEEL);
                }
            }
            Thing::Pipes => {
                for k in [-1.0, 0.0, 1.0] {
                    self.m.block(
                        [x + 2.4 * k, y + 0.1, z],
                        [0.1, 0.1, 0.45],
                        0.0,
                        false,
                        GREY,
                    );
                }
                for (dz, wide, tone) in [
                    (-0.26, 0.22, 0xC3C6C6),
                    (0.04, 0.16, 0x9BA1A3),
                    (0.28, 0.12, 0xC3C6C6),
                ] {
                    let ends = [-2.9, 2.9].map(|dx| [x + dx, y + 0.2, z + dz]);
                    let c = Cover::METAL.colour(tone);
                    self.m.beam(ends[0], ends[1], wide, [0.0, 1.0, 0.0], c);
                }
            }
            Thing::Vent => {
                self.m.column([x, z], y, y + 0.7, 0.34, STEEL);
                let cap = [[0.36, y + 0.62], [0.36, y + 0.78], [0.02, y + 0.98]];
                self.m.lathe([x, z], &cap, 8, ZINC);
            }
            Thing::Tank => self.tank([x, z], y),
            Thing::Dish => {
                self.m.column([x, z], y, y + 1.1, 0.16, GREY);
                // A bowl that leans toward the south.
                let bowl = [[0.05, y + 1.1], [0.55, y + 1.22], [0.95, y + 1.55]];
                self.m.lathe([x, z], &bowl, 10, PALE);
                let tip = [x, y + 1.85, z];
                self.m
                    .beam([x, y + 1.12, z], tip, 0.06, [0.0, 0.0, 1.0], GREY);
            }
            Thing::Aerials => {
                for k in 0..3 {
                    let (s, c) = (TAU * k as f32 / 3.0 + 0.5).sin_cos();
                    let [px, pz] = [x + 0.55 * s, z + 0.55 * c];
                    self.m.column([px, pz], y, y + 3.4, 0.10, STEEL);
                    let at = [px + 0.15 * s, y + 2.5, pz + 0.15 * c];
                    let turn = s.atan2(c);
                    self.m
                        .block(at, [0.15, 0.75, 0.06], turn, false, WHITE_STEEL);
                }
            }
            Thing::Solar => {
                for dz in [-1.15, 1.15] {
                    self.m.solar([x, y, z + dz], [3.3, 0.85], 0.0);
                }
            }
            Thing::Skylight => {
                let plan = outline::moved(&outline::rect(3.2, 2.2), x, z);
                self.m.wall(&plan, y, y + 0.45, ZINC);
                self.lantern(&plan, y + 0.45, 0.7);
            }
            Thing::Cage => self.cage([x, z], y),
            Thing::Pergola => {
                let wood = Cover::WOOD.colour(0x825A3B);
                for (dx, dz) in [(-2.0, -1.4), (2.0, -1.4), (2.0, 1.4), (-2.0, 1.4)] {
                    self.m.column([x + dx, z + dz], y, y + 2.5, 0.16, wood);
                }
                for k in 0..7 {
                    let at = [x - 2.1 + 0.7 * k as f32, y + 2.55, z];
                    self.m.block(at, [0.05, 0.08, 1.7], 0.0, false, wood);
                }
                self.m
                    .block([x, y + 0.25, z - 1.0], [1.5, 0.22, 0.25], 0.0, false, wood);
                self.m
                    .hedge([x, y, z + 1.0], [1.4, 0.32, 0.35], 0.0, self.seed >> 3);
            }
            Thing::Bed => {
                let edge = Cover::CAST.colour(0x9E9990);
                self.m
                    .block([x, y + 0.22, z], [1.7, 0.22, 0.6], 0.0, false, edge);
                self.m.hedge(
                    [x, y + 0.3, z],
                    [1.5, 0.34, 0.45],
                    0.0,
                    self.seed >> 2 ^ (x as i32) as u32,
                );
            }
            Thing::Lines => {
                for side in [-1.0, 1.0] {
                    self.m.column([x + side * 1.8, z], y, y + 1.9, 0.09, STEEL);
                }
                for k in 0..5 {
                    let tone = [0xD4CFC5, 0x6F8BA0, 0xC2A394, 0xDCDAD4, 0x95A387][k];
                    let at = [x - 1.3 + 0.65 * k as f32, y + 1.35, z];
                    let sheet = Cover::SMOOTH.colour(tone);
                    self.m.block(at, [0.26, 0.42, 0.02], 0.0, false, sheet);
                }
            }
        }
    }

    /// A box from the middle of its foot: width, height and depth.
    fn cased(&mut self, [x, y, z]: Vec3, [w, h, d]: Vec3, c: Cover) {
        let half = [w * 0.5, h * 0.5, d * 0.5];
        self.m.block([x, y + half[1], z], half, 0.0, false, c);
    }

    /// Close slats on the side of a machine.
    fn louvre(&mut self, [x, z]: Point, out: Point, [y0, y1]: Point, wide: f32) {
        self.m.cloth([x, y0, z], out, [wide, y1 - y0], LOUVRE);
    }

    /// A fan that blows upward: a ring around a dark well, and broad blades below its
    /// edge. Each stands still at a turn of its own.
    fn fan(&mut self, [x, z]: Point, y: f32, r: f32, ring: Cover) {
        let sides = if r > 0.8 { 14 } else { 10 };
        let lip = [
            [r + 0.07, y],
            [r + 0.07, y + 0.17],
            [r, y + 0.17],
            [r, y + 0.02],
        ];
        self.m.lathe([x, z], &lip, sides, ring);
        let wide = 2.0 * r + 0.06;
        let well = outline::moved(&outline::oval(wide, wide, 1.0, sides), x, z);
        self.m.sheet(&well, y + 0.02, true, WELL);
        for k in 0..5 {
            let (s, c) = (TAU * k as f32 / 5.0 + 1.7 * x + z).sin_cos();
            let at = |far: f32, side: f32, up: f32| {
                let (far, side) = (far * r, side * r);
                [x + s * far + c * side, y + up, z + c * far - s * side]
            };
            self.m.quad(
                [
                    at(0.18, -0.16, 0.06),
                    at(0.90, -0.30, 0.05),
                    at(0.90, 0.24, 0.12),
                    at(0.18, 0.12, 0.10),
                ],
                BLADE,
            );
        }
        let hub = outline::moved(&outline::oval(r * 0.46, r * 0.46, 1.0, 8), x, z);
        self.m.sheet(&hub, y + 0.14, true, STEEL);
    }

    fn bank(&mut self, [x, z]: Point, y: f32) {
        const EACH: f32 = 1.24;
        let case = self.casing();
        for side in [-0.32, 0.32] {
            self.m
                .block([x, y + 0.1, z + side], [2.6, 0.1, 0.06], 0.0, false, DARK);
        }
        for k in 0..4 {
            let at = x + (k as f32 - 1.5) * EACH;
            self.cased([at, y + 0.2, z], [1.08, 1.5, 0.84], case);
            self.louvre([at, z + 0.44], [0.0, 1.0], [y + 0.36, y + 1.45], 0.9);
            self.fan([at, z], y + 1.7, 0.35, case);
        }
        // The pipes that join them run along behind.
        let ends = [-2.5, 2.7].map(|dx| [x + dx, y + 0.35, z - 0.62]);
        self.m.beam(ends[0], ends[1], 0.18, [0.0, 1.0, 0.0], STEEL);
    }

    fn plant(&mut self, [x, z]: Point, y: f32) {
        let case = self.casing();
        for side in [-0.8, 0.8] {
            self.m
                .block([x, y + 0.12, z + side], [2.9, 0.12, 0.08], 0.0, false, DARK);
        }
        let floor = y + 0.24;
        self.cased([x + 0.45, floor, z], [4.9, 1.6, 2.0], case);
        // A lower part at one end, where the air goes down into the house.
        self.cased([x - 2.55, floor, z], [1.2, 1.1, 1.7], ZINC);
        for (dz, out) in [(1.02, 1.0), (-1.02, -1.0)] {
            let y = [floor + 0.35, floor + 1.35];
            self.louvre([x - 0.75, z + dz], [0.0, out], y, 1.7);
            self.louvre([x + 1.75, z + dz], [0.0, out], y, 1.9);
        }
        for dx in [0.95, 2.2] {
            self.fan([x + dx, z], floor + 1.6, 0.53, case);
        }
        // A hatch over its filters.
        self.m.block(
            [x - 1.05, floor + 1.64, z],
            [0.55, 0.05, 0.6],
            0.0,
            false,
            ZINC,
        );
    }

    fn tower(&mut self, [x, z]: Point, y: f32) {
        let shell = [0xCFCCC0, 0xB4C3C7, 0xD6D6D0][self.pick(43, 3) as usize];
        if self.pick(44, 2) == 0 {
            // A round one: a basin, slats around its foot and a shell that narrows.
            let shell = Cover::SMOOTH.colour(shell);
            let basin = [[1.42, y], [1.42, y + 0.32], [1.10, y + 0.32]];
            self.m.lathe([x, z], &basin, 14, shell);
            let slats = [[1.12, y + 0.30], [1.12, y + 0.86]];
            self.m.lathe([x, z], &slats, 14, LOUVRE);
            let body = [
                [1.16, y + 0.84],
                [1.42, y + 0.90],
                [1.42, y + 1.75],
                [1.02, y + 2.35],
                [0.92, y + 2.45],
            ];
            self.m.lathe([x, z], &body, 14, shell);
            self.fan([x, z], y + 2.43, 0.86, shell);
        } else {
            let case = Cover::METAL.colour(shell);
            self.m
                .block([x, y + 0.15, z], [1.45, 0.15, 1.45], 0.0, false, PAD);
            self.cased([x, y + 0.3, z], [2.6, 2.1, 2.6], case);
            for (dx, dz) in [(0.0, 1.0), (1.0, 0.0), (0.0, -1.0), (-1.0, 0.0)] {
                let at = [x + 1.32 * dx, z + 1.32 * dz];
                self.louvre(at, [dx, dz], [y + 0.5, y + 1.75], 2.1);
            }
            self.fan([x, z], y + 2.4, 0.98, case);
        }
    }

    fn tank(&mut self, [x, z]: Point, y: f32) {
        self.m
            .block([x, y + 0.08, z], [1.2, 0.08, 1.2], 0.0, false, PAD);
        if matches!(self.b.country, Country::Japan | Country::Singapore) {
            // Panels bolted into a box, on a frame.
            for side in [-0.8, 0.8] {
                self.m
                    .block([x, y + 0.36, z + side], [1.1, 0.20, 0.08], 0.0, false, DARK);
            }
            let plan = outline::moved(&outline::rect(2.1, 2.1), x, z);
            let panel = Cover::METAL.colour(0xD3D0C2);
            self.cased([x, y + 0.56, z], [2.1, 1.9, 2.1], panel);
            for k in [0.62, 1.26] {
                let at = y + 0.56 + k;
                self.m.belt(&plan, 0.03, at, at + 0.05, panel);
            }
            return;
        }
        for (dx, dz) in [(-0.7, -0.7), (0.7, -0.7), (0.7, 0.7), (-0.7, 0.7)] {
            self.m
                .column([x + dx, z + dz], y + 0.16, y + 0.9, 0.14, DARK);
        }
        let r = 1.1;
        let body = [
            [0.0, y + 0.85],
            [r, y + 0.9],
            [r, y + 2.5],
            [r * 0.62, y + 2.78],
            [0.02, y + 2.88],
        ];
        let steel = if self.pick(37, 2) == 0 { STEEL } else { ZINC };
        self.m.lathe([x, z], &body, 12, steel);
    }

    fn cage(&mut self, [x, z]: Point, y: f32) {
        const WIDE: f32 = 0.11;
        let (w, h, d) = (2.3, 2.7, 1.5);
        let feet = [[-w, d], [w, d], [w, -d], [-w, -d]].map(|[a, b]| [x + a, z + b]);
        let at = |[x, z]: Point, h: f32| [x, y + h, z];
        for k in 0..4 {
            let (a, b) = (feet[k], feet[(k + 1) % 4]);
            let out = [b[1] - a[1], a[0] - b[0]].map(|v| -v / outline::length(a, b));
            let out = [out[0], 0.0, out[1]];
            let c = WHITE_STEEL;
            self.m.beam(at(a, 0.0), at(a, h), WIDE, out, c);
            self.m.beam(at(a, h), at(b, h), WIDE, [0.0, 1.0, 0.0], c);
            self.m.beam(at(a, 0.2), at(b, h), WIDE * 0.7, out, c);
        }
        let mid = |k: usize, l: usize| [0, 1].map(|i| (feet[k][i] + feet[l][i]) * 0.5);
        let up = [0.0, 1.0, 0.0];
        for (a, b) in [
            (mid(0, 1), mid(2, 3)),
            (feet[0], mid(2, 3)),
            (mid(0, 1), feet[2]),
        ] {
            self.m.beam(
                at(a, h - 0.02),
                at(b, h - 0.02),
                WIDE * 0.8,
                up,
                WHITE_STEEL,
            );
        }
        let case = self.casing();
        self.cased([x - 0.7, y, z], [1.5, 1.5, 1.3], case);
        self.fan([x - 0.7, z], y + 1.5, 0.5, case);
        self.cased([x + 1.1, y, z], [1.1, 1.0, 1.1], ZINC);
    }

    /// A pitched roof of glass over a plan with four corners, between white bars.
    /// It runs along the longer side.
    pub(super) fn lantern(&mut self, plan: &[Point], y: f32, rise: f32) {
        const EACH: f32 = 1.6;
        let glass = Cover::METAL.colour(0x46606B);
        let c = super::centre(plan);
        let [w, d] = [0, 1].map(|a| plan.iter().map(|p| (p[a] - c[a]).abs()).fold(0.0, f32::max));
        let along = usize::from(d > w);
        let (long, short) = (w.max(d), w.min(d));
        let put = |u: f32, v: f32, h: f32| {
            let mut p = [0.0; 2];
            p[along] = c[along] + u;
            p[1 - along] = c[1 - along] + v;
            [p[0], y + h, p[1]]
        };
        let hip = (short * 0.6).min(long * 0.5);
        let size = |u: f32| {
            let mut s = [0.1; 2];
            s[along] = 2.0 * u;
            outline::moved(&outline::rect(s[0], s[1]), c[0], c[1])
        };
        let ridge = size(long - hip);
        self.m.belt(plan, 0.05, y - 0.08, y + 0.06, WHITE_STEEL);
        self.m
            .loft(plan, &level(plan, y), &level(&ridge, y + rise), glass);
        let bars = (2.0 * (long - hip) / EACH).round().max(1.0) as u32;
        for k in 0..=bars {
            let u = (long - hip) * (2.0 * k as f32 / bars as f32 - 1.0);
            for side in [-1.0, 1.0] {
                let (a, b) = (put(u, side * short, 0.02), put(u, 0.0, rise + 0.02));
                self.m.beam(a, b, 0.09, [0.0, 1.0, 0.0], WHITE_STEEL);
            }
        }
        let ends = [-1.0, 1.0].map(|s| put(s * (long - hip), 0.0, rise + 0.02));
        self.m
            .beam(ends[0], ends[1], 0.12, [0.0, 1.0, 0.0], WHITE_STEEL);
    }

    /// The house over the lifts or a stair: plain walls under a thin edge, a door with
    /// a lid over it and slats for the machines inside. `size` holds half its width, half
    /// its depth and its height.
    pub(super) fn house(&mut self, [x, z]: Point, y: f32, [w, d, high]: Vec3) {
        // Machines are hidden in plain render or metal, whatever the walls below wear.
        let own = matches!(self.b.stuff, super::Stuff::Render | super::Stuff::Concrete);
        let wall = match self.pick(45, 3) {
            0 if own => self.wall,
            1 => Cover::METAL.colour(0xB9BDBD),
            _ => Cover::PAINTED.colour(0xC4C2BA),
        };
        let plan = outline::moved(&outline::rect(2.0 * w, 2.0 * d), x, z);
        let top = y + high;
        self.m.wall(&plan, y, top, wall);
        self.m.belt(&plan, 0.12, top - 0.02, top + 0.16, ZINC);
        self.m
            .sheet(&plan, top + 0.12, true, Cover::FELT.colour(0x9A9D9A));
        // The door stands to one side of the front, with a step before it.
        let door = x - w + 0.95;
        let front = [0.0, 1.0];
        self.m
            .cloth([door, y + 0.08, z + d + 0.03], front, [0.95, 2.05], DARK);
        self.m.block(
            [door, y + 2.3, z + d + 0.40],
            [0.65, 0.05, 0.42],
            0.0,
            true,
            ZINC,
        );
        if w > 1.9 {
            self.louvre(
                [x + w * 0.42, z + d + 0.03],
                front,
                [y + 0.9, y + 2.1],
                w * 0.8,
            );
        }
        for side in [-1.0, 1.0] {
            let at = [x + side * (w + 0.03), z];
            self.louvre(at, [side, 0.0], [y + 1.3, y + 2.2], d * 0.9);
        }
        if w > 2.4 && d > 1.5 {
            self.m
                .column([x + w * 0.5, z - d * 0.3], top + 0.1, top + 0.8, 0.5, STEEL);
            self.m.block(
                [x - w * 0.4, top + 0.34, z],
                [0.6, 0.24, 0.45],
                0.0,
                false,
                ZINC,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::{Form, Stuff},
        *,
    };
    use crate::buildings::{Blueprint, mason::Mason, skin::Skin};

    #[test]
    fn machines_stand_on_their_roof_and_keep_apart() {
        for (country, size, form) in [
            (Country::China, [45, 28], Form::Store),
            (Country::Japan, [24, 18], Form::Slab),
            (Country::Korea, [14, 14], Form::Walkup),
            (Country::Singapore, [45, 14], Form::Mall),
        ] {
            for version in 0..6 {
                let b = Blueprint {
                    country,
                    form,
                    skin: Skin::Fins,
                    stuff: Stuff::Metal,
                    size,
                    floors: 4,
                    version,
                    lively: false,
                };
                let mut work = Work::new(&b, Mason::default());
                let o = outline::rect(f32::from(size[0]), f32::from(size[1]));
                // Half of a house that stands there before them.
                let mut taken = vec![[[0.0, -2.0], [3.0, 2.0]]];
                work.gear(&o, 0.0, &mut taken);
                let least = if size == [14, 14] { 5 } else { 9 };
                assert!(taken.len() >= least, "{b:?} has {}", taken.len());
                for (i, [p, q]) in taken.iter().enumerate() {
                    for a in 0..2 {
                        let edge = f32::from(size[a]) * 0.5;
                        assert!(p[a].abs() + q[a] <= edge, "{b:?} {p:?}");
                    }
                    for [other, half] in &taken[i + 1..] {
                        let apart = (0..2).any(|a| (p[a] - other[a]).abs() > q[a] + half[a]);
                        assert!(apart, "{b:?} {p:?} {other:?}");
                    }
                }
            }
        }
    }
}
