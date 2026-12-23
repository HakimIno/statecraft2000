//! Where the lots beside the roads lie. A lot is one cell to every rule. On the
//! ground it moves up to a road, turns to face it and stands wall to wall with
//! the lots next to it, whatever way the road runs.
use crate::view::LotView;
use crate::{
    NationId,
    curve::{Curve, Line, ONE, Point, Way, cross, dot, length},
    grid::Cell,
    net::{REACH, RoadNet, cell_of, cells_near, middle},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

/// Half of the side that no other lot may take. A little less than half a cell,
/// so that lots fit on the inside of a bend.
const HALF: i64 = 770;
/// Centimetres from the middle of a lot to its walls, which no tar may reach.
const WALLS: i64 = 740;
/// Centimetres from the end of a road for cars to the edge of the place where
/// they turn round. New lots keep off it.
pub const BULB: i64 = 600;
/// How far along its road a lot may move from its cell, and in what steps.
const SLIDE: i64 = 1_100;
const STEP: i64 = 60;
/// How far behind the middle of the lots a cell may lie. Rows of cells do not
/// follow a road that slants, so some lots come from the second row.
const BEHIND: i64 = 1_100;
/// Cells between two lots that may still touch.
const TOUCHING: u32 = 4;

/// The ground of one lot.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plot {
    pub at: Point,
    /// The point on the middle of the road that its front looks at.
    pub front: Point,
}

impl Plot {
    fn way(&self) -> Way {
        self.at.to(self.front)
    }

    /// Whether the ground of two lots runs into each other.
    pub fn overlaps(&self, other: &Self) -> bool {
        let gap = self.at.to(other.at);
        // Most are far apart, and turning costs more than this.
        if dot(gap, gap) >= 8 * HALF * HALF {
            return false;
        }
        let (a, b) = (self.way(), other.way());
        let long = [length(a).max(1), length(b).max(1)];
        // Both are squares, so what one reaches along the sides of the other is
        // the same along all four of them.
        let turned = (dot(a, b).abs() + cross(a, b).abs()) / long[0].max(1);
        let reach = HALF + HALF * turned / long[1];
        [(a, long[0]), (b, long[1])]
            .iter()
            .all(|&(way, l)| dot(gap, way).abs() < reach * l && cross(gap, way).abs() < reach * l)
    }

    /// Whether no road takes the ground that its walls stand on. Each comes with
    /// the width of its tar to one side.
    pub fn is_clear(&self, near: &[(i64, &Line)]) -> bool {
        let way = self.way();
        near.iter().all(|(tar, line)| {
            let foot = line.nearest(self.at);
            let gap = foot.at.to(self.at);
            // The corners of a square reach further than its sides, towards a
            // road that passes at a slant.
            let turned = dot(gap, way).abs() + cross(gap, way).abs();
            let long = (length(gap) * length(way)).max(1);
            let clear = tar + (WALLS * turned / long).max(WALLS);
            foot.square >= clear * clear
        })
    }
}

type Local = BTreeMap<usize, Plot>;

/// What the layout has to know about the land.
pub trait Rules {
    /// Whose lot a cell may be. `None` where nobody can build.
    fn owner(&self, cell: Cell) -> Option<NationId>;
    /// Something stands here already.
    fn keeps(&self, cell: Cell) -> bool;
    /// Whether a road leads anywhere.
    fn serves(&self, road: u32) -> bool;
}

/// Why something cannot stay on its lot.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Loss {
    InTheWay,
    NoRoad,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Changes {
    /// Cells whose lots came, went or moved, by rows.
    pub lots: Vec<Cell>,
    /// Cells where something stands that cannot stay.
    pub lost: Vec<(Cell, Loss)>,
}

/// The lots that roads reach, by chunk and cell. Copies share the chunks that
/// neither has changed.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Plots {
    chunks: Arc<BTreeMap<usize, Arc<Local>>>,
}

impl Plots {
    pub fn at(&self, cell: Cell) -> Option<&Plot> {
        let (chunk, offset) = cell.chunk_address();
        self.chunks.get(&chunk)?.get(&offset)
    }

    /// The lots of a chunk, by their offset in it. Their identity changes when
    /// one of them does, so callers may cache by it.
    pub fn chunk(&self, chunk: usize) -> Option<&Arc<Local>> {
        self.chunks.get(&chunk)
    }

    pub fn iter(&self) -> impl Iterator<Item = (Cell, &Plot)> + '_ {
        let chunks = self.chunks.iter();
        chunks.flat_map(|(&chunk, own)| {
            let cell = move |offset| Cell::from_address(chunk, offset);
            own.iter().map(move |(&offset, plot)| (cell(offset), plot))
        })
    }

    /// Every lot that `old` does not have or has elsewhere, and every one of its
    /// lots that is gone.
    pub fn changed_from(&self, old: &Self) -> Vec<LotView> {
        let mut out = Vec::new();
        let chunks: BTreeSet<usize> = self
            .chunks
            .keys()
            .chain(old.chunks.keys())
            .copied()
            .collect();
        for chunk in chunks {
            let (now, was) = (self.chunk(chunk), old.chunk(chunk));
            if let (Some(a), Some(b)) = (now, was)
                && Arc::ptr_eq(a, b)
            {
                continue;
            }
            let at = |own: Option<&Arc<Local>>, k: usize| own.and_then(|o| o.get(&k).copied());
            let offsets = now.into_iter().chain(was).flat_map(|own| own.keys());
            let offsets: BTreeSet<usize> = offsets.copied().collect();
            for offset in offsets {
                let plot = at(now, offset);
                if plot != at(was, offset) {
                    let cell = Cell::from_address(chunk, offset);
                    out.push(LotView { cell, plot });
                }
            }
        }
        out
    }

    pub fn put(&mut self, cell: Cell, plot: Option<Plot>) {
        if self.at(cell) == plot.as_ref() {
            return;
        }
        let (chunk, offset) = cell.chunk_address();
        let chunks = Arc::make_mut(&mut self.chunks);
        let own = Arc::make_mut(chunks.entry(chunk).or_default());
        match plot {
            Some(plot) => own.insert(offset, plot),
            None => own.remove(&offset),
        };
        if own.is_empty() {
            chunks.remove(&chunk);
        }
    }

    fn around(&self, cell: Cell) -> Vec<Plot> {
        let (x, z) = cell.coordinates();
        let side = |v: u32| v.saturating_sub(TOUCHING)..=v + TOUCHING;
        let cells = side(z).flat_map(|z| side(x).filter_map(move |x| Cell::new(x, z)));
        cells.filter_map(|c| self.at(c).copied()).collect()
    }

    /// Lay out the lots again around roads that changed within these boxes. What
    /// stands on a lot stays where it is as long as its road and its ground are
    /// there, and turns to another road when only its own is gone.
    pub fn update(&mut self, net: &RoadNet, boxes: &[[Point; 2]], rules: &impl Rules) -> Changes {
        let mut cells: Vec<Cell> = Vec::new();
        for &own in boxes {
            cells.extend(cells_near(own, REACH));
        }
        cells.sort_unstable_by_key(key);
        cells.dedup();
        let before: Vec<Option<Plot>> = cells.iter().map(|&c| self.at(c).copied()).collect();
        for &cell in &cells {
            self.put(cell, None);
        }
        let mut lost = Vec::new();
        let mut moved = Vec::new();
        // What looks for a road: it had none, or lost it.
        let mut seeking = BTreeSet::new();
        for (&cell, &was) in cells.iter().zip(&before) {
            if !rules.keeps(cell) {
                continue;
            }
            match refit(net, cell, was, rules) {
                Fit::Stays(plot) if Some(plot) == was => self.put(cell, was),
                Fit::Stays(plot) => moved.push((cell, plot)),
                Fit::Blocked => lost.push((cell, Loss::InTheWay)),
                Fit::Roadless => {
                    seeking.insert(key(&cell));
                }
            }
        }
        for (cell, plot) in moved {
            if self.around(cell).iter().any(|o| o.overlaps(&plot)) {
                lost.push((cell, Loss::InTheWay));
            } else {
                self.put(cell, Some(plot));
            }
        }
        // Each road takes the cells beside it, the oldest road first.
        let mut roads: Vec<u32> = (boxes.iter())
            .flat_map(|&b| net.near(b, 2 * REACH))
            .collect();
        roads.sort_unstable();
        roads.dedup();
        roads.retain(|&id| serves(net, id, rules));
        roads.sort_by_key(|&id| (net.get(id).expect("found above").laid, id));
        let built = |c: &Cell| rules.keeps(*c) && !lost.iter().any(|(l, _)| l == c);
        for id in &roads {
            self.line_up(net, *id, &cells, rules, |c| seeking.contains(&key(c)));
        }
        for id in &roads {
            self.line_up(net, *id, &cells, rules, |c| !built(c));
        }
        for (&cell, was) in cells.iter().zip(&before) {
            if was.is_some() && seeking.contains(&key(&cell)) && self.at(cell).is_none() {
                lost.push((cell, Loss::NoRoad));
            }
        }
        lost.sort_unstable_by_key(|(c, _)| key(c));
        let changed = cells.iter().zip(before);
        let changed = changed.filter(|&(&c, was)| self.at(c).copied() != was);
        Changes {
            lots: changed.map(|(&c, _)| c).collect(),
            lost,
        }
    }

    /// Give one road its lots, side by side from its start.
    fn line_up(
        &mut self,
        net: &RoadNet,
        id: u32,
        within: &[Cell],
        rules: &impl Rules,
        wanted: impl Fn(&Cell) -> bool,
    ) {
        let (own, line) = (net.get(id).expect("known"), net.line(id).expect("known"));
        let front = own.kind.front();
        let far = front + BEHIND;
        let near: Vec<(i64, &Line)> = (net.near(own.curve.bounds(), 2 * REACH).into_iter())
            .map(|i| {
                (
                    net.get(i).expect("near").kind.spec().tar,
                    net.line(i).expect("near"),
                )
            })
            .collect();
        // Cars turn round where a road leads no further.
        let bulbs: Vec<Line> = (net.near(own.curve.bounds(), 2 * REACH).into_iter())
            .filter_map(|i| net.get(i))
            .filter(|r| r.kind.spec().lanes[1] > 0)
            .flat_map(|r| [r.curve.a, r.curve.c])
            .filter(|&end| net.at_node(end).len() == 1)
            .map(|end| Curve::straight(end, end).line())
            .collect();
        let near: Vec<_> = (near.into_iter())
            .chain(bulbs.iter().map(|end| (BULB, end)))
            .collect();
        let mut row: Vec<(bool, i64, Cell)> = Vec::new();
        for cell in cells_near(own.curve.bounds(), far) {
            let p = middle(cell);
            let foot = line.nearest(p);
            if foot.square >= far * far
                || self.at(cell).is_some()
                || within.binary_search_by_key(&key(&cell), key).is_err()
                || rules.owner(cell) != Some(own.owner)
                || !wanted(&cell)
            {
                continue;
            }
            let (out, way) = (foot.at.to(p), own.curve.way(foot.share));
            let inside = foot.share > 0 && foot.share < ONE;
            // To the side of the road, and not past its end.
            if !inside && 2 * dot(out, way).abs() > length(out) * length(way) {
                continue;
            }
            if net.cover(cell).is_none() {
                row.push((cross(way, out) > 0, foot.along, cell));
            }
        }
        row.sort_by_key(|&(side, along, cell)| (side, along, key(&cell)));
        for (side, along, cell) in row {
            let others = self.around(cell);
            let tries = (0..=2 * SLIDE / STEP).map(|k| along - SLIDE + k * STEP);
            let plot = tries
                .filter(|s| (0..=line.length()).contains(s))
                .map(|s| {
                    let share = line.share(s);
                    let (at, (x, z)) = (own.curve.at(share), own.curve.way(share));
                    let out = if side { (-z, x) } else { (z, -x) };
                    Plot {
                        at: at.along(out, front),
                        front: at,
                    }
                })
                .find(|p| {
                    !others.iter().any(|o| o.overlaps(p))
                        && p.is_clear(&near)
                        // Nobody lives off a bridge.
                        && cell_of(p.front).is_some_and(|c| rules.owner(c).is_some())
                });
            self.put(cell, plot);
        }
    }
}

fn key(cell: &Cell) -> (u32, u32) {
    let (x, z) = cell.coordinates();
    (z, x)
}

fn serves(net: &RoadNet, id: u32, rules: &impl Rules) -> bool {
    let own = net.get(id);
    own.is_some_and(|r| r.kind.spec().lots && !r.is_raised()) && rules.serves(id)
}

enum Fit {
    Stays(Plot),
    Blocked,
    Roadless,
}

/// What becomes of a lot that something stands on, now that roads have changed.
/// It steps back from a road that became wider.
fn refit(net: &RoadNet, cell: Cell, plot: Option<Plot>, rules: &impl Rules) -> Fit {
    let at = plot.map_or(middle(cell), |p| p.at);
    let near = net.near([at, at], REACH);
    let lines: Vec<(i64, &Line)> = (near.iter())
        .map(|&i| {
            (
                net.get(i).expect("near").kind.spec().tar,
                net.line(i).expect("near"),
            )
        })
        .collect();
    if net.cover(cell).is_some() {
        return Fit::Blocked;
    }
    let Some(plot) = plot else {
        let bare = Plot { at, front: at };
        return if bare.is_clear(&lines) {
            Fit::Roadless
        } else {
            Fit::Blocked
        };
    };
    // The road may have another number by now.
    let own = near.iter().find(|&&id| {
        let line = net.line(id).expect("near");
        serves(net, id, rules) && line.nearest(plot.front).square < 50 * 50
    });
    let Some(&own) = own else {
        return Fit::Roadless;
    };
    let front = net.get(own).expect("near").kind.front();
    // Whole centimetres: a lot at the right distance does not creep.
    let mut moved = plot;
    if plot.front.distance(plot.at).abs_diff(front) > 2 {
        moved.at = plot.front.along(plot.front.to(plot.at), front);
    }
    if moved.is_clear(&lines) {
        Fit::Stays(moved)
    } else {
        Fit::Blocked
    }
}

/// The least box around some points.
pub fn around(points: impl IntoIterator<Item = Point>) -> Option<[Point; 2]> {
    points.into_iter().map(|p| [p, p]).reduce(|[a, b], [p, _]| {
        [
            Point::new(a.x.min(p.x), a.z.min(p.z)),
            Point::new(b.x.max(p.x), b.z.max(p.z)),
        ]
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::road::{Course, RoadKind};

    fn home() -> NationId {
        NationId::new(1).unwrap()
    }

    /// Metres, from the middle of a cell in the middle of the map.
    fn p(x: f64, z: f64) -> Point {
        Point::new(500_000 + (x * 100.0) as i32, 500_000 + (z * 100.0) as i32)
    }

    fn lay(net: &mut RoadNet, course: Course, kind: RoadKind) -> [Point; 2] {
        let trace = net.trace(&course, kind);
        assert_eq!(trace.refused, None);
        net.lay(&trace, home(), kind);
        around(trace.pieces.iter().flat_map(|p| p.curve.bounds())).unwrap()
    }

    fn straight(net: &mut RoadNet, a: Point, b: Point) -> [Point; 2] {
        lay(net, Course::straight(a, b).unwrap(), RoadKind::Street)
    }

    fn assert_apart(plots: &Plots, net: &RoadNet) {
        let all: Vec<_> = plots.iter().collect();
        for (i, (cell, one)) in all.iter().enumerate() {
            assert!(
                all[..i].iter().all(|(_, two)| !one.overlaps(two)),
                "{cell:?}"
            );
            for id in net.near([one.at, one.at], 1_200) {
                let tar = net.get(id).unwrap().kind.spec().tar;
                let line = net.line(id).unwrap();
                let gap = line.nearest(one.at).square.isqrt();
                assert!(gap >= tar + WALLS - 2, "{cell:?} stands on road {id}");
                let ahead = one.at.along(one.way(), WALLS);
                let behind = one.at.along(one.way(), -WALLS);
                let (x, z) = one.way();
                for side in [(-z, x), (z, -x)] {
                    for corner in [ahead, behind].map(|p| p.along(side, WALLS)) {
                        let gap = line.nearest(corner).square.isqrt();
                        assert!(gap >= tar - 3, "{cell:?} has a corner on road {id}");
                    }
                }
            }
            assert!(one.at.distance(middle(*cell)) < 2_100, "{cell:?} strays");
        }
    }

    /// Everything belongs to one nation, but for the land north of `border`.
    struct Land {
        built: bool,
        border: i32,
        lost: Vec<u32>,
    }

    impl Rules for Land {
        fn owner(&self, cell: Cell) -> Option<NationId> {
            if middle(cell).z > self.border {
                Some(home())
            } else {
                NationId::new(2)
            }
        }
        fn keeps(&self, _: Cell) -> bool {
            self.built
        }
        fn serves(&self, road: u32) -> bool {
            !self.lost.contains(&road)
        }
    }

    const OPEN: Land = Land {
        built: false,
        border: 0,
        lost: Vec::new(),
    };

    fn all(net: &RoadNet, own: [Point; 2]) -> Plots {
        let mut plots = Plots::default();
        plots.update(net, &[own], &OPEN);
        assert_apart(&plots, net);
        plots
    }

    #[test]
    fn lots_stand_side_by_side_along_a_road_at_any_angle() {
        for degrees in (0..180).step_by(15) {
            let mut net = RoadNet::default();
            let (s, c) = f64::from(degrees).to_radians().sin_cos();
            let own = straight(&mut net, p(-160.0 * c, -160.0 * s), p(160.0 * c, 160.0 * s));
            let plots = all(&net, own);
            // 320 m: 20 lots a side, and a few less where the cells do not fit.
            let sides = plots.iter().filter(|(_, q)| {
                cross((c.mul_add(1e3, 0.0) as i64, (s * 1e3) as i64), q.way()) > 0
            });
            let one = sides.count();
            for n in [one, plots.iter().count() - one] {
                assert!((14..=21).contains(&n), "{degrees}: {n}");
            }
        }
    }

    #[test]
    fn lots_follow_a_bend_and_leave_a_crossing_free() {
        let mut net = RoadNet::default();
        let bend = [p(150.0, 0.0), p(150.0, 150.0)];
        let own = lay(
            &mut net,
            Course::new(p(0.0, 0.0), &[bend], [0, 0]).unwrap(),
            RoadKind::Street,
        );
        let count = all(&net, own).iter().count();
        assert!((22..=32).contains(&count), "{count}");
        let other = straight(&mut net, p(20.0, 120.0), p(190.0, 20.0));
        let count = all(&net, around([own, other].concat()).unwrap())
            .iter()
            .count();
        assert!((34..=52).contains(&count), "{count}");
    }

    /// Something stands on every lot there is, and nowhere else.
    struct Full<'a>(&'a Plots);

    impl Rules for Full<'_> {
        fn owner(&self, _: Cell) -> Option<NationId> {
            Some(home())
        }
        fn keeps(&self, cell: Cell) -> bool {
            self.0.at(cell).is_some()
        }
        fn serves(&self, _: u32) -> bool {
            true
        }
    }

    #[test]
    fn what_stands_on_a_lot_keeps_it_until_a_road_needs_the_ground() {
        let mut net = RoadNet::default();
        let own = straight(&mut net, p(-200.0, 3.0), p(200.0, 40.0));
        let before = all(&net, own);
        // A side street through the row to the south.
        let new = straight(&mut net, p(10.0, 23.0), p(0.0, 150.0));
        let mut after = before.clone();
        let changes = after.update(&net, &[new], &Full(&before));
        assert_apart(&after, &net);
        assert!((1..=2).contains(&changes.lost.len()), "{changes:?}");
        assert!(changes.lost.iter().all(|(_, why)| *why == Loss::InTheWay));
        for (cell, plot) in before.iter() {
            if !changes.lost.iter().any(|(c, _)| *c == cell) {
                assert_eq!(after.at(cell), Some(plot), "nobody moves house");
            }
        }
        assert!(changes.lots.len() > 8, "new lots along the side street");
        // Wider: the houses step back.
        for (id, _) in net.clone().iter() {
            net.change(id, RoadKind::Boulevard, false);
        }
        let full = after.clone();
        let mut wide = after.clone();
        wide.update(&net, &[own, new], &Full(&full));
        assert_apart(&wide, &net);
        let back = |plots: &Plots| {
            let far = |(_, q): (Cell, &Plot)| q.at.distance(q.front);
            plots.iter().map(far).max().unwrap()
        };
        assert!(back(&after) <= 1_601 && back(&wide) > 1_900);
        // Gone: none of them has a road.
        for (id, _) in net.clone().iter() {
            net.remove(id);
        }
        let full = wide.clone();
        let changes = wide.update(&net, &[own, new], &Full(&full));
        assert_eq!(wide.iter().count(), 0);
        assert_eq!(changes.lost.len(), full.iter().count());
        assert!(changes.lost.iter().all(|(_, why)| *why == Loss::NoRoad));
    }

    #[test]
    fn a_house_turns_to_another_road_when_its_own_is_gone() {
        let mut net = RoadNet::default();
        let one = straight(&mut net, p(0.0, 0.0), p(200.0, 0.0));
        let two = straight(&mut net, p(0.0, 34.0), p(200.0, 34.0));
        let own = around([one, two].concat()).unwrap();
        let before = all(&net, own);
        net.remove(0);
        let mut after = before.clone();
        let changes = after.update(&net, &[one], &Full(&before));
        assert_apart(&after, &net);
        // One row stood between the two roads.
        let between = |c: Cell| (500_000..503_400).contains(&middle(c).z);
        let turned = before.iter().filter(|(c, _)| between(*c));
        let turned = turned.filter(|(c, _)| after.at(*c).is_some_and(|q| q.front.z == 503_400));
        assert!(turned.count() >= 9);
        assert!(changes.lost.iter().filter(|(c, _)| between(*c)).count() <= 2);
    }

    #[test]
    fn only_roads_that_lead_somewhere_have_lots_on_land_of_their_owner() {
        let mut net = RoadNet::default();
        let own = straight(&mut net, p(0.0, 0.0), p(200.0, 0.0));
        let half = Land {
            border: 500_000,
            ..OPEN
        };
        let mut plots = Plots::default();
        plots.update(&net, &[own], &half);
        assert!(plots.iter().all(|(c, _)| middle(c).z > 500_000));
        assert!(plots.iter().count() >= 12);
        let alone = Land {
            lost: vec![0],
            ..OPEN
        };
        plots.update(&net, &[own], &alone);
        assert_eq!(plots.iter().count(), 0);
        plots.update(&net, &[own], &OPEN);
        assert!(plots.iter().count() >= 24);
        net.change(0, RoadKind::Expressway, false);
        plots.update(&net, &[own], &OPEN);
        assert_eq!(plots.iter().count(), 0);
        // What stood on open land has to make way as well.
        let changes = plots.update(
            &net,
            &[own],
            &Land {
                built: true,
                ..OPEN
            },
        );
        assert!(changes.lost.iter().all(|(_, why)| *why == Loss::InTheWay));
        assert!(changes.lost.len() >= 24);
    }
}
