//! Houses of flats that differ in outline and not only in colour.
use super::{DECK, PALE, TURF, Work, perimeter};
use crate::buildings::{
    mason::Cover,
    outline::{self, Outline, Point},
    skin::Skin,
};

const SLAT_RAIL: Cover = Cover::SLAT.colour(0x4A6365);

impl Work<'_> {
    /// Balconies that swell and shrink from floor to floor, like hills.
    pub(super) fn wave(&mut self) {
        let (w, d) = (self.w - 5.0, (self.d - 5.0).min(self.w * 0.95));
        let o = outline::soft(w, d, [w.min(d) * 0.3; 4], 4);
        // More corners along the sides, so that the waves can bend there.
        let o = finer(&o, 2.6);
        let y = self.doorstep(&o);
        let floors = u32::from(self.b.floors);
        let top = y + floors as f32 * 3.0;
        self.m.wall(&o, y, top, self.face);
        self.m.volume(&outline::grown(&o, 0.6), 0.0, top);
        let whole = perimeter(&o);
        let mut along = 0.0;
        let places: Vec<f32> = (0..o.len())
            .map(|i| {
                let at = along / whole * std::f32::consts::TAU;
                along += outline::length(o[i], o[(i + 1) % o.len()]);
                at
            })
            .collect();
        let shift = self.pick(160, 7) as f32;
        let rail = [self.wall, Cover::SLAT.colour(0x7A5A40), SLAT_RAIL][self.pick(161, 3) as usize];
        for k in 0..=floors {
            let t = k as f32;
            let out: Vec<f32> = places
                .iter()
                .map(|a| {
                    let one = (a * 3.0 + shift + 1.1 * (t * 0.23).sin()).sin();
                    let two = (a * 5.0 - t * 0.31).sin();
                    1.15 + 0.62 * one * (t * 0.27 + shift).cos() + 0.36 * two
                })
                .collect();
            self.ripple(&o, &out, y + t * 3.0, rail);
        }
        self.m.roof(&o, top, 1.0, DECK, self.wall);
        let small = outline::grown(&o, -2.6);
        self.m.wall(&small, top, top + 3.4, self.face);
        self.m.belt(&small, 0.9, top + 3.3, top + 3.6, PALE);
        self.m.sheet(&small, top + 3.6, true, self.floor());
        self.m
            .garden(&o, top + 0.05, self.seed, std::slice::from_ref(&small));
        self.machines(&outline::grown(&small, -0.6), top + 3.6);
    }

    /// Blocks of a few floors that slide over each other, each with a garden on
    /// what the next one leaves free.
    pub(super) fn shift(&mut self) {
        let (w, d) = (self.w - 5.4, (self.d - 4.6).min(17.0));
        let foot = outline::rect(w, d);
        let mut y = self.doorstep(&foot);
        let mut left = u32::from(self.b.floors);
        let mut below: Option<Outline> = Some(foot);
        let second = self.b.stuff.cover().accent();
        for k in 0.. {
            if left == 0 {
                break;
            }
            let floors = (3 + self.pick(170 + k, 2)).min(left);
            let floors = if left - floors < 2 { left } else { floors };
            let side = if (k + self.pick(171, 2)).is_multiple_of(2) {
                1.0
            } else {
                -1.0
            };
            let o = outline::moved(&outline::rect(w, d), side * 1.5, -side * 0.5);
            if let Some(below) = below {
                let green = Cover::GRASS.colour(0x64814A);
                self.m.sheet(&below, y + 0.02, true, green);
            }
            let top = y + floors as f32 * 3.0;
            self.m.sheet(&o, y, false, PALE.open(140));
            let bare = if k % 2 == 0 { self.wall } else { second };
            self.m.wall(&o, y, top, bare.skin(self.b.skin));
            self.m.volume(&o, y, top);
            // A frame around each block.
            self.m.belt(&o, 0.35, y - 0.05, y + 0.35, bare);
            self.m.belt(&o, 0.35, top - 0.35, top + 0.05, bare);
            let front = [side * 1.5 - w * 0.5, side * 1.5 + w * 0.5];
            let z = d * 0.5 - side * 0.5;
            let bays = (w / 5.2).round().max(2.0) as u32;
            for b in 0..bays {
                if (b + k) % 3 == 2 {
                    continue;
                }
                let part = |b: f32| front[0] + (front[1] - front[0]) * b / bays as f32;
                let (from, to) = (part(b as f32) + 0.5, part(b as f32 + 1.0) - 0.5);
                self.balconies([from, z], [to, z], y, floors, 1.3);
                let back = -d * 0.5 - side * 0.5;
                self.balconies([to, back], [from, back], y, floors, 0.9);
            }
            below = Some(o);
            y = top;
            left -= floors;
        }
        let o = below.expect("it has a block");
        self.attic(&o, y);
    }

    /// Two slim slabs of unequal height with a stair of glass between them.
    pub(super) fn duo(&mut self) {
        let (w, d) = (self.w - 1.6, (self.d - 4.0).min(18.0));
        let wing = w * 0.43;
        let floors = u32::from(self.b.floors);
        let less = (floors / 5).max(1);
        let taller = self.pick(180, 2) as usize;
        let mut lowest = f32::INFINITY;
        let mut y0 = 0.0;
        for (k, side) in [-1.0, 1.0].into_iter().enumerate() {
            let own = if k == taller { floors } else { floors - less };
            let z = side * 0.9;
            let o = outline::moved(&outline::rect(wing, d - 1.8), side * (w - wing) * 0.5, z);
            let y = self.doorstep(&o);
            y0 = y;
            let top = y + own as f32 * 3.0;
            self.m.wall(&o, y, top, self.face);
            self.m.volume(&o, 0.0, top);
            let x = side * (w - wing) * 0.5;
            let half = wing * 0.5;
            let front = z + (d - 1.8) * 0.5;
            // Upright blades in the second colour hold the balconies.
            for e in [-1.0, 0.0, 1.0] {
                let at = [x + e * (half - 0.2), (y + top + 2.2) * 0.5, front + 0.75];
                let tall = (top + 2.2 - y) * 0.5;
                self.m.block(at, [0.18, tall, 0.8], 0.0, false, self.trim);
            }
            for (a, b) in [(-half + 0.45, -0.25), (0.25, half - 0.45)] {
                self.balconies([x + a, front], [x + b, front], y, own, 1.45);
                let back = z - (d - 1.8) * 0.5;
                self.balconies([x + b, back], [x + a, back], y, own, 1.0);
            }
            self.coolers(&o, y, own, |a, b| a[0] == b[0]);
            self.attic(&o, top);
            lowest = lowest.min(top);
        }
        // Glass and gardens between the two.
        let gap = w - 2.0 * wing + 0.6;
        let core = outline::rect(gap, d * 0.5);
        self.m
            .wall(&core, 0.0, lowest - 1.0, self.trim.skin(Skin::Curtain));
        self.m.sheet(&core, lowest - 1.0, true, DECK);
        for k in 1..=(self.b.floors as u32 / 6) {
            let y = y0 + k as f32 * 15.0;
            if y + 4.0 > lowest {
                break;
            }
            let deck = outline::rect(gap, d * 0.86);
            self.m.belt(&deck, 0.05, y - 0.35, y, PALE);
            self.m.sheet(&deck, y, true, TURF);
            self.m
                .hedge([0.0, y, d * 0.36], [gap * 0.42, 0.45, 0.5], 0.0, k);
            self.m.tree([0.0, y, d * 0.32], 3.0, 1.1);
        }
    }

    /// Terraces that step down toward one side, green from top to foot.
    pub(super) fn cascade(&mut self) {
        let (w, d) = (self.w - 1.6, (self.d - 4.0).min(17.0));
        let side = if self.pick(190, 2) == 0 { 1.0 } else { -1.0 };
        let steps = if self.w > 25.0 { 5 } else { 4 };
        let floors = u32::from(self.b.floors).max(steps);
        let foot = outline::rect(w, d);
        let mut y = self.doorstep(&foot);
        let mut done = 0;
        let mut o = foot;
        for k in 0..steps {
            let upto = (floors as f32 * ((k + 1) as f32 / steps as f32).powf(0.85)).round() as u32;
            let own = upto.max(done + 1) - done;
            done += own;
            let wide = w * (1.0 - 0.62 * k as f32 / (steps - 1) as f32);
            let next = outline::moved(&outline::rect(wide, d), side * (w - wide) * 0.5, 0.0);
            if k > 0 {
                // Only what the next part leaves free is a terrace.
                let [x, _] = outline::centre(&o);
                let was = o[1][0] - o[0][0];
                let free = outline::rect(was - wide - 0.03, d);
                let free = outline::moved(&free, x - side * (wide + 0.03) * 0.5, 0.0);
                self.m.roof(&free, y, 1.0, TURF, self.wall);
                let pool = (k == 1 && self.w > 25.0).then(|| {
                    outline::moved(&outline::rect(1.8, d * 0.5), -side * (w * 0.5 - 1.9), 0.0)
                });
                // Nothing grows in the water.
                self.m
                    .garden(&free, y + 0.05, self.seed ^ k, pool.as_slice());
                if let Some(pool) = &pool {
                    self.m.pool(pool, y + 0.05);
                }
            }
            let top = y + own as f32 * 3.0;
            self.m.wall(&next, y, top, self.face);
            self.m.volume(&next, y, top);
            let x = side * (w - wide) * 0.5;
            let bays = (wide / 6.4).round().max(1.0) as u32;
            for b in 0..bays {
                let part = |b: f32| x - wide * 0.5 + wide * b / bays as f32;
                let (from, to) = (part(b as f32) + 0.3, part(b as f32 + 1.0) - 0.3);
                let deep = if b % 2 == 0 { 1.5 } else { 1.1 };
                self.balconies([from, d * 0.5], [to, d * 0.5], y, own, deep);
                self.balconies([to, -d * 0.5], [from, -d * 0.5], y, own, 1.1);
            }
            self.coolers(&next, y, own, |a, b| a[0] == b[0]);
            y = top;
            o = next;
        }
        self.attic(&o, y);
    }
}

/// The same outline with corners no farther apart than some metres.
fn finer(o: &[Point], step: f32) -> Outline {
    let mut out = Vec::new();
    for (i, a) in o.iter().enumerate() {
        let b = o[(i + 1) % o.len()];
        let parts = (outline::length(*a, b) / step).round().max(1.0) as u32;
        for k in 0..parts {
            let t = k as f32 / parts as f32;
            out.push([0, 1].map(|c| a[c] + (b[c] - a[c]) * t));
        }
    }
    out
}
