//! Where the lots beside the roads lie. Every rule knows a lot by one cell, its
//! address. On the ground it takes some of the squares beside a road
//! ([`crate::squares`]), as many as what stands on it needs, and looks at that
//! road. Along a bend neighbours share the line between them.
use crate::{
    NationId,
    commands::Zone,
    curve::{Line, Point, Way, cross, dot, length},
    grid::{CHUNK_SIDE, CHUNKS_PER_SIDE, Cell, TILE_METRES, Tile},
    net::{REACH, RoadNet, cell_of, cells_near, middle, taken},
    squares::{Block, DEEP, Ground, OUT, SIDE, Squares},
    view::LotView,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

/// Centimetres along each side of a lot that another one may touch.
const SEAM: i64 = 30;
/// Half of a square that no tar may reach.
const WALLS: i64 = 370;
/// Centimetres that a bend may lie off the front of a lot that is wider than usual.
const BULGE: i64 = 200;
/// Centimetres from the end of a road for cars to the edge of the place where
/// they turn round. New lots keep off it.
pub const BULB: i64 = 600;
/// How far a building may move to a road that takes it in, the nearest first.
const MOVES: [i64; 4] = [300, 800, 1_200, MOVE];
const MOVE: i64 = 2_100;
/// How far one may move that never had a lot.
const FIND: i64 = 1_200;
/// A lot looks at a road that passes its front point this near.
const FRONT: i64 = 150;
/// Cells around the middle of a lot that may be its address.
const STRAY: u32 = 2;
/// Squares of a lot that no building asked for, along the road and away from
/// it. As large as a cell.
pub const USUAL: [u8; 2] = [2, 2];

/// How the ground of a lot along a bend differs from a rectangle, in centimetres.
/// Its sides stand square to the road, so inside a bend it is narrower behind than
/// at the road, and on the outside wider.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(from = "[i16; 3]", into = "[i16; 3]")]
pub struct Flare {
    /// How much wider its front is than its squares are.
    pub front: i16,
    /// How much farther out its back corners lie than those at the road, on the left
    /// and on the right of who looks at the road.
    pub back: [i16; 2],
}

impl From<[i16; 3]> for Flare {
    fn from([front, left, right]: [i16; 3]) -> Self {
        Self {
            front,
            back: [left, right],
        }
    }
}

impl From<Flare> for [i16; 3] {
    fn from(own: Flare) -> Self {
        [own.front, own.back[0], own.back[1]]
    }
}

impl Flare {
    fn is_none(&self) -> bool {
        *self == Self::default()
    }

    /// How much wider the ground is behind than at the road.
    pub(crate) fn turn(&self) -> i64 {
        self.back.into_iter().map(i64::from).sum()
    }
}

/// The ground of one lot.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plot {
    /// Half its depth behind the middle of its front.
    pub at: Point,
    /// The point in the middle of the road that its front looks at.
    pub front: Point,
    /// Squares along the road and away from it.
    pub size: [u8; 2],
    #[serde(default, skip_serializing_if = "Flare::is_none")]
    pub flare: Flare,
}

impl Plot {
    /// A rectangle, as beside a straight road.
    pub fn even(at: Point, front: Point, size: [u8; 2]) -> Self {
        Self {
            at,
            front,
            size,
            flare: Flare::default(),
        }
    }

    fn way(&self) -> Way {
        self.at.to(self.front)
    }

    /// Centimetres along its front and away from the road.
    pub fn sides(&self) -> [i64; 2] {
        let [wide, deep] = self.size.map(|n| i64::from(n) * SIDE);
        [wide + i64::from(self.flare.front), deep]
    }

    /// Centimetres between its sides, half way between its front and its back.
    pub fn across(&self) -> i64 {
        self.sides()[0] + self.flare.turn() / 2
    }

    /// Centimetres from its middle to its corners.
    fn reach(&self) -> i64 {
        let [wide, deep] = self.sides();
        let back = self.flare.back.into_iter().max().unwrap_or(0);
        length((wide + 2 * i64::from(back.max(0)), deep)) / 2
    }

    /// Centimetres from its middle line to its sides, on the left and on the right
    /// of who looks at the road, at some distance behind its front.
    fn halves(&self, behind: i64) -> [i64; 2] {
        let [wide, deep] = self.sides();
        let out = |back: i16| wide / 2 + i64::from(back) * behind / deep;
        self.flare.back.map(out)
    }

    /// Its corners, in order around it. The first two are at the road.
    pub fn corners(&self) -> [Point; 4] {
        let deep = self.sides()[1];
        let [front, back] = [0, deep].map(|behind| self.halves(behind));
        [
            self.place(-front[0], -deep / 2),
            self.place(front[1], -deep / 2),
            self.place(back[1], deep / 2),
            self.place(-back[0], deep / 2),
        ]
    }

    /// How far a bend lies from the straight line between two sides that are so far
    /// apart, in the middle between them.
    fn bow(&self, across: i64) -> i64 {
        across * self.flare.turn().abs() / (8 * self.sides()[1])
    }

    /// How much nearer to the road the squares of a column lie along a bend than
    /// they would behind a straight front.
    fn ahead(&self, column: i64, across: i64) -> i64 {
        let wide = i64::from(self.size[0]);
        let (all, off) = (wide * wide, (2 * column + 1 - wide).pow(2));
        let part = if self.flare.turn() > 0 {
            off + 1 - wide % 2
        } else {
            all - 1 - off
        };
        self.bow(across) * part / all
    }

    /// Centimetres from its front to the bend that the front is inside of, and
    /// nothing elsewhere.
    fn hollow(&self) -> i64 {
        let wide = i64::from(self.size[0]);
        if self.flare.turn() > 0 {
            return 0;
        }
        self.bow(self.sides()[0]) * (wide * wide - wide % 2) / (wide * wide)
    }

    /// The ground between the same two sides so many centimetres farther from the
    /// road.
    fn pushed(&self, by: i64) -> Self {
        let deep = self.sides()[1];
        let [left, right] = self.flare.back.map(|back| i64::from(back) * by / deep);
        let (x, z) = self.way();
        let front = self.front.along((-z, x), (right - left) / 2);
        let far = self.front.distance(self.at) + by;
        let wide = i64::from(self.flare.front) + left + right;
        Self {
            at: front.along((-x, -z), far),
            front,
            flare: Flare {
                front: wide.clamp(i16::MIN.into(), i16::MAX.into()) as i16,
                ..self.flare
            },
            ..*self
        }
    }

    /// A point some centimetres from the middle: along the road, and away from
    /// it.
    fn place(&self, along: i64, away: i64) -> Point {
        let (x, z) = self.way();
        self.at.along((-z, x), along).along((-x, -z), away)
    }

    /// The middles of its squares, the row at the road first.
    pub fn middles(&self) -> impl Iterator<Item = Point> + '_ {
        let [wide, deep] = self.size.map(i64::from);
        (0..deep).flat_map(move |row| {
            let behind = (2 * row + 1) * SIDE / 2;
            let [left, right] = self.halves(behind);
            (0..wide).map(move |column| {
                let along = (2 * column + 1) * (left + right) / (2 * wide) - left;
                let ahead = self.ahead(column, left + right);
                self.place(along, behind - ahead - deep * SIDE / 2)
            })
        })
    }

    /// The middle of the square at the road that its door is in. Its zone is the
    /// zone of the lot.
    pub fn door(&self) -> Point {
        let own = self.middles().nth(usize::from(self.size[0]) / 2);
        own.expect("a lot has squares")
    }

    /// Whether a point lies on it.
    pub fn covers(&self, p: Point) -> bool {
        let (gap, way) = (self.at.to(p), self.way());
        let long = length(way).max(1);
        let [wide, deep] = self.sides();
        let toward = dot(gap, way);
        if 2 * toward.abs() > deep * long {
            return false;
        }
        if self.flare.is_none() {
            return 2 * cross(gap, way).abs() <= wide * long;
        }
        let [left, right] = self.halves(deep / 2 - toward / long);
        (-left * long..=right * long).contains(&cross(way, gap))
    }

    /// The tiles to paint so that all its squares get a zone and no other does.
    pub fn tiles(&self) -> BTreeSet<Tile> {
        let far = self.reach() as i32 + TILE_METRES as i32 * 100;
        let steps = |v: i32| (v - far..=v + far).step_by(TILE_METRES as usize * 100);
        let near = steps(self.at.z).flat_map(|z| steps(self.at.x).map(move |x| Point::new(x, z)));
        let near = near.filter_map(Tile::of);
        let own = near.filter(|tile| self.covers(tile.middle()));
        own.chain(self.middles().filter_map(Tile::of)).collect()
    }

    /// Whether the ground of two lots runs into each other.
    pub fn overlaps(&self, other: &Self) -> bool {
        let gap = self.at.to(other.at);
        // Most are far apart, and turning costs more than this.
        let far = self.reach() + other.reach();
        if dot(gap, gap) >= far * far {
            return false;
        }
        if !self.flare.is_none() || !other.flare.is_none() {
            return meet(&self.corners(), &other.corners(), 2 * SEAM);
        }
        let half = |p: &Self| p.sides().map(|s| s / 2 - SEAM);
        let (a, b) = (self.way(), other.way());
        let long = [length(a).max(1), length(b).max(1)];
        // What a lot reaches along a way, as centimetres times its length.
        let along = |p: &Self, own: Way, l: i64, way: Way| {
            let [wide, deep] = half(p);
            (deep * dot(own, way).abs() + wide * cross(own, way).abs()) / l
        };
        let aside = |(x, z): Way| (-z, x);
        [a, aside(a), b, aside(b)].into_iter().all(|way| {
            dot(gap, way).abs() < along(self, a, long[0], way) + along(other, b, long[1], way)
        })
    }

    /// Whether no road takes the ground that its walls stand on. Each comes with
    /// the width of its tar to one side.
    pub fn is_clear(&self, near: &[(i64, &Line)]) -> bool {
        let (way, reach) = (self.way(), self.reach());
        near.iter().all(|(tar, line)| {
            if line.nearest(self.at).square >= (tar + reach) * (tar + reach) {
                return true;
            }
            let wide = i64::from(self.size[0]);
            self.middles().enumerate().all(|(i, at)| {
                let foot = line.nearest(at);
                let gap = foot.at.to(at);
                // Along a bend squares are wider or narrower than elsewhere.
                let behind = (2 * (i as i64 / wide) + 1) * SIDE / 2;
                let across: i64 = self.halves(behind).into_iter().sum();
                let walls = across / (2 * wide) - (SIDE / 2 - WALLS);
                // The corners of a square reach further than its sides, towards
                // a road that passes at a slant.
                let turned = WALLS * dot(gap, way).abs() + walls * cross(gap, way).abs();
                let long = (length(gap) * length(way)).max(1);
                let clear = tar + (turned / long).max(WALLS.min(walls));
                foot.square >= clear * clear
            })
        })
    }
}

/// Whether two pieces of ground with four straight sides lie more than so many
/// centimetres deep in each other.
pub(crate) fn meet(a: &[Point; 4], b: &[Point; 4], slack: i64) -> bool {
    let apart = |a: &[Point; 4], b: &[Point; 4]| {
        (0..4).any(|i| {
            let (from, side) = (a[i], a[i].to(a[(i + 1) % 4]));
            let inside = cross(side, from.to(a[(i + 2) % 4])).signum();
            let most = slack * length(side);
            // One that has no length keeps nothing apart.
            side != (0, 0) && b.iter().all(|&p| cross(side, from.to(p)) * inside <= most)
        })
    };
    !apart(a, b) && !apart(b, a)
}

type Local = BTreeMap<usize, Plot>;

/// What the layout has to know about the land, besides [`Ground`].
pub trait Rules: Ground {
    /// Something stands here already.
    fn keeps(&self, cell: Cell) -> bool;
    /// Whether a lot may have this cell as its address.
    fn is_open(&self, cell: Cell) -> bool;
    /// What the square with this middle is for.
    fn zone(&self, at: Point) -> Zone;
    /// Squares that buildings of a zone ask for, along the road and away from
    /// it. None where a zone holds no buildings.
    fn sizes(&self, zone: Zone) -> &[[u8; 2]];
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
    /// Whether another copy holds the very same lots, without a look at them.
    pub fn is_same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.chunks, &other.chunks)
    }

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

    /// Lots whose middle lies within `reach` centimetres of a box.
    pub fn near(
        &self,
        [low, high]: [Point; 2],
        reach: i64,
    ) -> impl Iterator<Item = (Cell, &Plot)> + '_ {
        const CHUNK: i64 = CHUNK_SIDE as i64 * 1_600;
        // An address may lie some way off its lot.
        let far = reach + MOVE + 1_600 * i64::from(STRAY);
        let last = i64::from(CHUNKS_PER_SIDE) - 1;
        let at = move |v: i32, by: i64| ((i64::from(v) + by).div_euclid(CHUNK)).clamp(0, last);
        let (x0, x1) = (at(low.x, -far), at(high.x, far));
        let chunks = (at(low.z, -far)..=at(high.z, far))
            .flat_map(move |z| (x0..=x1).map(move |x| (z * (last + 1) + x) as usize));
        let inside = move |p: Point| {
            let within = |v: i32, a: i32, b: i32| {
                (i64::from(a) - reach..=i64::from(b) + reach).contains(&i64::from(v))
            };
            within(p.x, low.x, high.x) && within(p.z, low.z, high.z)
        };
        let own = chunks.filter_map(|chunk| Some((chunk, self.chunks.get(&chunk)?)));
        own.flat_map(|(chunk, own)| {
            own.iter()
                .map(move |(&offset, plot)| (Cell::from_address(chunk, offset), plot))
        })
        .filter(move |(_, plot)| inside(plot.at))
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

    /// Lay out the squares and the lots again around roads that changed within
    /// these boxes. What stands on a lot stays where it is as long as its road
    /// and its ground are there, and turns to another road when only its own is
    /// gone.
    pub fn update(
        &mut self,
        net: &RoadNet,
        squares: &mut Squares,
        boxes: &[[Point; 2]],
        rules: &impl Rules,
    ) -> Changes {
        let before = self.clone();
        let mut roads = squares.update(net, boxes, rules);
        let mut lost = Vec::new();
        // What looks for a road: it had none, or lost it.
        let mut seeking: BTreeMap<(u32, u32), Option<Plot>> = BTreeMap::new();
        let mut moved = Vec::new();
        let mut standing: BTreeMap<(u32, u32), (Cell, Plot)> = BTreeMap::new();
        for &own in boxes {
            let near = self.near(own, OUT).filter(|(c, _)| rules.keeps(*c));
            standing.extend(near.map(|(c, p)| (key(&c), (c, *p))));
            for cell in cells_near(own, REACH) {
                if self.at(cell).is_none() && rules.keeps(cell) {
                    seeking.insert(key(&cell), None);
                }
            }
        }
        for (at, (cell, was)) in standing {
            match refit(net, was, rules) {
                Fit::Stays(plot) if plot == was => {}
                Fit::Stays(plot) => {
                    self.put(cell, None);
                    moved.push((cell, plot));
                }
                Fit::Blocked => {
                    self.put(cell, None);
                    lost.push((cell, Loss::InTheWay));
                }
                Fit::Roadless => {
                    self.put(cell, None);
                    seeking.insert(at, Some(was));
                }
            }
        }
        seeking.retain(|&(z, x), was| {
            let cell = Cell::new(x, z).expect("a cell of the map");
            let blocked = was.is_none() && is_paved(net, cell);
            if blocked {
                lost.push((cell, Loss::InTheWay));
            }
            !blocked
        });
        self.clear(net, &roads, boxes, rules);
        for (cell, plot) in moved {
            if self.make_room(&plot, rules) {
                self.put(cell, Some(plot));
            } else {
                lost.push((cell, Loss::InTheWay));
            }
        }
        for far in MOVES {
            seeking.retain(|&(z, x), was| {
                let cell = Cell::new(x, z).expect("a cell of the map");
                let far = if was.is_some() { far } else { far.min(FIND) };
                let found = self.taken_in(net, squares, (cell, *was), far, rules);
                if let Some((road, plot)) = found {
                    self.put(cell, Some(plot));
                    roads.insert(road);
                }
                found.is_none()
            });
        }
        let left = seeking.iter().filter(|(_, was)| was.is_some());
        lost.extend(left.map(|(&(z, x), _)| {
            let cell = Cell::new(x, z).expect("a cell of the map");
            (cell, Loss::NoRoad)
        }));
        self.cut(net, squares, &roads, rules);
        lost.sort_unstable_by_key(|(c, _)| key(c));
        Changes {
            lots: self.other_lots(&before),
            lost,
        }
    }

    /// Cut the free squares of some roads into lots again, after other zones
    /// were painted there. Returns the cells whose lots changed.
    pub fn recut(
        &mut self,
        net: &RoadNet,
        squares: &Squares,
        roads: &BTreeSet<u32>,
        rules: &impl Rules,
    ) -> Vec<Cell> {
        let before = self.clone();
        self.clear(net, roads, &[], rules);
        self.cut(net, squares, roads, rules);
        self.other_lots(&before)
    }

    fn other_lots(&self, before: &Self) -> Vec<Cell> {
        let mut cells: Vec<Cell> = self.changed_from(before).iter().map(|l| l.cell).collect();
        cells.sort_unstable_by_key(key);
        cells
    }

    /// Take away the empty lots of some roads, and those within some boxes whose
    /// road is gone.
    fn clear(
        &mut self,
        net: &RoadNet,
        roads: &BTreeSet<u32>,
        boxes: &[[Point; 2]],
        rules: &impl Rules,
    ) {
        let bounds = roads.iter().filter_map(|&id| net.get(id));
        let bounds = bounds
            .map(|r| r.curve.bounds())
            .chain(boxes.iter().copied());
        let mut gone = BTreeMap::new();
        for own in bounds {
            for (cell, plot) in self.near(own, OUT) {
                gone.entry(key(&cell)).or_insert((cell, plot.front));
            }
        }
        for (cell, front) in gone.into_values() {
            let road = net.nearest(front, FRONT);
            if road.is_none_or(|(id, _)| roads.contains(&id)) && !rules.keeps(cell) {
                self.put(cell, None);
            }
        }
    }

    /// Take away empty lots in the way of a building that moves. False where
    /// another building is.
    fn make_room(&mut self, plot: &Plot, rules: &impl Rules) -> bool {
        let others: Vec<Cell> = self.under(plot).collect();
        if others.iter().any(|&c| rules.keeps(c)) {
            return false;
        }
        others.into_iter().for_each(|c| self.put(c, None));
        true
    }

    /// The nearest place beside a road for something that has none.
    fn taken_in(
        &mut self,
        net: &RoadNet,
        squares: &Squares,
        (cell, was): (Cell, Option<Plot>),
        most: i64,
        rules: &impl Rules,
    ) -> Option<(u32, Plot)> {
        let (from, size) = was.map_or((middle(cell), USUAL), |p| (p.at, p.size));
        let mut offers = Offers::new((net, squares), rules.owner(cell)?, size, |_| true);
        let near = offers.near(from, most).into_iter();
        near.map(|(road, _, plot)| (road, plot))
            .find(|(_, plot)| self.make_room(plot, rules))
    }

    /// The lots that some ground takes something of.
    pub fn under(&self, plot: &Plot) -> impl Iterator<Item = Cell> + '_ {
        let plot = *plot;
        let near = self.near([plot.at, plot.at], 2 * OUT);
        near.filter(move |(_, o)| o.overlaps(&plot)).map(|(c, _)| c)
    }

    /// The place for a building of some size, on squares of one owner and of zones that
    /// `on` allows, where only empty lots are in the way, and its address. It is the
    /// nearest to the first of some points that has one, and its middle lies less than so
    /// many centimetres from that point.
    pub fn room(
        &self,
        land: (&RoadNet, &Squares),
        owner: NationId,
        (points, most): (&[Point], i64),
        size: [u8; 2],
        (on, rules): (impl Fn(Zone) -> bool, &impl Rules),
    ) -> Option<(Cell, Plot)> {
        let mut offers = Offers::new(land, owner, size, |at| on(rules.zone(at)));
        // Points lie close together, so many of them come upon the same lot.
        let mut known = BTreeMap::new();
        points.iter().find_map(|&from| {
            let mut near = offers.near(from, most).into_iter();
            near.find_map(|(road, k, plot)| {
                let cell = known.entry((road, k)).or_insert_with(|| {
                    let mut own = self.clone();
                    let free = own.make_room(&plot, rules);
                    free.then(|| own.address(&plot, owner, rules)).flatten()
                });
                Some(((*cell)?, plot))
            })
        })
    }

    /// Give a building the lot that [`Self::room`] found for it, and cut the free ground
    /// around it again. `rules` know already that something stands there. Returns the
    /// cells whose lots changed.
    pub fn take(
        &mut self,
        (net, squares): (&RoadNet, &Squares),
        (cell, plot): (Cell, Plot),
        rules: &impl Rules,
    ) -> Vec<Cell> {
        let before = self.clone();
        self.make_room(&plot, rules);
        self.put(cell, Some(plot));
        let ground = around(plot.corners()).expect("four corners");
        let roads: BTreeSet<u32> = net.near(ground, OUT).into_iter().collect();
        self.clear(net, &roads, &[], rules);
        self.cut(net, squares, &roads, rules);
        self.other_lots(&before)
    }

    /// Give some roads their empty lots, the oldest road first.
    fn cut(&mut self, net: &RoadNet, squares: &Squares, roads: &BTreeSet<u32>, rules: &impl Rules) {
        let mut order: Vec<(u32, u32)> = roads
            .iter()
            .filter_map(|&id| Some((net.get(id)?.laid, id)))
            .collect();
        order.sort_unstable();
        for (_, id) in order {
            let owner = net.get(id).expect("listed").owner;
            for block in squares.of(id) {
                self.cut_block(block, owner, rules);
            }
        }
    }

    fn cut_block(&mut self, block: &Block, owner: NationId, rules: &impl Rules) {
        let reach = i64::from(DEEP) * SIDE;
        let taken: Vec<Plot> = self.near(block.bounds(), reach).map(|(_, p)| *p).collect();
        // The zone of each column, and how deep it goes before another zone or a
        // building.
        let columns: Vec<(Zone, u8)> = (0..block.columns())
            .map(|column| {
                let zone = rules.zone(block.middle(column, 0));
                let free = |&row: &u8| {
                    let square = block.square(column, row);
                    rules.zone(square.at) == zone && !taken.iter().any(|t| t.overlaps(&square))
                };
                (zone, (0..block.deep(column)).take_while(free).count() as u8)
            })
            .collect();
        let mut at = 0;
        while at < columns.len() {
            let (zone, deep) = columns[at];
            let run = columns[at..].iter();
            let run = run.take_while(|&&(z, d)| z == zone && d > 0).count();
            if deep == 0 || rules.sizes(zone).is_empty() {
                at += run.max(1);
                continue;
            }
            let end = at + run;
            while at < end {
                let fits = |&[wide, deep]: &[u8; 2]| {
                    let own = columns[at..end].get(..usize::from(wide));
                    own.is_some_and(|own| own.iter().all(|&(_, d)| d >= deep))
                        && suits(block, at, wide)
                };
                let Some(size) = choose(rules.sizes(zone), end - at, block.middle(at, 0), fits)
                else {
                    at += 1;
                    continue;
                };
                let plot = block.lot(at, size);
                if let Some(cell) = self.address(&plot, owner, rules) {
                    self.put(cell, Some(plot));
                }
                at += usize::from(size[0]);
            }
        }
    }

    /// The nearest cell that no other lot goes by.
    fn address(&self, plot: &Plot, owner: NationId, rules: &impl Rules) -> Option<Cell> {
        let (x, z) = cell_of(plot.at)?.coordinates();
        let side = |v: u32| v.saturating_sub(STRAY)..=v + STRAY;
        let cells = side(z).flat_map(|z| side(x).filter_map(move |x| Cell::new(x, z)));
        let mut cells: Vec<Cell> = cells.collect();
        cells.sort_unstable_by_key(|c| (middle(*c).square(plot.at), key(c)));
        cells.into_iter().find(|&c| {
            self.at(c).is_none()
                && rules.owner(c) == Some(owner)
                && rules.is_open(c)
                && !rules.keeps(c)
        })
    }
}

/// Every lot of some size beside the roads of one owner. A road is worked out once, when
/// a search first comes near it.
struct Offers<'a, F> {
    net: &'a RoadNet,
    squares: &'a Squares,
    owner: NationId,
    size: [u8; 2],
    /// Which squares a lot may lie on.
    open: F,
    roads: BTreeMap<u32, Vec<Plot>>,
}

impl<'a, F: Fn(Point) -> bool> Offers<'a, F> {
    fn new(
        (net, squares): (&'a RoadNet, &'a Squares),
        owner: NationId,
        size: [u8; 2],
        open: F,
    ) -> Self {
        Self {
            net,
            squares,
            owner,
            size,
            open,
            roads: BTreeMap::new(),
        }
    }

    /// The lots whose middle lies less than so many centimetres from a point, the nearest
    /// first, each with its road and its number there.
    fn near(&mut self, from: Point, most: i64) -> Vec<(u32, usize, Plot)> {
        let mut near = Vec::new();
        for id in self.net.near([from, from], OUT.max(most)) {
            let Some(road) = self.net.get(id).filter(|r| r.owner == self.owner) else {
                continue;
            };
            let (squares, size, open) = (self.squares, self.size, &self.open);
            let lots = self.roads.entry(id);
            let lots = lots.or_insert_with(|| beside(squares.of(id), size, open));
            for (k, plot) in lots.iter().enumerate() {
                let far = plot.at.square(from);
                if far < most * most {
                    near.push((far, road.laid, id, k, *plot));
                }
            }
        }
        near.sort_unstable_by_key(|&(far, laid, id, k, _)| (far, laid, id, k));
        near.into_iter().map(|o| (o.2, o.3, o.4)).collect()
    }
}

/// Every lot of some size beside a road.
fn beside(blocks: &[Block], size: [u8; 2], open: impl Fn(Point) -> bool) -> Vec<Plot> {
    let mut lots = Vec::new();
    for block in blocks {
        for column in 0..(block.columns() + 1).saturating_sub(size[0].into()) {
            let mut own = column..column + usize::from(size[0]);
            let holds = own.all(|c| {
                block.deep(c) >= size[1] && (0..size[1]).all(|row| open(block.middle(c, row)))
            });
            if holds && suits(block, column, size[0]) {
                lots.push(block.lot(column, size));
            }
        }
    }
    lots
}

/// Whether a road runs straight enough before some columns for a building as wide
/// as they are.
fn suits(block: &Block, column: usize, wide: u8) -> bool {
    wide <= USUAL[0] || block.bulge(column, wide).abs() <= BULGE
}

/// One of the sizes that fit, mixed by the place so that neighbours differ. It
/// leaves no strip beside it that is too narrow for another.
fn choose(
    sizes: &[[u8; 2]],
    left: usize,
    at: Point,
    fits: impl Fn(&[u8; 2]) -> bool,
) -> Option<[u8; 2]> {
    let mix = (at.x as u32 / 400).wrapping_mul(0x9e37_79b1)
        ^ (at.z as u32 / 400).wrapping_mul(0x85eb_ca77);
    let mix = (mix ^ mix >> 15).wrapping_mul(0x2c1b_3c6d);
    let first = (mix ^ mix >> 13) as usize % sizes.len();
    let turned = || {
        sizes[first..]
            .iter()
            .chain(&sizes[..first])
            .filter(|s| fits(s))
    };
    let least = sizes.iter().map(|s| usize::from(s[0])).min()?;
    let whole = |s: &&[u8; 2]| {
        let rest = left - usize::from(s[0]);
        rest == 0 || rest >= least
    };
    let usual = Some(&USUAL).filter(|s| fits(s));
    let found = turned().find(whole).or_else(|| turned().next()).or(usual);
    found.copied()
}

fn key(cell: &Cell) -> (u32, u32) {
    let (x, z) = cell.coordinates();
    (z, x)
}

/// Whether a road takes ground that something without a lot stands on.
fn is_paved(net: &RoadNet, cell: Cell) -> bool {
    let at = middle(cell);
    let bare = Plot::even(at, Point::new(at.x, at.z + 1), USUAL);
    net.cover(cell).is_some() || !bare.is_clear(&tars(net, at))
}

/// The roads near a point, each with the width of its tar to one side.
fn tars(net: &RoadNet, at: Point) -> Vec<(i64, &Line)> {
    let near = net.near([at, at], OUT).into_iter();
    near.filter_map(|id| Some((net.get(id)?.kind.spec().tar, net.line(id)?)))
        .collect()
}

enum Fit {
    Stays(Plot),
    Blocked,
    Roadless,
}

/// What becomes of a lot that something stands on, now that roads have changed.
/// It steps back from a road that became wider.
fn refit(net: &RoadNet, plot: Plot, rules: &impl Rules) -> Fit {
    match stepped_back(net, plot, rules) {
        Some(moved) if moved.is_clear(&tars(net, plot.at)) => Fit::Stays(moved),
        Some(_) => Fit::Blocked,
        None => Fit::Roadless,
    }
}

/// The lot at its distance from the road that it looks at, if that serves it.
fn stepped_back(net: &RoadNet, plot: Plot, rules: &impl Rules) -> Option<Plot> {
    let near = net.near([plot.front; 2], FRONT).into_iter();
    // The road may have another number by now.
    let own = near.filter(|&id| {
        let road = net.get(id).expect("near");
        let line = net.line(id).expect("near");
        road.kind.spec().lots
            && !road.is_raised()
            && rules.serves(id)
            && line.nearest(plot.front).square < FRONT * FRONT
    });
    let kinds = own.map(|id| net.get(id).expect("near").kind);
    let edge = kinds.map(taken).min()?;
    let now = plot.front.distance(plot.at) - plot.sides()[1] / 2 - plot.hollow();
    // How far a bend lies off the front is only known within some centimetres.
    let least = if plot.flare.is_none() { 2 } else { SEAM };
    if (edge - least..=edge + 100).contains(&now) {
        Some(plot)
    } else {
        Some(plot.pushed(edge - now))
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
            assert!(one.is_clear(&tars(net, one.at)), "{cell:?} is on a road");
            assert!(one.at.distance(middle(*cell)) < 6_000, "{cell:?} strays");
        }
    }

    /// Everything belongs to one nation, but for the land north of `border`.
    struct Land {
        built: bool,
        border: i32,
        lost: Vec<u32>,
    }

    impl Ground for Land {
        fn owner(&self, cell: Cell) -> Option<NationId> {
            if middle(cell).z > self.border {
                Some(home())
            } else {
                NationId::new(2)
            }
        }
        fn serves(&self, road: u32) -> bool {
            !self.lost.contains(&road)
        }
    }

    impl Rules for Land {
        fn keeps(&self, _: Cell) -> bool {
            self.built
        }
        fn is_open(&self, _: Cell) -> bool {
            true
        }
        fn zone(&self, _: Point) -> Zone {
            Zone::Unzoned
        }
        fn sizes(&self, _: Zone) -> &[[u8; 2]] {
            &[USUAL]
        }
    }

    const OPEN: Land = Land {
        built: false,
        border: 0,
        lost: Vec::new(),
    };

    fn all(net: &RoadNet, own: [Point; 2]) -> Plots {
        let mut plots = Plots::default();
        plots.update(net, &mut Squares::default(), &[own], &OPEN);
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
        assert!((18..=36).contains(&count), "{count}");
        let other = straight(&mut net, p(20.0, 120.0), p(190.0, 20.0));
        let count = all(&net, around([own, other].concat()).unwrap())
            .iter()
            .count();
        assert!((30..=56).contains(&count), "{count}");
    }

    /// A road with one bend that turns by some degrees, and how many metres it is
    /// from either end to where its two ways cross.
    fn bend(degrees: i32, leg: f64) -> Course {
        let (s, c) = f64::from(degrees).to_radians().sin_cos();
        let corner = p(leg, 0.0);
        let legs = [[corner, p(leg + leg * c, leg * s)]];
        Course::new(p(0.0, 0.0), &legs, [0, 0]).unwrap()
    }

    #[test]
    fn lots_fill_both_sides_of_a_bend_without_a_gap_between_them() {
        // From a wide bend to one with a radius of 56 metres.
        for (degrees, leg) in [
            (30, 200.0),
            (60, 150.0),
            (90, 200.0),
            (90, 110.0),
            (90, 80.0),
        ] {
            let mut net = RoadNet::default();
            let own = lay(&mut net, bend(degrees, leg), RoadKind::Street);
            let mut squares = Squares::default();
            let mut plots = Plots::default();
            plots.update(&net, &mut squares, &[own], &OPEN);
            assert_apart(&plots, &net);
            for (side, block) in squares.of(0).iter().enumerate() {
                let first = |plot: &Plot| {
                    let mut columns = 0..block.columns();
                    columns.find(|&c| plot.covers(block.middle(c, 0)))
                };
                let row = plots.iter().map(|(_, plot)| (first(plot), plot));
                let mut row: Vec<_> = row.filter(|(at, _)| at.is_some()).collect();
                row.sort_unstable_by_key(|(at, _)| *at);
                // One column may be left over.
                assert_eq!(row.len(), block.columns() / 2, "{degrees} {leg} {side}");
                for pair in row.windows(2) {
                    let [one, two] = [pair[0].1.corners(), pair[1].1.corners()];
                    let sides = [(one[0], one[3]), (one[1], one[2])];
                    let next = [(two[1], two[2]), (two[0], two[3])];
                    let shared = sides.iter().zip(next).any(|(own, next)| {
                        // Fronts lie further out where a bend turns more.
                        own.1.distance(next.1) <= 60 && own.0.distance(next.0) <= 60
                    });
                    assert!(shared, "{degrees} {leg}: {pair:?}");
                }
            }
        }
    }

    /// Land where every tile has the zone that it was painted in.
    struct Painted(BTreeMap<(u32, u32), Zone>);

    impl Ground for Painted {
        fn owner(&self, _: Cell) -> Option<NationId> {
            Some(home())
        }
        fn serves(&self, _: u32) -> bool {
            true
        }
    }

    impl Rules for Painted {
        fn keeps(&self, _: Cell) -> bool {
            false
        }
        fn is_open(&self, _: Cell) -> bool {
            true
        }
        fn zone(&self, at: Point) -> Zone {
            let tile = Tile::of(at).unwrap().coordinates();
            self.0.get(&tile).copied().unwrap_or(Zone::Unzoned)
        }
        fn sizes(&self, zone: Zone) -> &[[u8; 2]] {
            match zone {
                Zone::Unzoned => &[],
                _ => &[[2, 2], [3, 3], [2, 4], [4, 3], [3, 4], [5, 4]],
            }
        }
    }

    #[test]
    fn a_lot_along_a_bend_has_the_zone_that_it_was_cut_for() {
        let zones = [Zone::Industrial, Zone::Offices, Zone::Mixed];
        let mut wide = 0;
        for (degrees, leg) in [
            (60, 150.0),
            (90, 150.0),
            (90, 60.0),
            (120, 110.0),
            (150, 200.0),
        ] {
            let mut net = RoadNet::default();
            let own = lay(&mut net, bend(degrees, leg), RoadKind::Street);
            let mut squares = Squares::default();
            squares.update(&net, &[own], &OPEN);
            // One zone after the other along the road, and no two as long.
            let mut land = Painted(BTreeMap::new());
            let zone = |column: usize| zones[(column * column / 40) % zones.len()];
            for block in squares.of(0) {
                for (column, row) in block.squares() {
                    let tiles = block.square(column, row).tiles();
                    let tiles = tiles.into_iter().map(|t| (t.coordinates(), zone(column)));
                    land.0.extend(tiles);
                }
            }
            let mut plots = Plots::default();
            plots.recut(&net, &squares, &BTreeSet::from([0]), &land);
            assert_apart(&plots, &net);
            assert!(plots.iter().count() >= 6, "{degrees} {leg}");
            for (_, plot) in plots.iter() {
                let own = land.zone(plot.door());
                wide += u32::from(plot.size[0] > 2);
                let mut columns = 0;
                for block in squares.of(0) {
                    let under = (0..block.columns()).filter(|&c| block.deep(c) > 0);
                    let under = under.filter(|&c| plot.covers(block.middle(c, 0)));
                    for column in under {
                        assert_eq!(zone(column), own, "{degrees} {leg}: {plot:?}");
                        columns += 1;
                    }
                }
                assert_eq!(columns, plot.size[0], "{degrees} {leg}: {plot:?}");
            }
        }
        assert!(wide > 10, "{wide}");
    }

    #[test]
    fn a_house_along_a_bend_steps_back_between_its_own_sides() {
        let mut net = RoadNet::default();
        let own = lay(&mut net, bend(90, 110.0), RoadKind::Street);
        let before = all(&net, own);
        // Nothing moves when a road is laid again as it was.
        let mut after = before.clone();
        let changes = after.update(&net, &mut Squares::default(), &[own], &Full(&before));
        assert_eq!(changes, Changes::default());
        for (id, _) in net.clone().iter() {
            net.change(id, RoadKind::Boulevard, false);
        }
        let changes = after.update(&net, &mut Squares::default(), &[own], &Full(&before));
        assert!(changes.lost.len() <= 2, "{changes:?}");
        assert_apart(&after, &net);
        let mut turned = [0, 0];
        for (cell, now) in after.iter() {
            let Some(was) = before.at(cell) else { continue };
            // Its back corners lie farther out on the same two lines.
            let moved = now.at.distance(was.at);
            assert!((445..=455).contains(&moved), "{cell:?}: {moved}");
            let ([a, b, c, d], [near, other, ..]) = (was.corners(), now.corners());
            for (from, to, p) in [(a, d, near), (b, c, other)] {
                let side = from.to(to);
                let off = cross(side, from.to(p)).abs() / length(side);
                assert!(off <= 3, "{cell:?}: {off}");
            }
            turned[usize::from(was.flare.turn() > 0)] += 1;
        }
        assert!(turned.iter().all(|&n| n > 5), "{turned:?}");
    }

    /// Something stands on every lot there is, and nowhere else.
    struct Full<'a>(&'a Plots);

    impl Ground for Full<'_> {
        fn owner(&self, _: Cell) -> Option<NationId> {
            Some(home())
        }
        fn serves(&self, _: u32) -> bool {
            true
        }
    }

    impl Rules for Full<'_> {
        fn keeps(&self, cell: Cell) -> bool {
            self.0.at(cell).is_some()
        }
        fn is_open(&self, _: Cell) -> bool {
            true
        }
        fn zone(&self, _: Point) -> Zone {
            Zone::Unzoned
        }
        fn sizes(&self, _: Zone) -> &[[u8; 2]] {
            &[USUAL]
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
        let changes = after.update(&net, &mut Squares::default(), &[new], &Full(&before));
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
        wide.update(&net, &mut Squares::default(), &[own, new], &Full(&full));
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
        let changes = wide.update(&net, &mut Squares::default(), &[own, new], &Full(&full));
        assert_eq!(wide.iter().count(), 0);
        assert_eq!(changes.lost.len(), full.iter().count());
        assert!(changes.lost.iter().all(|(_, why)| *why == Loss::NoRoad));
    }

    #[test]
    fn a_large_building_takes_the_nearest_ground_that_is_free() {
        // Along a straight road and along a bend.
        for course in [bend(0, 160.0), bend(60, 150.0)] {
            let mut net = RoadNet::default();
            let own = lay(&mut net, course, RoadKind::Street);
            let mut squares = Squares::default();
            let mut plots = Plots::default();
            plots.update(&net, &mut squares, &[own], &OPEN);
            let mut standing = Plots::default();
            let (from, far) = (p(100.0, 30.0), 6_000);
            let mut gaps = Vec::new();
            for size in [[5, 4], [2, 3], [6, 5], [4, 4]] {
                let rules = Full(&standing);
                let land = (&net, &squares);
                let any = |_: Zone| true;
                let site = plots.room(land, home(), (&[from], far), size, (any, &rules));
                let (cell, plot) = site.expect("free ground");
                assert_eq!(plot.size, size);
                assert!(standing.under(&plot).next().is_none(), "{size:?}");
                let before = plots.clone();
                standing.put(cell, Some(plot));
                let changed = plots.take(land, (cell, plot), &Full(&standing));
                assert_eq!(plots.at(cell), Some(&plot));
                assert_apart(&plots, &net);
                assert_eq!(changed, plots.other_lots(&before));
                for (cell, own) in standing.iter() {
                    assert_eq!(plots.at(cell), Some(own), "what stands stays");
                }
                gaps.push(plot.at.distance(from));
            }
            // The first is as near as it gets, and the others go beside it.
            assert!(
                gaps[0] < 1_600 && gaps[1..].iter().all(|&gap| gap > gaps[0]),
                "{gaps:?}"
            );
            let (rules, land) = (Full(&standing), (&net, &squares));
            let near = |at: &[Point], on: fn(Zone) -> bool| {
                plots.room(land, home(), (at, far), [3, 3], (on, &rules))
            };
            let first = near(&[from], |_| true);
            assert!(first.is_some());
            assert_eq!(near(&[from], |zone| zone == Zone::Park), None);
            // Of several points the first with room near it counts.
            let (away, along) = (p(100.0, 400.0), p(20.0, 30.0));
            assert_eq!(near(&[away], |_| true), None, "no road near it");
            assert_eq!(near(&[away, from, along], |_| true), first);
            assert_ne!(near(&[along, from], |_| true), first);
        }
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
        let changes = after.update(&net, &mut Squares::default(), &[one], &Full(&before));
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
        plots.update(&net, &mut Squares::default(), &[own], &half);
        assert!(plots.iter().all(|(c, _)| middle(c).z > 500_000));
        assert!(plots.iter().count() >= 12);
        let alone = Land {
            lost: vec![0],
            ..OPEN
        };
        plots.update(&net, &mut Squares::default(), &[own], &alone);
        assert_eq!(plots.iter().count(), 0);
        plots.update(&net, &mut Squares::default(), &[own], &OPEN);
        assert!(plots.iter().count() >= 24);
        net.change(0, RoadKind::Expressway, false);
        plots.update(&net, &mut Squares::default(), &[own], &OPEN);
        assert_eq!(plots.iter().count(), 0);
        // What stood on open land has to make way as well.
        let changes = plots.update(
            &net,
            &mut Squares::default(),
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
