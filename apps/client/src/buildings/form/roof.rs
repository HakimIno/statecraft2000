//! What stands on a roof. The camera looks down on the city, so roofs count as
//! much as walls: huts, coolers, ducts, tanks, solar racks, gardens and crowns.
use super::{DARK, DECK, GRAVEL, GREY, PALE, TURF, WHITE, Work, centre, perimeter};
use crate::{
    buildings::{
        mason::{Cover, Mason, level},
        outline::{self, Outline, Point},
        skin::Skin,
    },
    camera::Vec3,
    models::Country,
};

/// Something on a roof that needs a free place.
#[derive(Clone, Copy)]
pub(super) enum Thing {
    /// The top of a stair, with its door.
    Hut,
    /// A box with one fan, and a large one with two.
    Cooler,
    Tower,
    /// An air duct on feet.
    Duct,
    Vent,
    Tank,
    Dish,
    Solar,
    Skylight,
    /// A frame over a few seats, with plants.
    Pergola,
    Bed,
    /// Lines for washing.
    Lines,
}

impl Thing {
    /// Half its width and depth, with room to walk around it.
    const fn reach(self) -> Point {
        match self {
            Self::Hut => [2.0, 1.9],
            Self::Cooler => [1.1, 1.0],
            Self::Tower => [2.5, 1.6],
            Self::Duct => [2.9, 0.7],
            Self::Vent => [0.5, 0.5],
            Self::Tank => [1.4, 1.4],
            Self::Dish => [1.1, 1.1],
            Self::Solar => [2.5, 1.3],
            Self::Skylight => [1.8, 1.3],
            Self::Pergola => [2.4, 1.8],
            Self::Bed => [1.9, 0.8],
            Self::Lines => [2.2, 1.3],
        }
    }
}

const STEEL: Cover = Cover::METAL.colour(0x989EA2);
const ZINC: Cover = Cover::SEAM.colour(0x888F93);
const PAD: Cover = Cover::SLAB.colour(0x6E7172).open(165);

impl Work<'_> {
    /// What a flat roof is laid with.
    pub(super) fn floor(&self) -> Cover {
        let tones: &[u32] = match self.b.country {
            // Waterproof paint in green is the sign of a Korean roof.
            Country::Korea => &[0x4C6A5D, 0x5B7165, 0x767975],
            Country::Japan => &[0x757A79, 0x5E6E74, 0x8A857C],
            Country::China => &[0x7C6052, 0x767977, 0x8D8273],
            Country::Singapore => &[0xA4A7A2, 0x8E9493, 0x9C8F7D],
        };
        let tone = tones[self.pick(35, tones.len() as u32) as usize];
        match self.pick(36, 4) {
            0 => GRAVEL,
            1 => Cover::SLAB.colour(tone),
            _ => Cover::FELT.colour(tone),
        }
    }

    /// Put things where there is room, in rows along the roof. `taken` holds
    /// what stands there already, as middles and half sizes.
    pub(super) fn furnish(
        &mut self,
        o: &[Point],
        y: f32,
        things: &[Thing],
        taken: &mut Vec<[Point; 2]>,
    ) {
        let inner = outline::grown(o, -0.7);
        let (mut low, mut high) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
        for p in &inner {
            for a in 0..2 {
                low[a] = low[a].min(p[a]);
                high[a] = high[a].max(p[a]);
            }
        }
        for (n, &thing) in things.iter().enumerate() {
            let half = thing.reach();
            let spot = (0..14).find_map(|k| {
                let part =
                    |salt: u32| self.pick(1000 + 40 * n as u32 + 2 * k + salt, 97) as f32 / 96.0;
                // Rows of a metre and a half keep the roof tidy.
                let at = [0, 1].map(|a| {
                    let room = (high[a] - low[a] - 2.0 * half[a]).max(0.0);
                    let at = low[a] + half[a] + part(a as u32) * room;
                    (at / 1.5).round() * 1.5
                });
                let corners = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
                let inside = corners.iter().all(|c| {
                    outline::holds(&inner, [at[0] + c[0] * half[0], at[1] + c[1] * half[1]])
                });
                let free = taken
                    .iter()
                    .all(|[p, q]| (0..2).any(|a| (p[a] - at[a]).abs() > q[a] + half[a] + 0.25));
                (inside && free).then_some(at)
            });
            if let Some(at) = spot {
                taken.push([at, half]);
                self.thing(thing, at, y);
            }
        }
    }

    fn thing(&mut self, thing: Thing, [x, z]: Point, y: f32) {
        match thing {
            Thing::Hut => {
                let plan = outline::moved(&outline::rect(3.2, 3.0), x, z);
                self.m.wall(&plan, y, y + 2.7, self.wall);
                self.m.belt(&plan, 0.3, y + 2.7, y + 2.9, self.trim);
                self.m
                    .sheet(&outline::grown(&plan, 0.3), y + 2.9, true, self.floor());
                self.m.quad(
                    [
                        [x - 0.5, y + 0.1, z + 1.53],
                        [x + 0.5, y + 0.1, z + 1.53],
                        [x + 0.5, y + 2.2, z + 1.53],
                        [x - 0.5, y + 2.2, z + 1.53],
                    ],
                    DARK,
                );
            }
            Thing::Cooler => self.fan([x, z], y, [0.9, 1.5, 0.8], 0.62),
            Thing::Tower => {
                self.m
                    .block([x, y + 0.25, z], [2.4, 0.25, 1.5], 0.0, false, PAD);
                let louvre = Cover::PANEL.colour(0xB4B9B8).skin(Skin::Louvre);
                let plan = outline::moved(&outline::rect(4.4, 2.6), x, z);
                self.m.wall(&plan, y + 0.5, y + 2.7, louvre);
                self.m.sheet(&plan, y + 2.7, true, STEEL);
                for side in [-1.0, 1.0] {
                    self.rotor([x + side * 1.1, z], y + 2.7, 0.92);
                }
            }
            Thing::Duct => {
                self.m
                    .block([x, y + 0.95, z], [2.7, 0.38, 0.42], 0.0, true, ZINC);
                self.m
                    .block([x + 2.35, y + 0.4, z], [0.4, 0.4, 0.39], 0.0, false, ZINC);
                for side in [-1.6, 0.2] {
                    self.m
                        .block([x + side, y + 0.3, z], [0.06, 0.3, 0.4], 0.0, false, GREY);
                }
            }
            Thing::Vent => {
                self.m.column([x, z], y, y + 0.9, 0.36, STEEL);
                let cap = [[0.42, y + 0.9], [0.4, y + 1.02], [0.02, y + 1.25]];
                self.m.lathe([x, z], &cap, 8, STEEL);
            }
            Thing::Tank => {
                self.m
                    .block([x, y + 0.08, z], [1.25, 0.08, 1.25], 0.0, false, PAD);
                for (dx, dz) in [(-0.7, -0.7), (0.7, -0.7), (0.7, 0.7), (-0.7, 0.7)] {
                    self.m
                        .column([x + dx, z + dz], y + 0.16, y + 0.9, 0.14, DARK);
                }
                let r = 1.15;
                let body = [
                    [0.0, y + 0.85],
                    [r, y + 0.9],
                    [r, y + 2.7],
                    [r * 0.6, y + 3.0],
                    [0.02, y + 3.1],
                ];
                let steel = if self.pick(37, 2) == 0 { STEEL } else { ZINC };
                self.m.lathe([x, z], &body, 12, steel);
            }
            Thing::Dish => {
                self.m.column([x, z], y, y + 1.1, 0.16, GREY);
                // A bowl that leans toward the south.
                let bowl = [[0.05, y + 1.1], [0.55, y + 1.22], [0.95, y + 1.55]];
                self.m.lathe([x, z], &bowl, 10, PALE);
                let tip = [x, y + 1.85, z];
                self.m
                    .beam([x, y + 1.12, z], tip, 0.06, [0.0, 0.0, 1.0], GREY);
            }
            Thing::Solar => self.m.solar([x, y, z], [2.3, 1.0], 0.0),
            Thing::Skylight => {
                let plan = outline::moved(&outline::rect(3.2, 2.2), x, z);
                self.m.wall(&plan, y, y + 0.45, PAD);
                self.m.belt(&plan, 0.06, y + 0.42, y + 0.50, DARK);
                let ridge = outline::moved(&outline::rect(1.8, 0.1), x, z);
                let glass = Cover::METAL.colour(0x2E434E);
                self.m.loft(
                    &plan,
                    &level(&plan, y + 0.50),
                    &level(&ridge, y + 1.18),
                    glass,
                );
            }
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

    /// A cooler with a round fan on top. `size` holds half its width, its height
    /// and half its depth.
    fn fan(&mut self, [x, z]: Point, y: f32, [w, h, d]: Vec3, radius: f32) {
        self.m.block(
            [x, y + 0.10, z],
            [w + 0.12, 0.10, d + 0.12],
            0.0,
            false,
            PAD,
        );
        self.m.block(
            [x, y + 0.2 + h * 0.5, z],
            [w, h * 0.5, d],
            0.0,
            false,
            Cover::METAL.colour(0xB4B8B9),
        );
        let grille = Cover::PANEL.colour(0x7E8588).skin(Skin::Louvre);
        let front = outline::moved(&outline::rect(w * 1.7, d * 2.06), x, z);
        self.m.wall(&front, y + 0.4, y + h, grille);
        self.rotor([x, z], y + 0.2 + h, radius);
    }

    fn rotor(&mut self, [x, z]: Point, y: f32, radius: f32) {
        let drum = [[radius, y], [radius, y + 0.28], [radius * 0.86, y + 0.28]];
        self.m.lathe([x, z], &drum, 12, DARK);
        let plate = outline::moved(&outline::oval(radius * 1.8, radius * 1.8, 1.0, 12), x, z);
        self.m.sheet(&plate, y + 0.12, true, DARK.open(110));
        for turn in [0.4, 0.4 + std::f32::consts::FRAC_PI_2] {
            let blade = [radius * 0.8, 0.02, 0.13];
            self.m.block([x, y + 0.2, z], blade, turn, false, STEEL);
        }
    }

    /// A mast with rings and a red lamp.
    pub(super) fn mast(&mut self, [x, z]: Point, y: f32, high: f32) {
        let steel = Cover::METAL.colour(0xB8BCBC);
        let slim = [
            [0.42, y],
            [0.30, y + high * 0.5],
            [0.12, y + high * 0.8],
            [0.05, y + high],
        ];
        self.m.lathe([x, z], &slim, 8, steel);
        for t in [0.3, 0.52] {
            self.m
                .column([x, z], y + high * t, y + high * t + 0.25, 1.5, steel);
        }
        let lamp = Cover::SMOOTH.lamp(0xFF3A22);
        self.m.column([x, z], y + high, y + high + 0.35, 0.3, lamp);
    }

    /// The machines on a roof: a house for the lifts, and what offices need.
    pub(super) fn machines(&mut self, o: &[Point], y: f32) {
        let [x, z] = centre(o);
        let size = outline::area(o).sqrt();
        let half = [
            (size * 0.17).max(1.6),
            1.4 + self.pick(31, 3) as f32 * 0.45,
            (size * 0.12).max(1.4),
        ];
        let z = z - size * 0.10;
        let louvre = self.wall.skin(Skin::Louvre);
        let plan = outline::moved(&outline::rect(half[0] * 2.0, half[2] * 2.0), x, z);
        let top = y + half[1] * 2.0;
        self.m.wall(&plan, y, top, louvre);
        self.m.belt(&plan, 0.25, top - 0.1, top + 0.22, self.trim);
        self.m.sheet(&plan, top + 0.2, true, self.floor());
        if self.pick(38, 3) == 0 {
            self.rotor([x - half[0] * 0.45, z], top + 0.2, half[2] * 0.55);
            self.rotor([x + half[0] * 0.45, z], top + 0.2, half[2] * 0.55);
        }
        // A path of slabs around it.
        let path = outline::grown(&plan, 0.9);
        self.m.sheet(&path, y + 0.07, true, DECK);
        let mut taken = vec![[[x, z], [half[0] + 0.9, half[2] + 0.9]]];
        let own = match self.b.country {
            Country::Japan => Thing::Tank,
            Country::China => Thing::Solar,
            Country::Korea => Thing::Tower,
            Country::Singapore => Thing::Bed,
        };
        let mut things = vec![
            Thing::Tower,
            Thing::Cooler,
            Thing::Cooler,
            own,
            Thing::Duct,
            Thing::Vent,
            Thing::Cooler,
            own,
            Thing::Skylight,
            Thing::Dish,
            Thing::Vent,
        ];
        if size > 18.0 {
            things.extend([
                Thing::Tower,
                Thing::Duct,
                Thing::Solar,
                Thing::Solar,
                Thing::Cooler,
                Thing::Vent,
            ]);
        }
        self.furnish(o, y, &things, &mut taken);
    }

    /// The end of a tower against the sky.
    pub(super) fn crown(&mut self, o: &[Point], y: f32) -> f32 {
        let wide = outline::area(o).sqrt();
        let glass = matches!(self.b.skin, Skin::Curtain | Skin::Fins | Skin::Ribbon);
        let tall = self.b.floors >= 14;
        // The highest towers end flat: culling looks no higher.
        let kind = if y > 114.0 { 9 } else { self.pick(20, 9) };
        match kind {
            // A high screen of the same skin hides the machines.
            0 if wide > 13.0 => {
                let high = 5.0;
                let back: Outline = outline::grown(o, -0.5).into_iter().rev().collect();
                self.m.wall(o, y, y + high, self.trim.skin(Skin::Louvre));
                self.m.wall(&back, y, y + high, self.trim.open(170));
                let floor = self.floor();
                self.m
                    .sheet(&outline::grown(o, -0.4), y + 0.05, true, floor.open(170));
                self.m.belt(o, 0.15, y + high - 0.3, y + high, self.trim);
                self.machines(&outline::grown(o, -1.6), y + 0.05);
                y + high
            }
            // A roof set back, with light under its edge.
            1 if wide > 13.0 => {
                let small = outline::grown(o, -2.2);
                self.m.roof(o, y, 1.1, DECK, self.trim);
                self.m.belt(o, 0.12, y + 0.02, y + 0.2, WHITE);
                self.m.wall(&small, y, y + 5.0, self.trim.skin(Skin::Lobby));
                let eaves = outline::grown(o, -0.9);
                self.m.sheet(&eaves, y + 5.0, false, PALE.open(140));
                self.m.wall(&eaves, y + 5.0, y + 5.6, self.trim);
                self.m.sheet(&eaves, y + 5.6, true, self.floor());
                self.machines(&outline::grown(&eaves, -1.0), y + 5.6);
                y + 8.0
            }
            2 | 3 if self.green() && wide > 13.0 => {
                let top = self.m.roof(o, y, 1.2, TURF, self.trim);
                self.m.garden(o, y + 0.05, self.seed, &[]);
                self.machines(&outline::grown(o, -3.0), y);
                top + 4.0
            }
            // A ring of moving light under the sky.
            4 | 5 if glass && tall && self.b.lively => {
                let high = 5.4;
                self.m
                    .media(o, &level(o, y), &level(o, y + high), [0.0, high]);
                self.m.belt(o, 0.3, y - 0.25, y, self.trim);
                self.m.belt(o, 0.3, y + high, y + high + 0.3, self.trim);
                let back: Outline = outline::grown(o, -0.6).into_iter().rev().collect();
                self.m.wall(&back, y, y + high + 0.3, DARK.open(170));
                let inner = outline::grown(o, -0.5);
                self.m.sheet(&inner, y + 0.05, true, self.floor().open(170));
                self.machines(&outline::grown(o, -1.6), y + 0.05);
                y + high
            }
            // Blades that rise in a slow curve.
            6 if tall => {
                let whole = perimeter(o);
                let count = (whole / 2.0).round();
                self.m.roof(o, y, 0.9, self.floor(), self.trim);
                let mut heads: Vec<Vec3> = Vec::new();
                for k in 0..count as u32 {
                    let ([x, z], out) = Mason::spot(o, k as f32 * whole / count);
                    let turn = k as f32 / count * std::f32::consts::TAU;
                    let high = 4.2 + 2.6 * (turn + self.pick(39, 6) as f32).sin();
                    let head = [x, y + high, z];
                    let out = [out[0] * 0.3, 0.0, out[1] * 0.3];
                    self.m.beam([x, y, z], head, 0.32, out, self.trim);
                    heads.push(head);
                }
                for k in 0..heads.len() {
                    let next = heads[(k + 1) % heads.len()];
                    self.m.beam(heads[k], next, 0.3, [0.0, 1.0, 0.0], self.trim);
                }
                self.machines(&outline::grown(o, -1.8), y + 0.05);
                y + 7.0
            }
            // A place for helicopters.
            7 if tall && wide > 16.0 => {
                let top = self.m.roof(o, y, 1.2, self.floor(), self.trim);
                let [x, z] = centre(o);
                let r = (wide * 0.36).min(8.0);
                let foot = [[r * 0.4, y], [r * 0.4, y + 2.2], [r, y + 3.0], [r, y + 3.4]];
                self.m.lathe([x, z], &foot, 20, PALE);
                let plate = |s: f32| {
                    outline::moved(&outline::oval(2.0 * r * s, 2.0 * r * s, 1.0, 20), x, z)
                };
                self.m
                    .sheet(&plate(1.0), y + 3.4, true, Cover::FELT.colour(0x55605F));
                self.m
                    .sheet(&plate(0.86), y + 3.42, true, Cover::SMOOTH.colour(0xE8C23A));
                self.m
                    .sheet(&plate(0.80), y + 3.44, true, Cover::FELT.colour(0x55605F));
                let white = Cover::SMOOTH.colour(0xF2F2EE);
                for (dx, half) in [
                    (-0.26, [0.07, 0.4]),
                    (0.26, [0.07, 0.4]),
                    (0.0, [0.19, 0.07]),
                ] {
                    let mark = outline::rect(half[0] * 2.0 * r, half[1] * 2.0 * r);
                    self.m
                        .sheet(&outline::moved(&mark, x + dx * r, z), y + 3.46, true, white);
                }
                top + 2.6
            }
            // Steps with lines of light and a mast.
            8 if tall && wide > 12.0 => {
                let mut o = o.to_vec();
                let mut y = y;
                for k in 0..3 {
                    self.m.roof(&o, y, 0.8, DECK, self.trim);
                    o = outline::scaled_about(&o, 0.72);
                    let high = 4.0 - 0.6 * k as f32;
                    self.m.wall(&o, y, y + high, self.trim.skin(Skin::Fins));
                    self.m
                        .belt(&o, 0.12, y + high - 0.1, y + high + 0.1, super::GOLD);
                    y += high;
                }
                self.m.roof(&o, y, 0.6, self.floor(), self.trim);
                let high = (wide * 0.6).min(12.0).min(128.0 - y).max(3.0);
                self.mast(centre(&o), y, high);
                y + high
            }
            _ => {
                let top = self.m.roof(o, y, 1.5, self.floor(), self.trim);
                self.machines(&outline::grown(o, -1.0), y + 0.05);
                top + 3.0
            }
        }
    }

    /// The top of a house of flats: huts over the stairs, and what people keep
    /// on their roof. Some end in a tiled roof or a light frame.
    pub(super) fn attic(&mut self, o: &[Point], y: f32) {
        let [x, z] = centre(o);
        let kind = self.pick(34, 5);
        let floor = self.floor();
        self.m.roof(o, y, 1.2, floor, self.wall);
        let mut taken = Vec::new();
        // A house may cover only a part of its site.
        let wide = o.iter().map(|p| (p[0] - x).abs()).fold(0.0, f32::max) * 2.0;
        let count = ((wide - 2.0) / 15.0).round().max(1.0);
        for k in 0..count as u32 {
            let at = [x + ((k as f32 + 0.5) / count - 0.5) * wide * 0.96, z];
            if kind == 0 && self.b.country != Country::Singapore {
                // A pavilion under a hipped roof of tiles.
                let plan = outline::moved(&outline::rect(6.4, 5.6), at[0], at[1]);
                self.m
                    .wall(&plan, y, y + 3.2, self.b.stuff.cover().skin(Skin::Slots));
                let eaves = outline::grown(&plan, 0.9);
                self.m.sheet(&eaves, y + 3.2, false, PALE.open(130));
                let ridge = outline::moved(&outline::rect(2.6, 0.1), at[0], at[1]);
                let tile =
                    Cover::TILES.colour([0x54595C, 0x6E4A3E, 0x4E5F63][self.pick(41, 3) as usize]);
                self.m.loft(
                    &eaves,
                    &level(&eaves, y + 3.2),
                    &level(&ridge, y + 5.6),
                    tile,
                );
                taken.push([at, [4.3, 3.9]]);
            } else {
                self.thing(Thing::Hut, at, y + 0.05);
                taken.push([at, Thing::Hut.reach()]);
            }
        }
        let own: &[Thing] = match self.b.country {
            Country::China => &[
                Thing::Solar,
                Thing::Solar,
                Thing::Tank,
                Thing::Lines,
                Thing::Bed,
                Thing::Solar,
            ],
            Country::Japan => &[
                Thing::Tank,
                Thing::Cooler,
                Thing::Lines,
                Thing::Vent,
                Thing::Cooler,
                Thing::Dish,
            ],
            Country::Korea => &[
                Thing::Tank,
                Thing::Pergola,
                Thing::Bed,
                Thing::Dish,
                Thing::Bed,
                Thing::Tank,
            ],
            Country::Singapore => &[
                Thing::Pergola,
                Thing::Bed,
                Thing::Bed,
                Thing::Tank,
                Thing::Bed,
                Thing::Solar,
            ],
        };
        let mut things = own.to_vec();
        things.extend([Thing::Vent, Thing::Cooler, Thing::Vent]);
        if wide > 23.0 {
            things.extend(own);
        }
        self.furnish(o, y + 0.05, &things, &mut taken);
        if kind == 1 {
            // A light frame ends the building against the sky.
            let ring = outline::grown(o, -0.6);
            let whole = perimeter(&ring);
            for k in 0..(whole / 6.0) as u32 {
                let (at, _) = Mason::spot(&ring, k as f32 * 6.0);
                self.m.column(at, y, y + 4.6, 0.45, self.wall);
            }
            self.m
                .belt(&outline::grown(o, -0.9), 0.7, y + 4.6, y + 5.1, self.wall);
        }
        if kind == 2 {
            // A cornice in the second colour, cleanly below the roof coping cap.
            self.m.belt(o, 0.52, y + 0.52, y + 1.08, self.trim);
            self.m.belt(o, 0.28, y + 0.10, y + 0.48, self.wall);
        }
    }
}
