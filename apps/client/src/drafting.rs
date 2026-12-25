//! A road while the player draws it: straight, along a curve, on and on, as a
//! grid of blocks or round a place where roads meet. The pointer takes hold of
//! the roads that are there. What comes out is a course of curves; only that
//! reaches the simulation, which also says what it costs and why it cannot be.
use crate::{
    guides::{self, Guides, Last, Snaps, degrees, turned},
    models::Country,
    roads::{Look, Plot, V2, metres},
    terrain,
    tools::Tool,
};
use game_core::{
    NationId,
    commands::{Command, Rejection},
    curve::{Curve, Line, ONE, Point, Way, cross, dot, length},
    grid::{Cell, WORLD_METRES},
    net::{Piece, RoadNet, SHORTEST, Segment},
    road::{Course, HEADROOM, HIGHEST, Picked, RoadKind, Tier},
    squares::{Block, SIDE, Squares},
};
use simulation::{LandUse, Snapshot};
use spans::Flyover;
use std::collections::{BTreeSet, HashSet};

mod spans;

/// How the points that the player gives make a road.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum Shape {
    #[default]
    Straight,
    /// Its middle point pulls it into a bend.
    Curve,
    /// Each piece goes on where the last one ended, and the way it went.
    Chain,
    /// Up, over whatever lies there, and down again.
    Over,
    /// Blocks with streets around them.
    Grid,
    /// A one-way ring where roads meet.
    Round,
    /// The road that is there gets another kind, or runs the other way.
    Replace,
}

impl Shape {
    pub const ALL: [Self; 7] = [
        Self::Straight,
        Self::Curve,
        Self::Chain,
        Self::Over,
        Self::Grid,
        Self::Round,
        Self::Replace,
    ];

    /// Points before the one that finishes the road.
    fn points(self) -> usize {
        match self {
            Self::Replace => 0,
            Self::Straight | Self::Chain | Self::Over | Self::Round => 1,
            Self::Curve | Self::Grid => 2,
        }
    }

    /// Whether it runs where the points say, so that the next road can go on
    /// from its end.
    fn follows(self) -> bool {
        matches!(self, Self::Straight | Self::Curve | Self::Chain)
    }
}

/// How the player holds the road tools.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Drawing {
    pub shape: Shape,
    /// Metres above the ground at the pointer.
    pub level: u8,
    /// Metres above the ground between the ramps of a flyover.
    pub span: u8,
    /// A second road runs beside it.
    pub twin: bool,
    pub snaps: Snaps,
}

impl Default for Drawing {
    fn default() -> Self {
        Self {
            shape: Shape::default(),
            level: 0,
            span: HEADROOM,
            twin: false,
            snaps: Snaps::ALL,
        }
    }
}

impl Drawing {
    /// Metres that one press of a key raises or lowers the road.
    const STEP: u8 = 3;

    pub fn raise(&mut self, up: bool) {
        let (own, least) = match self.shape {
            Shape::Over => (&mut self.span, HEADROOM),
            _ => (&mut self.level, 0),
        };
        let level = if up {
            *own + Self::STEP
        } else {
            own.saturating_sub(Self::STEP)
        };
        *own = level.clamp(least, HIGHEST);
    }

    /// Metres above the ground at the pointer. A flyover ends on the ground, and
    /// nothing of a grid or a ring hangs in the air.
    fn level(&self) -> u8 {
        if self.shape.follows() { self.level } else { 0 }
    }

    /// How high the road gets, as the player sets it.
    pub fn height(&self) -> u8 {
        match self.shape {
            Shape::Over => self.span,
            _ => self.level(),
        }
    }
}

/// Centimetres within which the pointer takes hold of a road's end, and beyond
/// the edge of a road that it takes hold of its middle, both at most. From near
/// it reaches less far.
const NODE: i64 = 900;
const EDGE: i64 = 250;
/// Shortest road worth showing.
const LEAST: i64 = 300;
/// Lots along the longer side of a block, and rows of lots across it.
const BLOCK: i64 = 6;
/// Metres from the middle of a ring to its road, at most.
const WIDEST_RING: i64 = 8_000;

/// A place that the player points at.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Spot {
    pub at: Point,
    /// Metres above the ground.
    pub rise: u8,
    /// It lies on this road.
    pub road: Option<u32>,
    /// It is where roads end or meet.
    pub node: bool,
    /// The lines that hold it there.
    pub guides: Guides,
}

/// Two ways out of one place.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Corner {
    pub at: Point,
    pub ways: [Way; 2],
}

impl Corner {
    /// The narrowest of the corners that a way makes with others. `None` where
    /// it goes straight on or back.
    fn of(at: Point, way: Way, others: impl IntoIterator<Item = Way>) -> Option<Self> {
        let all = others.into_iter().map(|o| Self { at, ways: [o, way] });
        all.min_by_key(Self::degrees)
            .filter(|own| (1..180).contains(&own.degrees()))
    }

    pub fn degrees(&self) -> u16 {
        degrees(self.ways[0], self.ways[1]).abs().round() as u16
    }
}

/// What an order does.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Work {
    /// The place where a road would begin.
    Start(Spot, RoadKind),
    Road(Course, RoadKind),
    Over(Flyover, RoadKind),
    /// The corner of the first block, and the ends of both sides.
    Grid([Point; 3], RoadKind),
    /// A ring around a place, so many centimetres away, that takes up the
    /// roads inside it.
    Ring {
        course: Course,
        middle: Point,
        radius: i64,
        kind: RoadKind,
    },
    Change(Picked, RoadKind),
    Remove(Picked),
    Demolish(Cell),
}

/// What the player is about to order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Order {
    pub nation: NationId,
    pub work: Work,
    /// Where the new road leaves another, where it bends and where it ends at
    /// another.
    pub corners: [Option<Corner>; 3],
    /// The point that pulls it into a bend.
    pub bend: Option<Point>,
    /// The place that the pointer holds, as high as the road gets there.
    pub tip: Option<Spot>,
    /// Points that the player gave before.
    pub points: usize,
    /// It is too short to get as high, or as low, as the player set it.
    pub short: bool,
    /// The roads beside its own, piece by piece.
    pub twins: [Option<Course>; 3],
}

/// What the simulation says to an order now, and how the map shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Answer {
    pub metres: u32,
    pub bridge: u32,
    /// How far its steepest stretch climbs, in percent.
    pub slope: u32,
    pub cost_minor: u64,
    pub homes: u32,
    pub jobs: u32,
    pub refused: Option<Rejection>,
    /// No way leads from it to the town yet, so nobody can build beside it.
    pub alone: bool,
    pub shown: Marks,
}

/// Roads and lots to draw over the map.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Marks {
    pub pieces: Vec<(Piece, RoadKind, Look)>,
    /// Lots that go with what stands on them.
    pub razed: Vec<Plot>,
    /// Squares for zones that a road brings.
    pub squares: Vec<Plot>,
    /// Those that it would bring if it led to the town.
    pub faint: Vec<Plot>,
}

impl Order {
    /// How many whole squares a straight road is long.
    pub fn whole_squares(&self) -> Option<u32> {
        let Work::Road(course, _) = self.work else {
            return None;
        };
        let [a, c] = course.ends();
        let long = a.distance(c) + 2;
        let whole = self.bend.is_none() && course.curves().count() == 1 && long % SIDE <= 4;
        (whole && long >= SIDE).then_some((long / SIDE) as u32)
    }

    /// Nothing is laid out yet.
    pub fn is_start(&self) -> bool {
        matches!(self.work, Work::Start(..))
    }

    /// The most metres above the ground that it gets, where it leaves that.
    pub fn high(&self) -> Option<u8> {
        let high = match self.work {
            Work::Road(course, _) => course.rise[0].max(course.rise[1]),
            Work::Over(own, _) => own.high(),
            _ => 0,
        };
        (high > 0).then_some(high)
    }

    fn courses(&self) -> (Vec<Course>, RoadKind) {
        let (mut all, kind) = self.own_courses();
        all.extend(self.twins.iter().flatten());
        (all, kind)
    }

    fn own_courses(&self) -> (Vec<Course>, RoadKind) {
        match self.work {
            Work::Road(course, kind) | Work::Ring { course, kind, .. } => (vec![course], kind),
            Work::Over(own, kind) => (own.courses(), kind),
            Work::Grid(corners, kind) => (blocks(corners, kind), kind),
            _ => (Vec::new(), RoadKind::default()),
        }
    }

    /// The orders that carry it out, one after another.
    pub fn commands(&self, snapshot: &Snapshot) -> Vec<Command> {
        let nation = self.nation;
        let one = match self.work {
            Work::Start(..) => return Vec::new(),
            Work::Change(roads, kind) => Command::ChangeRoad {
                nation,
                roads,
                kind,
                turn: turns(snapshot.land_use().net(), &roads, kind),
            },
            Work::Remove(roads) => Command::RemoveRoad { nation, roads },
            Work::Demolish(cell) => Command::Demolish { nation, cell },
            Work::Road(..) | Work::Over(..) | Work::Grid(..) | Work::Ring { .. } => {
                let (courses, kind) = self.courses();
                // Streets of a grid that are there already are no news.
                let there = |c: &Course| {
                    let plan = snapshot.plan_road(nation, c, kind);
                    courses.len() > 1 && plan.outcome == Err(Rejection::Unchanged)
                };
                let new = courses.iter().filter(|c| !there(c));
                return new
                    .map(|&course| Command::BuildRoad {
                        nation,
                        course,
                        kind,
                    })
                    .collect();
            }
        };
        vec![one]
    }

    /// Whether a ring that was ordered is there now.
    pub fn is_laid(&self, snapshot: &Snapshot) -> bool {
        let Work::Ring { course, .. } = self.work else {
            return true;
        };
        let net = snapshot.land_use().net();
        course.ends().iter().all(|&e| !net.at_node(e).is_empty())
    }

    /// What is left to do once the orders are carried out: the roads inside a
    /// new ring go.
    pub fn afterwards(&self, snapshot: &Snapshot) -> Option<Command> {
        let Work::Ring { middle, radius, .. } = self.work else {
            return None;
        };
        let net = snapshot.land_use().net();
        let inside = |p: Point, most: i64| p.square(middle) < most * most;
        let own = net.near([middle; 2], radius).into_iter().filter(|&id| {
            net.get(id).is_some_and(|r| {
                let ends = [r.curve.a, r.curve.c];
                r.owner == self.nation
                    && ends.iter().all(|&e| inside(e, radius + 50))
                    && inside(r.curve.at(ONE / 2), radius - 200)
            })
        });
        let roads = Picked::of(own)?;
        Some(Command::RemoveRoad {
            nation: self.nation,
            roads,
        })
    }

    /// Ask the simulation.
    pub fn answer(&self, snapshot: &Snapshot) -> Answer {
        let land = snapshot.land_use();
        let net = land.net();
        let plot = |c: Cell| land.plots().at(c).map(Plot::from);
        let pieces = |roads: &[u32], kind: Option<RoadKind>, look: Look| -> Vec<_> {
            let own = roads.iter().filter_map(|&id| net.get(id));
            own.map(|r| (piece(r), kind.unwrap_or(r.kind), look))
                .collect()
        };
        let plan = match self.work {
            Work::Start(spot, kind) => {
                let stub = Curve::straight(spot.at.along((1, 0), -100), spot.at.along((1, 0), 100));
                let stub = Piece {
                    curve: stub,
                    rise: [spot.rise; 2],
                    kept: false,
                };
                return Answer {
                    shown: Marks {
                        pieces: vec![(stub, kind, Look::New)],
                        ..Marks::default()
                    },
                    ..Answer::default()
                };
            }
            Work::Demolish(cell) => {
                let gone = snapshot.razed(self.nation, cell);
                let answer = snapshot.plan_demolition(self.nation, cell);
                let fee = answer.map_or(0, |a| a.1);
                return Answer {
                    cost_minor: gone.map_or(0, |g| g.paid_minor + fee),
                    homes: gone.map_or(0, |g| g.homes),
                    jobs: gone.map_or(0, |g| g.jobs),
                    refused: answer.err(),
                    shown: Marks {
                        razed: plot(cell).into_iter().collect(),
                        ..Marks::default()
                    },
                    ..Answer::default()
                };
            }
            Work::Change(roads, kind) => {
                let turn = turns(net, &roads, kind);
                snapshot.plan_change(self.nation, &roads, kind, turn)
            }
            Work::Remove(roads) => snapshot.plan_removal(self.nation, &roads),
            Work::Road(..) | Work::Over(..) | Work::Grid(..) | Work::Ring { .. } => {
                let (courses, kind) = self.courses();
                snapshot.plan_roads(self.nation, &courses, kind)
            }
        };
        let ok = plan.outcome.is_ok();
        let look = |look: Look| if ok { look } else { Look::Refused };
        let shown = match self.work {
            Work::Change(roads, kind) => pieces(roads.ids(), Some(kind), look(Look::Change)),
            Work::Remove(_) => pieces(&plan.roads, None, look(Look::Change)),
            _ => {
                let kind = self.courses().1;
                let new = plan.pieces.iter().filter(|p| !p.kept);
                new.map(|&p| (p, kind, look(Look::New))).collect()
            }
        };
        let after = plan.land.as_ref().filter(|_| ok);
        let squares = after.map(|after| fresh([land, after].map(LandUse::squares)));
        let new = |id: &u32| net.get(*id).is_none();
        let alone = after.filter(|after| {
            let mut roads = after.net().iter().map(|r| r.0);
            roads.any(|id| new(&id) && after.is_cut_off(id))
        });
        let faint = alone.map(|after| {
            let map = snapshot.map();
            let [old, new] = [land, after].map(|l| l.squares_once_joined(map));
            fresh([&old, &new])
        });
        Answer {
            metres: plan.metres,
            bridge: plan.bridge_metres,
            slope: match self.work {
                Work::Change(..) | Work::Remove(_) => 0,
                _ => slope(plan.pieces.iter().filter(|p| !p.kept)),
            },
            cost_minor: plan.cost_minor,
            homes: plan.homes(),
            jobs: plan.jobs(),
            refused: plan.outcome.err(),
            alone: alone.is_some(),
            shown: Marks {
                pieces: shown,
                razed: plan.razed.iter().filter_map(|r| plot(r.cell)).collect(),
                squares: squares.unwrap_or_default(),
                faint: faint.unwrap_or_default(),
            },
        }
    }
}

/// How far roads climb at their steepest, in percent. The ground under a bridge
/// does not count.
fn slope<'a>(pieces: impl Iterator<Item = &'a Piece>) -> u32 {
    /// Metres of road over which it is taken, at most.
    const STEP: f32 = 12.0;
    let mut most = 0.0_f32;
    for piece in pieces.filter(|p| p.rise == [0; 2]) {
        let [a, c] = [piece.curve.a, piece.curve.c].map(metres);
        let long = (c[0] - a[0]).hypot(c[1] - a[1]);
        let steps = (long / STEP).ceil().max(1.0) as i64;
        let places: Vec<V2> = (0..=steps)
            .map(|k| metres(piece.curve.at(ONE * k / steps)))
            .collect();
        for pair in places.windows(2) {
            let [a, b] = [pair[0], pair[1]];
            let run = (b[0] - a[0]).hypot(b[1] - a[1]);
            let dry = pair.iter().all(|&[x, z]| terrain::freeboard(x, z) >= 0.0);
            // What is left of a division is no stretch of road.
            if dry && run > 0.5 * STEP {
                let up = terrain::height(b[0], b[1]) - terrain::height(a[0], a[1]);
                most = most.max(up.abs() / run);
            }
        }
    }
    (most * 100.0).round() as u32
}

/// The squares of some land that were not there before.
fn fresh([old, new]: [&Squares; 2]) -> Vec<Plot> {
    let same = |id: u32| std::ptr::eq(old.of(id), new.of(id));
    let of = |blocks: &[Block]| -> Vec<_> {
        let own = blocks.iter();
        own.flat_map(|b| b.squares().map(|(column, row)| b.square(column, row)))
            .collect()
    };
    let held: HashSet<Point> = (old.iter())
        .filter(|(id, _)| !same(*id))
        .flat_map(|(_, blocks)| of(blocks))
        .map(|square| square.at)
        .collect();
    let changed = new.iter().filter(|(id, _)| !same(*id));
    let own = changed.flat_map(|(_, blocks)| of(blocks));
    own.filter(|square| !held.contains(&square.at))
        .map(|square| Plot::from(&square))
        .collect()
}

fn piece(road: &Segment) -> Piece {
    Piece {
        curve: road.curve,
        rise: road.rise,
        kept: false,
    }
}

/// A one-way road that gets the kind it has turns round instead.
fn turns(net: &RoadNet, roads: &Picked, kind: RoadKind) -> bool {
    let mut own = roads.ids().iter().filter_map(|&id| net.get(id));
    kind.is_one_way() && own.all(|r| r.kind == kind)
}

fn point([x, z]: V2) -> Point {
    let edge = WORLD_METRES as i32 * 100 - 1;
    let cm = |v: f32| ((f64::from(v) * 100.0).round() as i32).clamp(0, edge);
    Point::new(cm(x), cm(z))
}

/// The points so far. Empty when the player is not drawing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Draft {
    points: Vec<Spot>,
    /// The way that the last road went, where the next one goes on from it.
    way: Option<Way>,
    /// Roads that a drag has passed over.
    swept: BTreeSet<u32>,
}

/// What a click did.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Click {
    /// The road goes on.
    Added,
    /// It is whole, and can be ordered.
    Done,
}

impl Draft {
    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Take back the last point.
    pub fn undo(&mut self) {
        self.points.pop();
        self.way = None;
    }

    /// Remember a road that the pointer passes with the button down.
    pub fn sweep(&mut self, road: Option<u32>) {
        if self.swept.len() < Picked::MOST {
            self.swept.extend(road);
        }
    }

    pub fn click(&mut self, spot: Spot, how: Shape) -> Click {
        if self.points.len() >= how.points() {
            return Click::Done;
        }
        if self.points.last().is_none_or(|l| l.at != spot.at) {
            self.points.push(spot);
        }
        Click::Added
    }

    /// The road was ordered. The next one goes on from its end, unless that met
    /// another road. A drag is a road by itself, but for a chain.
    pub fn finish(&mut self, order: &Order, how: Shape, dragged: bool) {
        let on = how == Shape::Chain || (how.follows() && !dragged);
        let end = order.tip.filter(|end| on && end.road.is_none());
        self.clear();
        if let (Work::Road(course, _), Some(end)) = (order.work, end) {
            self.points.push(end);
            self.way = course.curves().last().map(|c| c.way(ONE));
        }
    }

    /// Ways that a road from a place would keep to: those of the roads there,
    /// or the one that the drawing took.
    fn ways(&self, net: &RoadNet, from: usize) -> Vec<Way> {
        if from > 0 {
            return vec![self.points[from - 1].at.to(self.points[from].at)];
        }
        let own = self.points[from];
        let mut out: Vec<Way> = self.way.into_iter().collect();
        out.extend(ways_at(net, &own));
        if out.is_empty() {
            out.push((1, 0));
        }
        out
    }

    /// The place that the pointer means: the end or the middle of a road near
    /// it, or where a line or a round length holds it. A pixel there covers so
    /// many metres.
    pub fn aim(&self, net: &RoadNet, raw: V2, pixel: f32, tool: Tool, drawing: &Drawing) -> Spot {
        let p = point(raw);
        let free = Spot {
            at: p,
            rise: drawing.level(),
            road: None,
            node: false,
            guides: [None; 2],
        };
        let Tool::Road(kind) = tool else { return free };
        let (grip, snaps) = (guides::grip(pixel), drawing.snaps);
        // A ring only has a size.
        let ring = drawing.shape == Shape::Round && !self.points.is_empty();
        let ways = match self.points.len() {
            0 => Vec::new(),
            _ if ring => Vec::new(),
            n => self.ways(net, n - 1),
        };
        let long = match self.points[..] {
            [start, bend] if drawing.shape == Shape::Curve => Some(start.at.distance(bend.at)),
            _ => None,
        };
        let last = self.points.last().map(|own| Last {
            at: own.at,
            ways: &ways,
            long,
        });
        let lead = last.as_ref().filter(|_| snaps.angles);
        let lead = lead.map(|last| (last.at, guides::lead(last, p, grip)));
        if let Some(held) = hold(net, p, kind, grip, snaps, lead) {
            return held;
        }
        let snaps = Snaps {
            lines: snaps.lines && !ring,
            ..snaps
        };
        let (at, guides) = guides::rest(net, p, kind, grip, snaps, last.as_ref());
        let edge = WORLD_METRES as i32 * 100 - 1;
        let at = Point::new(at.x.clamp(0, edge), at.z.clamp(0, edge));
        Spot { at, guides, ..free }
    }

    /// What the tool would do from the points so far to the pointer. `None`
    /// where there is nothing to do.
    pub fn order(
        &self,
        tool: Tool,
        nation: NationId,
        snapshot: &Snapshot,
        drawing: &Drawing,
        pointer: Option<Aimed>,
    ) -> Option<Order> {
        let order = |work| Order {
            nation,
            work,
            corners: [None; 3],
            bend: None,
            tip: None,
            points: self.points.len(),
            short: false,
            twins: [None; 3],
        };
        let net = snapshot.land_use().net();
        let picked = || {
            let under = pointer.and_then(|p| p.over);
            Picked::of(self.swept.iter().copied().chain(under))
        };
        let kind = match tool {
            Tool::Bulldoze => {
                if let Some(roads) = picked() {
                    return Some(order(Work::Remove(roads)));
                }
                let cell = pointer?.lot?;
                snapshot.razed(nation, cell)?;
                return Some(order(Work::Demolish(cell)));
            }
            Tool::Road(kind) => kind,
            _ => return None,
        };
        if drawing.shape == Shape::Replace {
            return Some(order(Work::Change(picked()?, kind)));
        }
        let mut pointer = pointer?.spot;
        let order = |work, tip| Order {
            tip: Some(tip),
            ..order(work)
        };
        let Some(&start) = self.points.first() else {
            return Some(order(Work::Start(pointer, kind), pointer));
        };
        if start.at.square(pointer.at) < LEAST * LEAST {
            return Some(order(Work::Start(start, kind), pointer));
        }
        // On open ground it gets as high as it can on its way.
        let mut course = |curves: &[Curve]| {
            if pointer.road.is_none() {
                let long = curves.iter().map(|c| c.line().length()).sum();
                pointer.rise = spans::within_reach(start.rise, pointer.rise, long);
            }
            Course::of(curves, [start.rise, pointer.rise])
        };
        let straight = Curve::straight(start.at, pointer.at);
        let bend = self.points.get(1).map(|s| s.at);
        let work = match (drawing.shape, bend) {
            (Shape::Chain, _) => {
                let way = self.way.or_else(|| goes_on(net, &start));
                let curves = way.map(|w| arc(start.at, w, pointer.at));
                let curves = curves.unwrap_or_else(|| vec![straight]);
                Work::Road(course(&curves)?, kind)
            }
            (Shape::Over, _) => {
                let ends = [start.at, pointer.at];
                let rise = [start.rise, pointer.rise];
                Work::Over(Flyover::new(ends, rise, drawing.span), kind)
            }
            (Shape::Curve, Some(bend)) => {
                let own = Curve {
                    a: start.at,
                    b: bend,
                    c: pointer.at,
                };
                Work::Road(course(&[own])?, kind)
            }
            (Shape::Grid, Some(side)) => Work::Grid([start.at, side, pointer.at], kind),
            (Shape::Round, _) => {
                let kind = ring_kind(kind);
                let most = WIDEST_RING;
                let least = (kind.spec().radius + 500).max(1_600);
                let radius = start.at.distance(pointer.at).clamp(least, most) / 100 * 100;
                Work::Ring {
                    course: ring(start.at, radius, Country::of(nation).keeps_left())?,
                    middle: start.at,
                    radius,
                    kind,
                }
            }
            _ => Work::Road(course(&[straight])?, kind),
        };
        let bend = bend.filter(|_| drawing.shape == Shape::Curve);
        let mut corners = [None; 3];
        let own = match work {
            Work::Road(course, _) => Some(course),
            Work::Over(..) => Course::straight(start.at, pointer.at),
            _ => None,
        };
        if let Some(course) = own {
            let back = |(x, z): Way| (-x, -z);
            let first = course.curves().next().map(|c| c.way(0));
            let end = course.curves().last().map(|c| back(c.way(ONE)));
            let there = ways_at(net, &start).into_iter().chain(self.way);
            corners[0] = first.and_then(|way| Corner::of(start.at, way, there));
            let legs = bend.map(|b| (b, b.to(start.at), b.to(pointer.at)));
            corners[1] = legs.and_then(|(at, a, c)| Corner::of(at, c, [a]));
            corners[2] = end.and_then(|way| Corner::of(pointer.at, way, ways_at(net, &pointer)));
        }
        let short = match work {
            Work::Road(..) => pointer.road.is_none() && pointer.rise != drawing.level(),
            Work::Over(own, _) => own.high() < drawing.span,
            _ => false,
        };
        let mut order = Order {
            corners,
            bend,
            short,
            ..order(work, pointer)
        };
        if drawing.twin && own.is_some() {
            order.twins = twins(net, &order, Country::of(nation).keeps_left());
        }
        Some(order)
    }
}

/// The roads beside those of an order. Where traffic keeps to the left, what
/// comes the other way is on the right.
fn twins(net: &RoadNet, order: &Order, left: bool) -> [Option<Course>; 3] {
    let (own, kind) = order.own_courses();
    let off = spans::apart(kind) * if left { 1 } else { -1 };
    let mut own = own.iter().map(|course| {
        let beside = spans::beside(net, course, off)?;
        if kind.is_one_way() {
            spans::reversed(&beside)
        } else {
            Some(beside)
        }
    });
    [0; 3].map(|_| own.next().flatten())
}

/// What lies under the pointer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Aimed {
    /// Where a road would go through.
    pub spot: Spot,
    /// The road right below, and the lot.
    pub over: Option<u32>,
    pub lot: Option<Cell>,
}

/// Ways out of a place along the roads there.
fn ways_at(net: &RoadNet, spot: &Spot) -> Vec<Way> {
    if spot.node {
        return guides::ways_out(net, spot.at);
    }
    let road = spot.road.and_then(|id| net.get(id).zip(net.line(id)));
    road.map_or(Vec::new(), |(r, line)| {
        let (x, z) = r.curve.way(line.nearest(spot.at).share);
        vec![(x, z), (-x, -z)]
    })
}

/// The way on from the end of a road that leads no farther.
fn goes_on(net: &RoadNet, spot: &Spot) -> Option<Way> {
    let ways = ways_at(net, spot);
    let one = spot.node && ways.len() == 1;
    one.then(|| (-ways[0].0, -ways[0].1))
}

/// The end or the middle of a road near a place. `last` is the point before,
/// with the round angle that the pointer keeps to: then it is where that meets
/// the road, or where the new road would meet it square.
fn hold(
    net: &RoadNet,
    p: Point,
    kind: RoadKind,
    grip: i64,
    snaps: Snaps,
    last: Option<(Point, Option<Way>)>,
) -> Option<Spot> {
    let end = |id: u32, second: bool| {
        let road = net.get(id)?;
        Some(Spot {
            at: if second { road.curve.c } else { road.curve.a },
            rise: road.rise[usize::from(second)],
            road: Some(id),
            node: true,
            guides: [None; 2],
        })
    };
    let near = net.near([p, p], NODE + game_core::net::REACH);
    let ends = near.iter().filter_map(|&id| {
        let road = net.get(id)?;
        let reach = (grip * 3 / 2).max(road.kind.half()).min(NODE + 200);
        let ends = [(road.curve.a, false), (road.curve.c, true)];
        let ends = ends
            .into_iter()
            .map(move |(at, second)| (at.square(p), at, id, second));
        ends.filter(move |e| e.0 < reach * reach).min()
    });
    if let Some((_, _, id, second)) = ends.min() {
        return end(id, second);
    }
    if kind == RoadKind::Expressway && last.is_none_or(|l| l.1.is_none()) {
        // It begins on open ground more often than on a street.
        return None;
    }
    let roads = near.iter().filter_map(|&id| {
        let foot = net.line(id)?.nearest(p);
        let reach = net.get(id)?.kind.half() + EDGE.min(grip);
        (foot.square < reach * reach).then_some((foot.square, id, foot))
    });
    let (_, id, foot) = roads.min_by_key(|r| (r.0, r.1))?;
    let (road, line) = (net.get(id)?, net.line(id)?);
    let mut better: Vec<i64> = Vec::new();
    if let Some((from, lead)) = last {
        let reach = from.distance(p) + 2_500;
        let ray = |way| -> Line { Curve::straight(from, from.along(way, reach)).line() };
        let met = lead.map(|way| ray(way).crossings(line));
        better.extend(met.into_iter().flatten().map(|(_, t)| t));
        better.extend(snaps.angles.then(|| line.nearest(from).share));
    }
    let off = |t: i64| road.curve.at(t).square(p);
    let reach = (3 * grip) * (3 * grip);
    let better = better.into_iter().filter(|&t| off(t) < reach);
    let share = better.min_by_key(|&t| off(t)).unwrap_or_else(|| {
        if !snaps.lengths {
            return foot.share;
        }
        // Whole squares from the nearer end.
        let rest = line.length() - foot.along;
        if foot.along <= rest {
            line.share(guides::whole_squares(foot.along, grip))
        } else {
            line.share(line.length() - guides::whole_squares(rest, grip))
        }
    });
    // A road that joins another this near to its end does so at the end.
    let along = line.nearest(road.curve.at(share)).along;
    let rest = line.length() - along;
    if along.min(rest) < SHORTEST {
        return end(id, rest < along);
    }
    Some(Spot {
        at: road.curve.at(share),
        rise: road.level(share),
        road: Some(id),
        node: false,
        guides: [None; 2],
    })
}

/// A round way from a point, where it goes one way, to another point.
fn arc(a: Point, way: Way, c: Point) -> Vec<Curve> {
    let half = degrees(way, a.to(c)).to_radians();
    if half.abs() < 0.01 {
        return vec![Curve::straight(a, c)];
    }
    // More than most of a circle would come back over itself.
    let half = half.clamp(-2.6, 2.6);
    let radius = a.distance(c) as f64 / (2.0 * half.sin().abs());
    let parts = (2.0 * half.abs() / 0.9).ceil().max(1.0) as usize;
    let step = 2.0 * half / parts as f64;
    let leg = radius * (step.abs() * 0.5).tan();
    let mut out = Vec::new();
    let (mut from, mut way) = (a, turned(way, 0.0));
    for i in 0..parts {
        let bend = from.along(way, leg.round() as i64);
        way = turned(way, step.to_degrees());
        let to = if i + 1 == parts {
            c
        } else {
            bend.along(way, leg.round() as i64)
        };
        out.push(Curve {
            a: from,
            b: bend,
            c: to,
        });
        from = to;
    }
    out
}

/// Traffic goes one way round a ring, whatever leads to it.
fn ring_kind(kind: RoadKind) -> RoadKind {
    if kind.is_one_way() && kind != RoadKind::Ramp {
        return kind;
    }
    match kind.spec().tier {
        Tier::Avenue => RoadKind::OneWayAvenue,
        Tier::Lane | Tier::Street => RoadKind::OneWay,
    }
}

/// A ring of eight curves. Whoever keeps to the left goes round with the sun.
fn ring(middle: Point, radius: i64, left: bool) -> Option<Course> {
    let sign = if left { 1.0 } else { -1.0 };
    let half = 180.0 / Course::MOST as f64;
    let out = radius as f64 / half.to_radians().cos();
    let at = |k: usize| turned((1, 0), sign * half * k as f64);
    let place = |k: usize, far: f64| middle.along(at(k), far.round() as i64);
    let start = place(0, radius as f64);
    let legs: Vec<[Point; 2]> = (0..Course::MOST)
        .map(|k| {
            let end = (2 * k + 2) % (2 * Course::MOST);
            [place(2 * k + 1, out), place(end, radius as f64)]
        })
        .collect();
    Course::new(start, &legs, [0, 0])
}

/// The streets of a grid: along its first side with two rows of lots between
/// them, and across at the ends of the blocks.
fn blocks([a, side, far]: [Point; 3], kind: RoadKind) -> Vec<Course> {
    const MOST: i64 = 10;
    let way = a.to(side);
    let across = {
        let (x, z) = way;
        let to = a.to(far);
        if cross(way, to) >= 0 {
            (-z, x)
        } else {
            (z, -x)
        }
    };
    let long = length(way);
    let deep = dot(a.to(far), across) / length(across).max(1);
    let front = kind.front();
    // Without lots the streets lie as far apart as others.
    let (block, rows) = (2 * front + (BLOCK - 1) * 1_600, 2 * front + 1_600);
    let count = |size: i64, step: i64| ((size + step / 2) / step).clamp(1, MOST);
    let (n, m) = (count(long, block), count(deep, rows));
    let place = |i: i64, j: i64| {
        let along = a.along(way, long * i / n);
        along.along(across, rows * j)
    };
    let mut out: Vec<Option<Course>> = Vec::new();
    out.extend((0..=m).map(|j| Course::straight(place(0, j), place(n, j))));
    out.extend((0..=n).map(|i| Course::straight(place(i, 0), place(i, m))));
    out.into_iter().flatten().collect()
}

/// An order for a straight road between the middles of two cells.
#[cfg(test)]
pub fn straight_road(nation: NationId, a: Cell, b: Cell, kind: RoadKind) -> Command {
    use game_core::net::middle;
    Command::BuildRoad {
        nation,
        course: Course::straight(middle(a), middle(b)).expect("both lie on the map"),
        kind,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_road_says_how_steep_it_gets_but_a_bridge_does_not() {
        let road = |from: [i32; 2], to: [i32; 2], rise| {
            let [a, c] = [from, to].map(|p| Point::from(p.map(|v| v * 1_600)));
            let piece = Piece {
                curve: Curve::straight(a, c),
                rise,
                kept: false,
            };
            slope([piece].iter())
        };
        // Up a hillside, and over the plain of the first town.
        let up = road([322, 196], [326, 200], [0; 2]);
        assert!((8..=100).contains(&up), "{up}");
        assert_eq!(road([326, 200], [322, 196], [0; 2]), up);
        assert_eq!(road([322, 196], [326, 200], [1, 1]), 0);
        let plain = road([80, 100], [90, 100], [0; 2]);
        assert!(plain < 4, "{plain}");
    }
}
