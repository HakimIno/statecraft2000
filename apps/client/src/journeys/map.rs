//! The streets as whoever drives there sees them: which way leads where, how one turns
//! from one into another, and how one gets to a house beside it. Worked out from the
//! [streams](crate::roads::Flow), and the same as long as they are.
use crate::{
    camera::Vec3,
    roads::{Flow, Hop, Joint, V2},
    scene::{cell_at, neighbours},
    terrain,
    traffic::{FAST, SPEED},
};
use game_core::grid::Cell;
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap, HashSet},
    sync::Arc,
};

/// Half of the width of a vehicle, and how near the middles of two may pass each other.
pub const WIDE: f32 = 0.95;
const PASS: f32 = 2.4;
/// Nobody needs more room than this to turn: a radius in metres.
const WIDEST: f32 = 4.6;
/// And nobody turns with less than this.
const TIGHT: f32 = 2.2;
/// The middle of the stripes that people cross on, from the edge of a junction.
const STRIPES: f32 = 2.3;

fn sub(a: V2, b: V2) -> V2 {
    [a[0] - b[0], a[1] - b[1]]
}

fn dot(a: V2, b: V2) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}

fn go(from: V2, way: V2, far: f32) -> V2 {
    [from[0] + way[0] * far, from[1] + way[1] * far]
}

pub fn flat([x, _, z]: Vec3) -> V2 {
    [x, z]
}

fn long(a: V2) -> f32 {
    a[0].hypot(a[1])
}

/// One stream, for whoever drives along it.
#[derive(Clone, Debug)]
pub struct Way {
    pub flow: Arc<Flow>,
    /// 1 where traffic keeps to the right, and -1 where it keeps to the left.
    side: f32,
    /// The first of its joints among all of the map.
    first: usize,
    /// Who walks over the road before each joint and after it: a way, and which of its
    /// crossings.
    pub stripes: Vec<[Vec<(u32, u8)>; 2]>,
}

impl Way {
    fn hop(&self, along: f32) -> (&Hop, f32) {
        let hops = &self.flow.hops;
        let next = hops.partition_point(|h| h.start <= along);
        let hop = &hops[next.saturating_sub(1)];
        (hop, along - hop.start)
    }

    /// The middle of the road so many metres along, and the way it goes there. Beyond its
    /// ends it runs straight on.
    pub fn middle(&self, along: f32) -> (V2, V2) {
        let (hop, into) = self.hop(along);
        let inside = into.clamp(0.0, hop.length);
        let (at, way) = hop.course(inside / hop.length);
        (go(at, way, into - inside), way)
    }

    /// A point so many metres to the right of that, on the road.
    pub fn point(&self, along: f32, aside: f32) -> Vec3 {
        let ([x, z], way) = self.middle(along);
        let [x, z] = [x - way[1] * aside, z + way[0] * aside];
        let (hop, into) = self.hop(along);
        let height = hop.height((into / hop.length).clamp(0.0, 1.0));
        [x, height.unwrap_or_else(|| terrain::height(x, z)), z]
    }

    /// Whether the road hangs there.
    pub fn hangs(&self, along: f32) -> bool {
        self.hop(along).0.deck.is_some()
    }

    /// How far to the right of the middle a lane lies. Whoever is narrow keeps to the edge
    /// of the last one.
    pub fn aside(&self, along: f32, lane: u8, narrow: bool) -> f32 {
        let (hop, into) = self.hop(along);
        let rows = hop.row((into / hop.length).clamp(0.0, 1.0));
        let own = if narrow && lane + 1 >= hop.lanes.max(1) {
            rows.cycle
        } else {
            rows.at[usize::from(lane)]
        };
        own * self.side
    }

    /// The lanes that go all the way from one place to another, but for those of buses.
    pub fn lanes(&self, [from, to]: [f32; 2], bus: bool) -> u8 {
        let hops = self.flow.hops.iter();
        let own = hops.filter(|h| h.start < to && h.start + h.length > from);
        let own = own.map(|h| match h.bus {
            Some(lane) if !bus => lane.min(h.lanes),
            _ => h.lanes,
        });
        own.min().unwrap_or(0)
    }

    /// Metres per second.
    pub fn speed(&self) -> f32 {
        let fast = self.flow.hops[0].fast;
        if fast { FAST as f32 } else { SPEED as f32 }
    }

    pub fn long(&self) -> f32 {
        self.flow.length
    }

    /// Where it leaves the junction in which it begins, if it does.
    pub fn begins(&self) -> f32 {
        let first = self.flow.joints.first().filter(|j| j.along < 1.0);
        first.map_or(0.0, |j| j.along + j.mouths[1])
    }

    /// The first joint whose far edge lies ahead.
    pub fn next(&self, along: f32) -> usize {
        let joints = &self.flow.joints;
        joints.partition_point(|j| j.along + j.mouths[1] <= along)
    }

    pub fn joint(&self, k: usize) -> Option<&Joint> {
        self.flow.joints.get(k)
    }

    /// The nearest point of the road to one on the map: metres along and to the right.
    fn nearest(&self, at: V2, around: f32) -> (f32, f32) {
        const LOOKS: u32 = 48;
        const REACH: f32 = 24.0;
        let place = |k: u32| around + REACH * (k as f32 / LOOKS as f32 * 2.0 - 1.0);
        let places = (0..=LOOKS).map(place);
        let places = places.filter(|s| (0.0..=self.long()).contains(s));
        let far = |along: f32| long(sub(at, self.middle(along).0));
        let along = places.min_by(|a, b| far(*a).total_cmp(&far(*b)));
        let along = along.unwrap_or(around);
        let (middle, way) = self.middle(along);
        let off = sub(at, middle);
        let along = (along + dot(off, way)).clamp(0.0, self.long());
        (along, off[1] * way[0] - off[0] * way[1])
    }
}

/// One way on which a house has its front: where along it, and whether the house lies on
/// the side that its traffic keeps to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Access {
    pub way: u32,
    pub along: f32,
    pub near: bool,
}

/// Where a journey may begin or end: a way, metres along it, and seconds that it takes to
/// get from there into the lot or back.
pub type Spot = (u32, f32, f32);

/// A part of a journey along one way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leg {
    pub way: u32,
    pub from: f32,
    pub to: f32,
    /// The joint at which one turns off, and that of the next way.
    pub joint: Option<[u16; 2]>,
}

/// A turn, or the way straight on, through a junction: from the joint of one way and a
/// lane there to those of another.
pub type Turn = [(u32, u16, u8); 2];

/// The line that a [`Turn`] follows between the edges of the junction.
#[derive(Clone, Debug)]
pub struct Move {
    pub node: u32,
    pub line: Track,
    /// The road hangs there.
    pub hangs: bool,
    /// Metres along the way that it comes from where it begins.
    pub start: f32,
    /// Where it leads: a way, a lane and metres along.
    pub to: (u32, u8, f32),
    pub from: (u32, u8),
    /// It crosses the way of those who come against it.
    pub across: bool,
    pub straight: bool,
}

/// A line through some points.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    points: Vec<Vec3>,
    marks: Vec<f32>,
}

impl Track {
    pub fn new(points: Vec<Vec3>) -> Self {
        let mut marks = vec![0.0];
        for p in points.windows(2) {
            let far = (p[1][0] - p[0][0]).hypot(p[1][2] - p[0][2]);
            marks.push(marks[marks.len() - 1] + far.max(1e-4));
        }
        Self { points, marks }
    }

    pub fn long(&self) -> f32 {
        self.marks[self.marks.len() - 1]
    }

    /// A point so many metres along. It goes on straight at both ends.
    pub fn at(&self, along: f32) -> Vec3 {
        let next = self.marks.partition_point(|&m| m <= along);
        let k = next.clamp(1, self.marks.len() - 1);
        let (a, b) = (self.points[k - 1], self.points[k]);
        let t = (along - self.marks[k - 1]) / (self.marks[k] - self.marks[k - 1]);
        [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
    }

    /// The radius of its sharpest bend.
    fn radius(&self) -> f32 {
        const LOOK: f32 = 0.4;
        let looks = 1..(self.long() / LOOK) as u32;
        let radius = looks.map(|k| {
            let at = k as f32 * LOOK;
            let turned = dot(self.way(at - LOOK), self.way(at + LOOK));
            2.0 * LOOK / turned.clamp(-1.0, 1.0).acos().max(1e-3)
        });
        radius.fold(f32::MAX, f32::min)
    }

    /// A point so many metres to the right of it.
    pub fn beside(&self, along: f32, aside: f32) -> Vec3 {
        let ([x, y, z], way) = (self.at(along), self.way(along));
        [x - way[1] * aside, y, z + way[0] * aside]
    }

    /// The way it goes on the map.
    pub fn way(&self, along: f32) -> V2 {
        let [a, b] = [along - 0.1, along + 0.1].map(|s| self.at(s));
        let off = [b[0] - a[0], b[2] - a[2]];
        let far = long(off).max(1e-6);
        off.map(|v| v / far)
    }
}

/// A smooth bend from one place and direction to another.
fn bend((a, u): (V2, V2), (b, v): (V2, V2)) -> impl Fn(f32) -> V2 {
    let turned = u[0] * v[1] - u[1] * v[0];
    let gap = sub(b, a);
    let far = long(gap);
    // Metres from both ends to where the two directions meet.
    let ahead = [
        (gap[0] * v[1] - gap[1] * v[0]) / turned,
        (gap[0] * u[1] - gap[1] * u[0]) / turned,
    ];
    let meet = turned.abs() > 0.15 && ahead.iter().all(|&s| s > 0.0 && s < 3.0 * far);
    // With this share of them it is as good as the arc of a circle.
    let [one, two] = if meet {
        ahead.map(|s| 0.56 * s)
    } else {
        [far * 0.36; 2]
    };
    let (p, q) = (go(a, u, one), go(b, v, -two));
    move |t: f32| {
        let s = 1.0 - t;
        let own = [s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t];
        [0, 1].map(|k| own[0] * a[k] + own[1] * p[k] + own[2] * q[k] + own[3] * b[k])
    }
}

/// How someone gets from a lane to a place on a lot, or from there to the lane.
#[derive(Clone, Debug, PartialEq)]
pub struct Door {
    pub way: u32,
    pub lane: u8,
    /// Where one leaves the lane or comes to it.
    pub anchor: f32,
    /// From the lane to the place.
    pub line: Track,
    /// One drives in forward, and so one comes out in reverse. Or the other way round.
    pub nose_in: bool,
    /// Nobody can see where cars stand there. They go out of sight on the last metres.
    pub hides: bool,
    /// What of each lane one is in the way of: a way, a lane, and metres along it.
    pub sweeps: Vec<Block>,
    pub bay: Bay,
    all: Vec<Access>,
}

impl Door {
    /// The ways have other numbers now. Returns whether all of them are still there.
    pub fn rename(&mut self, name: &impl Fn(u32) -> Option<u32>) -> bool {
        let ways = [&mut self.way].into_iter();
        let ways = ways.chain(self.sweeps.iter_mut().map(|s| &mut s.0));
        let mut ways = ways.chain(self.all.iter_mut().map(|a| &mut a.way));
        ways.all(|way| name(*way).map(|now| *way = now).is_some())
    }
}

/// A part of a lane on which somebody is in the way: a way, a lane and metres along it.
pub type Block = (u32, u8, [f32; 2]);

/// Where a car stands on a lot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bay {
    pub at: Vec3,
    /// The direction that leads from the road into the lot.
    pub inward: V2,
    pub nose_in: bool,
    pub hides: bool,
    /// The floor of a garage, which may lie above or below the ground.
    pub level: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Map {
    pub ways: Vec<Way>,
    /// The ways that meet in each junction, and which of their joints that is.
    pub nodes: Vec<Vec<(u32, u16)>>,
    /// The junction of each joint, for all ways one after another.
    node_of: Vec<u32>,
    /// How many are on their way to each joint now.
    load: Vec<u8>,
    names: HashMap<u64, u32>,
    /// The ways that come through a cell, and how far along they are there.
    passes: HashMap<Cell, Vec<(u32, f32)>>,
    moves: Vec<Move>,
    known: HashMap<Turn, u32>,
    meets: HashMap<(u32, u32), Option<f32>>,
    /// From one joint to another where nobody can turn.
    tight: HashSet<((u32, u16), (u32, u16))>,
}

impl Map {
    pub fn new(flows: &[Arc<Flow>]) -> Self {
        let mut own = Self::default();
        let mut nodes: HashMap<[u32; 2], u32> = HashMap::new();
        for flow in flows {
            let way = own.ways.len() as u32;
            let first = own.node_of.len();
            for (k, joint) in flow.joints.iter().enumerate() {
                let next = nodes.len() as u32;
                let node = *nodes.entry(joint.at.map(f32::to_bits)).or_insert(next);
                if node == next {
                    own.nodes.push(Vec::new());
                }
                own.nodes[node as usize].push((way, k as u16));
                own.node_of.push(node);
            }
            for hop in &flow.hops {
                let mut last = None;
                for k in 0..=4 {
                    let t = k as f32 / 4.0;
                    let [x, z] = hop.course(t).0;
                    let cell = cell_at(x, z);
                    if let Some(cell) = cell.filter(|_| cell != last) {
                        let along = hop.start + hop.length * t;
                        own.passes.entry(cell).or_default().push((way, along));
                    }
                    last = cell;
                }
            }
            own.names.insert(flow.name, way);
            own.ways.push(Way {
                flow: flow.clone(),
                side: if flow.country.keeps_left() { -1.0 } else { 1.0 },
                first,
                stripes: vec![Default::default(); flow.joints.len()],
            });
        }
        own.load = vec![0; own.node_of.len()];
        own.paint_stripes();
        own.try_turns();
        own
    }

    /// Find the turns that are too sharp for anyone.
    fn try_turns(&mut self) {
        for node in 0..self.nodes.len() {
            let arms = self.nodes[node].clone();
            for (from, to) in arms.iter().flat_map(|a| arms.iter().map(move |b| (*a, *b))) {
                if self.may_turn(from, to) {
                    let turn = self.turn([(from.0, from.1, 0), (to.0, to.1, 0)]);
                    if self.moved(turn).line.radius() < TIGHT {
                        self.tight.insert((from, to));
                    }
                }
            }
        }
    }

    /// Find who walks over which road.
    fn paint_stripes(&mut self) {
        let mut found: Vec<(u32, u16, usize, (u32, u8))> = Vec::new();
        for (walked, way) in self.ways.iter().enumerate() {
            for (c, over) in way.flow.crossings.iter().enumerate() {
                let Some(aside) = over.aside else { continue };
                let along = (over.kerbs[0] + over.kerbs[1]) * 0.5;
                let near = |j: &Joint| (j.along - along).abs();
                let joints = way.flow.joints.iter().enumerate();
                let own = joints.min_by(|a, b| near(a.1).total_cmp(&near(b.1)));
                let Some((k, _)) = own else { continue };
                let (at, ahead) = way.middle(along);
                // People walk on the right of a stream.
                let at = [at[0] - ahead[1] * aside, at[1] + ahead[0] * aside];
                let node = self.node_of[way.first + k];
                for &(other, j) in &self.nodes[node as usize] {
                    let own = &self.ways[other as usize];
                    let joint = own.flow.joints[usize::from(j)];
                    for (after, sign) in [(0, -1.0), (1, 1.0)] {
                        let there = joint.along + sign * (joint.mouths[after] + STRIPES);
                        let inside = (0.0..own.long()).contains(&there);
                        if inside && long(sub(own.middle(there).0, at)) < 4.0 {
                            found.push((other, j, after, (walked as u32, c as u8)));
                        }
                    }
                }
            }
        }
        for (way, joint, after, who) in found {
            self.ways[way as usize].stripes[usize::from(joint)][after].push(who);
        }
    }

    /// Forget who is on their way.
    pub fn empty(&mut self) {
        self.load.fill(0);
    }

    /// One more is on the way to a joint.
    pub fn count(&mut self, way: u32, joint: u16) {
        let own = &mut self.load[self.ways[way as usize].first + usize::from(joint)];
        *own = own.saturating_add(1);
    }

    pub fn way(&self, way: u32) -> &Way {
        &self.ways[way as usize]
    }

    pub fn named(&self, name: u64) -> Option<u32> {
        self.names.get(&name).copied()
    }

    pub fn node(&self, way: u32, joint: usize) -> u32 {
        self.node_of[self.way(way).first + joint]
    }

    /// The ways that the front of a lot looks at, given a point of the road before it and
    /// one on the lot.
    pub fn accesses(&self, front: V2, lot: V2) -> Vec<Access> {
        let mut near: Vec<(u32, f32, f32)> = Vec::new();
        let cells = cell_at(front[0], front[1]).into_iter();
        for cell in cells.flat_map(|c| neighbours(c, 1)) {
            for &(way, along) in self.passes.get(&cell).into_iter().flatten() {
                let far = long(sub(self.way(way).middle(along).0, front));
                match near.iter_mut().find(|n| n.0 == way) {
                    Some(own) if far < own.2 => *own = (way, along, far),
                    Some(_) => {}
                    None => near.push((way, along, far)),
                }
            }
        }
        let mut out: Vec<(f32, Access)> = Vec::new();
        for (way, around, _) in near {
            let own = self.way(way);
            let (along, _) = own.nearest(front, around);
            let (middle, ahead) = own.middle(along);
            let hop = own.hop(along).0;
            let far = long(sub(middle, front));
            if far > 6.0 || hop.lanes == 0 || hop.fast || own.hangs(along) {
                continue;
            }
            let off = sub(lot, middle);
            let right = off[1] * ahead[0] - off[0] * ahead[1];
            let near = right * own.side > 0.0;
            if !near && hop.parted {
                continue;
            }
            out.push((far, Access { way, along, near }));
        }
        let least = out.iter().map(|o| o.0).fold(f32::INFINITY, f32::min);
        out.retain(|o| o.0 < least + 1.5);
        out.into_iter().map(|o| o.1).collect()
    }

    /// The way to one of some places from one of some others that takes the least time.
    /// Each is a way, metres along it, and seconds that it takes besides.
    pub fn route(&self, from: &[Spot], to: &[Spot]) -> Option<Vec<Leg>> {
        /// Seconds lost at a junction: with lights, where others go first, and by turning.
        const LIGHT: f32 = 9.0;
        const YIELD: f32 = 5.0;
        const TURN: f32 = 3.0;
        /// And for each who waits there already.
        const QUEUE: f32 = 3.0;
        /// Metres that one needs before a junction to get into it.
        const ROOM: f32 = 1.0;
        #[derive(Clone, Copy, PartialEq)]
        enum Before {
            Nothing,
            Start(usize),
            /// Along the same way, or by a turn to this joint of the next one.
            Joint(usize, Option<u16>),
        }
        let mut best = vec![(f32::INFINITY, Before::Nothing); self.node_of.len()];
        let mut open: BinaryHeap<Reverse<(u32, u32, u16)>> = BinaryHeap::new();
        let mut goal: Option<(f32, Before, usize)> = None;
        // Go along a way from a place: to the next joint, and to the end if it lies before.
        type Open = BinaryHeap<Reverse<(u32, u32, u16)>>;
        let along = |best: &mut Vec<(f32, Before)>,
                     open: &mut Open,
                     goal: &mut Option<(f32, Before, usize)>,
                     (way, at): (u32, f32),
                     (cost, before): (f32, Before)| {
            let own = self.way(way);
            let next = own.next(at);
            let joint = own.joint(next);
            let end = joint.map_or(own.long(), |j| j.along - j.mouths[0]);
            for (k, &(_, there, late)) in to.iter().enumerate().filter(|(_, t)| t.0 == way) {
                if there >= at && there <= end {
                    let cost = cost + (there - at) / own.speed() + late;
                    if goal.is_none_or(|g| cost < g.0) {
                        *goal = Some((cost, before, k));
                    }
                }
            }
            let Some(joint) = joint else { return };
            if end < at + ROOM && matches!(before, Before::Start(_)) {
                return;
            }
            let wait = match (joint.light, joint.yields) {
                (Some(_), _) => LIGHT,
                (None, true) => YIELD,
                _ => 0.0,
            };
            let state = own.first + next;
            let wait = wait + QUEUE * f32::from(self.load[state]);
            let cost = cost + (joint.along - at).max(0.0) / own.speed() + wait;
            if cost < best[state].0 {
                best[state] = (cost, before);
                open.push(Reverse(((cost * 64.0) as u32, way, next as u16)));
            }
        };
        for (k, &(way, at, late)) in from.iter().enumerate() {
            let start = (late, Before::Start(k));
            along(&mut best, &mut open, &mut goal, (way, at), start);
        }
        while let Some(Reverse((rank, way, joint))) = open.pop() {
            let state = self.way(way).first + usize::from(joint);
            let cost = best[state].0;
            if rank > (cost * 64.0) as u32 {
                continue;
            }
            if goal.is_some_and(|g| g.0 <= cost) {
                break;
            }
            for &(other, k) in &self.nodes[self.node_of[state] as usize] {
                let own = self.way(other);
                let there = own.flow.joints[usize::from(k)];
                if there.along + there.mouths[1] + 0.5 > own.long() {
                    continue;
                }
                let straight = other == way && k == joint;
                if !straight && !self.may_turn((way, joint), (other, k)) {
                    continue;
                }
                let more = if straight { 0.0 } else { TURN };
                let at = there.along + there.mouths[1];
                let before = Before::Joint(state, (!straight).then_some(k));
                let cost = cost + more + there.mouths[1] / own.speed();
                along(&mut best, &mut open, &mut goal, (other, at), (cost, before));
            }
        }
        let (_, mut before, k) = goal?;
        let owner = |state: usize| {
            let way = self.ways.partition_point(|w| w.first <= state) - 1;
            // Ways without a joint begin where the next one does.
            (way as u32, (state - self.ways[way].first) as u16)
        };
        let (way, there, _) = to[k];
        let mut out = vec![Leg {
            way,
            from: 0.0,
            to: there,
            joint: None,
        }];
        loop {
            let last = out.len() - 1;
            match before {
                Before::Nothing => return None,
                Before::Start(k) => {
                    out[last].from = from[k].1;
                    break;
                }
                Before::Joint(state, turns) => {
                    if let Some(enters) = turns {
                        let (way, joint) = owner(state);
                        let next = self.way(out[last].way).flow.joints[usize::from(enters)];
                        out[last].from = next.along + next.mouths[1];
                        let own = self.way(way).flow.joints[usize::from(joint)];
                        out.push(Leg {
                            way,
                            from: 0.0,
                            to: own.along - own.mouths[0],
                            joint: Some([joint, enters]),
                        });
                    }
                    before = best[state].1;
                }
            }
        }
        out.reverse();
        Some(out)
    }

    /// Nobody turns back in a junction, and nobody turns where a road just goes on.
    fn may_turn(&self, (from, j): (u32, u16), (to, k): (u32, u16)) -> bool {
        if from == to || self.tight.contains(&((from, j), (to, k))) {
            return false;
        }
        let (one, two) = (self.way(from), self.way(to));
        let (a, b) = (
            one.flow.joints[usize::from(j)],
            two.flow.joints[usize::from(k)],
        );
        let (u, v) = (
            one.middle(a.along - a.mouths[0]).1,
            two.middle(b.along + b.mouths[1]).1,
        );
        let drives = |way: &Way, at: f32| way.hop(at).0.lanes > 0;
        dot(u, v) > -0.72
            && drives(one, a.along - a.mouths[0] - 0.1)
            && drives(two, b.along + b.mouths[1] + 0.1)
    }

    /// How sharp one turns from one joint to another: below zero to the side on which those
    /// come who drive the other way, and above it to the side of the sidewalk.
    pub fn sharp(&self, (from, j): (u32, u16), (to, k): (u32, u16)) -> f32 {
        let (one, two) = (self.way(from), self.way(to));
        let (a, b) = (
            one.flow.joints[usize::from(j)],
            two.flow.joints[usize::from(k)],
        );
        let u = one.middle(a.along - a.mouths[0]).1;
        let v = two.middle(b.along + b.mouths[1]).1;
        (u[0] * v[1] - u[1] * v[0]) * one.side
    }

    /// The number of a turn.
    pub fn turn(&mut self, turn: Turn) -> u32 {
        if let Some(&own) = self.known.get(&turn) {
            return own;
        }
        let [(from, j, one), (to, k, two)] = turn;
        let (own, other) = (self.way(from), self.way(to));
        let come = own.flow.joints[usize::from(j)];
        let leave = other.flow.joints[usize::from(k)];
        let edges = [
            (come.along - come.mouths[0]).max(0.0),
            (leave.along + leave.mouths[1]).min(other.long()),
        ];
        let straight = from == to && j == k;
        let hangs = own.hangs(edges[0]) || other.hangs(edges[1]);
        let line = |[start, end]: [f32; 2]| {
            if straight {
                let count = ((end - start) / 1.5).ceil().max(2.0) as u32;
                let along = |i: u32| start + (end - start) * i as f32 / count as f32;
                let at = |s: f32| own.point(s, own.aside(s, one, false));
                return Track::new((0..=count).map(|i| at(along(i))).collect());
            }
            let (u, v) = (own.middle(start).1, other.middle(end).1);
            let a = own.point(start, own.aside(start, one, false));
            let b = other.point(end, other.aside(end, two, false));
            let curve = bend((flat(a), u), (flat(b), v));
            let point = |i: u32| {
                let t = i as f32 / 24.0;
                let [x, z] = curve(t);
                let y = if hangs {
                    a[1] + (b[1] - a[1]) * t
                } else {
                    terrain::height(x, z)
                };
                [x, y, z]
            };
            Track::new((0..=24).map(point).collect())
        };
        // Where two roads meet at a sharp angle one begins to turn before the junction, and
        // is straight again some metres behind it.
        let room = {
            let before = edges[0] - self.free(from, edges[0] - 0.1)[0];
            let after = self.free(to, edges[1] + 0.1)[1] - edges[1];
            // Not before the place where one waits.
            [(before / 3.0).min(come.line + 1.6), (after / 3.0).min(5.0)]
        };
        let tries = (0..6).map(|k| {
            let more = room.map(|r| r.max(0.0).min(k as f32));
            let ends = [edges[0] - more[0], edges[1] + more[1]];
            (ends, line(ends))
        });
        let mut best: Option<([f32; 2], Track, f32)> = None;
        for (ends, line) in tries {
            let least = if straight { WIDEST } else { line.radius() };
            if best.as_ref().is_none_or(|b| least > b.2) {
                best = Some((ends, line, least));
            }
            if least >= WIDEST {
                break;
            }
        }
        let ([start, end], line, _) = best.expect("there is at least one try");
        let across = !straight && self.sharp((from, j), (to, k)) < -0.3;
        let made = Move {
            node: self.node_of[own.first + usize::from(j)],
            line,
            hangs,
            start,
            to: (to, two, end),
            from: (from, one),
            across,
            straight,
        };
        let number = self.moves.len() as u32;
        self.moves.push(made);
        self.known.insert(turn, number);
        number
    }

    /// The same, if somebody has asked for it before.
    pub fn known(&self, turn: Turn) -> Option<u32> {
        self.known.get(&turn).copied()
    }

    pub fn moved(&self, turn: u32) -> &Move {
        &self.moves[turn as usize]
    }

    /// Up to where the first of two ways through a junction, in metres along it, is too near
    /// to the second one for two to be there at the same time. None if it never is.
    pub fn meet(&mut self, a: u32, b: u32) -> Option<f32> {
        if let Some(&known) = self.meets.get(&(a, b)) {
            return known;
        }
        let looks = |line: &Track| -> Vec<(f32, V2)> {
            let count = (line.long() / 0.7).ceil().max(1.0);
            let at = |k: u32| line.long() * k as f32 / count;
            let points = (0..=count as u32).map(at);
            points.map(|s| (s, flat(line.at(s)))).collect()
        };
        let [one, two] = [a, b].map(|m| looks(&self.moved(m).line));
        let near = |p: V2| two.iter().any(|q| long(sub(p, q.1)) < PASS);
        let last = one.iter().rev().find(|p| near(p.1)).map(|p| p.0);
        self.meets.insert((a, b), last);
        last
    }

    /// The metres of a way around a place that lie in no junction.
    fn free(&self, way: u32, along: f32) -> [f32; 2] {
        let own = self.way(way);
        let next = own.next(along);
        let before = next.checked_sub(1).and_then(|k| own.joint(k));
        let from = before.map_or(0.0, |j| j.along + j.mouths[1]);
        let to = own.joint(next).map(|j| j.along - j.mouths[0]);
        [from, to.unwrap_or(own.long())]
    }

    /// Where someone as long as this stops at the kerb before a lot, clear of the junctions.
    pub fn kerb(&self, access: Access, half: f32) -> Option<f32> {
        let [low, high] = self.free(access.way, access.along);
        let (low, high) = (low + half + 2.0, high - half - 7.0);
        (low < high).then(|| access.along.clamp(low, high))
    }

    /// How someone as long as this gets from an access to a bay. None where a junction or
    /// the end of the road is too near.
    /// Without a `lane` it is the one that is nearest to the lot.
    pub fn door(
        &self,
        (access, all): (Access, &[Access]),
        lane: Option<u8>,
        bay: Bay,
        half: f32,
    ) -> Option<Door> {
        const RADIUS: [f32; 2] = [5.2, 7.0];
        /// Metres from the middle of a car in a garage to the ramp, and those of the ramp.
        const FLOOR: f32 = 2.75;
        const RAMP: f32 = 2.4;
        // Whoever is long takes a wider turn.
        let wider = (half / 2.5).clamp(1.0, 1.6);
        let own = self.way(access.way);
        let flat = flat(bay.at);
        let (_, ahead) = own.middle(access.along);
        // Where the line on which the bay lies meets the road.
        let along = access.along + dot(sub(flat, own.middle(access.along).0), ahead);
        let (middle, ahead) = own.middle(along);
        let lanes = own.lanes([along - 1.0, along + 1.0], false).max(1);
        let lane = lane.unwrap_or(if access.near { lanes - 1 } else { 0 });
        let deep = |p: V2| dot(sub(p, middle), bay.inward);
        let aside = own.aside(along, lane, false);
        let start = deep(go(middle, [-ahead[1], ahead[0]], aside));
        let room = deep(flat) - 0.6 - start;
        let radius = (RADIUS[usize::from(!access.near)] * wider).min(room);
        if radius < 2.5 {
            return None;
        }
        let sign = if bay.nose_in { -1.0 } else { 1.0 };
        let [low, high] = self.free(access.way, along);
        let (low, high) = (low + half + 0.5, high - half - 0.5);
        if low > high {
            return None;
        }
        let anchor = (along + sign * radius).clamp(low, high);
        if (anchor - along) * sign < 0.45 * radius {
            return None;
        }
        let from = own.point(anchor, own.aside(anchor, lane, false));
        let (_, way) = own.middle(anchor);
        // Straight ahead of the bay, where the arc ends.
        let gate = go(flat, bay.inward, start + radius - deep(flat));
        let way = way.map(|v| v * -sign);
        let curve = bend(([from[0], from[2]], way), (gate, bay.inward));
        let mut points: Vec<V2> = (0..=14).map(|k| curve(k as f32 / 14.0)).collect();
        let rest = long(sub(flat, gate));
        let count = (rest / 0.8).ceil().max(1.0) as u32;
        points.extend((1..=count).map(|k| go(gate, bay.inward, rest * k as f32 / count as f32)));
        // On a drive it stands on the ground. The floor of a garage is level, with a ramp
        // before it.
        let line = points.into_iter().map(|[x, z]| {
            let ground = terrain::height(x, z);
            let left = long(sub(flat, [x, z]));
            let on = match bay.level {
                true => 1.0 - ((left - FLOOR) / RAMP).clamp(0.0, 1.0),
                false => 0.0,
            };
            [x, ground + (bay.at[1] - ground) * on, z]
        });
        let mut out = Door {
            way: access.way,
            lane,
            anchor,
            line: Track::new(line.collect()),
            nose_in: bay.nose_in,
            hides: bay.hides,
            sweeps: Vec::new(),
            bay,
            all: all.to_vec(),
        };
        out.sweeps = self.sweeps(&out, half);
        Some(out)
    }

    /// Where someone on their way through a door stands in the way of others.
    pub fn blocks(&self, door: &Door, half: f32, gone: f32) -> Vec<Block> {
        let ([x, _, z], heading) = (door.line.at(gone), door.line.way(gone));
        let mut out = Vec::new();
        for access in &door.all {
            let own = self.way(access.way);
            let around = if access.way == door.way {
                door.anchor
            } else {
                access.along
            };
            let (along, right) = own.nearest([x, z], around);
            let (_, ahead) = own.middle(along);
            let [with, over] = [dot(heading, ahead), {
                heading[1] * ahead[0] - heading[0] * ahead[1]
            }]
            .map(f32::abs);
            let (reach, aside) = (with * half + over * WIDE, over * half + with * WIDE);
            for lane in 0..own.hop(along).0.lanes {
                let off = right - own.aside(along, lane, false);
                if off.abs() < aside + WIDE + 0.2 {
                    out.push((access.way, lane, [along - reach, along + reach]));
                }
            }
        }
        out
    }

    fn sweeps(&self, door: &Door, half: f32) -> Vec<Block> {
        let mut out: Vec<Block> = Vec::new();
        for k in 0..=8 {
            let gone = door.line.long() * k as f32 / 8.0;
            for (way, lane, [from, to]) in self.blocks(door, half, gone) {
                match out.iter_mut().find(|o| (o.0, o.1) == (way, lane)) {
                    Some(own) => own.2 = [own.2[0].min(from), own.2[1].max(to)],
                    None => out.push((way, lane, [from, to])),
                }
            }
        }
        out
    }
}
