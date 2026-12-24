//! The upper part of a tower crane, which turns with the presentation clock: it takes
//! a load from the yard, swings it over the building, lets it down and comes back.
use crate::{
    camera::{Vec3, sub},
    models::Country,
    scene::{Aabb, Pickable},
    traffic::{Driven, Livery, smooth},
    vehicles::Vehicle,
};
use std::f32::consts::{PI, TAU};

/// Seconds from one load to the next. The presentation clock runs in hours, which
/// whole rounds fill.
const ROUND: f32 = 60.0;
/// Metres between the ring and what turns on it.
pub const GAP: f32 = 0.02;
/// From the ring: the lowest edge of a jib, its end, and that of the arm behind.
const JIB: f32 = 1.2;
const REACH: f32 = 32.2;
const TAIL: f32 = 11.7;
/// How near the runner comes to the mast, and how far it goes.
const RUNS: [f32; 2] = [5.0, 30.0];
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
    /// Nothing to do: it stands and waits.
    waits: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tower {
    /// The middle of what turns.
    pub at: Vec3,
    pub country: Country,
    /// Where loads lie, and the floor that they are for.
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

    /// Find a way to turn that keeps clear of these buildings and of the masts of
    /// other cranes, which stand where these turn.
    pub fn clear_of(&mut self, all: &[Pickable], others: &[Vec3]) {
        let (start, near) = self.toward(self.from);
        let (end, far) = self.toward(self.to);
        let rises = Self::rises(self.country);
        let slope = Self::rise(near.max(far)).tan();
        let (reach, tail) = if rises {
            (near.max(far) + 1.5, 8.0)
        } else {
            (REACH, TAIL)
        };
        let [x, y, z] = self.at;
        // The least height of it so many metres out.
        let low = |out: f32| match out {
            0.0.. if rises => y + HINGE[1] + (out - HINGE[0]).max(0.0) * slope - 0.6,
            0.0.. => y + JIB - 0.4,
            _ => y - 0.8,
        };
        let masts = others.iter().filter(|o| **o != self.at);
        let masts = masts.map(|&[x, y, z]| Aabb {
            min: [x - 0.9, 0.0, z - 0.9],
            max: [x + 0.9, y + JIB, z + 0.9],
        });
        let close: Vec<_> = all
            .iter()
            .map(|p| p.bounds)
            .chain(masts)
            .filter(|b| {
                let away = |a: usize, v: f32| (b.min[a] - v).max(v - b.max[a]).max(0.0);
                b.max[1] > y - 0.8 && away(0, x).hypot(away(2, z)) < reach + 1.5
            })
            .collect();
        let free = |turn: f32| {
            let (s, c) = turn.sin_cos();
            let steps = ((reach + tail) / 1.5).ceil() as u32;
            (0..=steps).all(|k| {
                let out = mix(-tail, reach, k as f32 / steps as f32);
                let at = [x + s * out, z + c * out];
                close.iter().all(|b| {
                    let over = b.max[1] < low(out);
                    let inside = |a: usize, v: f32| b.min[a] - 1.3 < v && v < b.max[a] + 1.3;
                    over || !(inside(0, at[0]) && inside(2, at[1]))
                })
            })
        };
        let short = shorter(start, end);
        let long = short - TAU * short.signum();
        let swings = [short, long];
        let way = swings.into_iter().find(|swing| {
            let steps = (swing.abs() / 0.09).ceil().max(1.0) as u32;
            (0..=steps).all(|k| free(start + swing * k as f32 / steps as f32))
        });
        self.way = match way {
            Some(swing) => Way {
                start,
                swing,
                waits: !self.works,
            },
            None => {
                let turns = (0..48).map(|k| end + k as f32 * TAU / 48.0);
                Way {
                    start: turns.clone().find(|&t| free(t)).unwrap_or(end),
                    swing: 0.0,
                    waits: true,
                }
            }
        };
    }

    /// Everything of it, wherever it turns.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let [x, y, z] = self.at;
        let reach = REACH + 4.0;
        let low = self.from[1].min(self.to[1]);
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
            waits,
        } = self.way;
        let phase = |from: f32, long: f32| smooth((t - from) / long);
        // How far it has turned, and how high the hook is between down and up.
        let (over, up) = if waits {
            (0.0, 1.0)
        } else {
            (
                phase(13.0, 13.0) - phase(43.0, 11.0),
                phase(4.0, 9.0) - phase(26.0, 8.0) + phase(38.0, 5.0) - phase(54.0, 6.0),
            )
        };
        let (_, near) = self.toward(self.from);
        let (_, far) = self.toward(self.to);
        let reach = if waits { far } else { mix(near, far, over) };
        // It stirs a little in the wind while it waits.
        let turn = start
            + swing * over
            + if waits {
                0.02 * (t * TAU / ROUND).sin()
            } else {
                0.0
            };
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
        let top = if Self::rises(self.country) {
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
        let (load, deep) = self.load(round);
        let floor = mix(self.from[1], self.to[1], if over > 0.5 { 1.0 } else { 0.0 });
        let high = (self.from[1].max(self.to[1]) + 5.0 + deep).min(top[1] - BLOCK - 1.5);
        let hook = mix((floor + deep).min(high), high, up);
        let hangs = [top[0], hook, top[2]];
        put(Vehicle::Hook, hangs, forward, UP, 1.0);
        let long = top[1] - hook - BLOCK;
        let count = (long / ROPE).ceil().max(1.0);
        for k in 0..count as u32 {
            let y = hook + BLOCK + long * k as f32 / count;
            let size = long / count / ROPE;
            put(Vehicle::Rope, [top[0], y, top[2]], forward, UP, size);
        }
        if !waits && t < 36.0 {
            put(load, [top[0], hook - deep, top[2]], forward, UP, 1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tower(country: Country) -> Tower {
        Tower {
            at: [100.0, 40.0, 100.0],
            country,
            from: [108.0, 0.0, 92.0],
            to: [102.0, 20.0, 115.0],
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
    fn a_load_goes_from_the_yard_to_the_floor_and_nothing_jumps() {
        for country in Country::ALL {
            let mut own = tower(country);
            own.clear_of(&[], &[]);
            assert!(!own.way.waits);
            let find = |clock: f32, v: Vehicle| {
                let all = parts(&own, clock);
                all.into_iter().find(|d| d.vehicle == v).map(|d| d.position)
            };
            let (load, _) = own.load(0);
            let near = |a: Vec3, b: Vec3| {
                let [x, y, z] = sub(a, b);
                x.hypot(z) < 0.6 && y.abs() < 0.2
            };
            let first = find(1.0, load).unwrap();
            assert!(near(first, own.from), "{country:?} {first:?}");
            let last = find(35.0, load).unwrap();
            assert!(near(last, own.to), "{country:?} {last:?}");
            assert_eq!(find(37.0, load), None, "{country:?}");
            let mut before = find(0.0, Vehicle::Hook).unwrap();
            for k in 1..=1_250 {
                let hook = find(k as f32 * 0.05, Vehicle::Hook).unwrap();
                let [x, y, z] = sub(hook, before);
                assert!(x.hypot(y).hypot(z) < 0.6, "{country:?} {k}");
                before = hook;
            }
        }
    }

    #[test]
    fn it_turns_the_other_way_round_a_tower_or_waits() {
        let mut own = tower(Country::China);
        own.clear_of(&[], &[]);
        let short = own.way.swing;
        // One stands where the short way passes. The arm behind passes it as well.
        let middle = own.way.start + short / 2.0;
        let at = [100.0 + 25.0 * middle.sin(), 100.0 + 25.0 * middle.cos()];
        let near = house(
            [at[0] - 4.0, 0.0, at[1] - 4.0],
            [at[0] + 4.0, 80.0, at[1] + 4.0],
        );
        own.clear_of(std::slice::from_ref(&near), &[]);
        assert!(own.way.swing * short < 0.0, "{:?}", own.way);
        assert!(!own.way.waits);
        // A low one is no matter.
        let mut low = near;
        low.bounds.max[1] = 30.0;
        own.clear_of(&[low], &[]);
        assert_eq!(own.way.swing, short);
        // The mast of a taller crane is in the way, and its own is not.
        let other = [at[0], 60.0, at[1]];
        own.clear_of(&[], &[own.at, other]);
        assert!(own.way.swing * short < 0.0, "{:?}", own.way);
        // Between tall neighbours it stands still.
        let row = |x: f32| house([x, 0.0, 60.0], [x + 10.0, 90.0, 140.0]);
        own.clear_of(&[row(80.0), row(112.0)], &[]);
        assert!(own.way.waits);
        let still = parts(&own, 20.0);
        assert!(still.iter().all(|d| d.vehicle != own.load(0).0));
    }

    #[test]
    fn every_part_stays_within_its_bounds() {
        for country in Country::ALL {
            let mut own = tower(country);
            own.clear_of(&[], &[]);
            let (min, max) = own.bounds();
            for k in 0..60 {
                for d in parts(&own, k as f32) {
                    let inside = (0..3).all(|a| (min[a]..max[a]).contains(&d.position[a]));
                    assert!(inside, "{country:?} {d:?}");
                    let along: f32 = (0..3).map(|a| d.forward[a] * d.up[a]).sum();
                    assert!(along.abs() < 1e-4, "{country:?} {d:?}");
                }
            }
        }
    }
}
