//! The upper part of a tower crane, which turns with the presentation clock: it takes
//! a load up through an opening in the floor that is being built, swings it round, lets
//! it down beside the opening and comes back. Nothing leaves the nets.
use crate::{
    camera::{Vec3, sub},
    models::Country,
    scene::{Aabb, Pickable},
    traffic::{Driven, Livery, smooth},
    vehicles::Vehicle,
};
use std::f32::consts::{PI, TAU};

/// Between the directions that are tried.
const STEP: f32 = TAU / 48.0;
/// How far back from the middle of its side the place for loads may lie. It is nearer to
/// the opening then, and the crane turns less.
const SHIFTS: [f32; 4] = [0.0, 0.55, 1.1, 1.65];
/// Seconds from one load to the next. A building stands within half a minute, and a
/// crane shows what it does in that time. The presentation clock runs in hours, which
/// three times any whole number of rounds fill.
const ROUND: f32 = 15.0;
/// How far under the floor a load is out of sight.
const BELOW: f32 = 9.0;
/// Metres between the ring and what turns on it.
pub const GAP: f32 = 0.02;
/// From the ring: the lowest edge of a jib, its end, and that of the arm behind.
const JIB: f32 = 1.2;
const REACH: f32 = 32.2;
const TAIL: f32 = 11.7;
/// How near the runner comes to the mast, and how far it goes.
const RUNS: [f32; 2] = [2.8, 30.0];
/// The boom that rises: its hinge before the mast and above the ring, its length, and
/// how far above its lower edge the ropes leave it.
const HINGE: [f32; 2] = [1.3, 1.5];
const BOOM: f32 = 34.45;
const TIP: f32 = 0.64;
/// The top of the frame that holds the boom, and where on the boom the ropes end.
const FRAME: [f32; 2] = [-3.35, 8.65];
const HELD: [f32; 2] = [32.5, 1.2];
/// Metres of rope in one model, and from the hook up to where they end.
const ROPE: f32 = 4.0;
const BLOCK: f32 = 1.15;

/// How it may turn without hitting a neighbour.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Way {
    /// Radians from the south toward the east where it takes loads, and from there on
    /// to where it leaves them.
    start: f32,
    swing: f32,
    /// With a boom that rises. Where a jib would hit a neighbour every country has one.
    boom: bool,
    /// The sides of the building that the opening and the place for loads are on.
    sides: [f32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tower {
    /// The middle of what turns.
    pub at: Vec3,
    pub country: Country,
    /// The middle of the building, where most of them stand.
    pub middle: Vec3,
    /// The opening in the floor, and where loads are left. They lie on two sides of the
    /// middle, one along each.
    pub from: Vec3,
    pub to: Vec3,
    /// Tells it from others.
    pub own: u32,
    /// Something is still being built.
    pub works: bool,
    pub way: Way,
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// The way from one direction to another by the shorter side.
fn shorter(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

impl Tower {
    /// Whether the country's cranes have a boom that rises, for the narrow lots of its
    /// towns, and not a jib.
    pub fn rises(country: Country) -> bool {
        matches!(country, Country::Japan | Country::Singapore)
    }

    /// Where a place lies from the mast: the direction and how far.
    fn toward(&self, place: Vec3) -> (f32, f32) {
        let [x, _, z] = sub(place, self.at);
        (x.atan2(z), x.hypot(z).clamp(RUNS[0], RUNS[1]))
    }

    fn livery(&self) -> Livery {
        let (paint, band) = match self.country {
            Country::China => (0xEDB01C, 0xC4261D),
            Country::Japan => (0xF0EEE6, 0xC63A2E),
            Country::Korea => (0xE06A28, 0xF2F3F0),
            Country::Singapore => (0xF0F2F2, 0x2C6FB0),
        };
        Livery { paint, band }
    }

    /// The rise of a boom whose ropes hang this far from the mast.
    fn rise(out: f32) -> f32 {
        let mut rise = 1.0_f32;
        for _ in 0..3 {
            rise = ((out - HINGE[0] + TIP * rise.sin()) / BOOM)
                .clamp(0.05, 0.98)
                .acos();
        }
        rise
    }

    /// Find a way to turn that keeps clear of these buildings and of the masts of other
    /// cranes, with a boom if a jib has none.
    pub fn clear_of(&mut self, all: &[Pickable], others: &[Vec3]) {
        let masts = others.iter().filter(|o| **o != self.at);
        let masts = masts.map(|&[x, y, z]| Aabb {
            min: [x - 0.9, 0.0, z - 0.9],
            max: [x + 0.9, y + JIB, z + 0.9],
        });
        let [x, y, z] = self.at;
        let near = |b: &Aabb| {
            let away = |a: usize, v: f32| (b.min[a] - v).max(v - b.max[a]).max(0.0);
            b.max[1] > y - 0.8 && away(0, x).hypot(away(2, z)) < REACH + 1.5
        };
        let all = all.iter().map(|p| p.bounds).chain(masts);
        let near: Vec<_> = all.filter(near).collect();
        let sides = [self.from, self.to].map(|place| {
            let [dx, _, dz] = sub(place, self.middle);
            dx.atan2(dz)
        });
        let (start, _) = self.toward(self.from);
        let (s, c) = sides[0].sin_cos();
        let mut best: Option<(u32, Self)> = None;
        for boom in [false, true]
            .into_iter()
            .filter(|b| *b || !Self::rises(self.country))
        {
            for back in SHIFTS {
                let to = [self.to[0] + s * back, self.to[1], self.to[2] + c * back];
                let (end, _) = self.toward(to);
                let swing = shorter(start, end);
                let own = Self {
                    to,
                    way: Way {
                        start,
                        swing,
                        boom,
                        sides,
                    },
                    ..*self
                };
                let count = (swing.abs() / STEP).ceil().max(1.0) as u32;
                let turns = (0..=count).map(|k| start + swing * k as f32 / count as f32);
                let hits = turns.map(|turn| own.hits(&near, turn)).sum();
                if hits == 0 {
                    *self = own;
                    return;
                }
                if best.is_none_or(|(least, _)| hits < least) {
                    best = Some((hits, own));
                }
            }
        }
        // Between towers on every side it brushes them where it does so least.
        if let Some((_, own)) = best {
            *self = own;
        }
    }

    /// How much of it is in the way of these in one direction.
    fn hits(&self, near: &[Aabb], turn: f32) -> u32 {
        let boom = self.way.boom;
        let (_, a) = self.toward(self.from);
        let (_, b) = self.toward(self.to);
        let out = a.max(b);
        let (reach, tail) = if boom {
            (out + 1.5, 8.0)
        } else {
            (REACH, TAIL)
        };
        let slope = Self::rise(out).tan();
        let [x, y, z] = self.at;
        // The least height of it so many metres out.
        let low = |out: f32| match out {
            0.0.. if boom => y + HINGE[1] + (out - HINGE[0]).max(0.0) * slope - 0.6,
            0.0.. => y + JIB - 0.4,
            _ => y - 0.8,
        };
        let (s, c) = turn.sin_cos();
        let parts = ((reach + tail) / 1.5).ceil() as u32;
        let blocked = |part: &u32| {
            let out = mix(-tail, reach, *part as f32 / parts as f32);
            let at = [x + s * out, 0.0, z + c * out];
            near.iter().any(|b| {
                let inside = |a: usize| b.min[a] - 1.3 < at[a] && at[a] < b.max[a] + 1.3;
                b.max[1] >= low(out) && inside(0) && inside(2)
            })
        };
        (0..=parts).filter(blocked).count() as u32
    }

    /// Everything of it, wherever it turns.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let [x, y, z] = self.at;
        let reach = REACH + 4.0;
        let low = self.to[1] - BELOW;
        (
            [x - reach, low - 1.0, z - reach],
            [x + reach, y + 38.0, z + reach],
        )
    }

    /// What the country lifts, and metres from the hook down to its foot.
    fn load(&self, round: u32) -> (Vehicle, f32) {
        match (self.country, (round + self.own) % 3) {
            (Country::Japan, _) => (Vehicle::Girder, 2.3),
            (Country::Singapore, _) => (Vehicle::Room, 6.2),
            (Country::Korea, 0 | 1) | (Country::China, 0) => (Vehicle::Skip, 2.5),
            _ => (Vehicle::Rebar, 2.0),
        }
    }

    /// Its parts at one moment.
    pub fn at(&self, clock: f32, out: &mut Vec<Driven>) {
        let own = (self.own % 60) as f32;
        let time = (clock + own).rem_euclid(3600.0);
        let (round, t) = ((time / ROUND) as u32, time % ROUND);
        let Way {
            start,
            swing,
            boom,
            sides: [side, last],
        } = self.way;
        let phase = |from: f32, to: f32| smooth((t - from) / (to - from));
        // How far it has turned, and how high the hook is between down and up.
        let (over, up) = if self.works {
            (
                phase(4.0, 7.2) - phase(10.2, 13.0),
                phase(0.3, 4.2) - phase(6.8, 9.0) + phase(9.4, 10.6) - phase(12.6, 15.0),
            )
        } else {
            (1.0, 1.0)
        };
        let (_, near) = self.toward(self.from);
        let (_, far) = self.toward(self.to);
        let reach = mix(near, far, over);
        let turn = start + swing * over;
        let (s, c) = turn.sin_cos();
        let forward = [s, 0.0, c];
        let [x, y, z] = self.at;
        let from_mast = |out: f32, high: f32| [x + s * out, y + high, z + c * out];
        let livery = self.livery();
        let mut put = |vehicle, position, forward, up, size| {
            out.push(Driven {
                vehicle,
                livery,
                position,
                forward,
                up,
                size,
            });
        };
        const UP: Vec3 = [0.0, 1.0, 0.0];
        let top = if boom {
            let rise = Self::rise(reach);
            let (sin, cos) = rise.sin_cos();
            put(Vehicle::Luffer, self.at, forward, UP, 1.0);
            let along = [s * cos, sin, c * cos];
            let above = [-s * sin, cos, -c * sin];
            let hinge = from_mast(HINGE[0], HINGE[1]);
            put(Vehicle::Boom, hinge, along, above, 1.0);
            // A place on the boom, along it and above its lower edge.
            let on = |[long, high]: [f32; 2]| {
                [
                    HINGE[0] + long * cos - high * sin,
                    HINGE[1] + long * sin + high * cos,
                ]
            };
            let held = on(HELD);
            let [dx, dy] = [held[0] - FRAME[0], held[1] - FRAME[1]];
            let long = dx.hypot(dy);
            let way = [s * dx / long, dy / long, c * dx / long];
            let side = [-s * dy / long, dx / long, -c * dy / long];
            let count = (long / ROPE).ceil();
            let size = long / count / ROPE;
            for k in 0..count as u32 {
                let t = k as f32 / count;
                let at = from_mast(FRAME[0] + dx * t, FRAME[1] + dy * t);
                put(Vehicle::Rope, at, side, way, size);
            }
            let [out, high] = on([BOOM, TIP]);
            from_mast(out, high)
        } else {
            let upper = match self.country {
                Country::Korea => Vehicle::FlatTop,
                _ => Vehicle::Saddle,
            };
            put(upper, self.at, forward, UP, 1.0);
            let runner = from_mast(reach, JIB - 0.5);
            put(Vehicle::Runner, runner, forward, UP, 1.0);
            from_mast(reach, JIB - 0.38)
        };
        // Loads lie along the walls of the building, and turn from one to the other.
        let along = |t: f32| {
            let (s, c) = (side + shorter(side, last) * t + PI / 2.0).sin_cos();
            [s, 0.0, c]
        };
        let (load, deep) = self.load(round);
        let floor = self.to[1];
        let foot = if over > 0.5 { floor } else { floor - BELOW };
        let high = (floor + 5.0 + deep).min(top[1] - BLOCK - 1.5);
        let hook = mix((foot + deep).min(high), high, up);
        let hangs = [top[0], hook, top[2]];
        put(Vehicle::Hook, hangs, forward, UP, 1.0);
        let long = top[1] - hook - BLOCK;
        let count = (long / ROPE).ceil().max(1.0);
        for k in 0..count as u32 {
            let y = hook + BLOCK + long * k as f32 / count;
            let size = long / count / ROPE;
            put(Vehicle::Rope, [top[0], y, top[2]], forward, UP, size);
        }
        if !self.works {
            return;
        }
        let hatch = match self.country {
            Country::Singapore => Vehicle::WideOpening,
            _ => Vehicle::Opening,
        };
        put(hatch, self.from, along(0.0), UP, 1.0);
        if t < 9.2 {
            put(load, [top[0], hook - deep, top[2]], along(over), UP, 1.0);
        }
        // What was left on the floor makes room for the next only when that is there.
        let left = if t < 9.2 { round + 2 } else { round };
        if !(8.4..9.2).contains(&t) {
            put(self.load(left).0, self.to, along(1.0), UP, 1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Twelve metres wide, with the free part of its floor at the back.
    fn tower(country: Country) -> Tower {
        Tower {
            at: [100.0, 40.0, 100.0],
            country,
            middle: [100.0, 0.0, 100.0],
            from: [100.0, 20.0, 97.0],
            to: [97.0, 20.0, 100.0],
            own: 0,
            works: true,
            way: Way::default(),
        }
    }

    fn house(min: Vec3, max: Vec3) -> Pickable {
        Pickable {
            bounds: Aabb { min, max },
            cell: game_core::grid::Cell::new(1, 1).unwrap(),
            lots: Vec::new(),
            parts: 0..0,
        }
    }

    fn parts(tower: &Tower, clock: f32) -> Vec<Driven> {
        let mut out = Vec::new();
        tower.at(clock, &mut out);
        out
    }

    #[test]
    fn a_load_comes_up_through_the_floor_and_never_leaves_it() {
        for country in Country::ALL {
            let mut crane = tower(country);
            crane.clear_of(&[], &[]);
            let turned = crane.way.swing.abs();
            assert!((turned - PI / 2.0).abs() < 0.1, "{country:?} {turned}");
            let hook = |clock: f32| {
                let all = parts(&crane, clock);
                let hook = all.iter().find(|d| d.vehicle == Vehicle::Hook);
                hook.unwrap().position
            };
            // From out of sight to well above the workers, and down to the floor.
            let (_, deep) = crane.load(0);
            assert!(hook(0.0)[1] + BLOCK < 20.0, "{country:?}");
            assert!(hook(4.2)[1] - deep > 23.0, "{country:?}");
            assert!((hook(9.1)[1] - deep - 20.0).abs() < 0.1, "{country:?}");
            let mut before = hook(0.0);
            for k in 0..=1_250 {
                let clock = k as f32 * 0.05;
                let now = hook(clock);
                let [x, y, z] = sub(now, before);
                assert!(x.hypot(y).hypot(z) < 0.6, "{country:?} {clock}");
                before = now;
                // Loads reach 3.2 m to each side of the hook.
                for d in parts(&crane, clock) {
                    if !(Vehicle::Rebar..=Vehicle::Room).contains(&d.vehicle) {
                        continue;
                    }
                    for end in [-3.2, 3.2] {
                        for a in [0, 2] {
                            let away = d.position[a] + d.forward[a] * end - 100.0;
                            assert!(away.abs() < 6.0, "{country:?} {clock} {away}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn it_keeps_clear_of_towers_with_a_shorter_way_or_a_boom() {
        let with = |all: &[Pickable], masts: &[Vec3]| {
            let mut crane = tower(Country::China);
            crane.clear_of(all, masts);
            crane.way
        };
        let free = with(&[], &[]);
        assert!(!free.boom);
        // One stands where it would stop, 25 m away: it stops a little earlier.
        let at = |turn: f32| [100.0 + 25.0 * turn.sin(), 100.0 + 25.0 * turn.cos()];
        let near =
            |[x, z]: [f32; 2], high: f32| house([x - 1.5, 0.0, z - 1.5], [x + 1.5, high, z + 1.5]);
        let last = at(free.start + free.swing);
        let less = with(&[near(last, 80.0)], &[]);
        assert!(!less.boom, "{less:?}");
        assert!(less.swing.abs() < free.swing.abs() - 0.1, "{less:?}");
        // A low one is no matter.
        assert_eq!(with(&[near(last, 30.0)], &[]), free);
        // The mast of a taller crane is in the way, and its own is not.
        let own = tower(Country::China).at;
        assert_eq!(with(&[], &[own]), free);
        assert_ne!(with(&[], &[own, [last[0], 60.0, last[1]]]), free);
        // Where no jib can pass, a boom turns all the same.
        let between = with(&[near(at(free.start + free.swing / 2.0), 80.0)], &[]);
        assert!(between.boom);
        assert_eq!(between.swing, free.swing);
        // Not even that has room here, but it works.
        let row = |x: f32| house([x, 0.0, 60.0], [x + 10.0, 90.0, 140.0]);
        assert_ne!(with(&[row(80.0), row(110.0)], &[]).swing, 0.0);
    }

    #[test]
    fn every_part_stays_within_its_bounds() {
        for country in Country::ALL {
            let mut crane = tower(country);
            crane.clear_of(&[], &[]);
            let (min, max) = crane.bounds();
            for k in 0..60 {
                for d in parts(&crane, k as f32) {
                    let inside = (0..3).all(|a| (min[a]..max[a]).contains(&d.position[a]));
                    assert!(inside, "{country:?} {d:?}");
                    let along: f32 = (0..3).map(|a| d.forward[a] * d.up[a]).sum();
                    assert!(along.abs() < 1e-4, "{country:?} {d:?}");
                }
            }
        }
    }
}
