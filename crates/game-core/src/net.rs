//! The roads of a map: pieces of curves that meet where their ends do. What an
//! order would add is found here, and so is the ground that roads take. The lots
//! beside them are in [`crate::plot`]. Rules about money and land are not here.
use crate::{
    NationId,
    commands::Rejection,
    curve::{Curve, Foot, Line, ONE, Point, Share, Way, cross, dot},
    grid::{CELL_METRES, Cell},
    road::{Course, HEADROOM, RoadKind},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

/// An end this near a road, in centimetres, lies on it.
const JOIN: i64 = 150;
/// A road that passes a crossing or an end this near goes through it.
const TOUCH: i64 = 400;
/// The shortest road between two crossings.
pub const SHORTEST: i64 = 800;
/// Two roads that differ by less than this many metres in height meet.
const LEVEL: u8 = 1;
/// Metres along a road for each one that it rises, at least.
pub const GRADE: i64 = 8;
/// Centimetres between two looks at a road.
pub const LOOK: i64 = 400;
/// Side of the squares that roads are looked up by.
const BLOCK: i32 = 12_800;
const HALF_CELL: i64 = CELL_METRES as i64 * 50;

/// A road from one crossing, bend or end to the next.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Segment {
    pub owner: NationId,
    pub kind: RoadKind,
    pub curve: Curve,
    /// Metres above the ground at both ends.
    pub rise: [u8; 2],
    /// When it was laid, as a number that only grows. A lot keeps to the road
    /// that was there first.
    pub laid: u32,
}

impl Segment {
    pub fn is_raised(&self) -> bool {
        self.rise != [0, 0]
    }

    /// Metres above the ground at a point.
    pub fn level(&self, share: Share) -> u8 {
        let [a, b] = self.rise.map(i64::from);
        ((a * (ONE - share) + b * share + ONE / 2) / ONE) as u8
    }

    /// The way out of one of its ends.
    fn out(&self, from: Point) -> Way {
        if from == self.curve.a {
            self.curve.way(0)
        } else {
            let (x, z) = self.curve.way(ONE);
            (-x, -z)
        }
    }
}

/// With its line, which takes a while to find.
#[derive(Clone, Debug)]
struct Road {
    own: Segment,
    line: Line,
    bounds: [Point; 2],
}

impl Road {
    fn new(own: Segment) -> Self {
        Self {
            line: own.curve.line(),
            bounds: own.curve.bounds(),
            own,
        }
    }
}

type Block = (i32, i32);

/// Every road, by a number that is never used again. Copies share what neither
/// has changed.
#[derive(Clone, Debug, Default)]
pub struct RoadNet {
    roads: Arc<BTreeMap<u32, Arc<Road>>>,
    /// The roads that meet at each point.
    nodes: Arc<BTreeMap<Point, Vec<u32>>>,
    blocks: Arc<BTreeMap<Block, Vec<u32>>>,
    next: u32,
}

impl PartialEq for RoadNet {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.roads, &other.roads)
            || (self.next == other.next && self.iter().eq(other.iter()))
    }
}

impl Eq for RoadNet {}

/// What joins a new road where it begins, ends or crosses.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Target {
    /// Roads meet there already.
    Node,
    /// A road that is cut in two there.
    Cut(u32, Share),
    New,
}

#[derive(Clone, Copy, Debug)]
struct Joint {
    at: Point,
    rise: u8,
    target: Target,
    /// Centimetres from the start of the course.
    along: i64,
    /// The curve of the course and the share of it where the piece before ends,
    /// and where the one after begins.
    left: (usize, Share),
    right: (usize, Share),
}

/// One piece of a new road.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Piece {
    pub curve: Curve,
    pub rise: [u8; 2],
    /// There is a road here already, and it stays.
    pub kept: bool,
}

/// What a course would add to the roads that are there.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Trace {
    pub pieces: Vec<Piece>,
    cuts: BTreeMap<u32, BTreeSet<Share>>,
    /// It meets a road that is there.
    pub joins: bool,
    /// The first thing wrong with it, and where.
    pub refused: Option<(Rejection, Point)>,
}

impl Trace {
    pub fn refuse(&mut self, reason: Rejection, at: Point) {
        self.refused.get_or_insert((reason, at));
    }

    /// The pieces that are not there yet.
    pub fn fresh(&self) -> impl Iterator<Item = &Piece> + '_ {
        self.pieces.iter().filter(|p| !p.kept)
    }
}

/// The middle of a cell.
pub fn middle(cell: Cell) -> Point {
    let (x, z) = cell.origin().centimetres();
    let half = HALF_CELL as i32;
    Point::new(x as i32 + half, z as i32 + half)
}

/// The cell that a point lies in.
pub fn cell_of(p: Point) -> Option<Cell> {
    crate::grid::WorldPosition::from_cm(p.x, p.z).map(crate::grid::WorldPosition::cell)
}

/// Cells whose middle lies within `reach` centimetres of a box, by rows.
pub fn cells_near([low, high]: [Point; 2], reach: i64) -> impl Iterator<Item = Cell> {
    let side = CELL_METRES as i64 * 100;
    let from = move |v: i32| ((i64::from(v) - reach).div_euclid(side)).max(0) as u32;
    let to = move |v: i32| ((i64::from(v) + reach).div_euclid(side)).max(0) as u32;
    (from(low.z)..=to(high.z))
        .flat_map(move |z| (from(low.x)..=to(high.x)).filter_map(move |x| Cell::new(x, z)))
}

/// Whether two ways out of one place lie less than 20 degrees apart.
fn is_sharp(a: Way, b: Way) -> bool {
    let (together, wide) = (
        i128::from(dot(a, b)),
        i128::from(dot(a, a)) * i128::from(dot(b, b)),
    );
    together > 0 && together * together * 10_000 > wide * 8_830
}

/// How far to the side of a road's middle nothing else can stand.
pub fn taken(kind: RoadKind) -> i64 {
    if kind.spec().lots {
        kind.front() - HALF_CELL
    } else {
        kind.half() + 500
    }
}

/// The farthest that a road matters to a cell, from its middle.
pub const REACH: i64 = 3_200;

impl RoadNet {
    pub fn is_empty(&self) -> bool {
        self.roads.is_empty()
    }

    pub fn len(&self) -> usize {
        self.roads.len()
    }

    /// Whether another copy holds the very same roads, without a look at them.
    pub fn is_same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.roads, &other.roads)
    }

    pub fn get(&self, id: u32) -> Option<&Segment> {
        self.roads.get(&id).map(|r| &r.own)
    }

    pub fn line(&self, id: u32) -> Option<&Line> {
        self.roads.get(&id).map(|r| &r.line)
    }

    pub fn iter(&self) -> impl Iterator<Item = (u32, &Segment)> + '_ {
        self.roads.iter().map(|(&id, r)| (id, &r.own))
    }

    /// Every place where a road begins, ends or meets another, with the roads
    /// there.
    pub fn nodes(&self) -> impl Iterator<Item = (Point, &[u32])> + '_ {
        self.nodes.iter().map(|(&at, ids)| (at, &ids[..]))
    }

    pub fn at_node(&self, at: Point) -> &[u32] {
        self.nodes.get(&at).map_or(&[], |ids| &ids[..])
    }

    /// Roads that may pass within `reach` of a box, in the order of their
    /// numbers.
    pub fn near(&self, [low, high]: [Point; 2], reach: i64) -> Vec<u32> {
        let reach = reach as i32;
        let (low, high) = (
            Point::new(low.x - reach, low.z - reach),
            Point::new(high.x + reach, high.z + reach),
        );
        let mut out = Vec::new();
        for block in blocks([low, high]) {
            for id in self.blocks.get(&block).into_iter().flatten() {
                let [a, b] = self.roads[id].bounds;
                if a.x <= high.x && b.x >= low.x && a.z <= high.z && b.z >= low.z {
                    out.push(*id);
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    /// The road that is nearest to a point, within `reach` of it.
    pub fn nearest(&self, p: Point, reach: i64) -> Option<(u32, Foot)> {
        let near = self.near([p, p], reach).into_iter();
        near.map(|id| (id, self.roads[&id].line.nearest(p)))
            .filter(|(_, foot)| foot.square <= reach * reach)
            .min_by_key(|(id, foot)| (foot.square, *id))
    }

    /// The road whose bed takes a cell. The widest, where there are several.
    pub fn cover(&self, cell: Cell) -> Option<&Segment> {
        let p = middle(cell);
        let near = self.near([p, p], REACH).into_iter();
        near.map(|id| &self.roads[&id])
            .filter(|r| r.line.nearest(p).square < taken(r.own.kind).pow(2))
            .map(|r| &r.own)
            .max_by_key(|own| (own.kind.half(), own.kind as u8))
    }

    fn insert(&mut self, own: Segment) -> u32 {
        let id = self.next;
        self.next += 1;
        self.put(id, own);
        id
    }

    fn put(&mut self, id: u32, own: Segment) {
        let road = Road::new(own);
        let all = Arc::make_mut(&mut self.blocks);
        for block in blocks(road.bounds) {
            all.entry(block).or_default().push(id);
        }
        let nodes = Arc::make_mut(&mut self.nodes);
        nodes.entry(own.curve.a).or_default().push(id);
        if own.curve.c != own.curve.a {
            nodes.entry(own.curve.c).or_default().push(id);
        }
        Arc::make_mut(&mut self.roads).insert(id, Arc::new(road));
    }

    pub fn remove(&mut self, id: u32) -> Option<Segment> {
        let road = Arc::make_mut(&mut self.roads).remove(&id)?;
        let all = Arc::make_mut(&mut self.blocks);
        for block in blocks(road.bounds) {
            if let Some(ids) = all.get_mut(&block) {
                ids.retain(|&i| i != id);
                if ids.is_empty() {
                    all.remove(&block);
                }
            }
        }
        let nodes = Arc::make_mut(&mut self.nodes);
        for end in [road.own.curve.a, road.own.curve.c] {
            if let Some(ids) = nodes.get_mut(&end) {
                ids.retain(|&i| i != id);
                if ids.is_empty() {
                    nodes.remove(&end);
                }
            }
        }
        Some(road.own)
    }

    /// Put a road under a number that another host gave it.
    pub fn restore(&mut self, id: u32, own: Segment) {
        self.remove(id);
        self.put(id, own);
        self.next = self.next.max(id + 1);
    }

    /// Give a road another kind, or turn the way that its traffic runs.
    pub fn change(&mut self, id: u32, kind: RoadKind, turn: bool) -> bool {
        let Some(&own) = self.get(id) else {
            return false;
        };
        let [a, b] = own.rise;
        let (curve, rise) = if turn {
            (own.curve.reversed(), [b, a])
        } else {
            (own.curve, own.rise)
        };
        self.remove(id);
        self.put(
            id,
            Segment {
                kind,
                curve,
                rise,
                ..own
            },
        );
        true
    }

    /// Lay what a course would add. Roads that it crosses are cut there and get
    /// new numbers. Returns the new ones, the roads on both sides of a cut among
    /// them.
    pub fn lay(&mut self, trace: &Trace, owner: NationId, kind: RoadKind) -> Vec<u32> {
        let mut out = Vec::new();
        for (&id, shares) in &trace.cuts {
            let Some(own) = self.remove(id) else { continue };
            let marks: Vec<Share> = (std::iter::once(0).chain(shares.iter().copied()))
                .chain([ONE])
                .collect();
            for part in marks.windows(2) {
                out.push(self.insert(Segment {
                    curve: own.curve.part(part[0], part[1]),
                    rise: [own.level(part[0]), own.level(part[1])],
                    ..own
                }));
            }
        }
        let laid = self.next;
        for piece in trace.fresh() {
            out.push(self.insert(Segment {
                owner,
                kind,
                curve: piece.curve,
                rise: piece.rise,
                laid,
            }));
        }
        out
    }
}

fn blocks([low, high]: [Point; 2]) -> impl Iterator<Item = Block> {
    let at = |v: i32| v.div_euclid(BLOCK);
    let (x, z) = ((at(low.x), at(high.x)), (at(low.z), at(high.z)));
    (z.0..=z.1).flat_map(move |z| (x.0..=x.1).map(move |x| (x, z)))
}

/// Finds out how a course meets the roads that are there.
struct Tracer<'a> {
    net: &'a RoadNet,
    kind: RoadKind,
    curves: Vec<Curve>,
    lines: Vec<Line>,
    /// Centimetres to the start of each curve, and to the end of the last.
    marks: Vec<i64>,
    rise: [u8; 2],
    joints: Vec<Joint>,
    out: Trace,
}

impl RoadNet {
    /// How a new road would lie: cut where it crosses others, joined to them
    /// where it begins and ends, and over or under those at another height.
    pub fn trace(&self, course: &Course, kind: RoadKind) -> Trace {
        let curves: Vec<Curve> = course.curves().collect();
        let lines: Vec<Line> = curves.iter().map(Curve::line).collect();
        let mut marks = vec![0];
        for line in &lines {
            marks.push(marks[marks.len() - 1] + line.length());
        }
        let mut own = Tracer {
            net: self,
            kind,
            curves,
            lines,
            marks,
            rise: course.rise,
            joints: Vec::new(),
            out: Trace::default(),
        };
        own.find_joints();
        own.merge_joints();
        own.cut_pieces();
        own.out
    }
}

impl Tracer<'_> {
    fn long(&self) -> i64 {
        self.marks[self.marks.len() - 1]
    }

    /// Metres above the ground, so far along.
    fn level(&self, along: i64) -> u8 {
        let ([a, b], long) = (self.rise.map(i64::from), self.long().max(1));
        ((a * (long - along) + b * along + long / 2) / long) as u8
    }

    fn joint(&self, leg: usize, share: Share, at: Point, target: Target) -> Joint {
        // Shares do not grow evenly along a curve, but the order stays right.
        let foot = self.lines[leg].nearest(self.curves[leg].at(share));
        let along = self.marks[leg] + foot.along;
        Joint {
            at,
            rise: self.level(along),
            target,
            along,
            left: (leg, share),
            right: (leg, share),
        }
    }

    /// Where a point on a road joins it, and how high that is: at its end, where one is
    /// close.
    fn target(&self, id: u32, foot: &Foot) -> (Point, Target, u8) {
        let road = &self.net.roads[&id];
        let rest = road.line.length() - foot.along;
        let [a, c] = [road.own.curve.a, road.own.curve.c];
        if foot.along < SHORTEST && foot.along <= rest {
            (a, Target::Node, road.own.rise[0])
        } else if rest < SHORTEST {
            (c, Target::Node, road.own.rise[1])
        } else {
            let at = road.own.curve.at(foot.share);
            (at, Target::Cut(id, foot.share), road.own.level(foot.share))
        }
    }

    /// Where an end of the course lies on a road that is there.
    fn catch(&mut self, end: usize) -> Joint {
        let (leg, share) = if end == 0 {
            (0, 0)
        } else {
            (self.curves.len() - 1, ONE)
        };
        let p = self.curves[leg].at(share);
        let own = self.rise[end];
        let mut joint = self.joint(leg, share, p, Target::New);
        (joint.along, joint.rise) = ([0, self.long()][end], own);
        let near = self.net.near([p, p], JOIN);
        let feet = near
            .into_iter()
            .map(|id| (id, self.net.roads[&id].line.nearest(p)));
        let level = |id: u32, foot: &Foot| self.net.roads[&id].own.level(foot.share);
        let best = feet
            .filter(|(id, f)| f.square <= JOIN * JOIN && level(*id, f).abs_diff(own) <= LEVEL)
            .min_by_key(|(id, f)| (f.square, *id));
        if let Some((id, foot)) = best {
            (joint.at, joint.target, joint.rise) = self.target(id, &foot);
        }
        joint
    }

    fn find_joints(&mut self) {
        let mut found = vec![self.catch(0), self.catch(1)];
        // A round course ends where it began.
        if self.curves.len() > 2 && found[0].at.square(found[1].at) <= JOIN * JOIN {
            found[1].at = found[0].at;
            found[1].target = found[0].target;
        }
        for leg in 1..self.curves.len() {
            let mut joint = self.joint(leg, 0, self.curves[leg].a, Target::New);
            joint.left = (leg - 1, ONE);
            joint.along = self.marks[leg];
            joint.rise = self.level(joint.along);
            found.push(joint);
        }
        for leg in 0..self.curves.len() {
            for id in self.net.near(self.curves[leg].bounds(), TOUCH) {
                self.meet(leg, id, &mut found);
            }
            for other in 0..leg {
                for (s, t) in self.lines[leg].crossings(&self.lines[other]) {
                    let ends = s == 0 && t == ONE || s == ONE && t == 0;
                    let at = self.curves[other].at(t);
                    let two = [
                        self.joint(leg, s, at, Target::New),
                        self.joint(other, t, at, Target::New),
                    ];
                    let apart = (two[0].along - two[1].along).abs();
                    if !ends && apart >= SHORTEST && two[0].rise.abs_diff(two[1].rise) < HEADROOM {
                        found.extend(two);
                    }
                }
            }
        }
        found.sort_by_key(|j| j.along);
        self.joints = found;
    }

    /// Where one curve of the course meets one road.
    fn meet(&mut self, leg: usize, id: u32, found: &mut Vec<Joint>) {
        let road = &self.net.roads[&id];
        let own = &road.own;
        for (s, t) in self.lines[leg].crossings(&road.line) {
            let ways = (self.curves[leg].way(s), own.curve.way(t));
            // Six degrees or less: it lies along the road and does not cross it.
            let turn = i128::from(cross(ways.0, ways.1)).pow(2);
            if turn * 100 < i128::from(dot(ways.0, ways.0)) * i128::from(dot(ways.1, ways.1)) {
                continue;
            }
            let (at, there) = (own.curve.at(t), own.level(t));
            let mut joint = self.joint(leg, s, at, Target::New);
            let apart = joint.rise.abs_diff(there);
            if apart >= HEADROOM {
                continue;
            }
            // Raised roads that are as high cross in the air. One on the ground does not
            // climb onto the foot of a ramp.
            if apart > LEVEL || (joint.rise > 0) != (there > 0) {
                self.out.refuse(Rejection::TooLow, at);
                continue;
            }
            (joint.at, joint.target, joint.rise) = self.target(id, &road.line.nearest(at));
            found.push(joint);
        }
        for (end, share) in [(own.curve.a, 0), (own.curve.c, ONE)] {
            let foot = self.lines[leg].nearest(end);
            if foot.square > TOUCH * TOUCH {
                continue;
            }
            let mut joint = self.joint(leg, foot.share, end, Target::Node);
            let there = own.level(share);
            if joint.rise.abs_diff(there) >= HEADROOM {
                continue;
            }
            if joint.rise.abs_diff(there) > LEVEL {
                self.out.refuse(Rejection::TooLow, end);
                continue;
            }
            joint.rise = there;
            found.push(joint);
        }
    }

    /// No piece is shorter than [`SHORTEST`]: what lies closer becomes one.
    fn merge_joints(&mut self) {
        let mut out: Vec<Joint> = Vec::new();
        for next in std::mem::take(&mut self.joints) {
            let Some(last) = out.last_mut() else {
                out.push(next);
                continue;
            };
            let near = last.at.square(next.at) <= JOIN * JOIN;
            let same = near && next.along - last.along < 4 * SHORTEST;
            if !same && next.along - last.along >= SHORTEST {
                out.push(next);
                continue;
            }
            let fixed = [last.target, next.target].map(|t| t != Target::New);
            if fixed == [true; 2] && !same {
                let ids = self.net.at_node(last.at);
                if ids.iter().any(|id| self.net.at_node(next.at).contains(id)) {
                    // A short road joins the two, and this one goes along it.
                    out.push(next);
                    continue;
                }
                self.out.refuse(Rejection::TooClose, next.at);
            } else if fixed == [false; 2] && !same {
                self.out.refuse(Rejection::TooShort, next.at);
            }
            let keep = if fixed[1] && !fixed[0] { next } else { *last };
            *last = Joint {
                left: last.left,
                right: next.right,
                ..keep
            };
        }
        self.joints = out;
    }

    fn cut_pieces(&mut self) {
        let joints = std::mem::take(&mut self.joints);
        if joints.len() < 2 {
            self.out.refuse(Rejection::TooShort, joints[0].at);
            return;
        }
        self.out.joins = joints.iter().any(|j| j.target != Target::New);
        for joint in &joints {
            if let Target::Cut(id, share) = joint.target {
                self.out.cuts.entry(id).or_default().insert(share);
            }
        }
        let meets: Vec<(u32, Point)> = (joints.iter())
            .flat_map(|j| self.arms(j).into_iter().map(|(id, _)| (id, j.at)))
            .collect();
        for pair in joints.windows(2) {
            let ((leg, from), (_, to)) = (pair[0].right, pair[1].left);
            let part = self.curves[leg].part(from.min(to), to.max(from));
            let [a, c] = [pair[0].at, pair[1].at];
            // What draws the curve moves along with its ends.
            let shift = |a: i32, was: i32, c: i32, had: i32| ((a - was) + (c - had)) / 2;
            let b = Point::new(
                part.b.x + shift(a.x, part.a.x, c.x, part.c.x),
                part.b.z + shift(a.z, part.a.z, c.z, part.c.z),
            );
            let curve = Curve { a, b, c };
            let rise = [pair[0].rise, pair[1].rise];
            let kept = self.lies_on_a_road(&curve, rise);
            if !kept {
                self.check(&curve, rise, pair, &meets);
            }
            self.out.pieces.push(Piece { curve, rise, kept });
        }
        let pieces = self.out.pieces.clone();
        for (i, pair) in pieces.windows(2).enumerate() {
            let [one, two] = [pair[0], pair[1]];
            let (x, z) = one.curve.way(ONE);
            if is_sharp((-x, -z), two.curve.way(0)) {
                self.out.refuse(Rejection::TooSharp, joints[i + 1].at);
            }
        }
    }

    /// The ways out of a joint along the roads that are there.
    fn arms(&self, joint: &Joint) -> Vec<(u32, Way)> {
        match joint.target {
            Target::New => Vec::new(),
            Target::Cut(id, share) => {
                let (x, z) = self.net.roads[&id].own.curve.way(share);
                vec![(id, (x, z)), (id, (-x, -z))]
            }
            Target::Node => (self.net.at_node(joint.at).iter())
                .map(|id| (*id, self.net.roads[id].own.out(joint.at)))
                .collect(),
        }
    }

    fn lies_on_a_road(&self, curve: &Curve, rise: [u8; 2]) -> bool {
        let line = curve.line();
        let near = self.net.near(curve.bounds(), JOIN);
        near.iter().any(|id| {
            let road = &self.net.roads[id];
            let level = |foot: &Foot| road.own.level(foot.share).abs_diff(rise[0]) <= LEVEL;
            line.steps(LOOK).all(|(p, _)| {
                let foot = road.line.nearest(p);
                foot.square <= JOIN * JOIN && level(&foot)
            })
        })
    }

    /// A piece bends no more than its kind may, leaves other roads at a fair
    /// angle and does not run into them.
    /// `meets` are the roads that the whole course joins, and where.
    fn check(&mut self, curve: &Curve, rise: [u8; 2], ends: &[Joint], meets: &[(u32, Point)]) {
        let line = curve.line();
        let half = curve.at(ONE / 2);
        if line.tightest().is_some_and(|r| r < self.kind.spec().radius) {
            self.out.refuse(Rejection::TooSharp, half);
        }
        if i64::from(rise[0].abs_diff(rise[1])) * GRADE * 100 > line.length() + GRADE * 100 {
            self.out.refuse(Rejection::TooSteep, half);
        }
        for (joint, way) in [
            (&ends[0], curve.way(0)),
            (&ends[1], {
                let (x, z) = curve.way(ONE);
                (-x, -z)
            }),
        ] {
            for (_, arm) in self.arms(joint) {
                if is_sharp(way, arm) {
                    self.out.refuse(Rejection::TooSharp, joint.at);
                }
            }
        }
        let own = self.kind.half();
        for id in self.net.near(curve.bounds(), own + REACH) {
            let road = &self.net.roads[&id];
            let need = own + road.own.kind.half() - 60;
            // Near a crossing the beds of its roads run into each other, and so
            // do those of the next roads after a short one.
            let ends = [road.own.curve.a, road.own.curve.c];
            let linked = |(arm, at): &(u32, Point)| {
                let next = |e: &Point| self.net.at_node(*e).contains(arm);
                (*arm == id || ends.iter().any(next)).then_some(*at)
            };
            let joined: Vec<Point> = meets.iter().filter_map(linked).collect();
            let far = need * 3;
            for (p, along) in line.steps(LOOK) {
                let foot = road.line.nearest(p);
                if foot.square >= need * need || joined.iter().any(|j| j.square(p) < far * far) {
                    continue;
                }
                let long = line.length().max(1);
                let [a, b] = rise.map(i64::from);
                let level = ((a * (long - along) + b * along) / long) as u8;
                let apart = level.abs_diff(road.own.level(foot.share));
                if apart < HEADROOM {
                    let reason = if apart > LEVEL {
                        Rejection::TooLow
                    } else {
                        Rejection::TooClose
                    };
                    self.out.refuse(reason, p);
                    break;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STREET: RoadKind = RoadKind::Street;

    /// Metres, on open land in the middle of the map.
    fn p(x: i32, z: i32) -> Point {
        Point::new(500_000 + x * 100, 500_000 + z * 100)
    }

    fn home() -> NationId {
        NationId::new(1).unwrap()
    }

    fn straight(a: Point, b: Point) -> Course {
        Course::straight(a, b).unwrap()
    }

    fn try_lay(net: &mut RoadNet, course: Course, kind: RoadKind) -> Result<usize, Rejection> {
        let trace = net.trace(&course, kind);
        if let Some((reason, _)) = trace.refused {
            return Err(reason);
        }
        let new = trace.fresh().count();
        net.lay(&trace, home(), kind);
        check(net);
        Ok(new)
    }

    fn lay(net: &mut RoadNet, a: Point, b: Point) -> usize {
        try_lay(net, straight(a, b), STREET).unwrap()
    }

    /// Every road is found at both of its ends and near every point of it.
    fn check(net: &RoadNet) {
        for (id, road) in net.iter() {
            for end in [road.curve.a, road.curve.c] {
                assert!(net.at_node(end).contains(&id));
            }
            for (at, _) in net.line(id).unwrap().steps(LOOK) {
                assert!(net.near([at, at], 0).contains(&id));
            }
        }
        for (at, ids) in net.nodes() {
            for id in ids {
                let c = net.get(*id).unwrap().curve;
                assert!([c.a, c.c].contains(&at));
            }
        }
    }

    #[test]
    fn roads_that_cross_are_cut_and_meet_in_one_point() {
        let mut net = RoadNet::default();
        assert_eq!(lay(&mut net, p(0, 0), p(200, 0)), 1);
        let copy = net.clone();
        assert_eq!(lay(&mut net, p(70, -80), p(110, 90)), 2);
        assert_eq!((copy.len(), net.len()), (1, 4));
        let four = net.nodes().filter(|(_, ids)| ids.len() == 4);
        assert_eq!(four.count(), 1);
        // The halves are as old as the road was.
        let old: Vec<_> = net.iter().filter(|(_, r)| r.laid == 0).collect();
        assert_eq!(old.len(), 2);
        assert!(net != copy);
        // Any angle will do, but not a very narrow one.
        for (z, outcome) in [(60, Ok(1)), (20, Err(Rejection::TooSharp))] {
            let mut net = copy.clone();
            let course = straight(p(100, 0), p(200, z));
            assert_eq!(try_lay(&mut net, course, STREET), outcome, "{z}");
        }
    }

    #[test]
    fn an_end_near_a_road_joins_it_and_a_near_crossing_is_used_again() {
        let mut net = RoadNet::default();
        lay(&mut net, p(0, 0), p(200, 0));
        let end = Point::new(p(100, 0).x, p(100, 0).z + 120);
        lay(&mut net, end, p(100, 90));
        let ends = |net: &RoadNet, n: usize| net.nodes().filter(|(_, i)| i.len() == n).count();
        assert_eq!((net.len(), ends(&net, 3)), (3, 1));
        // Five metres beside the crossing, on the other side.
        lay(&mut net, p(105, 0), p(105, -90));
        assert_eq!((net.len(), ends(&net, 4)), (4, 1));
        // Beyond the end of a road it goes on.
        assert_eq!(lay(&mut net, p(150, 0), p(300, 0)), 1);
        assert_eq!(net.iter().filter(|(_, r)| r.laid == 0).count(), 3);
        // There is nothing left to lay.
        let trace = net.trace(&straight(p(0, 0), p(300, 0)), STREET);
        assert_eq!((trace.fresh().count(), trace.refused), (0, None));
    }

    #[test]
    fn roads_keep_apart_by_no_more_than_their_width() {
        for (kind, gap) in [(STREET, 11), (RoadKind::Lane, 9), (RoadKind::Boulevard, 18)] {
            for (z, outcome) in [(gap, Ok(1)), (gap - 1, Err(Rejection::TooClose))] {
                let mut net = RoadNet::default();
                lay(&mut net, p(0, 0), p(200, 0));
                let beside = straight(p(0, z), p(200, z + 1));
                assert_eq!(try_lay(&mut net, beside, kind), outcome, "{kind:?} {z}");
            }
        }
        // Two blocks of a street may be as short as eight metres.
        let mut net = RoadNet::default();
        lay(&mut net, p(0, 0), p(200, 0));
        lay(&mut net, p(50, 0), p(50, 80));
        lay(&mut net, p(62, 0), p(62, -80));
        assert_eq!(net.len(), 5);
    }

    #[test]
    fn a_raised_road_passes_over_and_comes_down() {
        let mut net = RoadNet::default();
        lay(&mut net, p(0, 0), p(300, 0));
        let over = |r: [u8; 2]| Course::new(p(100, -150), &[[p(100, 0), p(100, 150)]], r).unwrap();
        for (rise, outcome) in [
            ([8, 8], Ok(1)),
            ([3, 3], Err(Rejection::TooLow)),
            ([0, 0], Ok(2)),
        ] {
            let mut net = net.clone();
            assert_eq!(try_lay(&mut net, over(rise), STREET), outcome, "{rise:?}");
        }
        try_lay(&mut net, over([8, 8]), STREET).unwrap();
        // On from its end, and down.
        let down = |to: i32| Course::new(p(100, 150), &[[p(100, 160), p(100, to)]], [8, 0]);
        assert_eq!(
            try_lay(&mut net, down(190).unwrap(), STREET),
            Err(Rejection::TooSteep)
        );
        try_lay(&mut net, down(230).unwrap(), STREET).unwrap();
        assert_eq!(net.at_node(p(100, 150)).len(), 2);
        // Another meets it in the air, where it is as high.
        let up = |r: u8| Course::new(p(0, 100), &[[p(50, 100), p(100, 100)]], [r, r]).unwrap();
        assert_eq!(try_lay(&mut net, up(5), STREET), Err(Rejection::TooLow));
        assert_eq!(try_lay(&mut net, up(8), STREET), Ok(1));
        assert_eq!(net.at_node(p(100, 100)).len(), 3);
        // And one crosses it there.
        let over = Course::new(p(40, 60), &[[p(100, 60), p(160, 60)]], [8, 8]).unwrap();
        assert_eq!(try_lay(&mut net, over, STREET), Ok(2));
        assert_eq!(net.at_node(p(100, 60)).len(), 4);
        assert!(net.iter().all(|(_, r)| r.rise[0].abs_diff(r.rise[1]) <= 8));
    }

    #[test]
    fn a_ramp_that_is_cut_keeps_its_slope() {
        let mut net = RoadNet::default();
        let ramp = Course::new(p(0, 0), &[[p(50, 0), p(100, 0)]], [0, 10]).unwrap();
        try_lay(&mut net, ramp, STREET).unwrap();
        let side = Course::new(p(50, 80), &[[p(50, 40), p(50, 0)]], [5, 5]).unwrap();
        assert_eq!(try_lay(&mut net, side, STREET), Ok(1));
        let joint = net.at_node(p(50, 0)).to_vec();
        let mut levels: Vec<[u8; 2]> = joint.iter().map(|&i| net.get(i).unwrap().rise).collect();
        levels.sort_unstable();
        assert_eq!(levels, [[0, 5], [5, 5], [5, 10]]);
        // A road on the ground cannot cross the foot of it.
        let below = Course::straight(p(15, -80), p(15, 80)).unwrap();
        assert_eq!(try_lay(&mut net, below, STREET), Err(Rejection::TooLow));
    }

    #[test]
    fn a_ring_closes_and_a_road_may_cross_itself() {
        let ring = |r: f64| {
            let at = |k: i32, r: f64| {
                let a = f64::from(k) * std::f64::consts::PI / 8.0;
                Point::new(
                    (r * a.cos()) as i32 + 500_000,
                    (r * a.sin()) as i32 + 500_000,
                )
            };
            let out = r / (std::f64::consts::PI / 8.0).cos();
            let legs: Vec<_> = (0..8)
                .map(|k| [at(2 * k + 1, out), at(2 * k + 2, r)])
                .collect();
            Course::new(at(0, r), &legs, [0, 0]).unwrap()
        };
        let mut net = RoadNet::default();
        assert_eq!(try_lay(&mut net, ring(2_400.0), RoadKind::OneWay), Ok(8));
        assert!(net.nodes().all(|(_, ids)| ids.len() == 2));
        for (r, kind, reason) in [
            (700.0, STREET, Rejection::TooShort),
            (1_500.0, RoadKind::Boulevard, Rejection::TooSharp),
        ] {
            assert_eq!(try_lay(&mut RoadNet::default(), ring(r), kind), Err(reason));
        }
        // Straight through a ring: two crossings, and a road across it.
        lay(&mut net, p(-60, 9), p(60, 9));
        assert_eq!(net.len(), 8 + 2 + 3);
        // A loop back over its own way.
        let legs = [
            [p(150, 0), p(150, 50)],
            [p(150, 100), p(100, 100)],
            [p(50, 100), p(60, -60)],
        ];
        let mut net = RoadNet::default();
        try_lay(
            &mut net,
            Course::new(p(0, 0), &legs, [0, 0]).unwrap(),
            STREET,
        )
        .unwrap();
        assert_eq!(net.nodes().filter(|(_, ids)| ids.len() == 4).count(), 1);
    }

    #[test]
    fn roads_change_turn_and_go() {
        let mut net = RoadNet::default();
        lay(&mut net, p(0, 0), p(200, 0));
        lay(&mut net, p(100, 0), p(100, 80));
        let before = net.clone();
        assert!(net.change(1, RoadKind::OneWay, true));
        let own = *net.get(1).unwrap();
        assert_eq!((own.curve.a, own.kind), (p(100, 0), RoadKind::OneWay));
        assert_eq!(net.nodes().count(), before.nodes().count());
        check(&net);
        assert!(net.remove(1).is_some() && net.remove(1).is_none());
        check(&net);
        assert_eq!(net.at_node(p(0, 0)), []);
        net.restore(1, *before.get(1).unwrap());
        assert_eq!(net, before);
    }
}
