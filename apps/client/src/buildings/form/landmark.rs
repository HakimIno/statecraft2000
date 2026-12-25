//! Workplaces that a town is known by: towers that are one screen from foot to
//! roof, globes, gates, ships in the sky and other shapes nobody mistakes.
use super::{DARK, DECK, GOLD, PALE, POOL, TURF, WHITE, Work};
use crate::{
    buildings::{
        mason::{Cover, Mason, level},
        outline::{self, Outline, Point},
        skin::Skin,
    },
    camera::Vec3,
};
use std::f32::consts::{PI, TAU};

/// Cold light along an edge.
const TIP: Cover = Cover::SMOOTH.lamp(0xBFE6FF);

impl Work<'_> {
    /// One screen from the glass hall to the roof.
    pub(super) fn beacon(&mut self) {
        let (w, d) = (self.w - 2.0, (self.d - 2.0).min(self.w * 1.1));
        let kind = self.pick(100, 4);
        let o = match kind {
            0 => outline::oval(w, d, 1.15, 28),
            1 => outline::soft(w, d, [w.min(d) * 0.42, 0.3, w.min(d) * 0.42, 0.3], 7),
            2 => outline::round(w, d, 2.4),
            _ => outline::oval(w, d, 1.9, 28),
        };
        let y = self.hall(&o, 0.0) + 0.4;
        self.m.belt(&o, 0.45, y - 0.18, y, self.trim);
        let high = self.floors() * self.storey();
        // The top rises toward one side.
        let slant = if kind == 2 { 0.0 } else { w.min(d) * 0.42 };
        let lean = if self.pick(101, 2) == 0 { 1.0 } else { -1.0 };
        let head = |[x, z]: Point| y + high - slant * (0.5 - lean * x / w * 0.8 - 0.2 * z / d);
        let ring: Vec<Vec3> = o.iter().map(|&p| [p[0], head(p), p[1]]).collect();
        let lowest = ring.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min);
        self.m.media(&o, &level(&o, y), &ring, [0.0, high]);
        self.m
            .shining(&outline::scaled(&o, 0.94, 0.94), y, y + high - slant * 0.5);
        self.m.volume(&outline::scaled(&o, 0.8, 0.8), 0.0, y);
        // A rim, the back of the screen, and the roof behind it.
        let inner = outline::grown(&o, -0.7);
        let back: Vec<Vec3> = inner
            .iter()
            .zip(&ring)
            .map(|(p, r)| [p[0], r[1], p[1]])
            .collect();
        let deep = lowest - 1.6;
        let turned: Outline = inner.iter().rev().copied().collect();
        let top: Vec<Vec3> = back.iter().rev().copied().collect();
        self.m
            .loft(&turned, &level(&turned, deep), &top, DARK.open(190));
        for i in 0..o.len() {
            let j = (i + 1) % o.len();
            self.m.quad([ring[i], ring[j], back[j], back[i]], self.trim);
        }
        let floor = self.floor();
        self.m.sheet(&inner, deep, true, floor.open(190));
        self.machines(&outline::grown(&inner, -0.6), deep);
        if kind == 1 {
            // Slim edges of light where its sides meet.
            for i in 0..o.len() {
                let turn = outline::outward(&o, (i + o.len() - 1) % o.len());
                let next = outline::outward(&o, i);
                if turn[0] * next[0] + turn[1] * next[1] < 0.2 {
                    let out = outline::grown(&o, 0.3)[i];
                    let way = [out[0] - o[i][0], 0.0, out[1] - o[i][1]];
                    let long = way[0].hypot(way[2]).max(1e-3);
                    let way = [way[0] / long, 0.0, way[2] / long];
                    self.m.beam([o[i][0], y, o[i][1]], ring[i], 0.35, way, TIP);
                }
            }
        }
    }

    /// A globe of light on a base of shops, or two of them on a tall mast.
    pub(super) fn orb(&mut self) {
        let o = outline::round(self.w - 2.2, self.d - 2.2, 5.0);
        let side = self.w.min(self.d);
        if self.b.floors >= 14 {
            return self.pearl(&o, side);
        }
        let y = self.base(&o, 2, false);
        let r = (side * 0.5 - 1.6).min(12.5);
        self.terrace_on(&o, y, &[outline::oval(r * 1.5, r * 1.5, 1.0, 16)]);
        let foot = [[r * 0.86, y], [r * 0.80, y + 1.4], [r * 0.72, y + 1.6]];
        self.m.lathe([0.0, 0.0], &foot, 28, self.trim);
        self.m.lathe(
            [0.0, 0.0],
            &[[r * 0.87, y + 0.05], [r * 0.87, y + 0.3]],
            28,
            GOLD,
        );
        self.globe([0.0, 0.0], y + r * 0.80, r);
    }

    /// A ball that shows one picture all around. It is cut off below its foot.
    fn globe(&mut self, at: Point, y: f32, r: f32) {
        let steps = 16;
        let from = -0.88_f32;
        let curve: Vec<Point> = (0..=steps)
            .map(|k| {
                let a = from + (PI * 0.5 - from) * k as f32 / steps as f32;
                [(r * a.cos()).max(0.02), y + r * a.sin()]
            })
            .collect();
        self.m.lathe(at, &curve, 32, Mason::globe(r));
        let block = outline::moved(&outline::rect(r * 1.5, r * 1.5), at[0], at[1]);
        self.m.shining(&block, y - r * 0.6, y + r * 0.8);
    }

    /// Two globes on three legs and a shaft, with a mast.
    fn pearl(&mut self, o: &[Point], side: f32) {
        let y = self.base(o, 1, false);
        self.terrace_on(o, y, &[outline::oval(side * 0.6, side * 0.6, 1.0, 16)]);
        let r = (side * 0.40).min(9.0);
        let whole = (self.floors() * 4.0).min(96.0);
        let (low, high) = (y + whole * 0.32, y + whole * 0.78);
        for k in 0..3 {
            let a = TAU * (k as f32 / 3.0 + 0.08);
            let (s, c) = a.sin_cos();
            // Straight shafts between the globes, and struts that stand out.
            self.m
                .column([s * r * 0.36, c * r * 0.36], y, high, 1.7, self.wall);
            let foot = [s * side * 0.40, y, c * side * 0.40];
            let head = [s * r * 0.42, low, c * r * 0.42];
            self.m.beam(foot, head, 1.1, [c, 0.0, -s], self.wall);
        }
        for t in [0.44, 0.52, 0.60, 0.68] {
            let at = y + whole * t;
            let ring = [
                [1.6, at],
                [r * 0.50, at + 0.5],
                [r * 0.50, at + 1.3],
                [1.6, at + 1.7],
            ];
            self.m.lathe([0.0, 0.0], &ring, 18, self.trim);
        }
        self.globe([0.0, 0.0], low, r);
        self.globe([0.0, 0.0], high, r * 0.64);
        self.m
            .volume(&outline::rect(r * 0.9, r * 0.9), 0.0, high + r * 0.6);
        let top = high + r * 0.60;
        self.mast([0.0, 0.0], top, (124.0 - top).clamp(4.0, 20.0));
    }

    /// Tiers that open toward their tops like a bamboo, and a stepped spire.
    pub(super) fn pagoda(&mut self) {
        let side = (self.w - 2.6).min(self.d - 2.6).min(26.0);
        let wide = (self.w - 2.6).min(side * 1.15);
        let cut = side * 0.16;
        let plan = outline::soft(wide, side, [cut; 4], 1);
        let whole = outline::round(self.w - 1.4, self.d - 1.4, 2.0);
        let mut y = self.base(&whole, 2, self.w > 25.0);
        self.terrace_on(&whole, y, std::slice::from_ref(&plan));
        let tiers = ((self.floors() - 2.0) / 3.4).round().clamp(2.0, 8.0) as u32;
        let floors = ((self.floors() - 2.0) / tiers as f32).round().max(2.0);
        let mut size = 1.0;
        for k in 0..tiers {
            let t = k as f32 / tiers as f32;
            size = 1.0 - 0.34 * t * t;
            let high = floors * self.storey();
            let (low, wide) = (size * 0.84, size * 0.97);
            let (a, b) = (
                outline::scaled(&plan, low, low),
                outline::scaled(&plan, wide, wide),
            );
            self.m
                .loft(&plan, &level(&a, y), &level(&b, y + high), self.face);
            self.m
                .volume(&outline::scaled(&plan, low, low), y, y + high);
            // Eaves with light under them, and a mark on every side.
            self.m
                .belt(&b, 0.55, y + high - 0.5, y + high + 0.15, self.trim);
            self.m.belt(&b, 0.3, y + high - 0.75, y + high - 0.44, GOLD);
            self.m.sheet(&b, y + high + 0.1, true, DECK);
            y += high;
        }
        for k in 0..3 {
            size *= [0.62, 0.70, 0.62][k];
            let o = outline::scaled(&plan, size, size);
            let high = [5.0, 4.0, 3.0][k];
            self.m.wall(&o, y, y + high, self.trim.skin(Skin::Fins));
            self.m.belt(&o, 0.35, y + high - 0.35, y + high, self.trim);
            self.m.belt(&o, 0.2, y + high - 0.55, y + high - 0.29, GOLD);
            self.m.sheet(&o, y + high, true, DECK);
            y += high;
        }
        self.mast([0.0, 0.0], y, (127.0 - y).clamp(3.0, 14.0));
    }

    /// Two legs that lean together into one tower, with the sky between them.
    pub(super) fn portal(&mut self) {
        let (w, d) = ((self.w - 2.0).min(38.0), (self.d - 2.4).min(17.0));
        let storey = self.storey();
        let floors = self.floors().max(8.0);
        let steps = (floors / 2.0).round() as u32;
        let high = steps as f32 * 2.0 * storey;
        let (open, gap) = (0.64, w * 0.23);
        // The gap closes along an ellipse, and the shoulders draw in.
        let inner = |t: f32| match t / open {
            s if s < 1.0 => gap * (1.0 - s * s).sqrt(),
            _ => 0.0,
        };
        let outer = |t: f32| w * 0.5 * (1.0 - 0.20 * t * t - 0.10 * t.powi(6));
        let deep = |t: f32| d * (1.0 - 0.16 * t);
        let y = 0.6;
        let leg = |t: f32, side: f32| {
            let (a, b) = (inner(t), outer(t));
            let o = outline::soft(b - a, deep(t), [0.9; 4], 2);
            outline::moved(&o, side * (a + b) * 0.5, 0.0)
        };
        let plan = [-1.0, 1.0].map(|side| leg(0.0, side));
        let one = outline::soft(w, d, [0.9; 4], 2);
        for k in 0..steps {
            let (t, u) = (k as f32 / steps as f32, (k + 1) as f32 / steps as f32);
            let (low, up) = (y + t * high, y + u * high);
            if t < open {
                for (side, plan) in [-1.0, 1.0].into_iter().zip(&plan) {
                    let (a, b) = (leg(t, side), leg(u.min(open), side));
                    self.m
                        .loft(plan, &level(&a, low), &level(&b, up), self.face);
                    if u >= open {
                        self.m.sheet(&b, up, true, DARK);
                    }
                }
            } else {
                let body = |t: f32| outline::soft(2.0 * outer(t), deep(t), [0.9; 4], 2);
                self.m
                    .loft(&one, &level(&body(t), low), &level(&body(u), up), self.face);
            }
        }
        // Edges of light follow the arch on both fronts.
        let arch = |t: f32, side: f32, front: f32| {
            [
                side * inner(t),
                y + t * high,
                front * (deep(t) * 0.5 + 0.05),
            ]
        };
        for side in [-1.0, 1.0] {
            for front in [-1.0, 1.0] {
                for k in 0..12 {
                    let t = |k: u32| open * (1.0 - (1.0 - k as f32 / 12.0).powi(2));
                    let ends = [k, k + 1].map(|k| arch(t(k), side, front));
                    self.m
                        .beam(ends[0], ends[1], 0.35, [0.0, 0.0, front], WHITE);
                }
            }
            let hall = outline::grown(&plan[usize::from(side > 0.0)], 1.1);
            self.m.wall(&hall, 0.0, 5.6, self.trim.skin(Skin::Lobby));
            self.m.roof(&hall, 5.6, 0.7, DECK, self.trim);
            let leg = outline::moved(&outline::rect(w * 0.24, d * 0.9), side * w * 0.36, 0.0);
            self.m.volume(&leg, 0.0, y + high * open);
        }
        let top = outline::soft(2.0 * outer(1.0), deep(1.0), [0.9; 4], 2);
        self.m.volume(&top, y + high * open * 0.86, y + high);
        self.crown(&top, y + high);
    }

    /// Three towers that carry a ship with trees and a long pool.
    pub(super) fn skydeck(&mut self) {
        let (w, d) = (self.w - 2.0, self.d - 2.0);
        let foot = outline::round(w, d, 3.0);
        let y = self.base(&foot, 1, false);
        let floors = self.floors().max(8.0);
        let high = floors * self.storey();
        let slim = (d * 0.62).clamp(8.5, 13.0);
        let wide = w * 0.215;
        let towers = [-1.0, 0.0, 1.0].map(|k| k * (w * 0.5 - wide * 0.72));
        let plans: Vec<Outline> = towers
            .iter()
            .map(|&x| outline::moved(&outline::rect(wide, (d - 1.5).min(slim * 1.7)), x, 0.0))
            .collect();
        self.terrace_on(&foot, y, &plans);
        for (&x, plan) in towers.iter().zip(&plans) {
            // Each spreads toward its foot in a slow curve.
            let deep = (d - 1.5).min(slim * 1.7);
            let part = |t: f32| {
                let z = slim + (deep - slim) * (1.0 - t).powi(3);
                outline::moved(&outline::rect(wide, z), x, 0.0)
            };
            let steps = (floors / 2.0).round() as u32;
            for k in 0..steps {
                let [t, u] = [k, k + 1].map(|k| k as f32 / steps as f32);
                let (low, up) = (level(&part(t), y + t * high), level(&part(u), y + u * high));
                self.m.loft(plan, &low, &up, self.face);
            }
            self.m.volume(&part(0.6), 0.0, y + high);
            for side in [-1.0, 1.0] {
                let at = x + side * (wide * 0.5 - 0.15);
                let edge = |t: f32| {
                    let z = slim + (deep - slim) * (1.0 - t).powi(3);
                    [at, y + t * high, z * 0.5]
                };
                for k in 0..5 {
                    let [a, b] = [k, k + 1].map(|k| edge(k as f32 / 5.0));
                    self.m.beam(a, b, 0.5, [0.0, 0.0, 1.0], self.wall);
                }
            }
        }
        // The hull is fuller above than below, and reaches past one tower.
        let y = y + high;
        let hull = outline::oval(w + 1.6, slim + 2.6, 2.4, 32);
        let keel = outline::scaled(&hull, 0.93, 0.60);
        self.m.sheet(&keel, y + 0.4, false, PALE.open(150));
        let cover = Cover::PANEL.colour(0xE3E6E6);
        self.m
            .loft(&hull, &level(&keel, y + 0.4), &level(&hull, y + 3.4), cover);
        self.m.volume(&outline::scaled(&hull, 0.9, 0.8), y, y + 3.4);
        self.m.belt(&hull, 0.12, y + 3.1, y + 3.35, GOLD);
        self.m.roof(&hull, y + 3.4, 1.0, DECK, cover);
        let y = y + 3.45;
        let pool = outline::moved(
            &outline::rect(w * 0.52, slim * 0.26),
            -w * 0.12,
            slim * 0.28,
        );
        self.m
            .sheet(&outline::grown(&pool, 0.3), y + 0.1, true, PALE);
        self.m.sheet(&pool, y + 0.14, true, POOL);
        let bar = outline::moved(&outline::oval(7.0, slim * 0.5, 1.6, 16), w * 0.30, 0.0);
        self.m.wall(&bar, y, y + 3.2, self.trim.skin(Skin::Lobby));
        self.m.belt(&bar, 0.8, y + 3.2, y + 3.6, PALE);
        self.m
            .sheet(&outline::grown(&bar, 0.8), y + 3.6, true, TURF);
        for k in 0..9 {
            let x = w * (-0.40 + 0.075 * k as f32);
            let z = -slim * (0.24 + 0.08 * (k % 2) as f32);
            self.m.hedge([x, y, z], [1.2, 0.35, 0.6], 0.0, k);
            self.m
                .tree([x, y + 0.2, z], 3.4 + (k % 3) as f32 * 0.5, 1.3);
        }
    }

    /// Small rooms with round windows, hung on two shafts.
    pub(super) fn capsule(&mut self) {
        let foot = outline::rect(self.w - 1.6, self.d - 1.6);
        let y = self.base(&foot, 1, false);
        let floors = u32::from(self.b.floors).clamp(5, 15);
        let (wide, high, deep) = (2.9, 2.9, 4.1);
        self.terrace_on(&foot, y, &[outline::rect(self.w * 0.8, self.d * 0.7)]);
        let shafts = if self.w > 25.0 { 3 } else { 2 };
        // Rooms of two shafts never touch.
        let apart = ((self.w - 7.0) / shafts as f32).max(6.4);
        for s in 0..shafts {
            let x = (s as f32 - (shafts - 1) as f32 * 0.5) * apart;
            // One shaft ends higher than the next.
            let own = floors - (self.pick(110 + s, 3) + s) % 4;
            let top = y + own as f32 * high;
            let shaft = outline::moved(&outline::rect(3.6, 4.2), x, 0.0);
            self.m
                .wall(&shaft, y, top + 3.2, self.b.stuff.cover().accent());
            self.m
                .volume(&outline::moved(&outline::rect(8.6, 9.5), x, 0.0), 0.0, top);
            self.m.sheet(&shaft, top + 3.2, true, DARK);
            for k in 0..own {
                let at = y + 0.5 + k as f32 * high;
                for (n, (sx, sz)) in [(-1.0, 1.0), (1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)]
                    .into_iter()
                    .enumerate()
                {
                    let h = self.pick(120 + 7 * k + 31 * s + n as u32, 9);
                    if h == 0 {
                        continue;
                    }
                    let push = [0.0, 0.35, 0.7][h as usize % 3];
                    let x = x + sx * (wide * 0.5 + 0.06 + push * 0.4);
                    let z = sz * (deep * 0.5 + 0.12 + push);
                    // They hang a little out of line, as if each came alone.
                    let up = at + high * 0.5 + [0.0, 0.2][(h as usize / 3) % 2];
                    let half = [wide * 0.5 - 0.08, high * 0.5 - 0.14, deep * 0.5];
                    let skin = if h == 5 { self.trim } else { self.wall };
                    self.m.block([x, up, z], half, 0.0, true, skin);
                    let face = z + sz * (half[2] + 0.02);
                    let grey = Cover::METAL.colour(0x5E6467);
                    self.m.disc([x, up, face], [0.0, sz], 0.92, grey);
                    let pane = if h == 7 {
                        GOLD
                    } else {
                        Cover::METAL.colour(0x18252E)
                    };
                    self.m
                        .disc([x, up, face + sz * 0.03], [0.0, sz], 0.74, pane);
                }
            }
            self.mast([x, 0.0], top + 3.2, 3.5);
        }
    }

    /// A sail: one side stands upright, the other swings in toward the top.
    pub(super) fn sail(&mut self) {
        let (w, d) = (self.w - 2.0, (self.d - 2.0).min(17.0));
        let side = if self.pick(130, 2) == 0 { 1.0 } else { -1.0 };
        let plan = outline::oval(w, d, 1.35, 24);
        let y = self.hall(&plan, 0.0);
        let steps = (self.floors() / 2.0).round().max(4.0) as u32;
        let high = steps as f32 * 2.0 * self.storey();
        let ring = |t: f32| {
            // A quarter of an ellipse, never thinner than a few rooms.
            let long = 0.26 + 0.74 * (1.0 - (t * 0.985).powi(2)).max(0.0).sqrt();
            let deep = 0.66 + 0.34 * (1.0 - t * t);
            let o = outline::scaled(&plan, long, deep);
            outline::moved(&o, side * w * 0.5 * (1.0 - long), 0.0)
        };
        let mut last = ring(0.0);
        for k in 1..=steps {
            let [t, u] = [k - 1, k].map(|k| k as f32 / steps as f32);
            let now = ring(u);
            let (low, up) = (level(&last, y + t * high), level(&now, y + u * high));
            self.m.loft(&plan, &low, &up, self.face);
            last = now;
        }
        for (t, u) in [(0.0, 0.45), (0.45, 0.75), (0.75, 1.0)] {
            self.m.volume(
                &outline::scaled_about(&ring(u), 0.94),
                y + t * high,
                y + u * high,
            );
        }
        self.m.volume(&outline::scaled(&plan, 0.9, 0.9), 0.0, y);
        // The outer edge carries light, and the upright one a spine.
        let far = if side > 0.0 { 0 } else { plan.len() / 2 };
        for k in 0..16 {
            let [a, b] = [k, k + 1].map(|k| {
                let t = k as f32 / 16.0;
                let [x, z] = ring(t)[far];
                [x - side * 0.05, y + t * high, z]
            });
            self.m.beam(a, b, 0.45, [-side, 0.0, 0.0], WHITE);
        }
        let spine = outline::moved(&outline::rect(1.6, d * 0.42), side * (w * 0.5 - 0.5), 0.0);
        let top = y + high;
        self.m.wall(&spine, 0.0, top + 6.0, self.wall);
        self.m.sheet(&spine, top + 6.0, true, DARK);
        self.m.roof(&last, top, 1.0, self.floor(), self.trim);
        self.mast([side * (w * 0.5 - 0.5), 0.0], top + 6.0, 8.0);
    }

    /// A slim waist: glass inside a net of straight tubes that lean both ways.
    pub(super) fn waist(&mut self) {
        let r = (self.w.min(self.d) * 0.5 - 1.2).min(12.5);
        let base = outline::round(self.w - 1.6, self.d - 1.6, 4.0);
        let y = self.base(&base, 1, false);
        let plan = outline::oval(2.0 * r, 2.0 * r, 1.0, 24);
        self.terrace_on(&base, y, std::slice::from_ref(&plan));
        let steps = (self.floors() / 2.0).round().max(5.0) as u32;
        let high = steps as f32 * 2.0 * self.storey();
        let size = |t: f32| {
            let s = (t - 0.60) / 0.60;
            0.56 + 0.44 * s * s
        };
        let mut last = outline::scaled(&plan, size(0.0) * 0.80, size(0.0) * 0.80);
        for k in 1..=steps {
            let [t, u] = [k - 1, k].map(|k| k as f32 / steps as f32);
            let now = outline::scaled(&plan, size(u) * 0.80, size(u) * 0.80);
            self.m.loft(
                &plan,
                &level(&last, y + t * high),
                &level(&now, y + u * high),
                self.face,
            );
            last = now;
        }
        self.m
            .volume(&outline::scaled(&plan, 0.62, 0.62), 0.0, y + high);
        let count = 12;
        let parts = 9;
        for way in [-1.0, 1.0] {
            for i in 0..count {
                let at = |k: u32| {
                    let t = k as f32 / parts as f32;
                    let a = TAU * i as f32 / count as f32 + way * 1.9 * t;
                    let (s, c) = a.sin_cos();
                    let r = r * size(t) * if way > 0.0 { 1.0 } else { 0.97 };
                    ([s * r, y + t * high, c * r], [s, 0.0, c])
                };
                for k in 0..parts {
                    let ((a, out), (b, _)) = (at(k), at(k + 1));
                    self.m.beam(a, b, 0.42, out, self.wall);
                }
            }
        }
        // Rings, two of them lit.
        for k in 1..=5 {
            let t = k as f32 / 5.0;
            let ring = r * size(t);
            let at = y + t * high;
            let band = [
                [ring - 0.2, at - 0.4],
                [ring + 0.35, at - 0.4],
                [ring + 0.35, at],
                [ring - 0.2, at],
            ];
            let cover = if k % 2 == 0 { GOLD } else { self.trim };
            self.m.lathe([0.0, 0.0], &band, 24, cover);
        }
        let top = y + high;
        let disc = [
            [r * size(1.0) * 0.8, top],
            [r * 0.92, top + 1.6],
            [r * 0.92, top + 2.4],
        ];
        self.m.lathe([0.0, 0.0], &disc, 24, self.trim);
        let plate = outline::oval(1.84 * r, 1.84 * r, 1.0, 24);
        self.m.roof(&plate, top + 2.4, 1.0, DECK, self.trim);
        self.m
            .garden(&plate, top + 2.45, self.seed, &[outline::rect(4.0, 4.0)]);
        self.mast([0.0, 0.0], top + 2.4, (128.0 - top).clamp(4.0, 16.0));
    }

    /// A round tower with a garden that winds up around it.
    pub(super) fn swirl(&mut self) {
        let (w, d) = (self.w - 4.6, self.d - 4.6);
        let d = d.min(w * 1.1);
        let plan = outline::oval(w, d, 1.2, 28);
        let y = self.hall(&plan, 0.0);
        let floors = u32::from(self.b.floors);
        let storey = self.storey();
        let top = y + floors as f32 * storey;
        self.m.wall(&plan, y, top, self.face);
        self.m.volume(&outline::scaled(&plan, 1.0, 1.0), 0.0, top);
        let turns = if self.pick(140, 2) == 0 { 1.0 } else { -1.0 };
        for k in 1..=floors {
            let phase = turns * k as f32 * 0.42;
            let at = y + k as f32 * storey;
            let out: Vec<f32> = (0..plan.len())
                .map(|i| {
                    let a = TAU * i as f32 / plan.len() as f32;
                    0.35 + 2.1 * (0.5 + 0.5 * (a - phase).cos()).powi(2)
                })
                .collect();
            self.ripple(&plan, &out, at, self.wall);
            // Plants grow where the ledge is wide.
            for i in (0..plan.len()).step_by(2) {
                if out[i] > 1.7 && self.pick(150 + k * 31 + i as u32, 5) > 0 {
                    let way = outline::outward(&plan, i);
                    let p = [
                        plan[i][0] + way[0] * out[i] * 0.55,
                        plan[i][1] + way[1] * out[i] * 0.55,
                    ];
                    let turn = way[0].atan2(way[1]);
                    self.m
                        .hedge([p[0], at, p[1]], [1.2, 0.36, 0.42], turn, i as u32 + k);
                    if i % 4 == 0 && k % 2 == 0 {
                        self.m.tree([p[0], at + 0.2, p[1]], 2.9, 1.1);
                    }
                }
            }
        }
        self.m.roof(&plan, top, 1.2, TURF, self.trim);
        self.m.garden(&plan, top + 0.05, self.seed, &[]);
        self.machines(&outline::grown(&plan, -3.2), top);
    }

    /// A floor that reaches out by another distance at every corner: its slab,
    /// its underside and its rail.
    pub(super) fn ripple(&mut self, o: &[Point], out: &[f32], y: f32, rail: Cover) {
        let line = |more: f32| -> Outline {
            let n = o.len();
            (0..n)
                .map(|i| {
                    let (a, b) = (outline::outward(o, (i + n - 1) % n), outline::outward(o, i));
                    let sum = [a[0] + b[0], a[1] + b[1]];
                    let fit = (1.0 + a[0] * b[0] + a[1] * b[1]).max(0.6);
                    let by = out[i] + more;
                    [o[i][0] + sum[0] / fit * by, o[i][1] + sum[1] / fit * by]
                })
                .collect()
        };
        let edge = line(0.0);
        self.m.slab(o, &edge, [y - 0.24, y + 0.04], PALE);
        let rim = line(-0.06);
        if self.m.corners() < 10_500 {
            self.m.wall(&rim, y + 0.04, y + 0.90, rail);
            let cap = Cover::METAL.colour(0x32363B);
            self.m.wall(&rim, y + 0.90, y + 0.98, cap);
        } else {
            self.m.wall(&rim, y + 0.04, y + 0.95, rail);
        }
    }
}
