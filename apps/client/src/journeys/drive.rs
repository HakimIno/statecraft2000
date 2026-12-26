//! How everyone on the streets drives: behind whoever goes ahead, up to a red light, and
//! into a junction once nobody is in the way there. Time goes on in steps of the same
//! length, so what comes out does not hang on how often a picture is drawn.
use super::map::{Block, Door, Leg, Map, Turn, WIDE, flat};
use crate::{
    calls,
    camera::{Vec3, add, scale},
    models::Country,
    queues::{self, Pedestrian, Queues, Stream},
    roads::lights::AMBER,
    traffic::{Driven, Livery, smooth, stand},
    vehicles::Vehicle,
};

/// Seconds of a step. The clock of the town starts again after a whole number of them.
pub const STEP: f32 = 0.2;
/// Metres per second gained and lost each second, and seconds after which one follows.
const PUSH: f32 = 1.9;
const BRAKE: f32 = 2.6;
const REACT: f32 = 0.9;
/// Metres between two who stand.
const SPACE: f32 = 1.9;
/// Metres per second in a turn to the side of the sidewalk, in one across the road, and
/// into a lot and out of it in reverse.
const NEAR: f32 = 4.2;
const ACROSS: f32 = 5.4;
const DRIVE: f32 = 2.7;
const REVERSE: f32 = 1.6;
/// No street has more lanes one way.
const LANES: usize = 4;
/// Seconds after which someone who cannot go on gives up.
const PATIENCE: f32 = 80.0;
/// The same for someone who wants to turn into a lot across the road.
const STUBBORN: f32 = 14.0;
/// Metres between the ways of two vehicles into their lots, below which one waits.
const NARROW: f32 = 2.7;
/// The row of those who walk, beside those of all lanes.
const SIDEWALK: u8 = u8::MAX;

/// What someone does at the end of their way.
#[derive(Clone, Debug)]
pub enum Goal {
    /// Drives into a lot.
    Park(Door),
    /// Stops at the kerb for some seconds.
    Call(f32),
    /// Goes through the gate of a harbour in this second.
    Gate(f64),
    /// The road ends there, or leads out of the town.
    End,
}

#[derive(Clone, Debug)]
enum Stage {
    /// Out of a lot, or into one: metres from the lane.
    Out(Door, f32),
    In(Door, f32),
    /// Along a way or through a junction: metres along it.
    Way(f32),
    Turn(f32),
    /// At the kerb, for so many seconds more.
    Call(f32, f32),
}

/// A part of a journey, in a lane.
#[derive(Clone, Copy, Debug)]
pub struct Run {
    pub leg: Leg,
    pub lane: u8,
}

impl Run {
    /// All the way along one road.
    pub fn one(way: u32, [from, to]: [f32; 2]) -> Vec<Self> {
        let leg = Leg {
            way,
            from,
            to,
            joint: None,
        };
        vec![Self { leg, lane: 0 }]
    }

    /// The lanes for a journey, each the right one for the next turn. `ends` are those in
    /// which it has to begin and to end, if they matter. One who drives a bus may use the
    /// lanes for them.
    pub fn all(
        map: &mut Map,
        legs: &[Leg],
        [first, last]: [Option<u8>; 2],
        bus: bool,
        own: u64,
    ) -> Vec<Self> {
        let lane = |(k, leg): (usize, &Leg)| {
            let count = map.way(leg.way).lanes([leg.from, leg.to], bus).max(1);
            let sharp = leg.joint.map(|[off, on]| {
                let next = legs[k + 1].way;
                map.sharp((leg.way, off), (next, on))
            });
            let lane = match sharp {
                _ if k == 0 && first.is_some() => first.unwrap_or(0),
                Some(s) if s < -0.3 => 0,
                Some(s) if s > 0.3 => count - 1,
                None if last.is_some() => last.unwrap_or(0),
                _ => (own >> (8 + k % 8)) as u8 % count,
            };
            Self {
                leg: *leg,
                lane: lane.min(count - 1),
            }
        };
        let mut runs: Vec<Self> = legs.iter().enumerate().map(lane).collect();
        for k in 1..runs.len() {
            if let Some(turn) = runs[k - 1].turn(&runs[k]) {
                let turn = map.turn(turn);
                let turn = map.moved(turn);
                (runs[k - 1].leg.to, runs[k].leg.from) = (turn.start, turn.to.2);
            }
        }
        runs
    }

    /// The turn from here into the next one.
    fn turn(&self, next: &Self) -> Option<Turn> {
        let [off, on] = self.leg.joint?;
        Some([
            (self.leg.way, off, self.lane),
            (next.leg.way, on, next.lane),
        ])
    }
}

/// The two axles of a vehicle, and whether the road hangs there.
type Pose = ([Vec3; 2], bool);

#[derive(Clone, Debug)]
pub struct Car {
    pub who: (Vehicle, Livery),
    /// The box that a lorry carries.
    pub load: Option<u32>,
    half: f32,
    runs: Vec<Run>,
    goal: Goal,
    /// Which part of the journey goes on.
    run: usize,
    stage: Stage,
    speed: f32,
    /// How fast it likes to go, as a share of what is usual.
    pace: f32,
    /// Metres that the last step made.
    gone: f32,
    /// The junctions that it may go through: a node, the way through it, and the metres
    /// from its middle to where that ends.
    held: Vec<(u32, u32, f32)>,
    /// Seconds that it has stood.
    waits: f32,
    /// Where it was before the last step, if it changed from a lane to a lot or back.
    was: Option<Pose>,
    /// It comes into sight where its way begins.
    comes: bool,
    /// Below 1 once it has given up.
    size: f32,
}

/// What somebody has to do with their journey now.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum News {
    /// It is where it wanted to go.
    There,
    /// It could not go on.
    Lost,
}

/// Something that takes up a part of a lane.
#[derive(Clone, Copy, Debug)]
struct Thing {
    at: f32,
    half: f32,
    speed: f32,
    car: u32,
    /// The junction ahead: which joint, the way through it, and whether it may go.
    next: Option<(u16, u32, bool)>,
    waits: f32,
}

/// A junction on someone's way, in metres from their middle.
#[derive(Clone, Copy, Debug)]
struct Ahead {
    node: u32,
    way: u32,
    joint: u16,
    turn: u32,
    /// Where one waits, where the junction begins and where it ends.
    line: f32,
    edge: f32,
    exit: f32,
}

/// Everyone on the streets.
#[derive(Default)]
pub struct Streets {
    pub map: Map,
    cars: Vec<Option<Car>>,
    spare: Vec<u32>,
    /// What is on each lane, the first one first.
    rows: Vec<Vec<Thing>>,
    /// Who may go through each junction, and half of their length.
    boxes: Vec<Vec<(u32, u32, f32)>>,
    walkers: Queues<Pedestrian>,
    /// How many people are out in each country.
    bustle: [f32; 4],
}

fn row(way: u32, lane: u8) -> usize {
    way as usize * LANES + usize::from(lane).min(LANES - 1)
}

/// The most metres per second at which one can still stop behind someone who goes so
/// fast and is so many metres ahead.
fn safe(gap: f32, speed: f32) -> f32 {
    if gap <= 0.0 {
        return 0.0;
    }
    let lag = BRAKE * REACT;
    (lag * lag + speed * speed + 2.0 * BRAKE * gap).sqrt() - lag
}

/// The speed from which one gets down to another within some metres.
fn slowing(rest: f32, to: f32) -> f32 {
    (to * to + 2.0 * 1.7 * rest.max(0.0)).sqrt()
}

impl Car {
    /// Someone who begins a journey. `door` is the lot that they come out of. Otherwise they
    /// come into sight on the way.
    pub fn new(
        who: ((Vehicle, Livery), f32),
        door: Option<Door>,
        mut runs: Vec<Run>,
        goal: Goal,
        own: u64,
    ) -> Self {
        if let (Goal::Park(door), Some(last)) = (&goal, runs.last_mut()) {
            last.leg.to = door.anchor;
        }
        let from = runs[0].leg.from;
        Self {
            who: who.0,
            load: None,
            half: who.1,
            runs,
            goal,
            run: 0,
            comes: door.is_none(),
            stage: match door {
                Some(door) => {
                    let long = door.line.long();
                    Stage::Out(door, long)
                }
                None => Stage::Way(from),
            },
            speed: 0.0,
            pace: 0.9 + (own >> 20 & 15) as f32 * 0.011,
            gone: 0.0,
            held: Vec::new(),
            waits: 0.0,
            was: None,
            size: 1.0,
        }
    }

    /// Whether no part of its way ends before it begins.
    pub fn goes_forward(&self) -> bool {
        self.runs.iter().all(|r| r.leg.from <= r.leg.to + 0.01)
    }

    /// Where it is along which way and in which lane, if it is on one.
    pub fn place(&self) -> Option<(u32, f32, u8)> {
        let Run { leg, lane } = self.runs[self.run];
        match self.stage {
            Stage::Way(at) | Stage::Call(at, _) => Some((leg.way, at, lane)),
            _ => None,
        }
    }

    /// The point that it is at, near enough to tell whether one could see it.
    pub fn spot(&self, map: &Map) -> [f32; 2] {
        let ([x, _, z], _) = self.point(map, 0.0);
        [x, z]
    }

    /// Whether nobody is in its way out of the lot.
    pub fn may_leave(&self, streets: &Streets, waits: f32) -> bool {
        match &self.stage {
            Stage::Out(door, _) => {
                streets.is_free(&door.sweeps, (u32::MAX, waits))
                    && !streets.is_shared(door, u32::MAX)
            }
            _ => self.has_room(streets),
        }
    }

    /// Whether nobody else is where it is.
    pub fn has_room(&self, streets: &Streets) -> bool {
        let place = self.place();
        place.is_none_or(|(way, at, lane)| streets.has_room(way, lane, at, self.half))
    }

    /// It comes through the gate of a harbour, and not out of nowhere.
    pub fn through_gate(mut self, load: Option<u32>) -> Self {
        (self.comes, self.load) = (false, load);
        self.speed = crate::calls::AT_GATE as f32;
        self
    }

    /// The ways have other numbers now. Returns whether all that it needs are still there.
    pub fn rename(&mut self, name: impl Fn(u32) -> Option<u32>) -> bool {
        self.held.clear();
        let from = self.run.saturating_sub(1);
        self.runs.drain(..from);
        self.run -= from;
        let mut runs = self.runs.iter_mut().map(|r| &mut r.leg.way);
        let there = runs.all(|way| name(*way).map(|now| *way = now).is_some());
        let mut doors = [
            match &mut self.stage {
                Stage::Out(door, _) | Stage::In(door, _) => Some(door),
                _ => None,
            },
            match &mut self.goal {
                Goal::Park(door) => Some(door),
                _ => None,
            },
        ]
        .into_iter()
        .flatten();
        there && doors.all(|door| door.rename(&name))
    }

    /// Metres that are left, about.
    pub fn left(&self) -> f32 {
        let rest = self.runs[self.run + 1..].iter();
        let rest: f32 = rest.map(|r| r.leg.to - r.leg.from + 14.0).sum();
        let here = self.runs[self.run].leg;
        let at = self.place().map_or(here.from, |p| p.1);
        here.to - at + rest
    }

    /// Set out so many metres along the way, for a picture without a past. Not in a
    /// junction, and only while the way goes on for some metres.
    pub fn begin_at(&mut self, map: &Map, mut metres: f32) -> bool {
        for (k, run) in self.runs.iter().enumerate() {
            let long = run.leg.to - run.leg.from;
            if metres < long {
                let at = run.leg.from + metres;
                let way = map.way(run.leg.way);
                let next = way.joint(way.next(at - self.half - 1.0));
                let free = next.is_none_or(|j| at + self.half < j.along - j.mouths[0] - j.line);
                if !free || metres < self.half + 2.0 || long - metres < 12.0 {
                    return false;
                }
                (self.run, self.stage, self.comes) = (k, Stage::Way(at), false);
                self.speed = 0.7 * way.speed();
                return true;
            }
            metres -= long + 14.0;
        }
        false
    }

    /// Go on from where it is to where another one goes, in the same lane.
    pub fn go_on(&mut self, next: Self) {
        *self = Self {
            comes: false,
            speed: self.speed,
            held: std::mem::take(&mut self.held),
            load: self.load,
            pace: self.pace,
            ..next
        };
    }

    /// It goes out of sight where it is.
    pub fn give_up(&mut self) {
        self.size = 1.0 - STEP;
    }

    fn turn(&self, map: &mut Map, run: usize) -> Option<u32> {
        let next = self.runs.get(run + 1)?;
        let turn = self.runs[run].turn(next)?;
        Some(map.turn(turn))
    }

    /// The junctions ahead of it, up to so many metres.
    fn ahead(&self, map: &mut Map, far: f32) -> Vec<Ahead> {
        let mut out = Vec::new();
        // Metres of the way less this are metres from its middle.
        let (mut run, mut less, mut from) = match self.stage {
            Stage::Way(at) => (self.run, at, at - self.half),
            Stage::Turn(at) => {
                let Some(turn) = self.turn(map, self.run) else {
                    return out;
                };
                let next = self.runs[self.run + 1].leg.from;
                (
                    self.run + 1,
                    next - (map.moved(turn).line.long() - at),
                    next,
                )
            }
            _ => return out,
        };
        loop {
            let Run { leg, lane } = self.runs[run];
            from = from.max(leg.from);
            let mut k = map.way(leg.way).next(from);
            let exit = loop {
                let Some(&joint) = map.way(leg.way).joint(k) else {
                    return out;
                };
                let edge = joint.along - joint.mouths[0] - less;
                if edge - joint.line > far || out.len() > 4 {
                    return out;
                }
                let off = leg.joint.is_some_and(|j| usize::from(j[0]) == k);
                // The journey ends before this one.
                if !off && joint.along - joint.mouths[0] >= leg.to {
                    return out;
                }
                let own = (leg.way, k as u16, lane);
                let turn = match off {
                    true => self.turn(map, run),
                    false => Some(map.turn([own, own])),
                };
                let Some(turn) = turn else { return out };
                let long = map.moved(turn).line.long();
                let exit = if off {
                    leg.to - less + long
                } else {
                    joint.along + joint.mouths[1] - less
                };
                out.push(Ahead {
                    node: map.node(leg.way, k),
                    way: leg.way,
                    joint: k as u16,
                    turn,
                    line: edge - joint.line,
                    edge,
                    exit,
                });
                if off {
                    break exit;
                }
                k += 1;
            };
            run += 1;
            from = self.runs[run].leg.from;
            less = from - exit;
        }
    }

    /// A point of its way, so many metres before its middle.
    fn point(&self, map: &Map, by: f32) -> (Vec3, bool) {
        let narrow = self.who.0.is_narrow();
        let on = |run: usize, at: f32| {
            let Run { leg, lane } = self.runs[run];
            let way = map.way(leg.way);
            (way.point(at, way.aside(at, lane, narrow)), way.hangs(at))
        };
        // Two wheels keep to the edge of a lane, and go on beside the middle of a turn.
        let edge = |run: usize, at: f32| {
            let Run { leg, lane } = self.runs[run];
            let way = map.way(leg.way);
            let own = |narrow| way.aside(at, lane, narrow);
            if narrow { own(true) - own(false) } else { 0.0 }
        };
        let turn = |run: usize| {
            let next = self.runs.get(run + 1)?;
            Some(map.moved(map.known(self.runs[run].turn(next)?)?))
        };
        // Metres into the turn after a run.
        let turned = |run: usize, at: f32| {
            let Some(own) = turn(run) else {
                return on(run, self.runs[run].leg.to + at);
            };
            let over = at - own.line.long();
            if at < 0.0 {
                return on(run, self.runs[run].leg.to + at);
            }
            if over > 0.0 {
                return on(run + 1, self.runs[run + 1].leg.from + over);
            }
            let t = at / own.line.long();
            let ends = [
                edge(run, self.runs[run].leg.to),
                edge(run + 1, self.runs[run + 1].leg.from),
            ];
            let aside = ends[0] + (ends[1] - ends[0]) * t;
            (own.line.beside(at, aside), own.hangs)
        };
        let (door, at) = match &self.stage {
            Stage::Way(at) | Stage::Call(at, _) => {
                let (at, leg) = (at + by, self.runs[self.run].leg);
                if at < leg.from
                    && let Some(own) = self.run.checked_sub(1).and_then(turn)
                {
                    return turned(self.run - 1, own.line.long() + at - leg.from);
                }
                if at > leg.to && turn(self.run).is_some() {
                    return turned(self.run, at - leg.to);
                }
                return on(self.run, at);
            }
            Stage::Turn(at) => return turned(self.run, at + by),
            Stage::Out(door, at) | Stage::In(door, at) => (door, *at),
        };
        let run = if matches!(self.stage, Stage::Out(..)) {
            0
        } else {
            self.runs.len() - 1
        };
        // Seen along the line, the lane goes the other way if one drives in in reverse.
        let ahead = if door.nose_in { 1.0 } else { -1.0 };
        let at = at + by * ahead;
        if at < 0.0 {
            return on(run, door.anchor + at * ahead);
        }
        let aside = edge(run, door.anchor) * ahead * (1.0 - smooth(at / 6.0));
        (door.line.beside(at, aside), false)
    }

    fn pose(&self, map: &Map, by: f32) -> Pose {
        let reach = self.half * 0.6;
        let ((front, a), (back, b)) = (self.point(map, by + reach), self.point(map, by - reach));
        ([front, back], a || b)
    }

    /// Where it is, as a share of the last step from 0 to 1.
    pub fn seen(&self, map: &Map, share: f32) -> Option<Driven> {
        let left = (1.0 - share) * self.gone;
        // In reverse it comes from ahead.
        let left = match &self.stage {
            Stage::Out(door, _) if door.nose_in => -left,
            Stage::In(door, _) if !door.nose_in => -left,
            _ => left,
        };
        let (axles, hangs) = match self.was {
            Some((was, hangs)) => {
                let (now, _) = self.pose(map, 0.0);
                let between = |k: usize| add(scale(was[k], 1.0 - share), scale(now[k], share));
                ([between(0), between(1)], hangs)
            }
            None => self.pose(map, -left),
        };
        let long = |door: &Door, at: f32| match door.hides {
            true => smooth((door.line.long() - at) / 5.5),
            false => 1.0,
        };
        let size = match &self.stage {
            Stage::Out(door, at) | Stage::In(door, at) => long(door, *at),
            Stage::Way(at) => {
                let leg = self.runs[self.run].leg;
                let begins = self.comes && self.run == 0;
                let ends = matches!(self.goal, Goal::End) && self.run + 1 == self.runs.len();
                let begins = if begins { at - left - leg.from } else { 9.0 };
                let ends = if ends { leg.to - at + left } else { 9.0 };
                smooth(begins / 6.4) * smooth(ends / 6.4)
            }
            _ => 1.0,
        };
        let size = size * self.size;
        (size > 0.05).then(|| stand(self.who, axles, hangs, size))
    }
}

impl Streets {
    /// Other streets than before. Everyone who was on their way is given back.
    pub fn rebuild(&mut self, map: Map) -> Vec<(u32, Car)> {
        self.map = map;
        self.rows = vec![Vec::new(); self.map.ways.len() * LANES];
        self.boxes = vec![Vec::new(); self.map.nodes.len()];
        self.spare.clear();
        let all = std::mem::take(&mut self.cars).into_iter().enumerate();
        let all = all.filter_map(|(id, car)| Some((id as u32, car?)));
        all.collect()
    }

    /// Who walks beside the streams, and how many of them are out in each country.
    pub fn hear(&mut self, streams: &[Stream]) {
        self.walkers.hear(streams);
    }

    pub fn set_bustle(&mut self, bustle: [f32; 4]) {
        self.bustle = bustle;
    }

    /// Everyone has gone.
    pub fn clear(&mut self) {
        self.cars.clear();
        self.spare.clear();
        self.walkers.forget();
        self.rows.iter_mut().for_each(Vec::clear);
        self.boxes.iter_mut().for_each(Vec::clear);
    }

    pub fn car(&self, id: u32) -> Option<&Car> {
        self.cars.get(id as usize)?.as_ref()
    }

    pub fn car_mut(&mut self, id: u32) -> Option<&mut Car> {
        self.cars.get_mut(id as usize)?.as_mut()
    }

    pub fn count(&self) -> usize {
        self.cars.len() - self.spare.len()
    }

    /// Whether someone stands at the kerb.
    pub fn calls(&self, id: u32) -> bool {
        let car = self.car(id);
        car.is_some_and(|c| c.size >= 1.0 && matches!(c.stage, Stage::Call(..)))
    }

    pub fn cars(&self) -> impl Iterator<Item = (u32, &Car)> {
        let all = self.cars.iter().enumerate();
        all.filter_map(|(id, car)| Some((id as u32, car.as_ref()?)))
    }

    /// One more. It takes its place at once, so that nobody else sets out into it.
    pub fn add(&mut self, car: Car) -> u32 {
        let id = self.spare.pop().unwrap_or(self.cars.len() as u32);
        if id as usize == self.cars.len() {
            self.cars.push(None);
        }
        self.list(id, &car);
        self.cars[id as usize] = Some(car);
        id
    }

    pub fn remove(&mut self, id: u32) -> Option<Car> {
        let car = self.cars.get_mut(id as usize)?.take()?;
        for &(node, ..) in &car.held {
            self.boxes[node as usize].retain(|own| own.0 != id);
        }
        self.spare.push(id);
        Some(car)
    }

    /// Whether nobody is on some parts of the road, or comes to them too soon. Whoever has
    /// waited for long takes a smaller gap.
    pub fn is_free(&self, blocks: &[Block], (own, waited): (u32, f32)) -> bool {
        let (react, brake) = if waited > 6.0 { (0.5, 2.8) } else { (1.4, 2.1) };
        blocks.iter().all(|&(way, lane, [from, to])| {
            self.rows[row(way, lane)].iter().all(|t| {
                if t.car == own || t.at - t.half > to + 0.8 {
                    return true;
                }
                let gap = from - t.at - t.half;
                gap > t.speed * t.speed / (2.0 * brake) + react * t.speed + 1.0
            })
        })
    }

    /// Whether somebody else is on their way through a door that lies so near to another
    /// one that both would meet.
    pub fn is_shared(&self, door: &Door, own: u32) -> bool {
        let points = |door: &Door| {
            let step = door.line.long() / 8.0;
            let at = |k: u32| flat(door.line.at(k as f32 * step));
            (0..=8).map(at).collect::<Vec<_>>()
        };
        let mine = points(door);
        self.cars().any(|(id, car)| {
            let (Stage::Out(other, _) | Stage::In(other, _)) = &car.stage else {
                return false;
            };
            let far = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
            let reach = door.line.long() + other.line.long();
            id != own
                && far(mine[0], flat(other.line.at(0.0))) < reach
                && (points(other).iter()).any(|a| mine.iter().any(|b| far(*a, *b) < NARROW))
        })
    }

    /// Whether there is room on a lane around a place.
    pub fn has_room(&self, way: u32, lane: u8, at: f32, half: f32) -> bool {
        let mut near = self.rows[row(way, lane)].iter();
        near.all(|t| (t.at - at).abs() > t.half + half + 4.0)
    }

    /// Write down where someone is in the way.
    fn list(&mut self, id: u32, car: &Car) {
        let thing = |at: f32| Thing {
            at,
            half: car.half,
            speed: car.speed,
            car: id,
            next: None,
            waits: car.waits,
        };
        let Run { leg, lane } = car.runs[car.run];
        match &car.stage {
            Stage::Way(at) | Stage::Call(at, _) => {
                let next = car.ahead(&mut self.map, 60.0);
                let next = next.iter().find(|a| a.edge > -car.half);
                let next = next.map(|a| {
                    let held = car.held.iter().any(|h| h.0 == a.node);
                    (a.joint, a.turn, held)
                });
                if let Some((joint, ..)) = next {
                    self.map.count(leg.way, joint);
                }
                self.rows[row(leg.way, lane)].push(Thing { next, ..thing(*at) });
            }
            Stage::Turn(at) => {
                let Some(turn) = car.turn(&mut self.map, car.run) else {
                    return;
                };
                let long = self.map.moved(turn).line.long();
                if *at < car.half + 1.0 {
                    self.rows[row(leg.way, lane)].push(thing(leg.to + at));
                }
                let next = car.runs[car.run + 1];
                let there = next.leg.from - (long - at);
                // Whoever drives into a lot behind the junction sees it come.
                let edge = leg.joint.map_or(there, |[_, on]| {
                    let joint = self.map.way(next.leg.way).flow.joints[usize::from(on)];
                    joint.along - joint.mouths[0]
                });
                let comes = long - at < 14.0 && there - car.half > edge + 2.0;
                if comes || long - at < car.half + 1.0 {
                    self.rows[row(next.leg.way, next.lane)].push(thing(there));
                }
            }
            Stage::Out(door, at) | Stage::In(door, at) => {
                // Others already make room for someone who comes out of a lot.
                let comes = matches!(car.stage, Stage::Out(..));
                let blocks = if comes || *at < 0.4 * door.line.long() {
                    door.sweeps.clone()
                } else {
                    self.map.blocks(door, car.half, *at)
                };
                for (way, lane, [from, to]) in blocks {
                    self.rows[row(way, lane)].push(Thing {
                        half: (to - from) * 0.5,
                        speed: 0.0,
                        ..thing((from + to) * 0.5)
                    });
                }
            }
        }
    }

    /// Who goes ahead of someone, up to so many metres: the metres between both, and how
    /// fast that one is.
    fn leader(&self, id: u32, car: &Car, far: f32) -> Option<(f32, f32)> {
        let gap = |ahead: f32, t: &Thing| (ahead - t.half - car.half, t.speed);
        let Run { leg, lane } = car.runs[car.run];
        let turn = |run: usize| {
            let next = car.runs.get(run + 1)?;
            Some((self.map.known(car.runs[run].turn(next)?)?, *next))
        };
        // Metres from its middle to the end of this way.
        let mut rest = match car.stage {
            Stage::Way(at) => {
                let all = &self.rows[row(leg.way, lane)];
                let first = all.partition_point(|t| t.at <= at);
                let ends = if leg.joint.is_some() {
                    leg.to
                } else {
                    f32::MAX
                };
                let mut ahead = all[first..].iter().filter(|t| t.car != id);
                // Whoever is past the turn does not matter, but for its tail.
                let next = ahead.find(|t| t.at - t.half < ends + 0.6);
                if let Some(t) = next {
                    return (t.at - at < far).then(|| gap(t.at - at, t));
                }
                leg.to - at
            }
            Stage::Turn(at) => -at,
            _ => return None,
        };
        let mut run = car.run;
        while rest < far {
            let (turn, next) = turn(run)?;
            let own = self.map.moved(turn);
            // Those who go the same way through the junction.
            let same = self.boxes[own.node as usize].iter();
            let same = same.filter(|b| b.1 == turn && b.0 != id);
            let same = same.filter_map(|b| {
                let other = self.car(b.0)?;
                let Stage::Turn(at) = other.stage else {
                    return None;
                };
                (other.runs[other.run].turn(other.runs.get(other.run + 1)?)?
                    == car.runs[run].turn(&next)?)
                .then_some((rest + at, other))
            });
            let same = same.filter(|(ahead, _)| *ahead > 0.0);
            let near = same.min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((ahead, other)) = near {
                return Some((ahead - other.half - car.half, other.speed));
            }
            rest += own.line.long();
            let all = &self.rows[row(next.leg.way, next.lane)];
            let from = next.leg.from;
            let first = all.partition_point(|t| t.at + t.half <= from);
            if let Some(t) = all[first..].iter().find(|t| t.car != id) {
                let ahead = rest + t.at - from;
                return (ahead < far).then(|| gap(ahead, t));
            }
            rest += next.leg.to - from;
            run += 1;
        }
        None
    }

    /// Whether someone may go through a junction, and through all that follow it without
    /// room to wait before them.
    fn admits(
        &mut self,
        (id, car): (u32, &Car),
        all: &[Ahead],
        now: f64,
    ) -> Option<Vec<(u32, u32, f32)>> {
        let mut out = Vec::new();
        for (k, own) in all.iter().enumerate() {
            if car.held.iter().any(|h| h.0 == own.node) {
                continue;
            }
            let enough = !out.is_empty() && own.line - all[k - 1].exit > 2.0 * car.half + 1.0;
            if enough {
                break;
            }
            if !self.lets((id, car), own, now) {
                return None;
            }
            out.push((own.node, own.turn, own.exit));
        }
        Some(out)
    }

    /// Whether it is too late to go on to a junction that one may still stop before.
    fn is_red(&self, own: &Ahead, now: f64) -> bool {
        let joint = self.map.way(own.way).flow.joints[usize::from(own.joint)];
        joint.light.is_some_and(|l| l.since(now) >= AMBER + 1.4)
    }

    fn rank(&self, way: u32, joint: u16, turn: u32) -> u8 {
        let yields = self.map.way(way).flow.joints[usize::from(joint)].yields;
        2 * u8::from(yields) + u8::from(self.map.moved(turn).across)
    }

    fn lets(&mut self, (id, car): (u32, &Car), own: &Ahead, now: f64) -> bool {
        let joint = self.map.way(own.way).flow.joints[usize::from(own.joint)];
        let front = (own.line - car.half).max(0.0);
        let since = joint.light.map(|l| l.since(now));
        let comes = f64::from(front / car.speed.max(4.0));
        // At the end of green, those who wait to turn across the road go at last.
        let late = since.is_some_and(|s| (AMBER - 1.0..AMBER + 1.2).contains(&s))
            && self.map.moved(own.turn).across
            && front < 1.5
            && car.waits > 2.0;
        if since.is_some_and(|s| s + comes >= AMBER) && !late {
            return false;
        }
        let (to_way, to_lane, exit) = self.map.moved(own.turn).to;
        let inside = std::mem::take(&mut self.boxes[own.node as usize]);
        // Metres that those take behind it who are still in there.
        let mut taken = 0.0;
        let clear = inside.iter().all(|&(other, turn, half)| {
            if other == id {
                return true;
            }
            let there = self.map.moved(turn);
            let long = there.line.long();
            // Metres from its middle to where it leaves the junction.
            let held = self
                .car(other)
                .map(|c| c.held.iter().find(|h| h.0 == own.node));
            let exit = held.flatten().map_or(long, |h| h.2);
            if (there.to.0, there.to.1) == (to_way, to_lane) && exit > 0.0 {
                taken += 2.0 * half + 2.0;
            }
            // Whoever goes the same way goes ahead. Others have to be past the place where
            // both ways meet.
            let last = self.map.meet(turn, own.turn);
            turn == own.turn || last.is_none_or(|last| long - exit - half > last)
        });
        self.boxes[own.node as usize] = inside;
        if !clear {
            return false;
        }
        // Nobody waits in a junction because there is no room behind it.
        for t in &self.rows[row(to_way, to_lane)] {
            if t.car == id || t.at <= exit {
                continue;
            }
            if t.speed < 3.0 {
                if t.at - t.half - exit - taken < 2.0 * car.half + 1.5 {
                    return false;
                }
                break;
            }
            taken += 2.0 * t.half + 2.0;
        }
        (late || !self.gives_way((id, car), own, now)) && !self.is_walked(car, own, now)
    }

    /// Whether somebody comes who may go first.
    fn gives_way(&mut self, (id, car): (u32, &Car), own: &Ahead, now: f64) -> bool {
        let rank = self.rank(own.way, own.joint, own.turn);
        if rank == 0 {
            return false;
        }
        let ahead = match car.waits {
            w if w > 20.0 => 1.6,
            w if w > 9.0 => 2.8,
            _ => 4.2,
        };
        let mut rivals: Vec<(u32, u16, u32)> = Vec::new();
        for &(way, k) in &self.map.nodes[own.node as usize] {
            if way == own.way {
                continue;
            }
            let there = self.map.way(way);
            let joint = there.flow.joints[usize::from(k)];
            if joint.light.is_some_and(|l| l.since(now) >= AMBER) {
                continue;
            }
            let edge = joint.along - joint.mouths[0];
            for lane in 0..LANES as u8 {
                let all = &self.rows[row(way, lane)];
                let next = all.partition_point(|t| t.at + t.half < edge + 0.5);
                for t in all[..next].iter().rev().take(2) {
                    let Some((joint, turn, held)) = t.next else {
                        continue;
                    };
                    let front = (edge - t.at - t.half).max(0.0);
                    // Someone who cannot go on holds up nobody.
                    let stuck = t.speed < 0.5 && t.waits > 3.0;
                    let soon = front / t.speed.max(3.0) < ahead;
                    if joint == k && !held && soon && !stuck && t.car != id {
                        rivals.push((way, k, turn));
                    }
                }
            }
        }
        rivals.into_iter().any(|(way, joint, turn)| {
            self.rank(way, joint, turn) < rank && self.map.meet(own.turn, turn).is_some()
        })
    }

    /// Whether somebody will be on the stripes before the junction or behind it when this
    /// one gets there.
    fn is_walked(&mut self, car: &Car, own: &Ahead, now: f64) -> bool {
        let there = self.map.moved(own.turn);
        let (to, from) = (there.to, there.from);
        let speed = if there.straight {
            car.speed.max(5.0)
        } else {
            car.speed.clamp(3.2, 4.5)
        };
        let joints = &self.map.nodes[own.node as usize];
        let leaves = joints.iter().find(|n| {
            let joint = self.map.way(n.0).flow.joints[usize::from(n.1)];
            n.0 == to.0 && (-0.1..6.0).contains(&(to.2 - joint.along - joint.mouths[1]))
        });
        let come = (own.way, own.joint, 0, from.1, own.edge - 2.3);
        let leave = leaves.map(|n| {
            let joint = self.map.way(n.0).flow.joints[usize::from(n.1)];
            let past = to.2 - joint.along - joint.mouths[1];
            (n.0, n.1, 1, to.1, own.exit - past + 2.3)
        });
        for (way, joint, after, lane, far) in std::iter::once(come).chain(leave) {
            let own = self.map.way(way);
            let on = own.flow.joints[usize::from(joint)];
            let along = if after == 0 {
                on.along - on.mouths[0] - 2.3
            } else {
                on.along + on.mouths[1] + 2.3
            };
            let spot = own.point(along, own.aside(along, lane, false));
            let first = (far - car.half).max(0.0) / speed;
            let last = (far + car.half + 0.5).max(0.0) / speed;
            let times = [first - 0.7, (first + last) * 0.5, last + 0.3];
            for &(walked, crossing) in &own.stripes[usize::from(joint)][after] {
                let walk = self.map.way(walked);
                let over = walk.flow.crossings[usize::from(crossing)];
                let level = self.bustle[walk.flow.country as usize];
                let aside = over.aside.unwrap_or(0.0);
                let key = (walk.flow.key, SIDEWALK);
                let people = self.walkers.row(key, now, queues::sidewalk);
                for time in times {
                    let time = now + f64::from(time.max(0.0));
                    let [from, to] = [over.kerbs[0] - 0.2, over.kerbs[1]].map(f64::from);
                    let on = queues::between(people, [from, to], |p| p.at(time));
                    let mut on = on.filter(|(p, _)| p.who.share < level);
                    let hit = on.any(|(_, at)| {
                        let ([x, z], ahead) = walk.middle(at as f32);
                        let [x, z] = [x - ahead[1] * aside, z + ahead[0] * aside];
                        (x - spot[0]).hypot(z - spot[2]) < WIDE + 0.9
                    });
                    if hit {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// Everyone goes on for one [`STEP`], which ends at `now`.
    pub fn step(&mut self, now: f64) -> Vec<(u32, News)> {
        self.rows.iter_mut().for_each(Vec::clear);
        self.map.empty();
        let all = std::mem::take(&mut self.cars);
        for (id, car) in all.iter().enumerate() {
            if let Some(car) = car {
                self.list(id as u32, car);
            }
        }
        self.cars = all;
        for row in &mut self.rows {
            row.sort_by(|a, b| a.at.total_cmp(&b.at));
        }
        let mut news = Vec::new();
        for id in 0..self.cars.len() as u32 {
            let Some(mut car) = self.cars[id as usize].take() else {
                continue;
            };
            let own = self.go(id, &mut car, now);
            news.extend(own.map(|own| (id, own)));
            self.cars[id as usize] = Some(car);
        }
        news
    }

    fn go(&mut self, id: u32, car: &mut Car, now: f64) -> Option<News> {
        car.was = None;
        if car.size < 1.0 {
            car.size -= STEP;
            car.gone = 0.0;
            return (car.size <= 0.0).then_some(News::Lost);
        }
        match &mut car.stage {
            Stage::Call(_, left) => {
                *left -= STEP;
                (car.gone, car.speed) = (0.0, 0.0);
                return (*left <= 0.0).then_some(News::There);
            }
            Stage::Out(door, at) => {
                let cruise = if door.nose_in { REVERSE } else { DRIVE };
                let end = if door.nose_in { 0.25 } else { DRIVE };
                car.speed = (car.speed + 1.4 * STEP).min(cruise).min(slowing(*at, end));
                car.gone = car.speed * STEP;
                *at -= car.gone;
                if *at <= 0.0 {
                    let (from, over) = (door.anchor, -*at);
                    let forward = !door.nose_in;
                    car.was = Some({
                        let mut before = car.clone();
                        if let Stage::Out(_, at) = &mut before.stage {
                            *at += before.gone;
                        }
                        before.pose(&self.map, 0.0)
                    });
                    car.stage = Stage::Way(from + if forward { over } else { 0.0 });
                    if !forward {
                        car.speed = 0.0;
                    }
                }
                return None;
            }
            Stage::In(door, at) => {
                let rest = door.line.long() - *at;
                let cruise = if door.nose_in { DRIVE } else { REVERSE };
                let top = slowing(rest * 0.6, 0.2);
                car.speed = (car.speed + 1.4 * STEP).min(cruise).min(top);
                car.gone = (car.speed * STEP).min(rest);
                *at += car.gone;
                return (rest < 0.03).then_some(News::There);
            }
            _ => {}
        }
        self.drive(id, car, now)
    }

    fn drive(&mut self, id: u32, car: &mut Car, now: f64) -> Option<News> {
        let leg = car.runs[car.run].leg;
        let last = car.run + 1 == car.runs.len();
        let usual = self.map.way(leg.way).speed() * car.pace;
        let far = car.speed * car.speed / (2.0 * 1.7) + car.speed * 1.2 + 9.0;
        let mut top = usual.min(car.speed + PUSH * STEP);
        let turning = |map: &Map, turn: u32| {
            let own = map.moved(turn);
            match (own.straight, own.across) {
                (true, _) => f32::MAX,
                (_, true) => ACROSS,
                _ => NEAR,
            }
        };
        // The end of the way.
        match car.stage {
            Stage::Way(at) if last => {
                let rest = leg.to - at;
                top = top.min(match &car.goal {
                    Goal::Park(door) if door.nose_in => slowing(rest, DRIVE),
                    Goal::Park(_) | Goal::Call(_) => safe(rest + 0.05, 0.0).max(0.25),
                    Goal::Gate(pass) => {
                        // It stands before the gate until it has to go, and gains speed so
                        // that it passes in the right moment.
                        let way = car.half + 1.0;
                        let left = calls::until(*pass, now) as f32;
                        if left <= 0.0 {
                            return Some(News::There);
                        }
                        if left > (2.0 * way / PUSH).sqrt() {
                            safe(rest - way, 0.0)
                        } else {
                            let push = 2.0 * (rest - car.speed * left) / (left * left);
                            (car.speed + push * STEP).clamp(0.0, 6.0)
                        }
                    }
                    Goal::End => top,
                });
            }
            Stage::Way(at) => {
                if let Some(turn) = car.turn(&mut self.map, car.run) {
                    top = top.min(slowing(leg.to - at, turning(&self.map, turn)));
                }
            }
            Stage::Turn(_) => {
                if let Some(turn) = car.turn(&mut self.map, car.run) {
                    top = top.min(turning(&self.map, turn));
                }
            }
            _ => {}
        }
        let leader = self.leader(id, car, far + 12.0);
        if let Some((gap, speed)) = leader {
            top = top.min(safe(gap - SPACE, speed));
        }
        // Metres from its front to where whoever goes ahead ends.
        let clear = leader.map_or(f32::MAX, |l| l.0);
        // Whoever stands before a junction because of somebody else lets others through.
        if car.speed < 0.3 && car.waits > 1.0 {
            let boxes = &mut self.boxes;
            car.held.retain(|&(node, turn, exit)| {
                let inside = exit < self.map.moved(turn).line.long() + car.half;
                if !inside {
                    boxes[node as usize].retain(|b| b.0 != id);
                }
                inside
            });
        }
        // Far enough to know whether there is room behind the next one to stand.
        let ahead = car.ahead(&mut self.map, far + car.half + 26.0);
        // Whoever was held up until the light changed stays before the line.
        if let Some(own) = ahead.first()
            && self.is_red(own, now)
            && own.line - car.half > car.speed * car.speed / (2.0 * BRAKE) + 1.6
        {
            for (node, ..) in car.held.drain(..) {
                self.boxes[node as usize].retain(|b| b.0 != id);
            }
        }
        for (k, own) in ahead.iter().enumerate() {
            if car.held.iter().any(|h| h.0 == own.node) {
                continue;
            }
            // Its front is in there already.
            if own.edge - car.half < -0.2 {
                self.boxes[own.node as usize].push((id, own.turn, car.half));
                car.held.push((own.node, own.turn, own.exit));
                continue;
            }
            // As long as it could still stop there, others may go before it. And nobody asks
            // for those who go ahead.
            let front = own.line - car.half;
            let near = front < car.speed * car.speed / (2.0 * BRAKE) + 1.1 * car.speed + 1.5;
            if !near {
                break;
            }
            if clear < front - 1.0 {
                top = top.min(safe(front, 0.0));
                break;
            }
            match self.admits((id, car), &ahead[k..], now) {
                Some(held) => {
                    for (node, turn, exit) in held {
                        self.boxes[node as usize].push((id, turn, car.half));
                        car.held.push((node, turn, exit));
                    }
                }
                None => {
                    let gap = own.line - car.half;
                    // Past the line it still stops before the junction.
                    let gap = if gap < -0.5 {
                        own.edge - car.half - 0.3
                    } else {
                        gap
                    };
                    top = top.min(safe(gap, 0.0));
                    break;
                }
            }
        }
        car.speed = top.max(0.0);
        car.gone = car.speed * STEP;
        car.waits = match car.speed {
            v if v < 0.3 => car.waits + STEP,
            v if v > 1.2 => 0.0,
            _ => car.waits,
        };
        let boxes = &mut self.boxes;
        let (gone, half) = (car.gone, car.half);
        car.held.retain_mut(|(node, _, exit)| {
            *exit -= gone;
            let stays = *exit > -half - 0.3;
            if !stays {
                boxes[*node as usize].retain(|b| b.0 != id);
            }
            stays
        });
        let gates = matches!(car.goal, Goal::Gate(_)) && last;
        if car.waits > PATIENCE && !gates {
            car.give_up();
            return None;
        }
        match car.stage {
            Stage::Way(at) => {
                let at = at + car.gone;
                car.stage = Stage::Way(at);
                if at < leg.to - if last { 0.04 } else { 0.0 } {
                    return None;
                }
                if !last {
                    car.stage = Stage::Turn(at - leg.to);
                    return None;
                }
                match &car.goal {
                    Goal::Gate(_) => {
                        car.stage = Stage::Way(leg.to);
                        return None;
                    }
                    Goal::End => return Some(News::There),
                    Goal::Call(seconds) => car.stage = Stage::Call(at, *seconds),
                    Goal::Park(door) => {
                        // Others on this lane stay behind.
                        let own = (door.way, door.lane);
                        let over = door.sweeps.iter().filter(|s| (s.0, s.1) != own);
                        let over: Vec<Block> = over.copied().collect();
                        if !self.is_free(&over, (id, car.waits)) || self.is_shared(door, id) {
                            // Nobody stands in the way of all others for long.
                            if car.waits > STUBBORN {
                                car.give_up();
                                return None;
                            }
                            car.stage = Stage::Way(leg.to - 0.02);
                            (car.speed, car.gone) = (0.0, 0.0);
                            car.waits += STEP;
                            return None;
                        }
                        let into = if door.nose_in { at - leg.to } else { 0.0 };
                        let mut before = car.clone();
                        before.stage = Stage::Way(at - car.gone);
                        car.was = Some(before.pose(&self.map, 0.0));
                        car.stage = Stage::In(door.clone(), into.max(0.0));
                        car.waits = 0.0;
                    }
                }
            }
            Stage::Turn(at) => {
                let at = at + car.gone;
                let turn = car.turn(&mut self.map, car.run)?;
                let over = at - self.map.moved(turn).line.long();
                car.stage = if over < 0.0 {
                    Stage::Turn(at)
                } else {
                    car.run += 1;
                    Stage::Way(car.runs[car.run].leg.from + over)
                };
            }
            _ => {}
        }
        None
    }
}

/// How many people are out in each country at a moment.
pub fn bustle(now: &crate::sky::Moment) -> [f32; 4] {
    let mut out = [0.0; 4];
    for country in Country::ALL {
        out[country as usize] = country.bustle(now);
    }
    out
}
