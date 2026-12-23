//! A road while the player draws it: a drag from one point to another, or any
//! number of clicked points with a smooth curve through them. Only its cells
//! reach the simulation, which also says what the road would cost and why it
//! cannot be.
use crate::{
    roads::{Class, Look, Roads, Setting, V2, nearest},
    scene::cell_at,
    tools::Tool,
};
use game_core::{
    NationId,
    commands::Command,
    grid::{CELL_METRES, Cell},
    road::{RoadKind, RoadPath, line},
};
use simulation::{RoadPlan, RoadStep, Snapshot};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet, BinaryHeap, VecDeque},
};

const CELL: f32 = CELL_METRES as f32;
/// Metres between two looks at a curve. Much less than a cell.
const LOOK: f32 = 2.0;
/// A path that comes back beside itself within this many cells takes the short
/// way instead. A line that only grazes a cell would leave a bump there.
const BUMP: usize = 6;
/// Between two points on roads, a road that keeps this close to the straight
/// way is the one the player means to widen.
const ALONG: f32 = 36.0;
/// Cells that a road may move aside to meet another one squarely.
const ASIDE: u32 = 3;

/// What the player is about to order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Order {
    pub nation: NationId,
    pub path: RoadPath,
    /// `None` takes the road up.
    pub kind: Option<RoadKind>,
    /// The first point is given. Before that the pointer only shows where the
    /// road would start.
    pub started: bool,
}

impl Order {
    pub fn command(&self) -> Command {
        let (nation, path) = (self.nation, self.path);
        match self.kind {
            Some(kind) => Command::BuildRoad { nation, path, kind },
            None => Command::RemoveRoad { nation, path },
        }
    }

    /// Metres of road. Its cells go round the corners that it cuts.
    pub fn metres(&self) -> u32 {
        const LEG: usize = 4;
        let at: Vec<V2> = self.path.cells().map(middle).collect();
        let marks = at
            .iter()
            .step_by(LEG)
            .chain((at.len() % LEG != 1).then(|| &at[at.len() - 1]));
        let marks: Vec<&V2> = marks.collect();
        let long = |w: &[&V2]| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        marks.windows(2).map(long).sum::<f32>().round() as u32
    }

    /// What the simulation says to it now.
    pub fn plan(&self, snapshot: &Snapshot) -> RoadPlan {
        match self.kind {
            Some(kind) => snapshot.plan_road(self.nation, &self.path, kind),
            None => snapshot.plan_removal(self.nation, &self.path),
        }
    }

    /// The cells to paint, and how. What stays as it is is left out.
    pub fn marks(&self, snapshot: &Snapshot, plan: &RoadPlan) -> Vec<(Cell, Class)> {
        let refused = |s: RoadStep| matches!(s, RoadStep::Refused(_));
        // Nothing on the way is wrong, but the order as a whole is.
        let all = self.started && plan.outcome.is_err() && !plan.steps.iter().any(|s| refused(s.1));
        let marks = plan.steps.iter().filter_map(|&(cell, step)| {
            let look = match step {
                RoadStep::Keep if self.started || self.kind.is_none() => return None,
                s if all || refused(s) => Look::Refused,
                RoadStep::Widen | RoadStep::Remove => Look::Change,
                _ => Look::New,
            };
            let there = snapshot.land_use().at(cell).planned_road();
            Some((
                cell,
                Class {
                    kind: self.kind.or(there).unwrap_or_default(),
                    setting: Setting::Plan(look),
                    bridge: snapshot.map().is_water(cell),
                },
            ))
        });
        marks.collect()
    }
}

/// A point that the player gave.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    at: V2,
    pub cell: Cell,
    /// It lies on a road that is there already.
    pub on_road: bool,
}

impl Point {
    /// What the pointer shows on the ground. It takes hold of a road near it.
    pub fn new(roads: &Roads, [x, z]: V2) -> Option<Self> {
        if roads.free(x, z, 0.0) {
            let cell = cell_at(x, z)?;
            return Some(Self {
                at: [x, z],
                cell,
                on_road: false,
            });
        }
        let cell = roads.cell_at(x, z)?;
        Some(Self {
            at: middle(cell),
            cell,
            on_road: true,
        })
    }
}

fn middle(cell: Cell) -> V2 {
    let (x, z) = cell.coordinates();
    [x, z].map(|v| (v as f32 + 0.5) * CELL)
}

/// The points so far. Empty when the player is not drawing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Draft {
    points: Vec<Point>,
}

/// What a click did.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Click {
    /// The road goes on.
    Added,
    /// It ends here.
    Done,
}

impl Draft {
    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    pub fn len(&self) -> usize {
        self.points.len()
    }

    pub fn clear(&mut self) {
        self.points.clear();
    }

    /// Take back the last point.
    pub fn undo(&mut self) {
        self.points.pop();
    }

    /// A road ends where it meets another, and where the player clicks twice.
    pub fn click(&mut self, point: Point) -> Click {
        let last = self.points.last().map(|p| p.cell);
        if last == Some(point.cell) {
            return Click::Done;
        }
        self.points.push(point);
        if last.is_some() && point.on_road {
            Click::Done
        } else {
            Click::Added
        }
    }

    /// What the tool would do from the first point to the last, and on to the
    /// pointer. `None` when there are no points, or for more cells than one
    /// order takes.
    pub fn order(
        &self,
        tool: Tool,
        nation: NationId,
        roads: &Roads,
        pointer: Option<Point>,
    ) -> Option<Order> {
        let kind = match tool {
            Tool::Road(kind) => Some(kind),
            Tool::RemoveRoad => None,
            _ => return None,
        };
        let mut points = self.points.clone();
        points.extend(pointer.filter(|p| points.last().is_none_or(|l| l.cell != p.cell)));
        // Someone who takes up a road follows it round every bend.
        let aside = kind.map_or(f32::INFINITY, |_| ALONG);
        let cells = match points[..] {
            [] => return None,
            [only] => vec![only.cell],
            _ => {
                let cells = curve(roads, &points, aside);
                match kind {
                    Some(_) => meeting(roads, cells),
                    None => cells,
                }
            }
        };
        // A new road may start under the pointer, but not on a bridge.
        let path = if kind.is_none() || points.len() > 1 {
            RoadPath::through(to_shore(roads, cells, kind.is_some()))?
        } else {
            RoadPath::through(cells)?
        };
        Some(Order {
            nation,
            path,
            kind,
            started: !self.is_empty(),
        })
    }
}

/// A bridge is made wider and taken up as a whole. Where a way along the roads
/// that are there begins or ends on one, it goes on to the shore, and with
/// `landings` one cell further.
fn to_shore(roads: &Roads, mut cells: Vec<Cell>, landings: bool) -> Vec<Cell> {
    if !cells.iter().all(|&c| roads.has(c)) {
        return cells;
    }
    for _ in 0..2 {
        while let Some(&last) = cells.last().filter(|&&c| roads.is_bridge(c)) {
            let goes = |c: &Cell| roads.is_bridge(*c) || landings && roads.has(*c);
            let mut on = last.neighbours().filter(|c| !cells.contains(c));
            let Some(next) = on.find(goes) else { break };
            cells.push(next);
        }
        cells.reverse();
    }
    cells
}

/// The road that leads from one point to another, never more than `aside`
/// metres off the straight way.
fn along(roads: &Roads, a: Point, b: Point, aside: f32) -> Option<Vec<Cell>> {
    if !a.on_road || !b.on_road {
        return None;
    }
    // From the far end, so that the way back is the way there.
    let mut from = BTreeMap::from([(b.cell.coordinates(), (b.cell, 0))]);
    let mut open = VecDeque::from([(b.cell, 0)]);
    while let Some((cell, steps)) = open.pop_front() {
        if cell == a.cell {
            let mut cells = vec![cell];
            while cells[cells.len() - 1] != b.cell {
                cells.push(from[&cells[cells.len() - 1].coordinates()].0);
            }
            return Some(cells);
        }
        if steps + 1 >= RoadPath::LONGEST {
            continue;
        }
        for next in cell.neighbours().filter(|&c| roads.has(c)) {
            let at = middle(next);
            let (foot, _) = nearest(at, a.at, b.at);
            let near = (foot[0] - at[0]).hypot(foot[1] - at[1]) <= aside;
            if near && !from.contains_key(&next.coordinates()) {
                from.insert(next.coordinates(), (cell, steps + 1));
                open.push_back((next, steps + 1));
            }
        }
    }
    None
}

/// Cells along a smooth curve through all points, each beside the last.
fn curve(roads: &Roads, points: &[Point], aside: f32) -> Vec<Cell> {
    let at = |i: isize| -> V2 {
        // Beyond both ends the curve goes on as it came.
        let last = points.len() as isize - 1;
        let mirror = |end: V2, next: V2| [0, 1].map(|k| 2.0 * end[k] - next[k]);
        match i {
            -1 => mirror(points[0].at, points[1].at),
            i if i > last => mirror(points[last as usize].at, points[last as usize - 1].at),
            i => points[i as usize].at,
        }
    };
    let mut cells = vec![points[0].cell];
    let mut walk = |to: Cell| {
        let from = *cells.last().expect("it has a start");
        if from != to {
            let [a, b] = [from, to].map(<[u32; 2]>::from);
            cells.extend(line(a, b).skip(1).filter_map(|(x, z)| Cell::new(x, z)));
        }
    };
    for i in 0..points.len() as isize - 1 {
        let [a, b] = [points[i as usize], points[i as usize + 1]];
        if let Some(road) = along(roads, a, b, aside) {
            road.into_iter().for_each(&mut walk);
            continue;
        }
        if points.len() == 2 {
            walk(b.cell);
            break;
        }
        let piece = [at(i - 1), at(i), at(i + 1), at(i + 2)];
        let long = (piece[2][0] - piece[1][0]).hypot(piece[2][1] - piece[1][1]);
        let looks = (long * 1.3 / LOOK).ceil().max(1.0) as u32;
        for k in 1..looks {
            let [x, z] = between(piece, k as f32 / looks as f32);
            if let Some(cell) = cell_at(x, z) {
                walk(cell);
            }
        }
        walk(b.cell);
    }
    without_bumps(&cells)
}

/// A curve from the second point to the third that knows where the ones around
/// them lie. Centripetal, so it never loops or overshoots at a sharp turn.
fn between([a, b, c, d]: [V2; 4], t: f32) -> V2 {
    let knot = |from: f32, p: V2, q: V2| from + (q[0] - p[0]).hypot(q[1] - p[1]).sqrt().max(1e-3);
    let t0 = 0.0;
    let t1 = knot(t0, a, b);
    let t2 = knot(t1, b, c);
    let t3 = knot(t2, c, d);
    let t = t1 + (t2 - t1) * t;
    let mix = |p: V2, q: V2, from: f32, to: f32| {
        let s = (t - from) / (to - from);
        [0, 1].map(|k| p[k] + (q[k] - p[k]) * s)
    };
    let (ab, bc, cd) = (mix(a, b, t0, t1), mix(b, c, t1, t2), mix(c, d, t2, t3));
    mix(mix(ab, bc, t0, t2), mix(bc, cd, t1, t3), t1, t2)
}

fn without_bumps(cells: &[Cell]) -> Vec<Cell> {
    let beside = |a: Cell, b: Cell| a.neighbours().any(|n| n == b);
    let mut out = vec![cells[0]];
    let mut i = 0;
    while i + 1 < cells.len() {
        let far = (i + 1..cells.len().min(i + BUMP + 1)).rev();
        // The same cell again, or one beside it: leave out what lies between.
        let next = far
            .into_iter()
            .find(|&j| cells[j] == cells[i] || beside(cells[i], cells[j]))
            .expect("the next cell is beside this one");
        if cells[next] != cells[i] {
            out.push(cells[next]);
        }
        i = next;
    }
    out
}

/// A place on the map as signed numbers, for steps in every direction.
type Place = (i32, i32);
/// A place, and which of [`WAYS`] led there.
type State = (Place, usize);

const WAYS: [Place; 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

fn place(cell: Cell) -> Place {
    let (x, z) = cell.coordinates();
    (x as i32, z as i32)
}

fn cell_of((x, z): Place) -> Option<Cell> {
    Cell::new(x.try_into().ok()?, z.try_into().ok()?)
}

/// Whether a new cell runs beside a road or beside itself: with another new
/// one it closes a square, which the simulation refuses.
fn crowds((x, z): Place, new: impl Fn(Place) -> bool, road: impl Fn(Place) -> bool) -> bool {
    let sides = [(1, 1), (1, -1), (-1, 1), (-1, -1)];
    sides.iter().any(|(a, b)| {
        let others = [(x + a, z), (x, z + b), (x + a, z + b)];
        others.iter().all(|&p| new(p) || road(p)) && others.iter().any(|&p| !road(p))
    })
}

/// The same way, but where it meets or leaves a road at a narrow angle, moved
/// aside until it does not run beside it. Where nothing helps it stays.
fn meeting(roads: &Roads, cells: Vec<Cell>) -> Vec<Cell> {
    let road = |p: Place| cell_of(p).is_some_and(|c| roads.has(c));
    let fits = |cells: &[Cell]| {
        let own: BTreeSet<Place> = cells.iter().copied().map(place).collect();
        own.iter()
            .all(|&p| road(p) || !crowds(p, |q| own.contains(&q), road))
    };
    if fits(&cells) {
        return cells;
    }
    // How far aside each cell near the way lies.
    let mut off: BTreeMap<Place, u32> = BTreeMap::new();
    let reach = ASIDE as i32;
    for (x, z) in cells.iter().copied().map(place) {
        for a in -reach..=reach {
            for b in -reach..=reach {
                let far = a.unsigned_abs().max(b.unsigned_abs());
                let near = off.entry((x + a, z + b)).or_insert(far);
                *near = far.min(*near);
            }
        }
    }
    // Where it starts or ends on a road it may do so a little farther along.
    let ends = [cells[0], cells[cells.len() - 1]].map(place);
    let shift = |end: Place, p: Place| {
        let far = end.0.abs_diff(p.0).max(end.1.abs_diff(p.1));
        let along = road(end) && road(p) && far <= ASIDE;
        (p == end || along).then_some(far * 3)
    };
    // Cheapest first, by the place and the way that led there.
    let mut open = BinaryHeap::new();
    let mut best: BTreeMap<State, (u32, Option<State>)> = BTreeMap::new();
    for &p in off.keys() {
        if let Some(cost) = shift(ends[0], p) {
            best.insert((p, WAYS.len()), (cost, None));
            open.push(Reverse((cost, false, (p, WAYS.len()))));
        }
    }
    while let Some(Reverse((cost, done, at))) = open.pop() {
        let (p, came) = at;
        if done {
            let mut way = vec![p];
            let mut last = at;
            while let Some(before) = best[&last].1 {
                way.push(before.0);
                last = before;
            }
            way.reverse();
            let way: Vec<Cell> = way.into_iter().filter_map(cell_of).collect();
            return if fits(&way) { way } else { cells };
        }
        if best[&at].0 < cost {
            continue;
        }
        if let Some(rest) = shift(ends[1], p) {
            open.push(Reverse((cost + rest, true, at)));
        }
        for (way, (dx, dz)) in WAYS.into_iter().enumerate() {
            let next = (p.0 + dx, p.1 + dz);
            let Some(&aside) = off.get(&next) else {
                continue;
            };
            let both = [p, next].map(road);
            if !both[0] {
                // Along the road, or round a corner of it.
                let beside = |(a, b): Place| {
                    !both[1] && road((p.0 + a, p.1 + b)) && road((next.0 + a, next.1 + b))
                };
                let round = WAYS.get(came).is_some_and(|&(a, b)| {
                    let before = (p.0 - a, p.1 - b);
                    !road(before) && road((before.0 + dx, before.1 + dz))
                });
                if beside((dz, dx)) || beside((-dz, -dx)) || round {
                    continue;
                }
            }
            let along = if both == [true; 2] { 4 } else { 0 };
            let cost = cost + 4 + 2 * aside + along;
            let state = (next, way);
            if best.get(&state).is_none_or(|b| cost < b.0) {
                best.insert(state, (cost, Some(at)));
                open.push(Reverse((cost, false, state)));
            }
        }
    }
    cells
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::commands::Rejection;
    use simulation::Simulation;

    const STREET: Tool = Tool::Road(RoadKind::Street);

    fn point(x: f32, z: f32) -> Point {
        Point::new(&Roads::default(), [x, z]).unwrap()
    }

    fn drawn(draft: &Draft, pointer: Option<Point>) -> Option<RoadPath> {
        let nation = NationId::new(1).unwrap();
        let order = draft.order(STREET, nation, &Roads::default(), pointer);
        order.map(|o| o.path)
    }

    fn cells(path: &RoadPath) -> Vec<(u32, u32)> {
        path.cells().map(Cell::coordinates).collect()
    }

    /// No four cells of a path make a square, which would be a paved yard.
    fn assert_thin(path: &RoadPath) {
        let own: std::collections::BTreeSet<_> = path.cells().map(Cell::coordinates).collect();
        for &(x, z) in &own {
            let square = [(x + 1, z), (x, z + 1), (x + 1, z + 1)];
            assert!(!square.iter().all(|c| own.contains(c)), "({x}, {z})");
        }
    }

    #[test]
    fn a_drag_is_straight_at_any_angle() {
        let mut draft = Draft::default();
        assert_eq!(drawn(&draft, None), None);
        assert_eq!(draft.click(point(1000.0, 1000.0)), Click::Added);
        let path = drawn(&draft, Some(point(1300.0, 1130.0))).unwrap();
        assert_eq!(path.ends().map(Cell::coordinates), [(62, 62), (81, 70)]);
        assert_eq!(path.length(), 19 + 8 + 1);
        let order = draft
            .order(
                STREET,
                NationId::new(1).unwrap(),
                &Roads::default(),
                Some(point(1300.0, 1130.0)),
            )
            .unwrap();
        // 19 cells one way and 8 the other.
        assert!((325..345).contains(&order.metres()), "{}", order.metres());
        assert_thin(&path);
        // The pointer has not left the first cell.
        let dot = drawn(&draft, Some(point(1001.0, 1001.0))).unwrap();
        assert_eq!(dot.length(), 1);
    }

    #[test]
    fn a_curve_passes_every_point_and_stays_one_cell_wide() {
        let courses = [
            vec![[1000.0, 1000.0], [1200.0, 1010.0], [1320.0, 1200.0]],
            // It skims the edge between two rows of cells.
            vec![
                [1000.0, 1007.0],
                [1100.0, 1008.5],
                [1300.0, 1007.5],
                [1500.0, 1009.0],
            ],
            vec![
                [1000.0, 1000.0],
                [1090.0, 1090.0],
                [1000.0, 1180.0],
                [900.0, 1090.0],
            ],
        ];
        for course in courses {
            let mut draft = Draft::default();
            for &[x, z] in &course {
                assert_eq!(draft.click(point(x, z)), Click::Added);
            }
            let path = drawn(&draft, None).unwrap();
            let own = cells(&path);
            assert_eq!(own[0], point(course[0][0], course[0][1]).cell.coordinates());
            for &[x, z] in &course {
                let near = own.iter().any(|&(cx, cz)| {
                    let [mx, mz] = middle(Cell::new(cx, cz).unwrap());
                    (mx - x).hypot(mz - z) < CELL * 1.5
                });
                assert!(near, "misses ({x}, {z})");
            }
            assert_thin(&path);
        }
    }

    #[test]
    fn clicks_add_points_until_one_is_given_twice() {
        let mut draft = Draft::default();
        draft.click(point(1000.0, 1000.0));
        draft.click(point(1100.0, 1000.0));
        draft.click(point(1100.0, 1100.0));
        draft.undo();
        let path = drawn(&draft, None).unwrap();
        assert_eq!(cells(&path).last(), Some(&(68, 62)));
        assert_eq!(draft.click(point(1101.0, 1001.0)), Click::Done);
        draft.clear();
        assert!(draft.is_empty());
        // Longer than one order.
        draft.click(point(100.0, 100.0));
        assert_eq!(drawn(&draft, Some(point(9000.0, 100.0))), None);
    }

    /// A town with streets five cells apart: columns and rows 5n + 4.
    fn town() -> (Snapshot, Roads) {
        let sim = Simulation::from_toml(simulation::GRID_SCENARIO, None).unwrap();
        let mut roads = Roads::default();
        roads.refresh(&sim.snapshot());
        (sim.snapshot(), roads)
    }

    fn at(roads: &Roads, x: f32, z: f32) -> Point {
        Point::new(roads, [(x + 0.4) * CELL, (z + 0.4) * CELL]).unwrap()
    }

    #[test]
    fn a_road_ends_where_it_meets_another() {
        let (_, roads) = town();
        let start = at(&roads, 71.0, 119.0);
        assert!(start.on_road);
        assert_eq!(start.cell.coordinates(), (71, 119));
        let mut draft = Draft::default();
        assert_eq!(draft.click(start), Click::Added, "it may start on one");
        assert_eq!(draft.click(at(&roads, 75.0, 125.0)), Click::Added);
        assert_eq!(draft.click(at(&roads, 79.0, 119.0)), Click::Done);
    }

    #[test]
    fn a_road_may_leave_a_slanting_one_at_any_angle() {
        // One road of every slope, and roads from its middle all round.
        let c = |x: f32, z: f32| [(x + 0.5) * CELL, (z + 0.5) * CELL];
        let mut kept = 0;
        for slope in 0..8 {
            let turn = slope as f32 * std::f32::consts::PI / 8.0;
            let ends = [-1.0, 1.0].map(|s| {
                let [x, z] = c(100.0 + 20.0 * s * turn.cos(), 100.0 + 20.0 * s * turn.sin());
                cell_at(x, z).unwrap()
            });
            let old = RoadPath::straight(ends[0], ends[1]).unwrap();
            let roads: Vec<_> = old.cells().map(|c| (c, Class::STREET)).collect();
            let roads = {
                let mut sorted = roads.clone();
                sorted.sort_by_key(|c| (c.0.coordinates().1, c.0.coordinates().0));
                Roads::of(&sorted)
            };
            for way in 0..24 {
                let angle = way as f32 * std::f32::consts::TAU / 24.0;
                // Along the road itself there is no room.
                if (angle - turn).sin().abs() < 0.35 {
                    continue;
                }
                let far = c(100.0 + 14.0 * angle.cos(), 100.0 + 14.0 * angle.sin());
                let mut draft = Draft::default();
                draft.click(Point::new(&roads, c(100.0, 100.0)).unwrap());
                let nation = NationId::new(1).unwrap();
                let end = Point::new(&roads, far).unwrap();
                let order = draft.order(STREET, nation, &roads, Some(end)).unwrap();
                let own: BTreeSet<Place> = order.path.cells().map(place).collect();
                let has = |p: Place| cell_of(p).is_some_and(|c| roads.has(c));
                let crowded = own
                    .iter()
                    .any(|&p| !has(p) && crowds(p, |q| own.contains(&q), has));
                assert!(!crowded, "slope {slope}, way {way}");
                let [start, last] = order.path.ends();
                assert!(
                    roads.has(start) && last == end.cell,
                    "slope {slope}, way {way}"
                );
                kept += usize::from(start.coordinates() == (100, 100));
            }
        }
        assert!(kept > 40, "most start where the player clicked, {kept}");
    }

    #[test]
    fn widening_and_removing_follow_the_road_that_is_there() {
        let (snapshot, roads) = town();
        let nation = snapshot.nations()[0];
        let order = |tool, a, b| {
            let mut draft = Draft::default();
            draft.click(a);
            draft.order(tool, nation, &roads, Some(b)).unwrap()
        };
        let avenue = Tool::Road(RoadKind::Avenue);
        let straight = order(avenue, at(&roads, 71.0, 119.0), at(&roads, 82.0, 119.0));
        assert_eq!(straight.path.length(), 12);
        let marks = straight.marks(&snapshot, &straight.plan(&snapshot));
        assert!(!marks.is_empty());
        let wider = Class {
            kind: RoadKind::Avenue,
            setting: Setting::Plan(Look::Change),
            bridge: false,
        };
        assert!(marks.iter().all(|m| m.1 == wider), "{marks:?}");
        // Round the corner of a block, two streets away.
        let (a, b) = (at(&roads, 74.0, 111.0), at(&roads, 82.0, 119.0));
        let gone = order(Tool::RemoveRoad, a, b);
        assert!(gone.path.cells().all(|c| roads.has(c)));
        assert_eq!(gone.path.length(), 17);
    }

    #[test]
    fn a_bridge_is_drawn_over_and_taken_up_as_a_whole() {
        use game_core::commands::{ActorId, Request};
        let mut sim = Simulation::from_toml(simulation::TERM_SCENARIO, None).unwrap();
        let nation = NationId::new(1).unwrap();
        let free = |x: u32, z: u32| Point {
            at: middle(Cell::new(x, z).unwrap()),
            cell: Cell::new(x, z).unwrap(),
            on_road: false,
        };
        let mut roads = Roads::default();
        roads.refresh(&sim.snapshot());
        // From the last street of the town over the lake, in one drawing.
        let points = [free(81, 135), free(79, 141), free(73, 145), free(73, 157)];
        let mut draft = Draft::default();
        points.into_iter().for_each(|p| {
            draft.click(p);
        });
        let order = draft.order(STREET, nation, &roads, None).unwrap();
        let plan = order.plan(&sim.snapshot());
        assert_eq!(plan.outcome, Ok(()));
        assert!((120..150).contains(&plan.bridge_metres), "{plan:?}");
        let marks = order.marks(&sim.snapshot(), &plan);
        assert!(marks.iter().filter(|m| m.1.bridge).count() >= 8);
        let (_, spans, _) = roads.planned(&marks);
        assert!(spans.len() > 25);

        let actor = ActorId(101.try_into().unwrap());
        let request = Request {
            sequence: sim.next_sequence(actor).unwrap(),
            execute_at: sim.snapshot().tick().next().unwrap(),
            command: order.command(),
        };
        sim.submit(actor, request).unwrap();
        for _ in 0..plan.ticks + 1 {
            sim.step().unwrap();
        }
        let s = sim.snapshot();
        roads.refresh(&s);
        let on = order.path.cells().find(|&c| roads.is_bridge(c)).unwrap();
        let wet = order.path.cells().filter(|&c| roads.is_bridge(c)).count();
        // Two points on the bridge are enough to make all of it wider.
        let mut draft = Draft::default();
        let there = |cell: Cell| Point {
            at: middle(cell),
            cell,
            on_road: true,
        };
        draft.click(there(on));
        let mid = order.path.cells().filter(|&c| roads.is_bridge(c)).nth(4);
        draft.click(there(mid.unwrap()));
        let wider = draft.order(Tool::Road(RoadKind::Avenue), nation, &roads, None);
        let wider = wider.unwrap().plan(&s);
        assert_eq!((wider.outcome, wider.changed as usize), (Ok(()), wet + 2));
        // The far shore would be cut off, but the bridge goes as one.
        let gone = Draft::default();
        let gone = gone.order(Tool::RemoveRoad, nation, &roads, Some(there(on)));
        let gone = gone.unwrap();
        assert_eq!(gone.path.length() as usize, wet);
        assert_eq!(gone.plan(&s).outcome, Err(Rejection::CutsOff));
    }

    #[test]
    fn colours_say_what_is_wrong() {
        let (snapshot, roads) = town();
        let nation = snapshot.nations()[0];
        let looks = |draft: &Draft, to| {
            let order = draft.order(STREET, nation, &roads, Some(to)).unwrap();
            let plan = order.plan(&snapshot);
            let marks = order.marks(&snapshot, &plan);
            let look = |c: &(Cell, Class)| c.1.setting;
            (plan.outcome, marks.iter().map(look).collect::<Vec<_>>())
        };
        let (new, refused) = (Setting::Plan(Look::New), Setting::Plan(Look::Refused));
        // The pointer alone, on open land and on a street it takes hold of.
        let nothing = Draft::default();
        assert_eq!(looks(&nothing, at(&roads, 71.0, 125.0)).1, [new]);
        assert_eq!(looks(&nothing, at(&roads, 71.0, 119.0)).1, [new]);
        let mut draft = Draft::default();
        draft.click(at(&roads, 71.0, 119.0));
        assert_eq!(
            looks(&draft, at(&roads, 71.0, 122.0)),
            (Ok(()), vec![new; 3])
        );
        // Far from any road the whole of it is refused.
        let mut draft = Draft::default();
        draft.click(at(&roads, 71.0, 130.0));
        assert_eq!(
            looks(&draft, at(&roads, 73.0, 130.0)),
            (Err(Rejection::NotConnected), vec![refused; 3])
        );
    }
}
