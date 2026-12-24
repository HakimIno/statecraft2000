//! A road while the player draws it: straight, along a curve, on and on, as a
//! grid of blocks or round a place where roads meet. The pointer takes hold of
//! the roads that are there. What comes out is a course of curves; only that
//! reaches the simulation, which also says what it costs and why it cannot be.
use crate::{
    models::Country,
    roads::{Look, Plot, V2},
    tools::Tool,
};
use game_core::{
    NationId,
    commands::{Command, Rejection},
    curve::{Curve, Line, ONE, Point, Way, cross, dot, length},
    grid::{Cell, WORLD_METRES},
    net::{Piece, RoadNet, Segment},
    road::{Course, HIGHEST, Picked, RoadKind, Tier},
    squares::Block,
};
use simulation::{LandUse, Snapshot};
use std::collections::{BTreeSet, HashSet};

/// How the points that the player gives make a road.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum Shape {
    #[default]
    Straight,
    /// Its middle point pulls it into a bend.
    Curve,
    /// Each piece goes on where the last one ended, and the way it went.
    Chain,
    /// Blocks with streets around them.
    Grid,
    /// A one-way ring where roads meet.
    Round,
    /// The road that is there gets another kind, or runs the other way.
    Replace,
}

impl Shape {
    pub const ALL: [Self; 6] = [
        Self::Straight,
        Self::Curve,
        Self::Chain,
        Self::Grid,
        Self::Round,
        Self::Replace,
    ];

    /// Points before the one that finishes the road.
    fn points(self) -> usize {
        match self {
            Self::Replace => 0,
            Self::Straight | Self::Chain | Self::Round => 1,
            Self::Curve | Self::Grid => 2,
        }
    }
}

/// How the player holds the road tools.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Drawing {
    pub shape: Shape,
    /// Metres above the ground at the pointer.
    pub level: u8,
    /// The pointer takes hold of round angles and lengths.
    pub snap: bool,
}

impl Default for Drawing {
    fn default() -> Self {
        Self {
            shape: Shape::default(),
            level: 0,
            snap: true,
        }
    }
}

impl Drawing {
    /// Metres that one press of a key raises or lowers the road.
    const STEP: u8 = 3;

    pub fn raise(&mut self, up: bool) {
        let level = if up {
            self.level + Self::STEP
        } else {
            self.level.saturating_sub(Self::STEP)
        };
        self.level = level.min(HIGHEST);
    }

    /// Nothing of a grid or a ring hangs in the air.
    pub fn level(&self) -> u8 {
        match self.shape {
            Shape::Straight | Shape::Curve | Shape::Chain => self.level,
            Shape::Grid | Shape::Round | Shape::Replace => 0,
        }
    }
}

/// Centimetres within which the pointer takes hold of a road's end, and beyond
/// the edge of a road that it takes hold of its middle.
const NODE: i64 = 900;
const EDGE: i64 = 250;
/// Lengths snap to half a lot.
const LENGTH: i64 = 800;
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
}

/// What an order does.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Work {
    /// The place where a road would begin.
    Start(Spot, RoadKind),
    Road(Course, RoadKind),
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
    /// Degrees between the new road and the one that it leaves.
    pub angle: Option<u16>,
}

/// What the simulation says to an order now, and how the map shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Answer {
    pub metres: u32,
    pub bridge: u32,
    pub cost_minor: u64,
    pub homes: u32,
    pub jobs: u32,
    pub refused: Option<Rejection>,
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
}

impl Order {
    /// Nothing is laid out yet.
    pub fn is_start(&self) -> bool {
        matches!(self.work, Work::Start(..))
    }

    fn courses(&self) -> (Vec<Course>, RoadKind) {
        match self.work {
            Work::Road(course, kind) | Work::Ring { course, kind, .. } => (vec![course], kind),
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
            Work::Road(..) | Work::Grid(..) | Work::Ring { .. } => {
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
            Work::Road(..) | Work::Grid(..) | Work::Ring { .. } => {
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
        let squares = after.map_or(Vec::new(), |after| fresh(land, after));
        Answer {
            metres: plan.metres,
            bridge: plan.bridge_metres,
            cost_minor: plan.cost_minor,
            homes: plan.homes(),
            jobs: plan.jobs(),
            refused: plan.outcome.err(),
            shown: Marks {
                pieces: shown,
                razed: plan.razed.iter().filter_map(|r| plot(r.cell)).collect(),
                squares,
            },
        }
    }
}

/// The squares of some land that were not there before.
fn fresh(before: &LandUse, after: &LandUse) -> Vec<Plot> {
    let [old, new] = [before, after].map(LandUse::squares);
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

/// A way of a hundred thousand steps, `degrees` to the right of another.
fn turned(way: Way, degrees: f64) -> Way {
    let (s, c) = degrees.to_radians().sin_cos();
    let long = (way.0 as f64).hypot(way.1 as f64).max(1.0);
    let (x, z) = (way.0 as f64 / long, way.1 as f64 / long);
    let to = |v: f64| (v * 100_000.0).round() as i64;
    (to(x * c - z * s), to(x * s + z * c))
}

/// Degrees from one way to another, to the right.
fn degrees(from: Way, to: Way) -> f64 {
    (cross(from, to) as f64)
        .atan2(dot(from, to) as f64)
        .to_degrees()
}

/// The points so far. Empty when the player is not drawing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Draft {
    points: Vec<Spot>,
    /// The way that a chain goes on.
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

    /// The road was ordered. A chain goes on from its end, unless that met
    /// another road.
    pub fn finish(&mut self, order: &Order, end: Spot, how: Shape) {
        let way = match order.work {
            Work::Road(course, _) if how == Shape::Chain && end.road.is_none() => {
                course.curves().last().map(|c| c.way(ONE))
            }
            _ => None,
        };
        self.clear();
        if way.is_some() {
            self.points.push(end);
            self.way = way;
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
    /// it, or a round angle and length from the last point.
    pub fn aim(&self, net: &RoadNet, raw: V2, tool: Tool, drawing: &Drawing) -> Spot {
        let p = point(raw);
        let free = Spot {
            at: p,
            rise: drawing.level(),
            road: None,
            node: false,
        };
        let Tool::Road(kind) = tool else { return free };
        let last = self.points.last().map(|s| s.at);
        let mut from = self.points.len();
        let mut leads = Vec::new();
        if let (true, Some(last)) = (drawing.snap, last) {
            from -= 1;
            let goes = last.to(p);
            for way in self.ways(net, from) {
                let off = degrees(way, goes);
                let near = |step: f64, reach: f64| {
                    let round = (off / step).round() * step;
                    ((off - round).abs() < reach).then_some(round)
                };
                let angle = near(90.0, 7.0).or(near(45.0, 5.0)).or(near(15.0, 2.5));
                leads.extend(angle.map(|a| (((a - off).abs() * 100.0) as i64, turned(way, a))));
            }
            leads.sort_by_key(|l| l.0);
        }
        let lead = leads.first().map(|l| l.1);
        if let Some(held) = hold(net, p, kind, last.zip(lead)) {
            return held;
        }
        let Some(last) = last.filter(|_| drawing.snap) else {
            return free;
        };
        let goes = last.to(p);
        let way = lead.unwrap_or(goes);
        let long = dot(goes, way) / length(way).max(1);
        let long = (long + LENGTH / 2).div_euclid(LENGTH) * LENGTH;
        let at = if long > 0 && length(way) > 0 {
            last.along(way, long)
        } else {
            p
        };
        let edge = WORLD_METRES as i32 * 100 - 1;
        let at = Point::new(at.x.clamp(0, edge), at.z.clamp(0, edge));
        Spot { at, ..free }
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
            angle: None,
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
        let pointer = pointer?.spot;
        let Some(&start) = self.points.first() else {
            return Some(order(Work::Start(pointer, kind)));
        };
        if start.at.square(pointer.at) < LEAST * LEAST {
            return Some(order(Work::Start(start, kind)));
        }
        let ends = [start.rise, pointer.rise];
        let straight = Curve::straight(start.at, pointer.at);
        let bend = self.points.get(1).map(|s| s.at);
        let work = match (drawing.shape, bend) {
            (Shape::Chain, _) => {
                let way = self.way.or_else(|| goes_on(net, &start));
                let curves = way.map(|w| arc(start.at, w, pointer.at));
                let curves = curves.unwrap_or_else(|| vec![straight]);
                Work::Road(Course::of(&curves, ends)?, kind)
            }
            (Shape::Curve, Some(bend)) => {
                let own = Curve {
                    a: start.at,
                    b: bend,
                    c: pointer.at,
                };
                Work::Road(Course::of(&[own], ends)?, kind)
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
            _ => Work::Road(Course::of(&[straight], ends)?, kind),
        };
        let first = match work {
            Work::Road(course, _) => course.curves().next().map(|c| c.way(0)),
            _ => None,
        };
        let there = ways_at(net, &start);
        let there = there.into_iter().chain(self.way);
        let angle = first.and_then(|own| {
            let turns = there.map(|w| degrees(w, own).abs().round() as u16);
            turns.min()
        });
        Some(Order {
            angle,
            ..order(work)
        })
    }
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
        let roads = net.at_node(spot.at).iter().filter_map(|&id| net.get(id));
        return roads
            .map(|r| {
                if r.curve.a == spot.at {
                    r.curve.way(0)
                } else {
                    r.curve.reversed().way(0)
                }
            })
            .collect();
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

/// The end or the middle of a road near a place. Along `lead`, from a point and
/// one way, it is where that meets the road.
fn hold(net: &RoadNet, p: Point, kind: RoadKind, lead: Option<(Point, Way)>) -> Option<Spot> {
    let near = net.near([p, p], NODE + game_core::net::REACH);
    let ends = near.iter().filter_map(|&id| {
        let road = net.get(id)?;
        let reach = NODE.max(road.kind.half()).min(NODE + 200);
        let ends = [(road.curve.a, road.rise[0]), (road.curve.c, road.rise[1])];
        let ends = ends
            .into_iter()
            .map(move |(at, rise)| (at.square(p), at, rise, id));
        ends.filter(move |e| e.0 < reach * reach).min()
    });
    if let Some((_, at, rise, id)) = ends.min() {
        return Some(Spot {
            at,
            rise,
            road: Some(id),
            node: true,
        });
    }
    if kind == RoadKind::Expressway && lead.is_none() {
        // It begins on open ground more often than on a street.
        return None;
    }
    let roads = near.iter().filter_map(|&id| {
        let foot = net.line(id)?.nearest(p);
        let reach = net.get(id)?.kind.half() + EDGE;
        (foot.square < reach * reach).then_some((foot.square, id, foot))
    });
    let (_, id, foot) = roads.min_by_key(|r| (r.0, r.1))?;
    let (road, line) = (net.get(id)?, net.line(id)?);
    let mut share = foot.share;
    if let Some((from, way)) = lead {
        let reach = from.distance(p) + 2_500;
        let ray: Line = Curve::straight(from, from.along(way, reach)).line();
        let met = ray.crossings(line).into_iter().map(|(_, t)| t);
        let off = |t: i64| road.curve.at(t).square(p);
        let best = met
            .min_by_key(|&t| off(t))
            .filter(|&t| off(t) < 1_400 * 1_400);
        share = best.unwrap_or(share);
    }
    Some(Spot {
        at: road.curve.at(share),
        rise: road.level(share),
        road: Some(id),
        node: false,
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
