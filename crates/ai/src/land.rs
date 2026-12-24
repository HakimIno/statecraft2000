//! Land as a governor's view shows it, and where a town can grow this month:
//! open lots on its streets, and the next side street once those run out.
use crate::{NationStatic, Patch, Static};
use game_core::{
    curve::{Curve, Line, Point, Way},
    grid::{Cell, CellUse},
    lots::Lots,
    net::{REACH, Segment, cell_of, cells_near, middle},
    plot::{Plot, USUAL},
    road::{Course, RoadKind},
    squares::OUT,
    view::View,
};
use simulation::{Harbour, LandUse};
use std::collections::{BTreeMap, BTreeSet};

/// Side of the squares that open lots are zoned in, and the fewest open lots
/// that make a square or a street worth a command.
const SQUARE: u32 = 5;
const FEWEST_LOTS: usize = 4;
/// A cell, in centimetres.
const CELL: i64 = 1_600;
/// Along a road, from one lot kept open to the next, in centimetres.
const GAP: i64 = 9 * CELL;
/// Shortest side street, in cells. The longest is four cells longer.
const SHORTEST: i64 = 6;

/// Lots that make a street of this length worth laying.
fn fewest_lots(length: i64) -> usize {
    ((length / CELL) as usize).max(FEWEST_LOTS)
}

/// Coordinates as `(z, x)`, so that sets are row-major.
type At = (u32, u32);

fn key(cell: Cell) -> At {
    let (x, z) = cell.coordinates();
    (z, x)
}

/// Current land use and built cells of one nation.
pub(crate) struct Land<'a> {
    rules: &'a Static,
    home: &'a NationStatic,
    land: LandUse,
    built: BTreeSet<At>,
    cleared: BTreeSet<At>,
    /// Where the town begins.
    pub centre: (u64, u64),
    /// Its harbour, which no street may touch.
    harbour: Option<(Cell, Harbour)>,
}

impl<'a> Land<'a> {
    pub fn new(
        rules: &'a Static,
        view: &View,
        home: &'a NationStatic,
        laid: Option<&LandUse>,
    ) -> Self {
        let mut land = LandUse::from_view(&rules.opening, view);
        if let Some(laid) = laid {
            land.share_squares(laid);
        }
        let structures = view.structures.iter().filter(|s| s.owner == home.id);
        let founded = view.nations.iter().find(|n| n.id == home.id);
        let founded = founded.and_then(|n| n.town);
        let harbour = founded.and_then(|at| Some((at, rules.places.harbour(home.id, at)?)));
        let centre = founded.map(Cell::coordinates);
        Self {
            centre: centre.map_or(home.centre, |(x, z)| (x.into(), z.into())),
            harbour,
            rules,
            home,
            land,
            built: structures.map(|s| key(s.cell)).collect(),
            cleared: view.cleared.iter().map(|&c| key(c)).collect(),
        }
    }

    fn at(&self, cell: Cell) -> CellUse {
        self.land.at(cell)
    }

    pub fn reachable(&self, cell: Cell) -> bool {
        self.land.reachable(cell)
    }

    fn stands(&self, cell: Cell) -> bool {
        let town = self.rules.places.town(self.home.id);
        self.built.contains(&key(cell))
            || (town.is_some_and(|t| t.at(cell).is_some()) && !self.cleared.contains(&key(cell)))
    }

    /// The nation may build here and nothing stands or is laid out here yet.
    fn free(&self, cell: Cell) -> bool {
        let land = self.rules.places.map().land(cell);
        let own = land.owner == self.home.id && land.buildable;
        own && !self.at(cell).is_public() && !self.stands(cell)
    }

    /// The orders that paint a patch: the whole of an empty block, or else the
    /// ground beside a street as deep as it goes.
    pub fn ground(&self, patch: &Patch) -> Vec<Lots> {
        if !self.home.blocks.is_empty() {
            return Lots::of(patch.lots.iter().copied()).into_iter().collect();
        }
        let near = [patch.min, patch.max].map(middle);
        let mut land = self.land.clone();
        land.lay_squares(self.rules.places.map(), near);
        Lots::of_tiles(land.columns(&patch.lots))
    }

    /// Free lots that a road reaches.
    fn lots(&self) -> impl Iterator<Item = Cell> + '_ {
        let lots = self.land.plots().iter().map(|(c, _)| c);
        lots.filter(|&c| self.free(c))
    }

    /// Lots kept open every so often along a road, so that a side street can
    /// still leave once the others are built on.
    fn kept_open(&self) -> BTreeSet<At> {
        let net = self.land.net();
        let mut kept = BTreeSet::new();
        for (id, road) in net.iter().filter(|(_, r)| r.owner == self.home.id) {
            let line = net.line(id).expect("listed");
            let mut along = (GAP / 2).min(line.length() / 2);
            while along < line.length() {
                let share = line.share(along);
                let (p, (x, z)) = (road.curve.at(share), road.curve.way(share));
                for out in [(z, -x), (-z, x)] {
                    kept.extend(cell_of(p.along(out, road.kind.front())).map(key));
                }
                along += GAP;
            }
        }
        kept
    }

    /// Land to zone, nearest the centre first: a block grid's empty blocks, or
    /// squares with enough lots on a street that nobody has zoned yet.
    pub fn open(&self) -> Vec<Patch> {
        if !self.home.blocks.is_empty() {
            let blocks = self.home.blocks.iter();
            let unzoned = |c: Cell| self.at(c) == CellUse::Unzoned;
            let empty = blocks.filter(|b| b.lots.iter().all(|&c| self.free(c) && unzoned(c)));
            return empty.cloned().collect();
        }
        self.squares(&self.kept_open(), FEWEST_LOTS)
    }

    /// Every lot that is left, for a town with no room for another street. There
    /// is nothing to keep lots open for then.
    pub fn left_over(&self) -> Vec<Patch> {
        self.squares(&BTreeSet::new(), 1)
    }

    fn squares(&self, kept: &BTreeSet<At>, fewest: usize) -> Vec<Patch> {
        let unzoned = |c: Cell| self.at(c) == CellUse::Unzoned;
        let mut squares: BTreeMap<At, BTreeSet<At>> = BTreeMap::new();
        for c in self.lots() {
            if unzoned(c) && !kept.contains(&key(c)) {
                let (z, x) = key(c);
                let lots = squares.entry((z / SQUARE, x / SQUARE)).or_default();
                lots.insert((z, x));
            }
        }
        let mut out: Vec<Patch> = squares
            .into_iter()
            .filter(|(_, lots)| lots.len() >= fewest)
            .filter_map(|((z, x), lots)| {
                Some(Patch {
                    min: Cell::new(x * SQUARE, z * SQUARE)?,
                    max: Cell::new((x + 1) * SQUARE - 1, (z + 1) * SQUARE - 1)?,
                    lots: lots.iter().filter_map(|&(z, x)| Cell::new(x, z)).collect(),
                })
            })
            .collect();
        out.sort_by_key(|p| p.distance(self.centre));
        out
    }

    /// The street nearest the centre of a drawn town that opens enough free lots
    /// and pulls nothing down. Blocks have streets around them already. A town that
    /// is walled in by its own houses takes a dead end further.
    pub fn side_street(&self) -> Option<Course> {
        if !self.home.blocks.is_empty() {
            return None;
        }
        let net = self.land.net();
        let mut offers: Vec<_> = net
            .iter()
            .filter(|&(id, r)| self.leads(id, r))
            .flat_map(|(id, r)| {
                let line = net.line(id).expect("listed");
                let places = line.steps(CELL).map(|(_, along)| along);
                let ways = places.flat_map(|along| [false, true].map(|left| (along, left)));
                ways.filter_map(|(along, left)| self.offer(r, line.share(along), left))
                    .collect::<Vec<_>>()
            })
            .collect();
        // Streets that are tried one after the other lie by the same squares.
        let mut land = self.land.clone();
        let mut best = |offers: &mut Vec<(i64, Curve)>| {
            offers.sort_by_key(|&(d, c)| (d, c.a, c.c));
            let open = offers.iter().filter(|(_, c)| self.is_open(c));
            let mut courses = open.filter_map(|(_, c)| Course::of(&[*c], [0, 0]));
            courses.find(|c| self.fits(&mut land, c))
        };
        best(&mut offers).or_else(|| best(&mut self.dead_ends()))
    }

    /// Streets that go on from where one ends.
    fn dead_ends(&self) -> Vec<(i64, Curve)> {
        let net = self.land.net();
        let roads = net.iter().filter(|&(id, r)| self.leads(id, r));
        roads
            .flat_map(|(id, r)| {
                let line = net.line(id).expect("listed");
                [0, line.length()].map(|along| {
                    let share = line.share(along);
                    let (from, (x, z)) = (r.curve.at(share), r.curve.way(share));
                    let on = if along == 0 { (-x, -z) } else { (x, z) };
                    (net.at_node(from).len() == 1).then(|| self.street(from, on, (-z, x)))?
                })
            })
            .flatten()
            .collect()
    }

    /// Side streets may leave this road.
    fn leads(&self, id: u32, road: &Segment) -> bool {
        road.owner == self.home.id
            && road.kind.spec().lots
            && !road.is_raised()
            && !self.land.is_cut_off(id)
    }

    /// A street that leaves a place on a road to one side.
    fn offer(&self, road: &Segment, share: i64, left: bool) -> Option<(i64, Curve)> {
        let (x, z) = road.curve.way(share);
        let out = if left { (z, -x) } else { (-z, x) };
        self.street(road.curve.at(share), out, (x, z))
    }

    /// A street that leaves a place in some direction and bends a little across it,
    /// and its squared distance from the centre.
    fn street(&self, from: Point, out: Way, across: Way) -> Option<(i64, Curve)> {
        let cell = cell_of(from)?;
        // A fixed mix of lengths and bends, so that new quarters form no grid.
        let mix = key(cell).0.wrapping_mul(0x9e37_79b1) ^ key(cell).1.wrapping_mul(0x85eb_ca77);
        let long = (SHORTEST + i64::from((mix >> 13) % 5)) * CELL;
        let bend = i64::from((mix >> 17) % 5) - 2;
        let half = from.along(out, long / 2);
        let to = from.along(out, long).along(across, bend * 600);
        let (cx, cz) = self.centre;
        let centre = Point::new(cx as i32 * CELL as i32, cz as i32 * CELL as i32);
        let curve = Curve {
            a: from,
            b: half,
            c: to,
        };
        Some((half.square(centre), curve))
    }

    /// Nothing stands or runs where the street would, but for its start, and the
    /// harbour keeps its ground.
    fn is_open(&self, curve: &Curve) -> bool {
        let line = curve.line();
        let mut steps = line
            .steps(CELL / 2)
            .filter(|&(_, along)| along >= 5 * CELL / 4);
        steps.all(|(p, _)| cell_of(p).is_some_and(|c| self.free(c)))
            && self.harbour.is_none_or(|(at, harbour)| {
                let on = harbour.stops(at, RoadKind::Street, &line);
                on.is_none()
            })
            && self.brings_lots(curve)
            && self.spares_all(curve, &line)
    }

    /// No lot with something on it reaches into the bed.
    fn spares_all(&self, curve: &Curve, line: &Line) -> bool {
        let bed = [(RoadKind::Street.spec().tar, line)];
        cells_near(curve.bounds(), REACH).all(|c| {
            let plot = self.land.plots().at(c).filter(|_| self.stands(c));
            plot.is_none_or(|plot| plot.is_clear(&bed))
        })
    }

    /// Room beside it for enough lots between those that are there. A quick look,
    /// which spares most streets the exact answer of [`Self::fits`].
    fn brings_lots(&self, curve: &Curve) -> bool {
        /// From the middle of a street to the middle of the lots beside it.
        const BESIDE: i64 = 1_800;
        let line = curve.line();
        let places = line.steps(CELL).filter(|&(_, along)| along >= 2 * CELL);
        let lots = places.flat_map(|(front, along)| {
            let (x, z) = curve.way(line.share(along));
            [(z, -x), (-z, x)].map(|out| Plot {
                at: front.along(out, BESIDE),
                front,
                size: USUAL,
            })
        });
        let plots = self.land.plots();
        let open = lots.filter(|lot| {
            let mut ground = lot.middles().map(cell_of);
            ground.all(|c| c.is_some_and(|c| self.free(c)))
                && !plots.near([lot.at; 2], OUT).any(|(_, p)| p.overlaps(lot))
        });
        open.count() >= fewest_lots(line.length())
    }

    /// It can be laid, nothing has to go, and more lots come than it takes.
    /// `known` is the land with the squares that were looked at so far.
    fn fits(&self, known: &mut LandUse, course: &Course) -> bool {
        let map = self.rules.places.map();
        let trace = self.land.net().trace(course, RoadKind::Street);
        if trace.refused.is_some() || trace.pieces.len() != 1 {
            return false;
        }
        let line = trace.pieces[0].curve.line();
        if line.steps(CELL / 4).any(|(p, _)| {
            let land = cell_of(p).map(|c| map.land(c));
            land.is_none_or(|l| l.owner != self.home.id || !l.buildable)
        }) {
            return false;
        }
        let mut net = self.land.net().clone();
        net.lay(&trace, self.home.id, RoadKind::Street);
        let bounds = trace.pieces[0].curve.bounds();
        known.lay_squares(map, bounds);
        let mut land = known.clone();
        let changes = land.set_net(map, net, vec![bounds], |c| self.stands(c));
        let count = |l: &LandUse, c: Cell| usize::from(l.reachable(c) && self.free(c));
        let more: usize = changes.lots.iter().map(|&c| count(&land, c)).sum();
        let less: usize = changes.lots.iter().map(|&c| count(&self.land, c)).sum();
        changes.lost.is_empty() && more >= less + FEWEST_LOTS
    }
}
