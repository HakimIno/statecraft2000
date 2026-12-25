//! The squares beside the roads, on which zones are painted. They lie in columns
//! that stand square to a road on both sides, up to six deep, and a building takes
//! as many of them as it needs ([`crate::plot`]). Along a bend the columns share
//! the lines between them, so they are narrower behind on its inside and wider on
//! its outside.
//!
//! Where they lie follows from the roads and the land alone, so nobody has to
//! send or save them.
use crate::{
    NationId,
    curve::{Line, Point, Way, cross, dot, length, rounded},
    grid::Cell,
    net::{RoadNet, Segment, cell_of, taken},
    plot::{BULB, Flare, Plot},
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
/// that the squares of two roads may touch.
const HALF: i64 = 360;
/// Centimetres from the middle of a square to where the land must be free.
const GROUND: i64 = 350;
/// Inside a bend a column is wide enough for half of the least building, whose back
/// lies this far behind the front.
const BACK: [i64; 2] = [700, 1_400];
/// Centimetres across the middle of a square along a bend, at least: any less and
/// two of them could share a tile of paint. And at most, behind the first rows.
const ACROSS: [i64; 2] = [580, 1_200];
/// The most that a bend may turn along one column, as a part of [`UNIT`]: about 24
/// degrees. Inside a sharper corner a lot would be a triangle.
const TURN: i64 = UNIT * 2 / 5;
/// Where two roads want the same ground the older one takes this many rows
/// before the other one: no building stands on fewer.
const LEAST: u8 = 2;
/// How long the ways of a block are.
const UNIT: i64 = 1 << 20;
/// The farthest that the squares of a road reach from its middle.
pub const OUT: i64 = 6_800;
/// Blocks may begin this much later, in steps, if more of them fit then.
const STEP: i64 = 200;
/// Side of the boxes that squares are looked up by. Two that touch lie in boxes that
/// touch.
const BIN: i32 = 1_700;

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

/// A line between two columns along a bend.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Ray {
    /// Where it leaves the front.
    at: Point,
    /// Away from the road and square to it, [`UNIT`] long.
    out: Way,
}

/// The lines between the columns of a block.
#[derive(Clone, Debug, Eq, PartialEq)]
enum Lines {
    /// All of them parallel and one square apart, from the front corner of the
    /// first column.
    Even { corner: Point, along: Way, out: Way },
    /// One on each side of every column.
    Bent(Vec<Ray>),
}

/// The ground between two of those lines, measured from the middle of the straight
/// line between the points where they leave the front.
#[derive(Clone, Copy)]
struct Wedge {
    middle: Point,
    /// To the right hand of who looks at the road, and away from it.
    along: Way,
    out: Way,
    /// Where its left and its right side begin.
    start: [i64; 2],
    /// How far they lean to the right, as a part of [`UNIT`].
    lean: [i64; 2],
}

impl Wedge {
    fn new(a: Ray, b: Ray) -> Self {
        let (x, z) = unit(a.at.to(b.at));
        let ((x, z), sides) = if dot((-z, x), a.out) > 0 {
            ((x, z), [a, b])
        } else {
            ((-x, -z), [b, a])
        };
        let (along, out) = ((x, z), (-z, x));
        let middle = a.at.middle(b.at);
        // Round the inside of the sharpest corners a line may lead sideways, or even
        // back to the road. No squares are laid there, but others ask where they would
        // be.
        let away = |ray: Ray| dot(ray.out, out).max(UNIT * UNIT / 16);
        Self {
            middle,
            along,
            out,
            start: sides.map(|ray| dot(middle.to(ray.at), along) / UNIT),
            lean: sides.map(|ray| dot(ray.out, along) * UNIT / away(ray)),
        }
    }

    /// Where its sides are at some distance from the front.
    fn sides(&self, away: i64) -> [i64; 2] {
        [0, 1].map(|k| self.start[k] + self.lean[k] * away / UNIT)
    }

    fn at(&self, aside: i64, away: i64) -> Point {
        moved(self.middle, (self.along, aside), (self.out, away))
    }
}

/// A stretch of squares on one side of a road.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Block {
    lines: Lines,
    /// Centimetres from the front to the middle of the road.
    edge: i64,
    /// How many squares each column has, from the road outward.
    deep: Vec<u8>,
}

/// A point so many centimetres along two ways that are [`UNIT`] long.
fn moved(from: Point, along: (Way, i64), out: (Way, i64)) -> Point {
    let to = |a: i64, b: i64| rounded(a * along.1 + b * out.1, UNIT) as i32;
    Point::new(
        from.x + to(along.0.0, out.0.0),
        from.z + to(along.0.1, out.0.1),
    )
}

impl Block {
    pub fn columns(&self) -> usize {
        self.deep.len()
    }

    /// How many squares a column has.
    pub fn deep(&self, column: usize) -> u8 {
        self.deep[column]
    }

    /// Whether it lies along a bend. No two of its columns have the same shape then.
    pub fn is_bent(&self) -> bool {
        matches!(self.lines, Lines::Bent(_))
    }

    /// The ground of some columns from the road to a depth.
    pub fn lot(&self, column: usize, size: [u8; 2]) -> Plot {
        self.ground(column, size, 0)
    }

    /// How far the bend lies off the straight front of some columns. More than
    /// nothing where the front is on its outside.
    pub fn bulge(&self, column: usize, wide: u8) -> i64 {
        let Lines::Bent(rays) = &self.lines else {
            return 0;
        };
        let own = &rays[column..=column + usize::from(wide)];
        let [first, between @ .., last] = own else {
            return 0;
        };
        if between.is_empty() {
            return 0;
        }
        let wedge = Wedge::new(*first, *last);
        let off = |ray: &Ray| dot(first.at.to(ray.at), wedge.out) / UNIT;
        let off = between.iter().map(off).max_by_key(|off| off.abs());
        off.unwrap_or(0)
    }

    /// Some columns from a distance behind the front on.
    fn ground(&self, column: usize, size: [u8; 2], from: i64) -> Plot {
        let [wide, deep] = size.map(|n| i64::from(n) * SIDE);
        let rays = match &self.lines {
            Lines::Even { corner, along, out } => {
                let across = (*along, column as i64 * SIDE + wide / 2);
                return Plot::even(
                    moved(*corner, across, (*out, from + deep / 2)),
                    moved(*corner, across, (*out, -self.edge)),
                    size,
                );
            }
            Lines::Bent(rays) => rays,
        };
        let wedge = Wedge::new(rays[column], rays[column + usize::from(size[0])]);
        // The front is straight, and nowhere nearer to the road than the bend is.
        let bulge = self.bulge(column, size[0]);
        let near = from + bulge.max(0);
        let [front, back] = [near, near + deep].map(|away| wedge.sides(away));
        let aside = (front[0] + front[1]) / 2;
        let short = |v: i64| v.clamp(i16::MIN.into(), i16::MAX.into()) as i16;
        Plot {
            at: wedge.at(aside, near + deep / 2),
            front: wedge.at(aside, bulge - self.edge),
            size,
            flare: Flare {
                front: short(front[1] - front[0] - wide),
                back: [short(front[0] - back[0]), short(back[1] - front[1])],
            },
        }
    }

    pub fn middle(&self, column: usize, row: u8) -> Point {
        match &self.lines {
            Lines::Even { corner, along, out } => {
                let half = |v: i64| v * SIDE + SIDE / 2;
                let across = (*along, half(column as i64));
                moved(*corner, across, (*out, half(row.into())))
            }
            Lines::Bent(_) => self.square(column, row).at,
        }
    }

    /// One square, as ground that looks at the road.
    pub fn square(&self, column: usize, row: u8) -> Plot {
        self.group(column, row, [1, 1])
    }

    /// Squares that lie together, as ground that looks at the road, from the column and
    /// the row of the first of them on. `size` counts them along the road and away
    /// from it.
    pub fn group(&self, column: usize, row: u8, size: [u8; 2]) -> Plot {
        self.ground(column, size, i64::from(row) * SIDE)
    }

    /// Every square as its column and its row, column by column.
    pub fn squares(&self) -> impl Iterator<Item = (usize, u8)> + '_ {
        let columns = self.deep.iter().enumerate();
        columns.flat_map(|(column, &deep)| (0..deep).map(move |row| (column, row)))
    }

    /// The least box around it.
    pub fn bounds(&self) -> [Point; 2] {
        let deep = i64::from(DEEP) * SIDE;
        let corners: Vec<Point> = match &self.lines {
            Lines::Even { corner, along, out } => {
                let long = self.deep.len() as i64 * SIDE;
                let corners = [(0, 0), (long, 0), (0, deep), (long, deep)];
                let corner = |(a, b)| moved(*corner, (*along, a), (*out, b));
                corners.map(corner).to_vec()
            }
            Lines::Bent(rays) => {
                let ends = |ray: &Ray| [0, deep].map(|b| ray.at.along(ray.out, b));
                rays.iter().flat_map(ends).collect()
            }
        };
        crate::plot::around(corners).expect("corners")
    }

    /// The squares of a column that go so deep, from the road outward.
    fn patches(&self, column: usize, deep: u8) -> impl Iterator<Item = Patch> + '_ {
        let wedge = match &self.lines {
            Lines::Even { .. } => None,
            Lines::Bent(rays) => Some(Wedge::new(rays[column], rays[column + 1])),
        };
        (0..deep).map(move |row| match (&self.lines, wedge) {
            (Lines::Even { along, out, .. }, _) => {
                Patch::even(self.middle(column, row), *along, *out)
            }
            (_, wedge) => Patch::wedge(&wedge.expect("between two lines"), row),
        })
    }
}

/// The ground of one square, as the layout looks at it.
#[derive(Clone, Copy)]
struct Patch {
    at: Point,
    along: Way,
    out: Way,
    /// From its middle to its corners along a bend, in order around it. All others
    /// are square.
    corners: Option<[Way; 4]>,
    /// Centimetres from its middle to where nothing of it lies any more.
    far: i64,
}

impl Patch {
    fn even(at: Point, along: Way, out: Way) -> Self {
        Self {
            at,
            along,
            out,
            corners: None,
            far: 2 * HALF,
        }
    }

    fn wedge(own: &Wedge, row: u8) -> Self {
        let near = i64::from(row) * SIDE;
        let [front, back] = [near, near + SIDE].map(|away| own.sides(away));
        let aside = (front[0] + front[1]) / 2;
        let at = own.at(aside, near + SIDE / 2);
        let corners = [
            (front[0], near),
            (front[1], near),
            (back[1], near + SIDE),
            (back[0], near + SIDE),
        ];
        let corners = corners.map(|(aside, away)| at.to(own.at(aside, away)));
        let far = corners.map(|way| dot(way, way)).into_iter().max();
        Self {
            at,
            along: own.along,
            out: own.out,
            corners: Some(corners),
            far: far.expect("four corners").isqrt() + 1,
        }
    }

    /// Its corners, or those of a smaller one in its middle, whose sides are twice
    /// `half` where this one has eight metres.
    fn within(&self, half: i64) -> [Point; 4] {
        match self.corners {
            None => {
                let ways = [(-1, -1), (1, -1), (1, 1), (-1, 1)];
                ways.map(|(a, b)| moved(self.at, (self.along, a * half), (self.out, b * half)))
            }
            Some(corners) => corners.map(|(x, z)| {
                let to = |v: i64| rounded(v * half, SIDE / 2) as i32;
                Point::new(self.at.x + to(x), self.at.z + to(z))
            }),
        }
    }

    /// Centimetres that it takes from its middle back along a way.
    fn reach(&self, gap: Way) -> i64 {
        let long = length(gap).max(1);
        match self.corners {
            None => {
                // Its corners reach further than its sides, towards a road that
                // passes at a slant.
                let turned = (dot(gap, self.along).abs() + dot(gap, self.out).abs()) / UNIT;
                (HALF * turned / long).max(HALF)
            }
            Some(corners) => {
                let back = corners.map(|corner| -dot(corner, gap));
                let most = back.into_iter().max().expect("four corners");
                most / long * HALF / (SIDE / 2)
            }
        }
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
    let fits = |patch: &Patch| {
        let own_land = |p: Point| cell_of(p).and_then(|c| ground.owner(c)) == Some(own.owner);
        patch.within(GROUND).into_iter().all(own_land)
            && kerbs.iter().all(|kerb| kerb.spares(patch))
    };
    let mut out = Vec::new();
    for left in [true, false] {
        let front = Front { own, line, left };
        if line.points().len() > 2 {
            let Some(mut block) = front.bent() else {
                continue;
            };
            for column in 0..block.deep.len() {
                if block.turn(column) > TURN {
                    continue;
                }
                let there = |(row, patch): &(u8, Patch)| {
                    let across = block.across(column, *row);
                    let [least, most] = ACROSS;
                    let most = if *row < LEAST { i64::MAX } else { most };
                    (least..=most).contains(&across) && fits(patch)
                };
                let rows = (0..).zip(block.patches(column, DEEP));
                block.deep[column] = rows.take_while(there).count() as u8;
            }
            out.extend(block.useful());
            continue;
        }
        let lay = |begin: i64| {
            let mut block = front.even(begin)?;
            // Lots of the usual width that fit, and then single columns.
            let mut front = (0, 0);
            let mut run = 0;
            for column in 0..block.deep.len() {
                let there = block.patches(column, 1).all(|patch| fits(&patch));
                block.deep[column] = u8::from(there);
                run = if there { run + 1 } else { 0 };
                front.0 += usize::from(run > 0 && run % 2 == 0);
                front.1 += usize::from(there);
            }
            Some((front, block))
        };
        let mut best = lay(0);
        for begin in (1..SIDE / STEP).map(|k| k * STEP) {
            let other = lay(begin);
            let count = |own: &Option<((usize, usize), Block)>| own.as_ref().map(|o| o.0);
            if count(&other) > count(&best) {
                best = other;
            }
        }
        let Some((_, mut block)) = best else { continue };
        for column in 0..block.deep.len() {
            if block.deep[column] > 0 {
                let rows = block.patches(column, DEEP).skip(1);
                block.deep[column] += rows.take_while(&fits).count() as u8;
            }
        }
        out.extend(block.useful());
    }
    out
}

impl Kerb<'_> {
    /// Whether a square keeps off it.
    fn spares(&self, patch: &Patch) -> bool {
        let at = patch.at;
        let far = (self.clear + patch.far) as i32;
        let [low, high] = self.bounds;
        if at.x + far < low.x || at.x - far > high.x || at.z + far < low.z || at.z - far > high.z {
            return true;
        }
        let foot = self.line.nearest(at);
        foot.square >= (self.clear + patch.reach(foot.at.to(at))).pow(2)
    }
}

/// One side of a road, where its squares begin.
struct Front<'a> {
    own: &'a Segment,
    line: &'a Line,
    left: bool,
}

impl Front<'_> {
    /// Centimetres from one look at a bend to the next.
    const GAP: i64 = 200;

    fn aside(&self, (x, z): Way) -> Way {
        if self.left { (z, -x) } else { (-z, x) }
    }

    /// The columns along a straight road, from a place on.
    fn even(&self, begin: i64) -> Option<Block> {
        let edge = taken(self.own.kind);
        let [a, c] = [0, self.line.length()].map(|along| {
            let share = self.line.share(along);
            let out = self.aside(self.own.curve.way(share));
            self.own.curve.at(share).along(out, edge)
        });
        let long = self.line.length();
        let columns = (long - begin) / SIDE;
        let (x, z) = a.to(c);
        let part = |v: i64| rounded(v * begin, long.max(1)) as i32;
        let along = unit((x, z));
        (columns > 0).then(|| Block {
            lines: Lines::Even {
                corner: Point::new(a.x + part(x), a.z + part(z)),
                along,
                out: self.aside(along),
            },
            edge,
            deep: vec![0; columns as usize],
        })
    }

    fn ray(&self, along: i64) -> Ray {
        let share = self.line.share(along);
        let out = unit(self.aside(self.own.curve.way(share)));
        let at = self.own.curve.at(share).along(out, taken(self.own.kind));
        Ray { at, out }
    }

    /// The columns along a bend, from one end of it to the other. They are as wide
    /// as a square at the front. Inside a tight bend they are wider there, so that
    /// a building still finds room behind it.
    fn bent(&self) -> Option<Block> {
        // A column, in parts that both of its widths are whole numbers of.
        const WHOLE: i64 = 7 * SIDE;
        let long = self.line.length();
        let count = (long / Self::GAP).max(1);
        let looks: Vec<i64> = (0..=count).map(|k| long * k / count).collect();
        let mut marks = vec![0];
        let mut last: Option<[Point; 3]> = None;
        for &along in &looks {
            let ray = self.ray(along);
            let now = [-taken(self.own.kind), 0, BACK[1]].map(|far| ray.at.along(ray.out, far));
            if let Some(last) = last {
                let on = last[0].to(now[0]);
                // Less than nothing beyond the middle of a bend.
                let [front, back] = [1, 2].map(|k| dot(last[k].to(now[k]), on) / length(on).max(1));
                let part = (front * WHOLE / SIDE).min(back * WHOLE / BACK[0]);
                // No square is wider than two.
                let least = front.max(0) * WHOLE / (2 * SIDE);
                marks.push(marks[marks.len() - 1] + part.max(least));
            }
            last = Some(now);
        }
        let all = marks[marks.len() - 1];
        // One more if all of them are only a little narrower for it.
        let columns = all / (WHOLE * 15 / 16);
        if columns == 0 {
            return None;
        }
        // What is left over goes to all of them, unless that is much for a few.
        let each = (all / columns).min(WHOLE * 5 / 4);
        let begin = (all - columns * each) / 2;
        let place = |mark: i64| {
            let k = marks
                .partition_point(|&m| m <= mark)
                .clamp(1, marks.len() - 1);
            let (from, to) = (marks[k - 1], marks[k]);
            let step = looks[k] - looks[k - 1];
            looks[k - 1] + rounded((mark - from) * step, (to - from).max(1))
        };
        let rays = (0..=columns).map(|k| self.ray(place(begin + k * each)));
        Some(Block {
            lines: Lines::Bent(rays.collect()),
            edge: taken(self.own.kind),
            deep: vec![0; columns as usize],
        })
    }
}

impl Block {
    /// How much the road turns along a column: the sine of the angle between its
    /// sides, as a part of [`UNIT`].
    fn turn(&self, column: usize) -> i64 {
        let Lines::Bent(rays) = &self.lines else {
            return 0;
        };
        let (a, b) = (rays[column].out, rays[column + 1].out);
        if dot(a, b) > 0 {
            cross(a, b).abs() / UNIT
        } else {
            UNIT
        }
    }

    /// Centimetres across the middle of a square.
    fn across(&self, column: usize, row: u8) -> i64 {
        let Lines::Bent(rays) = &self.lines else {
            return SIDE;
        };
        let own = |far: i64| {
            let [a, b] = [column, column + 1].map(|i| rays[i].at.along(rays[i].out, far));
            a.to(b)
        };
        // Beyond the middle of a tight bend they cross, and it is less than nothing.
        let way = own(-self.edge);
        dot(own(i64::from(row) * SIDE + SIDE / 2), way) / length(way).max(1)
    }

    /// None if it has no squares. Along a bend a column that no building could
    /// stand on is left out.
    fn useful(mut self) -> Option<Self> {
        if self.is_bent() {
            let short = self.deep.iter_mut().filter(|deep| **deep < LEAST);
            short.for_each(|deep| *deep = 0);
        }
        self.deep.iter().any(|&deep| deep > 0).then_some(self)
    }
}

/// A square that wants its ground, and what decides whether it gets it.
#[derive(Clone, Copy)]
struct Claim {
    ground: Patch,
    row: u8,
    laid: u32,
    road: u32,
    block: u32,
    column: u32,
}

impl Patch {
    /// Whether two of them are near enough to touch at all.
    fn is_near(&self, other: &Self) -> bool {
        debug_assert!(2 * self.far * HALF / (SIDE / 2) <= BIN.into());
        self.at.square(other.at) < (self.far + other.far).pow(2)
    }

    fn overlaps(&self, other: &Self) -> bool {
        let gap = self.at.to(other.at);
        let far = dot(gap, gap);
        if self.corners.is_some() || other.corners.is_some() {
            return crate::plot::meet(&self.within(HALF), &other.within(HALF), 0);
        }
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
}

impl Claim {
    /// Squares of one road that cannot lie on each other: all of a straight one, and
    /// along a bend those of columns that share the line between them.
    fn is_beside(&self, other: &Self) -> bool {
        (self.road, self.block) == (other.road, other.block)
            && (self.ground.corners.is_none() || self.column.abs_diff(other.column) <= 1)
    }

    /// Whether it keeps the ground that both want. Between two roads each takes
    /// what is nearer to it. At a corner the older one takes all that is behind
    /// the first rows, so that lots there are not cut along a slant.
    fn beats(&self, other: &Self) -> bool {
        let facing = dot(self.ground.out, other.ground.out).abs() / UNIT;
        let corner = facing < UNIT / 2;
        let rank = |c: &Self| {
            let row = if corner {
                u8::from(c.row >= LEAST)
            } else {
                c.row.max(LEAST - 1)
            };
            (row, c.laid, c.road, c.block, c.column)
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
        (0..block.columns()).flat_map(move |column| {
            let rows = (0..).zip(block.patches(column, block.deep(column)));
            rows.map(move |(row, ground)| Claim {
                ground,
                row,
                laid,
                road,
                block: k as u32,
                column: column as u32,
            })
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
                out.entry(bin(claim.ground.at)).or_default().push(claim);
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
        out.into_iter().filter_map(Block::useful).collect()
    }

    fn is_lost(&self, own: &Claim) -> bool {
        let (x, z) = bin(own.ground.at);
        let mut near = (z - 1..=z + 1).flat_map(|z| (x - 1..=x + 1).map(move |x| (x, z)));
        near.any(|at| {
            let others = self.0.get(&at).into_iter().flatten();
            others
                .filter(|c| c.ground.is_near(&own.ground) && !c.is_beside(own))
                .any(|c| c.beats(own) && c.ground.overlaps(&own.ground))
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

    /// Single bends from a wide one to a street corner, each at some angle to the map.
    fn bends() -> Vec<Course> {
        let mut out = Vec::new();
        for (turn, legs) in [
            (30, [45, 150]),
            (60, [60, 200]),
            (90, [60, 110]),
            (90, [45, 220]),
            (120, [80, 300]),
            (150, [150, 300]),
        ] {
            for (k, leg) in legs.into_iter().enumerate() {
                let at = |from: Point, degrees: i32| {
                    let (s, c) = f64::from(degrees).to_radians().sin_cos();
                    let far = f64::from(leg) * 100.0;
                    Point::new(from.x + (far * c) as i32, from.z + (far * s) as i32)
                };
                let (from, first) = (p(0, 0), turn + 37 * k as i32);
                let corner = at(from, first);
                let course = Course::new(from, &[[corner, at(corner, first + turn)]], [0, 0]);
                out.push(course.unwrap());
            }
        }
        out
    }

    fn along(course: Course) -> (RoadNet, Squares) {
        let mut net = RoadNet::default();
        let boxes = lay(&mut net, course, RoadKind::Street);
        let mut squares = Squares::default();
        squares.update(&net, &boxes, &Open);
        (net, squares)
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

    /// The squares of a town with roads of all sorts, and those of single bends.
    fn towns() -> Vec<(RoadNet, Squares)> {
        let mut net = RoadNet::default();
        let boxes = (courses().into_iter()).flat_map(|(c, kind)| lay(&mut net, c, kind));
        let boxes: Vec<_> = boxes.collect();
        let mut squares = Squares::default();
        squares.update(&net, &boxes, &Open);
        assert!(all(&squares).len() > 1_500, "{}", all(&squares).len());
        let mut out = vec![(net, squares)];
        out.extend(bends().into_iter().map(along));
        out
    }

    #[test]
    fn squares_keep_off_each_other_and_off_the_roads() {
        for (net, squares) in towns() {
            let all = all(&squares);
            for (i, one) in all.iter().enumerate() {
                // No tile has the middles of two.
                let near = all[..i].iter().filter(|o| o.at.distance(one.at) < 566);
                assert_eq!(near.count(), 0, "{one:?}");
                let near = all[..i].iter().filter(|o| o.at.distance(one.at) < 2_400);
                let near = near.filter(|o| crate::plot::meet(&o.corners(), &one.corners(), 85));
                assert_eq!(near.count(), 0, "{one:?}");
                for id in net.near([one.at; 2], 2_000) {
                    let gap = net.line(id).unwrap().nearest(one.at).square.isqrt();
                    let tar = net.get(id).unwrap().kind.spec().tar;
                    assert!(gap >= tar + 360, "{one:?} is on road {id}");
                }
            }
        }
    }

    #[test]
    fn painting_one_square_paints_no_other() {
        for (_, squares) in towns() {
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
    }

    #[test]
    fn columns_along_a_bend_share_the_lines_between_them() {
        for course in bends() {
            let (net, squares) = along(course);
            let blocks = squares.of(0);
            assert_eq!(blocks.len(), 2, "one on each side");
            let mut wider = [0, 0];
            for (side, block) in blocks.iter().enumerate() {
                assert!(block.is_bent());
                let columns = (0..block.columns()).filter(|&c| block.deep(c) > 1);
                for column in columns {
                    let first = block.square(column, 0);
                    // It stands square to the road, right beside the verge.
                    let foot = net.line(0).unwrap().nearest(first.front);
                    assert!(foot.square <= 60 * 60, "{first:?}");
                    let front = first.at.distance(first.front) - SIDE / 2;
                    assert!((taken(RoadKind::Street) - 2..=802).contains(&front));
                    // The next row goes on between the same lines.
                    let [_, _, right, left] = first.corners();
                    let [a, b, ..] = block.square(column, 1).corners();
                    assert!(a.distance(left) <= 5 && b.distance(right) <= 5);
                    wider[side] += first.flare.turn();
                    if column + 1 < block.columns() && block.deep(column + 1) > 1 {
                        let next = block.square(column + 1, 0).corners();
                        let one = first.corners();
                        let shared = |a: usize, b: usize| one[a].distance(next[b]);
                        // Which of them is on the left depends on the side.
                        let near = shared(1, 0).min(shared(0, 1));
                        assert!(near <= 5, "{first:?}");
                    }
                }
            }
            wider.sort_unstable();
            assert!(wider[0] < 0 && wider[1] > 0, "narrow inside, wide outside");
        }
    }

    #[test]
    fn the_sharpest_corners_of_every_kind_of_road_leave_sound_lots() {
        let kinds = RoadKind::ALL.into_iter().filter(|kind| kind.spec().lots);
        let mut seen = 0;
        for (kind, turn) in kinds.flat_map(|kind| (30..=170).step_by(20).map(move |t| (kind, t))) {
            for legs in [[12, 12], [20, 20], [20, 45], [70, 25], [30, 160], [90, 90]] {
                let (s, c) = f64::from(turn + 11).to_radians().sin_cos();
                let (t, d) = 11_f64.to_radians().sin_cos();
                let far = legs.map(|leg| f64::from(leg) * 100.0);
                let by =
                    |from: Point, x: f64, z: f64| Point::new(from.x + x as i32, from.z + z as i32);
                let corner = by(p(0, 0), far[0] * d, far[0] * t);
                let end = by(corner, far[1] * c, far[1] * s);
                let mut net = RoadNet::default();
                let course = Course::new(p(0, 0), &[[corner, end]], [0, 0]).unwrap();
                if net.trace(&course, kind).refused.is_some() {
                    continue;
                }
                let boxes = lay(&mut net, course, kind);
                let mut squares = Squares::default();
                squares.update(&net, &boxes, &Open);
                for block in squares.of(0) {
                    seen += 1;
                    for column in 0..block.columns() {
                        // Rules ask for these before they know whether there is room.
                        for wide in 1..=(block.columns() - column).min(5) {
                            block.lot(column, [wide as u8, DEEP]);
                        }
                        for row in 0..DEEP {
                            block.middle(column, row);
                        }
                        for row in 0..block.deep(column) {
                            let own = block.square(column, row).corners();
                            let side = |i: usize| own[i].to(own[(i + 1) % 4]);
                            let turns = (0..4).map(|i| cross(side(i), side((i + 1) % 4)));
                            let turns: Vec<i64> = turns.collect();
                            assert!(
                                turns.iter().all(|&t| t > 0),
                                "{kind:?} {turn} {legs:?} {own:?}"
                            );
                        }
                    }
                }
            }
        }
        assert!(seen > 300, "{seen}");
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
