//! How a building ends against the sky: what its roof is laid with, which machines
//! stand there and in what order, and the crowns of towers. `gear.rs` makes the
//! machines themselves.
use super::{DARK, DECK, GRAVEL, PALE, TURF, WHITE, Work, centre, gear::Thing, perimeter};
use crate::{
    buildings::{
        mason::{Cover, Mason, level},
        outline::{self, Outline, Point},
        skin::Skin,
    },
    camera::Vec3,
    models::Country,
};

impl Work<'_> {
    /// What a flat roof is laid with.
    pub(super) fn floor(&self) -> Cover {
        let tones: &[u32] = match self.b.country {
            // Waterproof paint in green is the sign of a Korean roof.
            Country::Korea => &[0x5F7469, 0x9A9E9C, 0x858A8A, 0xA5A59F],
            Country::Japan => &[0x8D9292, 0x7E878B, 0x9C988F, 0xA6A8A5],
            Country::China => &[0x8E8B85, 0x9C9F9D, 0x8A7566, 0xA7A49B],
            Country::Singapore => &[0xB2B5B1, 0x9A9F9E, 0xA59D8F, 0x8E9493],
        };
        let tone = tones[self.pick(35, tones.len() as u32) as usize];
        match self.pick(36, 4) {
            0 => GRAVEL,
            1 => Cover::SLAB.colour(tone),
            _ => Cover::FELT.colour(tone),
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

    /// A roof with a house over the lifts, and the machines around it.
    pub(super) fn machines(&mut self, o: &[Point], y: f32) {
        let [x, z] = centre(o);
        let size = outline::area(o).sqrt();
        let half = [(size * 0.15).clamp(1.5, 4.4), (size * 0.10).clamp(1.3, 2.6)];
        let high = 2.7 + 0.35 * self.pick(31, 3) as f32;
        let at = [x, z - size * 0.10];
        self.house(at, y, [half[0], half[1], high]);
        // Whoever comes out of the door walks on slabs, and keeps off the skin of the roof.
        let clear = outline::grown(o, -0.9);
        let door = at[0] - half[0] + 0.95;
        let path = outline::moved(&outline::rect(0.9, 2.6), door, at[1] + half[1] + 1.75);
        if path.iter().all(|&p| outline::holds(&clear, p)) {
            self.m
                .sheet(&path, y + 0.07, true, Cover::SLAB.colour(0xB4B5B0));
        }
        let mut taken = vec![[at, [half[0] + 0.7, half[1] + 0.9]]];
        self.gear(o, y, &mut taken);
    }

    /// What a building of this size and use needs on its roof, around what stands there.
    pub(super) fn gear(&mut self, o: &[Point], y: f32, taken: &mut Vec<[Point; 2]>) {
        let size = outline::area(o).sqrt();
        let own = match self.b.country {
            Country::Japan => Thing::Tank,
            Country::China => Thing::Solar,
            Country::Korea => Thing::Aerials,
            Country::Singapore => Thing::Bed,
        };
        // The heat of a store leaves through long casings, that of offices through towers.
        let shops = self.b.form.sells();
        let main = if shops { Thing::Plant } else { Thing::Tower };
        let mut things = Vec::new();
        if size > 15.0 {
            things.extend([main, main, Thing::Bank, Thing::Duct]);
        }
        things.extend([Thing::Bank, own, Thing::Cooler, Thing::Duct, Thing::Vent]);
        if size > 15.0 {
            let more = [Thing::Cage, Thing::Skylight, Thing::Pipes][self.pick(38, 3) as usize];
            things.extend([more, Thing::Plant, Thing::Pipes, Thing::Vent]);
        }
        things.extend([Thing::Cooler, Thing::Vent, Thing::Aerials]);
        if size > 22.0 {
            things.extend([
                Thing::Solar,
                Thing::Bank,
                Thing::Duct,
                Thing::Vent,
                Thing::Solar,
            ]);
        }
        self.furnish(o, y, &things, taken);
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
        // Few still end in a pavilion or a frame, and only where they are high enough for it.
        let kind = self.pick(34, 9);
        let hipped = kind == 0 && self.b.floors > 8 && self.b.country == Country::China;
        let framed = kind == 1 && self.b.floors > 11;
        let floor = self.floor();
        self.m.roof(o, y, 1.2, floor, self.wall);
        let mut taken = Vec::new();
        // A house may cover only a part of its site.
        let wide = o.iter().map(|p| (p[0] - x).abs()).fold(0.0, f32::max) * 2.0;
        let count = ((wide - 2.0) / 15.0).round().max(1.0);
        for k in 0..count as u32 {
            let at = [x + ((k as f32 + 0.5) / count - 0.5) * wide * 0.96, z];
            if hipped {
                // A pavilion under a hipped roof of tiles.
                let plan = outline::moved(&outline::rect(6.4, 5.6), at[0], at[1]);
                self.m
                    .wall(&plan, y, y + 3.2, self.b.stuff.cover().skin(Skin::Slots));
                let eaves = outline::grown(&plan, 0.9);
                self.m.sheet(&eaves, y + 3.2, false, PALE.open(130));
                let ridge = outline::moved(&outline::rect(2.6, 0.1), at[0], at[1]);
                let tile = [0x54595C, 0x5E4A42, 0x474D50][self.pick(41, 3) as usize];
                let tile = Cover::TILES.colour(tile);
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
        if framed {
            // A light frame ends the building against the sky.
            let ring = outline::grown(o, -0.6);
            let whole = perimeter(&ring);
            for k in 0..(whole / 6.0) as u32 {
                let (at, _) = Mason::spot(&ring, k as f32 * 6.0);
                self.m.column(at, y, y + 4.6, 0.34, self.wall);
            }
            self.m
                .belt(&outline::grown(o, -0.9), 0.7, y + 4.6, y + 4.9, self.wall);
        }
        if (2..5).contains(&kind) {
            // A cornice in the second colour, cleanly below the roof coping cap.
            self.m.belt(o, 0.52, y + 0.52, y + 1.08, self.trim);
            self.m.belt(o, 0.28, y + 0.10, y + 0.48, self.wall);
        }
    }
}
