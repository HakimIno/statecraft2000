//! The squares beside the roads, on which zones are painted. They lie in blocks
//! of straight columns that follow a road on both sides, up to six deep, and a
//! building takes as many of them as it needs ([`crate::plot`]).
//!
//! Where they lie follows from the roads and the land alone, so nobody has to
//! send or save them.
use crate::{
    NationId,
    curve::{Line, Point, Way, dot, length, rounded},
    grid::Cell,
    net::{RoadNet, Segment, cell_of, taken},
    plot::{BULB, Plot},
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::Arc,
};

/// Centimetres along a side of a square.
pub const SIDE: i64 = 800;
/// Rows of squares beside a road, at most.
pub const DEEP: u8 = 6;
/// Half of the side that no other square may take. A little less than half, so
/// that rows on the inside of a bend may touch.
const HALF: i64 = 360;
/// Centimetres from the middle of a square to where the land must be free.
const GROUND: i64 = 350;
/// Centimetres that a bend may lie off the straight front of a block.
const BULGE: i64 = 100;
/// Where two roads want the same ground the older one takes this many rows
/// before the other one: no building stands on fewer.
const LEAST: u8 = 2;
/// How long the ways of a block are.
const UNIT: i64 = 1 << 20;
/// The farthest that the squares of a road reach from its middle.
pub const OUT: i64 = 6_800;
/// Blocks may begin this much later, in steps, if more of them fit then.
const STEP: i64 = 200;
/// Side of the boxes that squares are looked up by.
const BIN: i32 = 1_600;

/// What the layout has to know about the land.
pub trait Ground {
    /// Whose square may lie here. `None` where nobody can build.
    fn owner(&self, cell: Cell) -> Option<NationId>;
    /// Whether a road leads anywhere.
    fn serves(&self, road: u32) -> bool;
}

/// The same way, [`UNIT`] long.
fn unit(way: Way) -> Way {
    let most = way.0.abs().max(way.1.abs());
    if most == 0 {
        return (UNIT, 0);
    }
    let up = most.leading_zeros().saturating_sub(34);
    let (x, z) = (way.0 << up, way.1 << up);
    let long = length((x, z));
    (rounded(x * UNIT, long), rounded(z * UNIT, long))
}

/// A straight stretch of squares beside a road.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Block {
    /// The front corner of the first column.
    corner: Point,
    along: Way,
    out: Way,
    /// Centimetres from the front to the middle of the road.
    edge: i64,
    /// How many squares each column has, from the road outward.
    deep: Vec<u8>,
}

impl Block {
    fn point(&self, along: i64, out: i64) -> Point {
        let to = |a: i64, b: i64| rounded(a * along + b * out, UNIT) as i32;
        Point::new(
            self.corner.x + to(self.along.0, self.out.0),
            self.corner.z + to(self.along.1, self.out.1),
        )
    }

    pub fn columns(&self) -> usize {
        self.deep.len()
    }

    /// How many squares a column has.
    pub fn deep(&self, column: usize) -> u8 {
        self.deep[column]
    }

    /// The ground of some columns from the road to a depth.
    pub fn lot(&self, column: usize, [wide, deep]: [u8; 2]) -> Plot {
        let across = column as i64 * SIDE + i64::from(wide) * SIDE / 2;
        Plot {
            at: self.point(across, i64::from(deep) * SIDE / 2),
            front: self.point(across, -self.edge),
            size: [wide, deep],
        }
    }

    pub fn middle(&self, column: usize, row: u8) -> Point {
        let half = |v: i64| v * SIDE + SIDE / 2;
        self.point(half(column as i64), half(row.into()))
    }

    /// One square, as ground that looks at the road.
    pub fn square(&self, column: usize, row: u8) -> Plot {
        let half = |v: i64| v * SIDE + SIDE / 2;
        let across = half(column as i64);
        Plot {
            at: self.middle(column, row),
            front: self.point(across, -self.edge),
            size: [1, 1],
        }
    }

    /// Every square as its column and its row, column by column.
    pub fn squares(&self) -> impl Iterator<Item = (usize, u8)> + '_ {
        let columns = self.deep.iter().enumerate();
        columns.flat_map(|(column, &deep)| (0..deep).map(move |row| (column, row)))
    }

    /// The least box around it.
    pub fn bounds(&self) -> [Point; 2] {
        let long = self.deep.len() as i64 * SIDE;
        let deep = i64::from(DEEP) * SIDE;
        let corners = [(0, 0), (long, 0), (0, deep), (long, deep)];
        let corners = corners.map(|(a, b)| self.point(a, b));
        crate::plot::around(corners).expect("four corners")
    }
}

type Strips = Arc<BTreeMap<u32, Arc<Vec<Block>>>>;

/// The squares of every road. Copies share those that neither has changed.
#[derive(Clone, Debug, Default)]
pub struct Squares {
    /// What each road would have if no other road had squares.
    alone: Strips,
    held: Strips,
}

/// They follow from the roads, so two that lie by the same ones are the same.
impl PartialEq for Squares {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Squares {}

impl Squares {
    /// The squares of a road, first those on its left side.
    pub fn of(&self, road: u32) -> &[Block] {
        self.held.get(&road).map_or(&[], |blocks| &blocks[..])
    }

    /// By the number of their road.
    pub fn iter(&self) -> impl Iterator<Item = (u32, &[Block])> + '_ {
        self.held.iter().map(|(&id, blocks)| (id, &blocks[..]))
    }

    /// Whether another copy holds the very same squares, without a look at them.
    pub fn is_same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.held, &other.held)
    }

    /// Lay the squares again around roads that changed within these boxes.
    /// Returns the roads whose squares are others now.
    pub fn update(
        &mut self,
        net: &RoadNet,
        boxes: &[[Point; 2]],
        ground: &impl Ground,
    ) -> BTreeSet<u32> {
        let near = |reach: i64| -> BTreeSet<u32> {
            boxes.iter().flat_map(|&b| net.near(b, reach)).collect()
        };
        let (alone, held) = (
            Arc::make_mut(&mut self.alone),
            Arc::make_mut(&mut self.held),
        );
        alone.retain(|&id, _| net.get(id).is_some());
        held.retain(|&id, _| net.get(id).is_some());
        for id in near(OUT + 1_600) {
            alone.remove(&id);
        }
        // A road matters to the squares of another as far as both reach.
        self.lay(net, near(2 * OUT), ground)
    }

    /// Lay the squares of roads near a box that have none yet.
    pub fn fill(&mut self, net: &RoadNet, own: [Point; 2], ground: &impl Ground) {
        let mut wanted: BTreeSet<u32> = net.near(own, 2 * OUT).into_iter().collect();
        wanted.retain(|id| !self.held.contains_key(id));
        self.lay(net, wanted, ground);
    }

    fn lay(&mut self, net: &RoadNet, wanted: BTreeSet<u32>, ground: &impl Ground) -> BTreeSet<u32> {
        let mut other = BTreeSet::new();
        if wanted.is_empty() {
            return other;
        }
        let alone = Arc::make_mut(&mut self.alone);
        for &id in &wanted {
            let bounds = net.get(id).expect("near").curve.bounds();
            for id in net.near(bounds, 2 * OUT) {
                alone
                    .entry(id)
                    .or_insert_with(|| Arc::new(strip(net, id, ground)));
            }
        }
        let bins = Bins::of(net, alone, &wanted);
        let held = Arc::make_mut(&mut self.held);
        for id in wanted {
            let blocks = bins.settle(net.get(id).expect("near"), id, &alone[&id]);
            if held.get(&id).is_none_or(|old| **old != blocks) {
                held.insert(id, Arc::new(blocks));
                other.insert(id);
            }
        }
        other
    }
}

/// A road that squares keep away from, as centimetres from its middle.
struct Kerb<'a> {
    line: std::borrow::Cow<'a, Line>,
    clear: i64,
    bounds: [Point; 2],
}

/// The squares that a road has room for between the other roads.
fn strip(net: &RoadNet, id: u32, ground: &impl Ground) -> Vec<Block> {
    let own = net.get(id).expect("known");
    if !own.kind.spec().lots || own.is_raised() || !ground.serves(id) {
        return Vec::new();
    }
    let line = net.line(id).expect("known");
    let near = net.near(own.curve.bounds(), OUT + 1_600);
    let mut kerbs: Vec<Kerb> = Vec::new();
    for other in near {
        let (road, line) = (
            net.get(other).expect("near"),
            net.line(other).expect("near"),
        );
        let lots = road.kind.spec().lots && !road.is_raised();
        kerbs.push(Kerb {
            clear: if lots {
                taken(road.kind) - 45
            } else {
                road.kind.half()
            },
            line: std::borrow::Cow::Borrowed(line),
            bounds: road.curve.bounds(),
        });
        // Cars turn round where a road leads no further.
        if road.kind.spec().lanes[1] > 0 {
            let ends = [road.curve.a, road.curve.c].into_iter();
            for end in ends.filter(|&end| net.at_node(end).len() == 1) {
                kerbs.push(Kerb {
                    clear: BULB,
                    line: std::borrow::Cow::Owned(crate::curve::Curve::straight(end, end).line()),
                    bounds: [end, end],
                });
            }
        }
    }
    let fits = |block: &Block, column: usize, row: u8| {
        let at = block.middle(column, row);
        let corner = |a: i64, b: i64| {
            let to = |p: i64, q: i64| rounded((p * a + q * b) * GROUND, UNIT) as i32;
            let (x, z) = (
                to(block.along.0, block.out.0),
                to(block.along.1, block.out.1),
            );
            Point::new(at.x + x, at.z + z)
        };
        let own_land = |p: Point| cell_of(p).and_then(|c| ground.owner(c)) == Some(own.owner);
        [(1, 1), (1, -1), (-1, 1), (-1, -1)]
            .into_iter()
            .all(|(a, b)| own_land(corner(a, b)))
            && kerbs.iter().all(|kerb| kerb.spares(at, block))
    };
    let mut out = Vec::new();
    for left in [true, false] {
        let front = Front::new(own, line, left);
        let lay = |begin: i64| {
            let mut blocks = front.blocks(begin);
            // Lots of the usual width that fit, and then single columns.
            let mut front = (0, 0);
            for block in &mut blocks {
                let mut run = 0;
                for column in 0..block.deep.len() {
                    let there = fits(block, column, 0);
                    block.deep[column] = u8::from(there);
                    run = if there { run + 1 } else { 0 };
                    front.0 += usize::from(run > 0 && run % 2 == 0);
                    front.1 += usize::from(there);
                }
            }
            (front, blocks)
        };
        let mut best = lay(0);
        for begin in (1..SIDE / STEP).map(|k| k * STEP) {
            let other = lay(begin);
            if other.0 > best.0 {
                best = other;
            }
        }
        for mut block in best.1 {
            for column in 0..block.deep.len() {
                while (1..DEEP).contains(&block.deep[column])
                    && fits(&block, column, block.deep[column])
                {
                    block.deep[column] += 1;
                }
            }
            if block.deep.iter().any(|&d| d > 0) {
                out.push(block);
            }
        }
    }
    out
}

impl Kerb<'_> {
    /// Whether a square keeps off it.
    fn spares(&self, at: Point, block: &Block) -> bool {
        let far = (self.clear + 2 * HALF) as i32;
        let [low, high] = self.bounds;
        if at.x + far < low.x || at.x - far > high.x || at.z + far < low.z || at.z - far > high.z {
            return true;
        }
        let foot = self.line.nearest(at);
        let gap = foot.at.to(at);
        // Its corners reach further than its sides, towards a road that passes
        // at a slant.
        let turned = (dot(gap, block.along).abs() + dot(gap, block.out).abs()) / UNIT;
        let reach = (HALF * turned / length(gap).max(1)).max(HALF);
        foot.square >= (self.clear + reach).pow(2)
    }
}

/// Where the squares on one side of a road begin.
struct Front {
    left: bool,
    /// Centimetres from the middle of the road.
    edge: i64,
    long: i64,
    /// A point at every [`Self::GAP`] along the road, and one at its end.
    points: Vec<Point>,
}

impl Front {
    const GAP: i64 = 200;

    fn new(own: &Segment, line: &Line, left: bool) -> Self {
        let (edge, long) = (taken(own.kind), line.length());
        let point = |along: i64| {
            let share = line.share(along);
            let (x, z) = own.curve.way(share);
            let out = if left { (z, -x) } else { (-z, x) };
            own.curve.at(share).along(out, edge)
        };
        // A straight one needs no points between its ends.
        let gap = if line.points().len() == 2 {
            long.max(1)
        } else {
            Self::GAP
        };
        let along = (0..(long + gap - 1) / gap).map(|k| k * gap).chain([long]);
        Self {
            left,
            edge,
            long,
            points: along.map(point).collect(),
        }
    }

    fn is_straight(&self) -> bool {
        self.points.len() == 2
    }

    fn at(&self, along: i64) -> Point {
        let gap = if self.is_straight() {
            self.long
        } else {
            Self::GAP
        };
        let k = (along / gap).min(self.points.len() as i64 - 2);
        let (a, b) = (self.points[k as usize], self.points[k as usize + 1]);
        let (from, whole) = (along - k * gap, gap.min(self.long - k * gap).max(1));
        let (x, z) = a.to(b);
        let part = |v: i64| rounded(v * from, whole) as i32;
        Point::new(a.x + part(x), a.z + part(z))
    }

    fn block(&self, corner: Point, way: Way, bulge: i64, columns: i64) -> Block {
        let along = unit(way);
        let mut block = Block {
            corner,
            along,
            out: self.aside(along),
            edge: self.edge + bulge,
            deep: vec![0; columns as usize],
        };
        block.corner = block.point(0, bulge);
        block
    }

    fn aside(&self, (x, z): Way) -> Way {
        if self.left { (z, -x) } else { (-z, x) }
    }

    /// Columns from a place on. A bend gets one block after the other, each as
    /// long as the bend stays close to it.
    fn blocks(&self, begin: i64) -> Vec<Block> {
        if self.is_straight() {
            let columns = (self.long - begin) / SIDE;
            let way = self.points[0].to(self.points[1]);
            let block = (columns > 0).then(|| self.block(self.at(begin), way, 0, columns));
            return block.into_iter().collect();
        }
        let mut out = Vec::new();
        let mut from = begin;
        while from < self.long {
            let corner = self.at(from);
            // The last end that fits: where it is, how many columns, the bulge.
            let mut held: Option<(i64, i64, i64)> = None;
            let mut to = from;
            for columns in 1.. {
                let Some(end) = self.reached(corner, columns * SIDE, to) else {
                    break;
                };
                to = end;
                let along = unit(corner.to(self.at(to)));
                let half = corner.to(self.at((from + to) / 2));
                let bulge = dot(half, self.aside(along)) / UNIT;
                if columns > 2 && bulge.abs() > BULGE {
                    break;
                }
                // An odd one is left over only at the end.
                if columns == 1 || columns % 2 == 0 || to + SIDE > self.long {
                    held = Some((to, columns, bulge.max(0)));
                }
            }
            let Some((to, columns, bulge)) = held else {
                break;
            };
            out.push(self.block(corner, corner.to(self.at(to)), bulge, columns));
            from = to;
        }
        out
    }

    /// Where it has gone so far from a point, looking from `after` on.
    fn reached(&self, from: Point, far: i64, after: i64) -> Option<i64> {
        let is_far = |along: i64| from.square(self.at(along)) >= far * far;
        let mut low = after;
        let mut high = (after + SIDE).min(self.long);
        while !is_far(high) {
            if high == self.long {
                return None;
            }
            low = high;
            high = (high + SIDE).min(self.long);
        }
        while high - low > 1 {
            let half = (low + high) / 2;
            if is_far(half) {
                high = half;
            } else {
                low = half;
            }
        }
        Some(high)
    }
}

/// A square that wants its ground, and what decides whether it gets it.
#[derive(Clone, Copy)]
struct Claim {
    at: Point,
    along: Way,
    out: Way,
    row: u8,
    laid: u32,
    road: u32,
    block: u32,
}

impl Claim {
    fn overlaps(&self, other: &Self) -> bool {
        let gap = self.at.to(other.at);
        let far = dot(gap, gap);
        if far >= 8 * HALF * HALF {
            return false;
        }
        if far < 4 * HALF * HALF {
            return true;
        }
        // Both are squares, so what one reaches along the sides of the other is
        // the same along all four of them.
        let turned = dot(self.along, other.along).abs() + dot(self.along, other.out).abs();
        let reach = (HALF + HALF * (turned / UNIT) / UNIT) * UNIT;
        [self.along, self.out, other.along, other.out]
            .into_iter()
            .all(|way| dot(gap, way).abs() < reach)
    }

    /// Whether it keeps the ground that both want. Between two roads each takes
    /// what is nearer to it. At a corner the older one takes all that is behind
    /// the first rows, so that lots there are not cut along a slant.
    fn beats(&self, other: &Self) -> bool {
        let facing = dot(self.out, other.out).abs() / UNIT;
        let corner = facing < UNIT / 2;
        let rank = |c: &Self| {
            let row = if corner {
                u8::from(c.row >= LEAST)
            } else {
                c.row.max(LEAST - 1)
            };
            (row, c.laid, c.road, c.block)
        };
        rank(self) < rank(other)
    }
}

/// Every square that is wanted, by where it lies.
struct Bins(HashMap<(i32, i32), Vec<Claim>>);

fn bin(p: Point) -> (i32, i32) {
    (p.x.div_euclid(BIN), p.z.div_euclid(BIN))
}

fn claims<'a>(own: &Segment, road: u32, blocks: &'a [Block]) -> impl Iterator<Item = Claim> + 'a {
    let laid = own.laid;
    blocks.iter().enumerate().flat_map(move |(k, block)| {
        block.squares().map(move |(column, row)| Claim {
            at: block.middle(column, row),
            along: block.along,
            out: block.out,
            row,
            laid,
            road,
            block: k as u32,
        })
    })
}

impl Bins {
    /// Those around some roads.
    fn of(net: &RoadNet, alone: &BTreeMap<u32, Arc<Vec<Block>>>, roads: &BTreeSet<u32>) -> Self {
        let around: BTreeSet<u32> = (roads.iter())
            .flat_map(|&id| net.near(net.get(id).expect("near").curve.bounds(), 2 * OUT))
            .collect();
        let mut out: HashMap<(i32, i32), Vec<Claim>> = HashMap::new();
        for id in around {
            for claim in claims(net.get(id).expect("near"), id, &alone[&id]) {
                out.entry(bin(claim.at)).or_default().push(claim);
            }
        }
        Self(out)
    }

    /// What a road keeps of the squares that it wants.
    fn settle(&self, own: &Segment, road: u32, wanted: &[Block]) -> Vec<Block> {
        let mut out = wanted.to_vec();
        out.iter_mut().for_each(|b| b.deep.fill(0));
        let mut claims = claims(own, road, wanted);
        for (k, block) in wanted.iter().enumerate() {
            for (column, row) in block.squares() {
                let claim = claims.next().expect("one for each square");
                // Behind one that is lost nothing is left.
                if out[k].deep[column] == row && !self.is_lost(&claim) {
                    out[k].deep[column] += 1;
                }
            }
        }
        out.retain(|b| b.deep.iter().any(|&d| d > 0));
        out
    }

    fn is_lost(&self, own: &Claim) -> bool {
        let (x, z) = bin(own.at);
        let mut near = (z - 1..=z + 1).flat_map(|z| (x - 1..=x + 1).map(move |x| (x, z)));
        near.any(|at| {
            let others = self.0.get(&at).into_iter().flatten();
            others
                .filter(|c| (c.road, c.block) != (own.road, own.block))
                .any(|c| c.beats(own) && c.overlaps(own))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        grid::Tile,
        road::{Course, RoadKind},
    };

    struct Open;

    impl Ground for Open {
        fn owner(&self, _: Cell) -> Option<NationId> {
            NationId::new(1)
        }
        fn serves(&self, _: u32) -> bool {
            true
        }
    }

    /// Metres, from the middle of the map.
    fn p(x: i32, z: i32) -> Point {
        Point::new(500_000 + x * 100, 500_000 + z * 100)
    }

    fn lay(net: &mut RoadNet, course: Course, kind: RoadKind) -> Vec<[Point; 2]> {
        let trace = net.trace(&course, kind);
        assert_eq!(trace.refused, None);
        net.lay(&trace, NationId::new(1).unwrap(), kind);
        trace.pieces.iter().map(|p| p.curve.bounds()).collect()
    }

    /// Roads that cross, bend and run side by side, one after the other.
    fn courses() -> Vec<(Course, RoadKind)> {
        let straight = |a, b| Course::straight(a, b).unwrap();
        let bend = |a, b, c| Course::new(a, &[[b, c]], [0, 0]).unwrap();
        vec![
            (straight(p(-300, 0), p(300, 0)), RoadKind::Avenue),
            (straight(p(0, -200), p(0, 250)), RoadKind::Street),
            (straight(p(110, 0), p(110, 200)), RoadKind::Lane),
            (straight(p(0, 90), p(200, 90)), RoadKind::Street),
            (bend(p(-150, 0), p(-150, 150), p(0, 150)), RoadKind::Street),
            (straight(p(0, -60), p(250, -220)), RoadKind::Boulevard),
        ]
    }

    fn all(squares: &Squares) -> Vec<Plot> {
        let blocks = squares.iter().flat_map(|(_, blocks)| blocks);
        blocks
            .flat_map(|b| b.squares().map(|(column, row)| b.square(column, row)))
            .collect()
    }

    #[test]
    fn a_straight_road_has_six_rows_of_squares_on_both_sides() {
        let mut net = RoadNet::default();
        let course = Course::straight(p(0, 0), p(160, 0)).unwrap();
        let boxes = lay(&mut net, course, RoadKind::Street);
        let mut squares = Squares::default();
        let other = squares.update(&net, &boxes, &Open);
        assert_eq!(other.into_iter().collect::<Vec<_>>(), [0]);
        // Cars turn round at both ends, but beside the lots.
        assert_eq!(all(&squares).len(), 2 * 20 * 6);
        let block = &squares.of(0)[0];
        let lot = block.lot(3, [2, 4]);
        assert_eq!(lot.squares(), 8);
        let own: Vec<Point> = lot.middles().collect();
        for at in [lot.door(), own[0], own[1]] {
            assert!([3, 4].map(|c| block.middle(c, 0)).contains(&at));
        }
        for at in [own[6], own[7]] {
            assert!([3, 4].map(|c| block.middle(c, 3)).contains(&at));
        }
        assert!(own.iter().all(|&at| lot.covers(at)));
        assert!(!lot.covers(block.middle(5, 0)) && !lot.covers(block.middle(3, 4)));
    }

    #[test]
    fn squares_keep_off_each_other_and_off_the_roads() {
        let mut net = RoadNet::default();
        let boxes = (courses().into_iter()).flat_map(|(c, kind)| lay(&mut net, c, kind));
        let boxes: Vec<_> = boxes.collect();
        let mut squares = Squares::default();
        squares.update(&net, &boxes, &Open);
        let all = all(&squares);
        assert!(all.len() > 1_500, "{}", all.len());
        for (i, one) in all.iter().enumerate() {
            let near = all[..i].iter().filter(|o| o.at.distance(one.at) < 700);
            assert_eq!(near.count(), 0, "{one:?}");
            for id in net.near([one.at; 2], 2_000) {
                let gap = net.line(id).unwrap().nearest(one.at).square.isqrt();
                let tar = net.get(id).unwrap().kind.spec().tar;
                assert!(gap >= tar + 360, "{one:?} is on road {id}");
            }
        }
    }

    #[test]
    fn painting_one_square_paints_no_other() {
        let mut net = RoadNet::default();
        let boxes = (courses().into_iter()).flat_map(|(c, kind)| lay(&mut net, c, kind));
        let boxes: Vec<_> = boxes.collect();
        let mut squares = Squares::default();
        squares.update(&net, &boxes, &Open);
        let all = all(&squares);
        let door = |one: &Plot| Tile::of(one.at).unwrap();
        let doors: BTreeSet<Tile> = all.iter().map(door).collect();
        assert_eq!(doors.len(), all.len());
        for one in &all {
            let own: BTreeSet<Tile> = one.tiles().intersection(&doors).copied().collect();
            assert_eq!(own, BTreeSet::from([door(one)]));
            assert!(one.tiles().len() >= 2);
        }
    }

    #[test]
    fn a_new_road_changes_only_the_squares_that_it_would_change_on_a_new_map() {
        let mut net = RoadNet::default();
        let mut squares = Squares::default();
        let mut before = Vec::new();
        for (course, kind) in courses() {
            before.extend(lay(&mut net, course, kind));
            squares.update(&net, &before[before.len() - 1..], &Open);
        }
        for id in [2, 5] {
            let Some(gone) = net.remove(id) else { continue };
            squares.update(&net, &[gone.curve.bounds()], &Open);
        }
        let mut anew = Squares::default();
        anew.update(&net, &before, &Open);
        assert!(squares.iter().eq(anew.iter()));
    }
}
