//! Ships that call at the harbours: the way of each between its berth and the
//! open sea, its hours, and where it is at a moment. Presentation only. Like
//! [traffic](crate::traffic), a ship has no state: its place follows from the
//! presentation clock, so it stops with the game and starts where it stopped.
//!
//! A ferry or a freighter comes in from one side of the harbour, lies at the quay
//! and leaves on the other side for the edge of the map, over deep water all the
//! way. Fishing boats go out, drift over their ground and come back.
use crate::{
    camera::{self, Vec3},
    companies::Paint,
    harbour::Harbour,
    models::{Country, Model},
    roads::Roads,
    scene::turned,
    terrain,
};
use game_core::grid::{CELL_METRES, CELLS_PER_SIDE, CHUNK_COUNT};
use simulation::Snapshot;
use std::{
    cmp::Reverse,
    collections::BinaryHeap,
    f32::consts::{FRAC_PI_3, PI, SQRT_2, TAU},
    slice,
    sync::Arc,
};

type V2 = [f32; 2];

/// Seconds after which the presentation clock starts again. Every line repeats
/// within it a whole number of times, so nobody jumps then.
const ROUND: f32 = 3600.0;
/// Seconds from one ship of a line to the next.
const PERIOD: f32 = 300.0;
/// Seconds in which a ship is pushed sideways between the quay and its way.
const SLIDE: f32 = 30.0;
/// How long before the end of that it stops moving ahead.
const REST: f32 = 13.0;
/// Metres a second at sea. All large ships are as fast as each other, so none has
/// to overtake.
const CRUISE: f32 = 9.5;
/// How far from the middle of its way a ship keeps at sea, for those that meet it.
const ASIDE: f32 = 32.0;
/// Metres in which a fishing boat backs out of its berth and comes round.
const ASTERN: f32 = 70.0;
/// Seconds that a fishing boat is away.
const TRIP: f32 = 450.0;
/// Metres between the points of a way.
const STEP: f32 = 10.0;
/// Points of a way that still belong to the harbour, which may be shallow.
const NEAR: usize = 26;
/// How far beyond the edge of the map a ship is still there.
const BEYOND: f32 = 1500.0;
/// The harbour is nowhere shallower than this where ships pass.
const SHALLOW: f32 = 1.1;

/// One ship at a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sailing {
    pub model: Model,
    /// Tells ships apart for as long as they are there.
    pub number: u32,
    pub paint: Paint,
    pub at: V2,
    /// As [`crate::scene::Instance::turn`]. The bow lies along X before it.
    pub turn: f32,
    /// Metres a second through the water.
    pub speed: f32,
    /// How far its way bends to the right, as one over the radius in metres.
    pub bend: f32,
    /// Whether it lies at its berth.
    pub moored: bool,
}

/// Places for containers on a freighter that are free for a crane: one row in the
/// upper layer of its third bay, from side to side. Along the ship, above the
/// water and from the middle, as `tools/buildings/ships.py` has the others.
pub const SLOTS: usize = 4;
const BAY: f32 = 0.58;
const LAYER: f32 = 8.03;
const ROWS: [f32; SLOTS] = [-3.81, -1.27, 1.27, 3.81];

/// How a ship lies in the swell.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    at: Vec3,
    pub ahead: Vec3,
    pub up: Vec3,
    side: Vec3,
}

impl Frame {
    /// Where the bottom of a container is in one of the [`SLOTS`].
    pub fn slot(&self, row: usize) -> Vec3 {
        let ways = [(self.ahead, BAY), (self.up, LAYER), (self.side, ROWS[row])];
        ways.into_iter().fold(self.at, |at, (way, far)| {
            camera::add(at, camera::scale(way, far))
        })
    }
}

/// Metres that long waves lift the sea. The same as `swell` in `water.wgsl`.
fn swell([x, z]: V2, waves: f32) -> f32 {
    let last = CELLS_PER_SIDE as f32 * CELL_METRES as f32;
    let edge = x.min(z).min(last - x).min(last - z);
    let long = |a: f32, b: f32, speed: f32, from: f32| (x * a + z * b - waves * speed + from).sin();
    smooth(edge / 300.0)
        * (0.13 * long(0.0372, 0.0251, 0.66, 0.0)
            + 0.09 * long(-0.0214, 0.0561, 0.77, 1.9)
            + 0.10 * long(0.0093, -0.0147, 0.41, 4.1))
}

impl Sailing {
    /// How the swell lifts and tilts it. `waves` is the clock of the water. The same
    /// as `afloat` in `boxes.wgsl`.
    pub fn frame(&self, waves: f32) -> Frame {
        let (s, c) = self.turn.sin_cos();
        let (ahead, right) = ([c, -s], [s, c]);
        let [long, wide] = build(self.model).half;
        let long = long * 0.7;
        let lift = |way: V2, by: f32| swell(add(self.at, way, by), waves);
        let (bow, stern) = (lift(ahead, long), lift(ahead, -long));
        let (one, other) = (lift(right, wide), lift(right, -wide));
        let (fore, aside) = ((bow - stern) / (2.0 * long), (one - other) / wide);
        let ahead = [ahead[0], 0.0, ahead[1]];
        let tilted = [
            -ahead[0] * fore - right[0] * aside,
            1.0,
            -ahead[2] * fore - right[1] * aside,
        ];
        let up = camera::normalize(tilted);
        let off = camera::scale(up, -camera::dot(ahead, up));
        let ahead = camera::normalize(camera::add(ahead, off));
        Frame {
            at: [self.at[0], (bow + stern + one + other) / 4.0, self.at[1]],
            ahead,
            up,
            side: camera::cross(ahead, up),
        }
    }
}

/// How a kind of ship moves, and how it lies in the water.
#[derive(Clone, Copy, Debug)]
pub struct Build {
    /// Metres from the water down to its lowest point.
    pub draught: f32,
    /// Half of its length and of its width.
    pub half: V2,
    cruise: f32,
    /// How fast it gains speed, in metres a second each second.
    push: f32,
}

pub fn build(model: Model) -> Build {
    let (draught, half, cruise, push) = match model {
        Model::Ferry => (2.3, [27.6, 5.8], CRUISE, 0.13),
        Model::Freighter => (3.2, [30.4, 6.7], CRUISE, 0.11),
        _ => (0.8, [6.9, 2.2], 6.0, 0.35),
    };
    Build {
        draught,
        half,
        cruise,
        push,
    }
}

fn add(a: V2, b: V2, by: f32) -> V2 {
    [a[0] + b[0] * by, a[1] + b[1] * by]
}

fn sub(a: V2, b: V2) -> V2 {
    [a[0] - b[0], a[1] - b[1]]
}

fn length(a: V2) -> f32 {
    a[0].hypot(a[1])
}

fn along(a: V2) -> V2 {
    let long = length(a).max(1e-4);
    a.map(|v| v / long)
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// The turn of a ship whose bow points this way.
fn heading([x, z]: V2) -> f32 {
    (-z).atan2(x)
}

/// From one turn toward another, the short way round.
fn between(a: f32, b: f32, share: f32) -> f32 {
    a + ((b - a + PI).rem_euclid(TAU) - PI) * share
}

/// A way over the water that begins at a berth, and when a ship that casts off
/// comes by each of its points.
#[derive(Debug, PartialEq)]
struct Lane {
    points: Vec<V2>,
    times: Vec<f32>,
}

impl Lane {
    /// `speed` is how fast a ship may be so many metres from the start and from
    /// the end.
    fn new(line: &[V2], speed: impl Fn(f32, f32) -> f32) -> Self {
        let points = even(line);
        let last = (points.len() - 1) as f32 * STEP;
        let mut times = vec![0.0];
        for k in 1..points.len() {
            let from = (k as f32 - 0.5) * STEP;
            let long = length(sub(points[k], points[k - 1]));
            times.push(times[k - 1] + long / speed(from, last - from).max(0.4));
        }
        Self { points, times }
    }

    fn seconds(&self) -> f32 {
        *self.times.last().expect("a way has points")
    }

    /// How far along a ship is, in points.
    fn far(&self, seconds: f32) -> f32 {
        let next = self.times.partition_point(|&t| t <= seconds);
        let k = next.clamp(1, self.times.len() - 1);
        let (a, b) = (self.times[k - 1], self.times[k]);
        (k - 1) as f32 + ((seconds - a) / (b - a)).clamp(0.0, 1.0)
    }

    /// A point of the way, which goes on straight at both ends.
    fn point(&self, far: f32) -> V2 {
        let k = (far.max(0.0) as usize).min(self.points.len() - 2);
        let (a, b) = (self.points[k], self.points[k + 1]);
        add(a, sub(b, a), far - k as f32)
    }

    /// Which way it runs around a point, over so many metres to both sides.
    fn way(&self, far: f32, reach: f32) -> V2 {
        let by = reach / STEP;
        along(sub(self.point(far + by), self.point(far - by)))
    }

    fn speed(&self, far: f32) -> f32 {
        let k = (far as usize).min(self.points.len() - 2);
        length(sub(self.points[k + 1], self.points[k])) / (self.times[k + 1] - self.times[k])
    }

    /// How far it bends to the right of one who goes out or comes in.
    fn bend(&self, far: f32, out: bool) -> f32 {
        const AROUND: f32 = 3.0;
        let [a, b] = [-AROUND, AROUND].map(|by| self.way(far + by, STEP));
        let way = self.way(far, STEP).map(|v| if out { v } else { -v });
        let change = sub(b, a);
        (change[1] * way[0] - change[0] * way[1]) / (2.0 * AROUND * STEP)
    }
}

/// Points every [`STEP`] metres along a line.
fn even(line: &[V2]) -> Vec<V2> {
    let mut out = vec![line[0]];
    let mut left = STEP;
    for pair in line.windows(2) {
        let (long, way) = (length(sub(pair[1], pair[0])), along(sub(pair[1], pair[0])));
        let mut from = 0.0;
        while long - from >= left {
            from += left;
            out.push(add(pair[0], way, from));
            left = STEP;
        }
        left -= long - from;
    }
    if out.len() < 2 {
        out.push(line[line.len() - 1]);
    }
    out
}

/// Cut the corners of a line, a few times over.
fn rounded(mut line: Vec<V2>, times: u32) -> Vec<V2> {
    for _ in 0..times {
        let mut next = vec![line[0]];
        for pair in line.windows(2) {
            let step = sub(pair[1], pair[0]);
            next.extend([add(pair[0], step, 0.25), add(pair[0], step, 0.75)]);
        }
        next.push(line[line.len() - 1]);
        line = next;
    }
    line
}

/// Where a line goes from its berth.
#[derive(Clone, Debug, PartialEq)]
enum Way {
    /// Nowhere: land or a bridge closes the harbour.
    None,
    /// In by one way, read backwards, and out by another.
    Through {
        inbound: Arc<Lane>,
        outbound: Arc<Lane>,
    },
    /// Out and back.
    Trip(Arc<Lane>),
}

/// Ships of one kind that take turns at one berth.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    model: Model,
    paints: Vec<Paint>,
    berth: V2,
    turn: f32,
    /// From the berth to where the way begins.
    slide: V2,
    /// When the first ship comes alongside, and how long it stays.
    first: f32,
    stay: f32,
    period: f32,
    way: Way,
    /// Numbers of its ships begin here.
    numbers: u32,
}

impl Line {
    pub fn model(&self) -> Model {
        self.model
    }

    /// Where its ships lie at the quay.
    pub fn berth(&self) -> V2 {
        self.berth
    }

    /// One of its ships at the quay.
    pub fn berthed(&self) -> Sailing {
        self.place(0.0)
    }

    /// Seconds from one ship to the next.
    #[cfg(test)]
    pub fn period(&self) -> f32 {
        self.period
    }

    /// When the ship of a call comes alongside.
    pub fn comes(&self, call: usize) -> f32 {
        (self.first + call as f32 * self.period).rem_euclid(ROUND)
    }

    /// The call whose ship lies at the quay from one moment to another.
    pub fn lies(&self, from: f32, to: f32) -> Option<usize> {
        if self.way == Way::None {
            return Some(0);
        }
        let since = |call: &usize| (from - self.comes(*call)).rem_euclid(ROUND);
        let all = 0..(ROUND / self.period).round() as usize;
        all.into_iter()
            .find(|call| since(call) + to - from <= self.stay)
    }

    /// Its ships that are somewhere to be seen at a moment.
    pub fn sailing(&self, clock: f32) -> impl Iterator<Item = Sailing> + '_ {
        self.calls(clock).map(|(_, _, ship)| ship)
    }

    /// The same with the number of its call and the seconds since it came alongside.
    pub fn calls(&self, clock: f32) -> impl Iterator<Item = (usize, f32, Sailing)> + '_ {
        let now = (clock - self.first).rem_euclid(ROUND);
        let count = (now / self.period).floor();
        let since = now - count * self.period;
        let (before, after) = match &self.way {
            Way::None => (0.0, self.period),
            Way::Through { inbound, outbound } => {
                let rest = SLIDE - REST;
                (
                    inbound.seconds() + REST,
                    self.stay + rest + outbound.seconds(),
                )
            }
            Way::Trip(trip) => (0.0, self.stay + trip.seconds()),
        };
        let first = -(after / self.period).ceil() as i32;
        let last = (before / self.period).ceil() as i32;
        let round = (ROUND / self.period).round() as i32;
        (first..=last).filter_map(move |k| {
            // Seconds since this one came alongside.
            let seconds = since - k as f32 * self.period;
            if !(-before..after).contains(&seconds) {
                return None;
            }
            // One that lies there for good is always the same.
            let own = match self.way {
                Way::None => 0,
                _ => (count as i32 + k).rem_euclid(round) as u32,
            };
            let call = own as usize;
            let own = own % self.paints.len() as u32;
            let ship = Sailing {
                number: self.numbers + own,
                paint: self.paints[own as usize],
                ..self.place(seconds)
            };
            Some((call, seconds, ship))
        })
    }

    /// Half as many ships.
    fn thin_out(&mut self) {
        self.period = 2.0 * PERIOD;
        // The boat that comes back is the one that went out.
        if let Way::Trip(_) = self.way {
            self.paints.truncate(1);
        }
    }

    /// The same line at hours at which its ships keep clear of each other and of the
    /// `others`: its own if they do, or the next that will do, with fewer ships if
    /// need be. Without any its ship stays at the berth.
    fn settle(mut self, others: &[Self]) -> Self {
        /// Seconds between two looks, and between two hours to try.
        const LOOK: usize = 2;
        const TRY: usize = 10;
        // After this everything repeats.
        const LOOKS: usize = 2 * PERIOD as usize / LOOK;
        let moments = |of: &Self| -> Vec<Vec<Sailing>> {
            let at = |k| of.sailing((k * LOOK) as f32).collect();
            (0..LOOKS).map(at).collect()
        };
        let others: Vec<_> = others.iter().map(moments).collect();
        for thin in [false, true] {
            if thin {
                self.thin_out();
            }
            let own = moments(&self);
            let meet =
                |a: &[Sailing], b: &[Sailing]| a.iter().any(|a| b.iter().any(|b| crowded(a, b)));
            let alone = |now: &Vec<Sailing>| (1..now.len()).all(|k| !meet(&now[..k], &now[k..=k]));
            if !own.iter().all(alone) {
                continue;
            }
            let fits = |later: &usize| {
                own.iter().enumerate().all(|(k, now)| {
                    let k = (k + later * TRY / LOOK) % LOOKS;
                    others.iter().all(|o| !meet(now, &o[k]))
                })
            };
            if let Some(later) = (0..self.period as usize / TRY).find(fits) {
                self.first += (later * TRY) as f32;
                return self;
            }
        }
        self.way = Way::None;
        self
    }

    /// Where the ship is that came alongside so many seconds ago.
    fn place(&self, seconds: f32) -> Sailing {
        let moored = Sailing {
            model: self.model,
            number: 0,
            paint: self.paints[0],
            at: self.berth,
            turn: self.turn,
            speed: 0.0,
            bend: 0.0,
            moored: true,
        };
        // Seconds on the way, whether out, and how much of the slide is left.
        let (lane, on, out, off) = match &self.way {
            Way::Through { inbound, .. } if seconds < 0.0 => {
                (inbound, -seconds - REST, false, -seconds / SLIDE)
            }
            Way::Through { outbound, .. } if seconds > self.stay => {
                let left = seconds - self.stay;
                (outbound, left - (SLIDE - REST), true, left / SLIDE)
            }
            Way::Trip(trip) if seconds > self.stay => {
                // Stern first out of the berth, round over the ground, and in
                // again.
                let far = trip.far(seconds - self.stay);
                let swing = smooth((far * STEP - 16.0) / (ASTERN - 16.0));
                // Always round by the same side, or it would jump from one to the
                // other when it has turned by half.
                const LEAST: f32 = -1.5 * PI;
                let round = heading(trip.way(far, 6.0)) - self.turn;
                let round = (round - LEAST).rem_euclid(TAU) + LEAST;
                return Sailing {
                    at: trip.point(far),
                    turn: self.turn + round * swing,
                    speed: trip.speed(far) * swing,
                    bend: trip.bend(far, true),
                    moored: false,
                    ..moored
                };
            }
            _ => return moored,
        };
        let far = lane.far(on.max(0.0));
        let toward = |way: V2| heading(if out { way } else { way.map(|v| -v) });
        let ahead = toward(lane.way(far, build(self.model).half[0] * 0.7));
        // One that came in the other way round swings before the quay.
        let round = between(0.0, toward(lane.way(0.0, STEP)) - self.turn, 1.0).abs();
        let swing = smooth(far * STEP / (30.0 + 40.0 * round));
        Sailing {
            at: add(lane.point(far), self.slide, smooth(off) - 1.0),
            turn: between(self.turn, ahead, swing),
            speed: if on > 0.0 { lane.speed(far) } else { 0.0 },
            bend: lane.bend(far, out),
            moored: false,
            ..moored
        }
    }
}

/// Whether two ships are closer than they should be, as boxes with `room` metres
/// of water between them.
fn touch(a: &Sailing, b: &Sailing, room: f32) -> bool {
    let apart = sub(b.at, a.at);
    let [one, other] = [a, b].map(|s| build(s.model).half);
    if length(apart) > one[0] + other[0] + one[1] + other[1] + room {
        return false;
    }
    let axes = |s: &Sailing| {
        let (sin, cos) = s.turn.sin_cos();
        [[cos, -sin], [sin, cos]]
    };
    let dot = |a: V2, b: V2| a[0] * b[0] + a[1] * b[1];
    let reach = |s: &Sailing, half: V2, on: V2| {
        let [ahead, right] = axes(s);
        half[0] * dot(ahead, on).abs() + half[1] * dot(right, on).abs()
    };
    let mut all = axes(a).into_iter().chain(axes(b));
    all.all(|on| dot(apart, on).abs() < reach(a, one, on) + reach(b, other, on) + room)
}

/// Whether two ships are too close to each other for what they are doing.
fn crowded(a: &Sailing, b: &Sailing) -> bool {
    let small = |s: &Sailing| s.model == Model::HarbourBoat;
    let room = match (a.moored || b.moored, small(a) && small(b)) {
        (true, _) => 1.0,
        (_, true) => 2.0,
        _ => 5.0,
    };
    touch(a, b, room)
}

/// How deep the sea is, in squares of a few cells, and which of them a ship may
/// cross.
struct SeaChart {
    /// Metres of water over the shallowest point of a square and those around
    /// it, or zero where no ship goes.
    depth: Vec<f32>,
    /// Points of the bridges over the sea.
    closed: Vec<V2>,
}

impl SeaChart {
    /// Cells along a side of a square.
    const CELLS: usize = 4;
    const SIDE: usize = CELLS_PER_SIDE as usize / Self::CELLS;
    const SQUARE: f32 = (Self::CELLS * CELL_METRES as usize) as f32;
    /// What a square should hold everywhere. Ships cross less only where a sea has no
    /// other way out.
    const LEAST: f32 = 3.4;

    fn new(closed: &[V2]) -> Self {
        let side = CELLS_PER_SIDE as usize + 1;
        let mut depth = terrain::soundings(|grid| {
            let mut out = Vec::with_capacity(Self::SIDE * Self::SIDE);
            for z in 0..Self::SIDE {
                for x in 0..Self::SIDE {
                    // One cell more on each side.
                    let span = |v: usize| {
                        (v * Self::CELLS).saturating_sub(1)
                            ..=((v + 1) * Self::CELLS + 1).min(side - 1)
                    };
                    let points = span(z).flat_map(|k| span(x).map(move |i| k * side + i));
                    let sea = |[ground, water]: [f32; 2]| if water < 0.1 { -ground } else { 0.0 };
                    let least = points.map(|k| sea(grid[k])).fold(f32::MAX, f32::min);
                    out.push(if least < SHALLOW { 0.0 } else { least });
                }
            }
            out
        });
        for &at in closed {
            if let Some(k) = Self::square(at) {
                depth[k] = 0.0;
            }
        }
        Self {
            depth,
            closed: closed.to_vec(),
        }
    }

    /// Whether no bridge is close.
    fn free(&self, at: V2) -> bool {
        const ROOM: f32 = 30.0;
        self.closed.iter().all(|&b| length(sub(b, at)) > ROOM)
    }

    fn square([x, z]: V2) -> Option<usize> {
        let [i, k] = [x, z].map(|v| (v / Self::SQUARE).floor());
        let inside = |v: f32| (0.0..Self::SIDE as f32).contains(&v);
        (inside(i) && inside(k)).then(|| k as usize * Self::SIDE + i as usize)
    }

    fn middle(k: usize) -> V2 {
        [k % Self::SIDE, k / Self::SIDE].map(|v| (v as f32 + 0.5) * Self::SQUARE)
    }

    /// Whether a point of a way may move there, which must not make it shallower.
    fn open(&self, from: V2, to: V2) -> bool {
        let depth = |at| Self::square(at).map_or(Self::LEAST, |k| self.depth[k]);
        depth(to) >= depth(from).min(Self::LEAST)
    }

    /// The nearest open square that a ship can reach straight from a point.
    fn enter(&self, from: V2) -> Option<usize> {
        let k = Self::square(from)?;
        let (x, z) = ((k % Self::SIDE) as i32, (k / Self::SIDE) as i32);
        let near = (-3..=3).flat_map(|dz| (-3..=3).map(move |dx| (x + dx, z + dz)));
        let inside = |v: i32| (0..Self::SIDE as i32).contains(&v);
        let mut near: Vec<usize> = near
            .filter(|&(x, z)| inside(x) && inside(z))
            .map(|(x, z)| z as usize * Self::SIDE + x as usize)
            .filter(|&k| self.depth[k] > 0.0)
            .collect();
        let far = |k: usize| length(sub(Self::middle(k), from));
        near.sort_by(|&a, &b| {
            let shoal = |k: usize| self.depth[k] < Self::LEAST;
            shoal(a).cmp(&shoal(b)).then(far(a).total_cmp(&far(b)))
        });
        near.into_iter().find(|&k| clear(from, Self::middle(k)))
    }

    /// From a point to the edge of the map, rather toward the side `lean`. A map
    /// whose sea does not reach its edge ends the way far out on that sea.
    fn out_to_sea(&self, from: V2, lean: V2) -> Option<Vec<V2>> {
        const NONE: u32 = u32::MAX;
        let start = self.enter(from)?;
        let mut cost = vec![NONE; self.depth.len()];
        let mut before = vec![start as u32; self.depth.len()];
        let mut next = BinaryHeap::from([Reverse((0u32, start as u32))]);
        cost[start] = 0;
        let side = Self::SIDE as i32;
        let last = Self::SIDE - 1;
        let edge = |k: usize| {
            [k % Self::SIDE, k / Self::SIDE]
                .iter()
                .any(|&v| v == 0 || v == last)
        };
        // A way is worth more the farther it leads to the side.
        let score = |k: usize, cost: u32| {
            let aside = sub(Self::middle(k), from);
            cost as f32 - 0.5 * (aside[0] * lean[0] + aside[1] * lean[1])
        };
        let mut end: Option<(f32, usize)> = None;
        while let Some(Reverse((own, k))) = next.pop() {
            let k = k as usize;
            if own > cost[k] {
                continue;
            }
            // That is never more than half of what the way costs.
            if end.is_some_and(|(best, _)| 0.5 * own as f32 > best) {
                break;
            }
            if edge(k) && end.is_none_or(|(best, _)| score(k, own) < best) {
                end = Some((score(k, own), k));
            }
            let (x, z) = ((k % Self::SIDE) as i32, (k / Self::SIDE) as i32);
            for (dx, dz) in (-1..=1).flat_map(|dz| (-1..=1).map(move |dx| (dx, dz))) {
                let (a, b) = (x + dx, z + dz);
                if (dx, dz) == (0, 0) || !(0..side).contains(&a) || !(0..side).contains(&b) {
                    continue;
                }
                let to = (b * side + a) as usize;
                // Not between two squares that touch at a corner.
                let beside = [(z * side + a) as usize, (b * side + x) as usize];
                if self.depth[to] <= 0.0 || beside.iter().any(|&q| self.depth[q] <= 0.0) {
                    continue;
                }
                // Deep water is worth a detour, and to stay off a shoal a long one.
                let shoal = 1.0
                    + 1.6 * (1.0 - self.depth[to] / 12.0).max(0.0)
                    + if self.depth[to] < Self::LEAST {
                        40.0
                    } else {
                        0.0
                    };
                let long = if dx != 0 && dz != 0 { SQRT_2 } else { 1.0 };
                let sum = own + (long * shoal * 64.0) as u32;
                if sum < cost[to] {
                    cost[to] = sum;
                    before[to] = k as u32;
                    next.push(Reverse((sum, to as u32)));
                }
            }
        }
        let at_edge = end.is_some();
        let end = end.map(|(_, k)| k).or_else(|| {
            let reached = (0..cost.len()).filter(|&k| cost[k] != NONE);
            let far = reached.max_by_key(|&k| cost[k])?;
            (length(sub(Self::middle(far), from)) > 800.0).then_some(far)
        })?;
        let mut line = vec![Self::middle(end)];
        let mut k = end;
        while k != start {
            k = before[k] as usize;
            line.push(Self::middle(k));
        }
        line.push(from);
        line.reverse();
        // Squares make a jagged line. Each point moves between its neighbours
        // for as long as that is open water.
        for _ in 0..40 {
            for i in 1..line.len() - 1 {
                let between = [0, 1].map(|a| (line[i - 1][a] + line[i + 1][a]) * 0.5);
                if self.open(line[i], between) {
                    line[i] = between;
                }
            }
        }
        if at_edge {
            let (x, z) = (end % Self::SIDE, end / Self::SIDE);
            let out = match (x, z) {
                (0, _) => [-1.0, 0.0],
                (x, _) if x == last => [1.0, 0.0],
                (_, 0) => [0.0, -1.0],
                _ => [0.0, 1.0],
            };
            line.push(add(line[line.len() - 1], out, BEYOND));
        }
        Some(line)
    }
}

/// Whether the water between two points floats a ship.
fn clear(a: V2, b: V2) -> bool {
    let count = (length(sub(b, a)) / 8.0).ceil().max(1.0);
    (0..=count as u32).all(|k| {
        let [x, z] = add(a, sub(b, a), k as f32 / count);
        terrain::freeboard(x, z) < -SHALLOW
    })
}

/// Every line of every harbour, and what they were made for.
#[derive(Default)]
pub struct Ships {
    harbours: Vec<Harbour>,
    ground: u32,
    /// Points of the bridges that cross the sea.
    closed: Vec<V2>,
    /// The lines of each harbour at its busiest. To find them takes a while.
    found: Vec<Vec<Line>>,
    lines: Arc<Vec<Line>>,
}

impl Ships {
    /// Follow a snapshot. Ways are found again when a town is founded or a bridge
    /// changes, and a goal makes the hours busier. Returns whether the lines are
    /// others now. `paved` tells that roads have changed.
    pub fn refresh(&mut self, snapshot: &Snapshot, roads: &Roads, paved: bool) -> bool {
        let harbours = Harbour::all(snapshot);
        let ground = terrain::turn();
        if !paved && self.ground == ground && self.harbours == harbours {
            return false;
        }
        let closed: Vec<V2> = if harbours.is_empty() {
            Vec::new()
        } else {
            let bridges = (0..CHUNK_COUNT).flat_map(|c| &roads.local(c).bridges);
            let places = bridges.flat_map(|b| b.line.iter().map(|rib| rib.at));
            places
                .filter(|&[x, z]| terrain::freeboard(x, z) < 0.0)
                .collect()
        };
        if self.ground == ground && self.harbours == harbours && self.closed == closed {
            return false;
        }
        let stays = self.ground == ground && self.closed == closed;
        let mut held = std::mem::take(&mut self.found);
        let mut chart = None;
        for (k, own) in harbours.iter().enumerate() {
            let same = self.harbours.get(k).is_some_and(|h| h.lies_as(own));
            self.found.push(if stays && same {
                std::mem::take(&mut held[k])
            } else {
                let chart = chart.get_or_insert_with(|| SeaChart::new(&closed));
                lines(own, chart, 100 * k as u32)
            });
        }
        let all = harbours.iter().zip(&self.found);
        let all = all.flat_map(|(h, found)| grown(found.clone(), h.goals()));
        self.lines = Arc::new(all.collect());
        (self.harbours, self.ground, self.closed) = (harbours, ground, closed);
        true
    }

    pub fn lines(&self) -> &Arc<Vec<Line>> {
        &self.lines
    }
}

/// Bands and funnels of ferries, the sides of freighters, and fishing boats, in paint
/// that sun and salt have dulled.
const FERRIES: [u32; 3] = [0x2D5880, 0x2F6B62, 0x994536];
const FREIGHTERS: [u32; 5] = [0x2B4C60, 0x70342E, 0x34564A, 0x31363A, 0x4E688A];
const BOATS: [u32; 4] = [0x3C6888, 0x3B7060, 0x9C543D, 0x5A6B75];

fn paints(colours: &[u32], from: usize, count: usize) -> Vec<Paint> {
    let one = |k: usize| Paint {
        wall: 0xF2F1EC,
        roof: 0x7F8D86,
        accent: colours[(from + k) % colours.len()],
        show: 0,
    };
    (0..count).map(one).collect()
}

/// The ships of one harbour at its busiest. A freighter passes while the ferry lies
/// at its berth, and the fishing boats, whose two berths take turns, cross the way
/// between two large ships. Where the sea lies so that some would meet, they come at
/// other hours.
fn lines(harbour: &Harbour, chart: &SeaChart, numbers: u32) -> Vec<Line> {
    let from = Country::ALL
        .iter()
        .position(|c| *c == harbour.country())
        .unwrap_or(0);
    let shore = harbour.shore();
    let mut known = [None, None];
    let mut large =
        |model, first, numbers| through(harbour, chart, model, first, (numbers, from), &mut known);
    let ferry = large(Model::Ferry, 0.0, numbers).settle(&[]);
    let freighter = large(Model::Freighter, 88.0, numbers + 20);
    let freighter = freighter.settle(slice::from_ref(&ferry));
    let mut out = vec![ferry, freighter];
    let lanes: Vec<Arc<Lane>> = out
        .iter()
        .flat_map(|l| match &l.way {
            Way::Through { inbound, outbound } => vec![inbound.clone(), outbound.clone()],
            _ => Vec::new(),
        })
        .collect();
    for (k, (u, first)) in [(-57.0, 215.0), (-47.2, 75.0)].into_iter().enumerate() {
        let berth = harbour.point([u, harbour.edge() + 13.5]);
        let way = match trip(harbour, chart, berth, u, &lanes) {
            Some(lane) => Way::Trip(Arc::new(lane)),
            None => Way::None,
        };
        let boat = Line {
            model: Model::HarbourBoat,
            paints: paints(&BOATS, from + 2 * k, 2),
            berth,
            // The bow to the land.
            turn: heading(shore.map(|v| -v)),
            slide: [0.0; 2],
            first,
            stay: 2.0 * PERIOD - TRIP,
            period: PERIOD,
            way,
            numbers: numbers + 40 + 10 * k as u32,
        };
        out.push(boat.settle(&out));
    }
    out
}

/// The lines as busy as a harbour is after so many goals.
fn grown(mut lines: Vec<Line>, goals: usize) -> Vec<Line> {
    // Every other freighter comes at first, and one boat to each berth.
    for (line, least) in lines[1..].iter_mut().zip([1, 1, 2]) {
        if goals < least {
            line.thin_out();
        }
    }
    lines
}

/// A line that comes in on one side of the harbour and leaves on the other.
fn through(
    harbour: &Harbour,
    chart: &SeaChart,
    model: Model,
    first: f32,
    (numbers, from): (u32, usize),
    known: &mut [Option<Vec<V2>>; 2],
) -> Line {
    // Its berth, how far it is pushed off, the radius of its first bend, and how
    // long it stays.
    let ([u, v], off, bend, stay, colours) = match model {
        Model::Ferry => ([-15.8, 6.1], 36.0, 50.0, 90.0, &FERRIES[..]),
        _ => ([64.0, 7.0], 27.0, 90.0, 196.0, &FREIGHTERS[..]),
    };
    let Build { cruise, push, .. } = build(model);
    let edge = harbour.edge();
    let start = [u, edge + v + off];
    let mut lane = |side: f32, out: bool| {
        let known = &mut known[usize::from(side > 0.0)];
        let line = leave(harbour, chart, start, bend, side, known)?;
        // They come in on one side of the harbour and go out on the other, and stay
        // on those sides at sea, where it is wide enough. So their ways never cross.
        let aside = if out { -ASIDE } else { ASIDE };
        let deep = |line: &Vec<V2>| {
            let afloat =
                |&at: &V2| -terrain::freeboard(at[0], at[1]) > SeaChart::LEAST && chart.free(at);
            line.iter().skip(NEAR).all(afloat)
        };
        let ways = [1.0, 0.6, 0.3].map(|share| beside(&line, aside * share));
        let line = ways.into_iter().find(deep).unwrap_or(line);
        let speed = |from: f32, _: f32| (2.0 * push * from).sqrt().min(cruise);
        Some(Arc::new(Lane::new(&line, speed)))
    };
    let (left, other) = (lane(-1.0, false), lane(1.0, true));
    // The bow points away from where it came.
    let bow = if left.is_some() { 1.0 } else { -1.0 };
    let inbound = left.or_else(|| lane(1.0, false));
    let outbound = other.or_else(|| lane(-1.0, true));
    let way = match (inbound, outbound) {
        (Some(inbound), Some(outbound)) => Way::Through { inbound, outbound },
        _ => Way::None,
    };
    // The crane reaches down into one bay of a freighter.
    let along = if model == Model::Freighter {
        u - bow * BAY
    } else {
        u
    };
    let berth = harbour.point([along, edge + v]);
    Line {
        model,
        paints: paints(colours, from, (ROUND / PERIOD) as usize),
        berth,
        turn: harbour.turn() + if bow > 0.0 { 0.0 } else { PI },
        slide: sub(harbour.point(start), berth),
        first,
        stay,
        period: PERIOD,
        way,
        numbers,
    }
}

/// Along the quay toward one side, then in a bend out to sea and on to the edge
/// of the map.
fn leave(
    harbour: &Harbour,
    chart: &SeaChart,
    from: V2,
    bend: f32,
    side: f32,
    known: &mut Option<Vec<V2>>,
) -> Option<Vec<V2>> {
    let lean = turned([side, 0.0, 0.0], harbour.turn());
    [1.0, 0.75, 1.3].into_iter().find_map(|share| {
        let angle = FRAC_PI_3 * share;
        let arc = |k: u32| {
            let a = angle * k as f32 / 8.0;
            [
                from[0] + side * bend * a.sin(),
                from[1] + bend * (1.0 - a.cos()),
            ]
        };
        let mut near: Vec<V2> = (0..=8).map(arc).collect();
        let end = near[8];
        near.push([
            end[0] + side * 45.0 * angle.cos(),
            end[1] + 45.0 * angle.sin(),
        ]);
        let near: Vec<V2> = near.into_iter().map(|p| harbour.point(p)).collect();
        if !near
            .windows(2)
            .all(|p| clear(p[0], p[1]) && chart.free(p[1]))
        {
            return None;
        }
        // The search is slow, so the second ship joins the way of the first.
        let (end, ahead) = (near[9], along(sub(near[9], near[8])));
        let joins = |&at: &V2| {
            let step = sub(at, end);
            step[0] * ahead[0] + step[1] * ahead[1] > 60.0 && clear(end, at)
        };
        let near_by = known.iter().flat_map(|far| far.iter().take(12).enumerate());
        let joint = near_by.filter(|(_, at)| joins(at)).map(|(k, _)| k).next();
        let far = match (joint, &known) {
            (Some(k), Some(far)) => far[k..].to_vec(),
            _ => {
                let far = chart.out_to_sea(end, [lean[0], lean[2]])?[1..].to_vec();
                known.insert(far).clone()
            }
        };
        let mut line = near;
        line.extend(far);
        Some(rounded(line, 3))
    })
}

/// A line moved to its right, more and more from its beginning on.
fn beside(line: &[V2], right: f32) -> Vec<V2> {
    let line = even(line);
    let last = line.len() - 1;
    let moved = |k: usize| {
        // Bends over a few ships' lengths, so the line stays smooth.
        let way = along(sub(line[(k + 6).min(last)], line[k.saturating_sub(6)]));
        let by = right * smooth((k as f32 * STEP - 160.0) / 500.0);
        add(line[k], [-way[1], way[0]], by)
    };
    (0..line.len()).map(moved).collect()
}

/// Out of a berth at the jetty, around a fishing ground and back.
fn trip(
    harbour: &Harbour,
    chart: &SeaChart,
    berth: V2,
    u: f32,
    lanes: &[Arc<Lane>],
) -> Option<Lane> {
    /// Metres from the middle of the ground that the boat keeps.
    const ROUND_IT: f32 = 48.0;
    let edge = harbour.edge();
    let out = [[u * 0.99, edge + 34.0], [u * 0.55, edge + 95.0]].map(|p| harbour.point(p));
    // The farther from the ways of the ships, the better.
    let ground = [-0.45, -0.25, -0.05, 0.15, 0.35, 0.55]
        .into_iter()
        .flat_map(|a: f32| [430.0, 330.0, 240.0].map(|far| [far * a.sin(), edge + far * a.cos()]))
        .map(|p| harbour.point(p))
        .filter(|&middle| {
            let rim = |k: u32| {
                let (s, c) = (k as f32 * TAU / 12.0).sin_cos();
                add(middle, [s, c], ROUND_IT + 10.0)
            };
            clear(out[1], middle)
                && (0..12).all(|k| clear(rim(k), rim(k + 1)) && chart.free(rim(k)))
        })
        .map(|middle| {
            let points = lanes.iter().flat_map(|l| &l.points);
            let gap = points
                .map(|&p| length(sub(p, middle)))
                .fold(400.0, f32::min);
            // The two berths have grounds of their own.
            let apart = harbour.point([if u < -50.0 { -200.0 } else { 200.0 }, edge + 330.0]);
            (gap - 0.12 * length(sub(middle, apart)), middle)
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))?
        .1;
    if !clear(berth, out[0]) || !clear(out[0], out[1]) {
        return None;
    }
    let way = along(sub(ground, out[1]));
    let aside = [-way[1], way[0]];
    // The way back lies a little beside the way out.
    let mut line = vec![berth, out[0], add(out[1], aside, -7.0)];
    let start = (-way[1]).atan2(-way[0]);
    line.extend((1..=11).map(|k| {
        let (s, c) = (start - k as f32 * TAU / 12.0).sin_cos();
        add(ground, [c, s], ROUND_IT)
    }));
    line.extend([add(out[1], aside, 7.0), out[0], berth]);
    let line = rounded(line, 3);
    let Build { cruise, push, .. } = build(Model::HarbourBoat);
    let leg =
        length(sub(out[0], berth)) + length(sub(out[1], out[0])) + length(sub(ground, out[1]))
            - ROUND_IT;
    let paced = |drift: f32| {
        Lane::new(&line, |from, left| {
            let gone = from;
            let from = from.min(left);
            // It slows down over its ground.
            let slow = drift + (2.0 * push * 0.5 * (leg - from).max(0.0)).sqrt();
            let astern = if gone < ASTERN { 2.4 } else { cruise };
            (2.0 * push * from).sqrt().min(astern).min(slow)
        })
    };
    // As slow over the ground as it takes to be back in time.
    let (mut low, mut high) = (0.3, cruise);
    for _ in 0..14 {
        let middle = 0.5 * (low + high);
        if paced(middle).seconds() > TRIP {
            low = middle;
        } else {
            high = middle;
        }
    }
    let mut lane = paced(0.5 * (low + high));
    // A short ground is done early, and a long way may take a little more.
    let whole = TRIP / lane.seconds();
    lane.times.iter_mut().for_each(|t| *t *= whole);
    Some(lane)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use game_core::{
        NationId,
        commands::{ActorId, Command, Request},
    };
    use simulation::Simulation;
    use std::sync::LazyLock;

    /// The harbour that each country would begin with, after so many goals, and
    /// its lines.
    pub static TOWNS: LazyLock<Vec<(Harbour, Vec<Line>)>> = LazyLock::new(|| {
        let sim = Simulation::from_toml(simulation::NEW_CITY_SCENARIO, None).unwrap();
        let s = sim.snapshot();
        let chart = SeaChart::new(&[]);
        let one = |(k, &id): (usize, &NationId)| {
            let at = s.promising_site(id).unwrap();
            let lies = s.survey(id, at).unwrap().harbour.unwrap();
            let harbour = Harbour::new(id, at, lies);
            let own = grown(lines(&harbour, &chart, 100 * k as u32), 6);
            (harbour, own)
        };
        s.nations().iter().enumerate().map(one).collect()
    });

    /// The lines of a harbour that has reached no goal yet.
    pub fn quiet(lines: &[Line]) -> Vec<Line> {
        grown(lines.to_vec(), 0)
    }

    fn moments(step: f32) -> impl Iterator<Item = f32> {
        (0..(ROUND / step) as u32).map(move |k| k as f32 * step)
    }

    /// The wall around the deck once stopped short of the bow, on every ship.
    #[test]
    fn the_wall_of_a_ship_runs_round_its_bow() {
        let catalog = crate::models::Catalog::load().unwrap();
        for model in [Model::Ferry, Model::Freighter, Model::HarbourBoat] {
            let mesh = &catalog.design(model).meshes[0];
            let corners = || mesh.vertices.iter().map(|v| v.position);
            let tip = corners().map(|p| p[0]).fold(f32::MIN, f32::max);
            let ahead = corners().filter(|p| p[0] > tip - 1.0);
            let rail = ahead.map(|p| p[1]).fold(f32::MIN, f32::max);
            for aside in [-0.1, 0.0, 0.1] {
                let ray = camera::Ray {
                    origin: [tip + 1.0, rail - 0.25, aside],
                    dir: [-1.0, 0.0, 0.0],
                };
                let wall = mesh.hit(&ray);
                assert!(wall.is_some_and(|d| d < 1.5), "{model:?}: {wall:?}");
            }
        }
    }

    #[test]
    fn every_harbour_has_ships_that_come_and_go() {
        for (harbour, lines) in TOWNS.iter() {
            let country = harbour.country();
            assert_eq!(lines.len(), 4, "{country:?}");
            for line in lines {
                assert!(line.way != Way::None, "{country:?} {:?}", line.model);
                let moored = |t: f32| line.sailing(t).any(|s| s.moored);
                let at_berth = moments(5.0).filter(|&t| moored(t)).count();
                assert!(
                    at_berth > 0 && at_berth < 720,
                    "{country:?} {:?}",
                    line.model
                );
                assert!(line.berth == line.place(1.0).at);
            }
            // A ferry lies there when the clock begins.
            let first: Vec<_> = lines[0].sailing(1.0).filter(|s| s.moored).collect();
            assert_eq!(first.len(), 1);
        }
    }

    #[test]
    fn ships_keep_to_water_that_carries_them() {
        for (harbour, lines) in TOWNS.iter() {
            for line in lines {
                let build = build(line.model);
                for t in moments(1.0).take(600) {
                    for s in line.sailing(t).filter(|s| !s.moored) {
                        // The sea is shallow before some quays, where the keel
                        // is out of sight. Farther out nothing is in its way.
                        let off = length(sub(s.at, harbour.point([0.0, harbour.edge()])));
                        let least = if off < 300.0 { 0.5 } else { build.draught };
                        let way = [s.turn.cos(), -s.turn.sin()];
                        for by in [-build.half[0], 0.0, build.half[0]] {
                            let [x, z] = add(s.at, way, by);
                            let deep = -terrain::freeboard(x, z);
                            let who = (harbour.country(), s.model);
                            assert!(deep > least, "{who:?} at {t}: {deep} m, {off} m off");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn nobody_jumps_and_the_clock_may_start_again() {
        for (_, lines) in TOWNS.iter() {
            for line in grown(lines.clone(), 0).iter().chain(lines) {
                let build = build(line.model);
                let before: Vec<_> = line.sailing(ROUND - 0.01).collect();
                for s in line.sailing(0.0) {
                    let near = |b: &Sailing| b.number == s.number && length(sub(b.at, s.at)) < 1.0;
                    assert!(before.iter().any(near), "{s:?}");
                }
                for t in moments(0.5).take(1200) {
                    let next: Vec<_> = line.sailing(t + 0.1).collect();
                    for a in line.sailing(t) {
                        // One that has left the picture is far away.
                        let Some(b) = next
                            .iter()
                            .find(|b| b.number == a.number && length(sub(b.at, a.at)) < 50.0)
                        else {
                            let whole = CELLS_PER_SIDE as f32 * CELL_METRES as f32;
                            let edge = a.at[0]
                                .min(a.at[1])
                                .min(whole - a.at[0])
                                .min(whole - a.at[1]);
                            assert!(edge < 0.0, "{a:?} is gone at {t}");
                            continue;
                        };
                        let far = length(sub(b.at, a.at));
                        assert!(far < 0.1 * (build.cruise + 1.0) + 0.1, "{a:?} {far} at {t}");
                        let swing = (b.turn - a.turn + PI).rem_euclid(TAU) - PI;
                        assert!(swing.abs() < 0.03, "{a:?} turns by {swing} at {t}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_shoal_is_crossed_only_where_nothing_else_leads_out() {
        let (harbour, _) = &TOWNS[0];
        let from = harbour.point([0.0, harbour.edge() + 200.0]);
        let mut chart = SeaChart::new(&[]);
        let way = |chart: &SeaChart| chart.out_to_sea(from, harbour.shore());
        let squares = |line: &[V2]| -> Vec<usize> {
            line.iter().filter_map(|&at| SeaChart::square(at)).collect()
        };
        let open = squares(&way(&chart).unwrap());
        // A shoal halfway is passed at a distance.
        let shoal = open[open.len() / 2];
        chart.depth[shoal] = 2.0;
        assert!(!squares(&way(&chart).unwrap()).contains(&shoal));
        // A sea that is shallow all over still has a way out, and a dry one has none.
        chart.depth.iter_mut().for_each(|d| *d = d.min(2.0));
        assert!(way(&chart).is_some());
        chart.depth.fill(0.0);
        assert!(way(&chart).is_none());
    }

    #[test]
    fn a_line_finds_hours_of_its_own() {
        let (_, own) = &TOWNS[0];
        // At the same berth at the same time. There is room for a second ship only
        // if both lines have half as many.
        let mut other = own[0].clone();
        other.thin_out();
        let twin = Line {
            first: other.first + 20.0,
            numbers: 60,
            ..own[0].clone()
        };
        let settled = twin.settle(slice::from_ref(&other));
        assert!(settled.way != Way::None);
        assert_eq!(settled.period, 2.0 * PERIOD);
        for t in moments(1.0).take(600) {
            for a in other.sailing(t) {
                assert!(settled.sailing(t).all(|b| !crowded(&a, &b)), "{t}");
            }
        }
        // No hour is left at a berth where somebody always lies.
        let blocked = Line {
            way: Way::None,
            ..own[0].clone()
        };
        assert_eq!(own[0].clone().settle(&[blocked]).way, Way::None);
        // The usual hours are kept where they fit.
        let hours: Vec<f32> = own.iter().map(|l| l.first).collect();
        assert_eq!(hours, [0.0, 88.0, 215.0, 75.0]);
    }

    #[test]
    fn no_two_ships_meet() {
        for (harbour, lines) in TOWNS.iter() {
            for t in moments(1.0).take(1200) {
                let all: Vec<_> = lines.iter().flat_map(|l| l.sailing(t)).collect();
                for (k, a) in all.iter().enumerate() {
                    for b in &all[k + 1..] {
                        assert!(
                            !crowded(a, b),
                            "{:?} at {t}: {a:?} {b:?}",
                            harbour.country()
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn ways_are_made_once_for_a_town_and_again_when_it_grows() {
        let mut sim = Simulation::from_toml(simulation::NEW_CITY_SCENARIO, None).unwrap();
        let mut ships = Ships::default();
        let roads = Roads::default();
        ships.refresh(&sim.snapshot(), &roads, true);
        assert!(ships.lines().is_empty(), "no town has begun");
        let nation = sim.snapshot().nations()[0];
        let at = sim.snapshot().promising_site(nation).unwrap();
        let governor = ActorId(sim.snapshot().nation(nation).unwrap().governor.unwrap());
        let request = Request {
            sequence: sim.next_sequence(governor).unwrap(),
            execute_at: sim.snapshot().tick().next().unwrap(),
            command: Command::FoundTown { nation, at },
        };
        sim.submit(governor, request).unwrap();
        sim.step().unwrap();
        assert!(ships.refresh(&sim.snapshot(), &roads, false));
        let held = ships.lines().clone();
        assert!(held.iter().any(|l| l.model == Model::Ferry));
        assert!(!ships.refresh(&sim.snapshot(), &roads, true));
        assert!(Arc::ptr_eq(&held, ships.lines()));
        // More ships come later on, by the same ways.
        let [early, late] = [0, 6].map(|goals| grown(ships.found[0].clone(), goals));
        let at_sea = |lines: &[Line]| lines.iter().map(|l| l.sailing(20.0).count()).sum::<usize>();
        assert_eq!(*held, early);
        assert!(at_sea(&late) > at_sea(&early));
    }
}
