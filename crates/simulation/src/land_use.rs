//! Roads, the lots beside them and zones: the only part of the map a command
//! can change. Chunks are shared between snapshots and copied only when a
//! command writes.
//!
//! Zones are painted on the ground, on tiles of four metres. Squares and lots
//! beside the roads read theirs from there, so paint outlasts any change of the
//! roads. See [ADR 0052](../../../docs/adr/0052-fine-zoning-squares.md).
use crate::{
    Land, Nation, Simulation, Unlock, WorldMap, economy::AdministrationPayment, town::Town,
};
use game_core::{
    NationId, Tick,
    commands::{Fact, Rejection, RequestId, Zone},
    curve::Point,
    grid::{
        CELLS_PER_CHUNK, CELLS_PER_SIDE, CHUNK_TILES, CHUNKS_PER_SIDE, Cell, CellUse, Density,
        TILES_PER_CHUNK, Tile,
    },
    lots::Lots,
    net::{self, RoadNet},
    plot::{self, Changes, Plot, Plots, USUAL},
    road::RoadKind,
    squares::{self, DEEP, OUT, Squares},
    view::{LandRow, LandRun, LotView, RoadView, View, ZoneRow},
};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LandChunk([CellUse; CELLS_PER_CHUNK]);

impl LandChunk {
    /// Row-major offset inside the chunk.
    pub fn at(&self, offset: usize) -> CellUse {
        self.0[offset]
    }
}

/// The zones of a chunk's tiles, by rows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PaintChunk([Zone; TILES_PER_CHUNK]);

impl PaintChunk {
    pub fn at(&self, offset: usize) -> Zone {
        self.0[offset]
    }

    /// Whether any of it has this zone.
    pub fn has(&self, zone: Zone) -> bool {
        self.0.contains(&zone)
    }
}

/// The roads, and what the land beside them is for. Unzoned unless a chunk
/// records otherwise.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LandUse {
    /// Roads and town squares. Zones are painted.
    chunks: Arc<Chunks>,
    paint: Arc<Paint>,
    net: RoadNet,
    squares: Squares,
    plots: Plots,
    /// Roads that do not lead to the oldest road of their nation. They have no
    /// lots yet.
    cut_off: Arc<BTreeSet<u32>>,
    sizes: Arc<LotSizes>,
    /// How many tiles of each cell are kept green, as `(z, x)`.
    parks: Arc<BTreeMap<(u32, u32), u32>>,
}

type Chunks = BTreeMap<usize, Arc<LandChunk>>;
type Paint = BTreeMap<usize, Arc<PaintChunk>>;

fn use_of(chunks: &Chunks, cell: Cell) -> CellUse {
    let (chunk, offset) = cell.chunk_address();
    let own = chunks.get(&chunk);
    own.map_or(CellUse::Unzoned, |c| c.0[offset])
}

fn zone_of(paint: &Paint, tile: Tile) -> Zone {
    let (chunk, offset) = tile.chunk_address();
    paint.get(&chunk).map_or(Zone::Unzoned, |c| c.0[offset])
}

type Sizes = Vec<[u8; 2]>;

/// How many squares the buildings of each zone take, along the road and away
/// from it. Each building takes one of these, as the place has it. Where a zone
/// is not listed they take two by two.
#[derive(Clone, Debug, Default, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct LotSizes {
    low: Sizes,
    medium: Sizes,
    high: Sizes,
    commercial: Sizes,
    offices: Sizes,
    industrial: Sizes,
    mixed: Sizes,
}

/// Whether a building may take so many squares along the road and away from it.
pub(crate) fn is_lot([wide, deep]: [u8; 2]) -> bool {
    (2..=WIDE).contains(&wide) && (2..=DEEP).contains(&deep)
}

/// Squares along the road that one building takes, at most.
pub(crate) const WIDE: u8 = 8;
/// Centimetres between a lot and a store that takes some of it, from middle to middle.
const BESIDE: i64 = 3_200;

impl LotSizes {
    fn of(&self, zone: Zone) -> &[[u8; 2]] {
        let own = match zone {
            Zone::Park => return &[],
            Zone::Unzoned => return &[USUAL],
            Zone::Residential(Density::Low) => &self.low,
            Zone::Residential(Density::Medium) => &self.medium,
            Zone::Residential(Density::High) => &self.high,
            Zone::Commercial => &self.commercial,
            Zone::Offices => &self.offices,
            Zone::Industrial => &self.industrial,
            Zone::Mixed => &self.mixed,
        };
        if own.is_empty() { &[USUAL] } else { own }
    }

    fn validate(&self) -> Result<(), String> {
        let fits = |&size: &[u8; 2]| is_lot(size);
        if Zone::ALL.iter().any(|&z| !self.of(z).iter().all(fits)) {
            return Err(format!(
                "zoning.lots: a lot is 2 to {WIDE} squares wide and 2 to {DEEP} deep"
            ));
        }
        Ok(())
    }
}

/// Lots go to land that its own nation can build on.
struct LotRules<'a, F> {
    map: &'a WorldMap,
    chunks: &'a Chunks,
    paint: &'a Paint,
    cut_off: &'a BTreeSet<u32>,
    sizes: &'a LotSizes,
    built: F,
}

impl<F> squares::Ground for LotRules<'_, F> {
    fn owner(&self, cell: Cell) -> Option<NationId> {
        let land = self.map.land(cell);
        let lot = land.buildable && use_of(self.chunks, cell) != CellUse::Square;
        lot.then_some(land.owner)
    }
    fn serves(&self, road: u32) -> bool {
        !self.cut_off.contains(&road)
    }
}

impl<F: Fn(Cell) -> bool> plot::Rules for LotRules<'_, F> {
    fn keeps(&self, cell: Cell) -> bool {
        (self.built)(cell)
    }
    fn is_open(&self, cell: Cell) -> bool {
        !use_of(self.chunks, cell).is_public()
    }
    fn zone(&self, at: Point) -> Zone {
        Tile::of(at).map_or(Zone::Unzoned, |tile| zone_of(self.paint, tile))
    }
    fn sizes(&self, zone: Zone) -> &[[u8; 2]] {
        self.sizes.of(zone)
    }
}

/// Boxes around the parts of some roads, small enough that a long road which
/// slants does not claim all the land in its square.
pub(crate) fn boxes_along(net: &RoadNet, roads: impl IntoIterator<Item = u32>) -> Vec<[Point; 2]> {
    let lines = roads.into_iter().filter_map(|id| net.line(id));
    lines
        .flat_map(|line| {
            let points: Vec<Point> = line.steps(4_000).map(|(p, _)| p).collect();
            let pairs = points
                .windows(2)
                .filter_map(|p| plot::around(p.iter().copied()));
            pairs.collect::<Vec<_>>()
        })
        .collect()
}

impl LandUse {
    /// What a lot is for, by its address, or else the ground of a cell.
    pub fn at(&self, cell: Cell) -> CellUse {
        let own = use_of(&self.chunks, cell);
        if own.is_public() {
            return own;
        }
        let door = self.plots.at(cell).map(Plot::door);
        self.zone_at(door.unwrap_or_else(|| net::middle(cell)))
            .into()
    }

    /// The zone that is painted on a point.
    pub fn zone_at(&self, p: Point) -> Zone {
        Tile::of(p).map_or(Zone::Unzoned, |tile| zone_of(&self.paint, tile))
    }

    /// Squares of green within some cells of a cell.
    pub(crate) fn green_near(&self, cell: Cell, radius: u32) -> u32 {
        let (x, z) = cell.coordinates();
        let (x0, x1) = (x.saturating_sub(radius), x + radius);
        let rows = z.saturating_sub(radius)..=z + radius;
        let own = rows.flat_map(|z| self.parks.range((z, x0)..=(z, x1)));
        let near = own.filter(|&(&(z, x), _)| {
            Cell::new(x, z).is_some_and(|c| crate::land_value::within(c, cell, radius))
        });
        near.map(|(_, tiles)| tiles).sum::<u32>() / 4
    }

    /// The squares beside the roads.
    pub fn squares(&self) -> &Squares {
        &self.squares
    }

    pub fn net(&self) -> &RoadNet {
        &self.net
    }

    /// The lots that roads reach.
    pub fn plots(&self) -> &Plots {
        &self.plots
    }

    /// The road leads nowhere: no way along it goes to the rest of the nation.
    pub fn is_cut_off(&self, road: u32) -> bool {
        self.cut_off.contains(&road)
    }

    /// Every cell under a road.
    pub(crate) fn paved(&self) -> impl Iterator<Item = Cell> + '_ {
        self.chunks.iter().flat_map(|(&chunk, own)| {
            let paved = (0..CELLS_PER_CHUNK).filter(|&k| own.at(k).is_paved());
            paved.map(move |k| Cell::from_address(chunk, k))
        })
    }

    /// The shared chunk, if a road or a square ever took a cell of it. Its
    /// identity changes whenever a cell in it changes, so callers may cache by
    /// it.
    pub fn chunk(&self, chunk: usize) -> Option<&Arc<LandChunk>> {
        self.chunks.get(&chunk)
    }

    /// The shared zones of a chunk, like [`Self::chunk`].
    pub fn painted(&self, chunk: usize) -> Option<&Arc<PaintChunk>> {
        self.paint.get(&chunk)
    }

    /// Paint a tile. Tells whether it had another zone.
    fn dab(&mut self, tile: Tile, zone: Zone) -> bool {
        let was = zone_of(&self.paint, tile);
        if was == zone {
            return false;
        }
        if [was, zone].contains(&Zone::Park) {
            let (x, z) = tile.cell().coordinates();
            let parks = Arc::make_mut(&mut self.parks);
            let green = parks.entry((z, x)).or_default();
            if zone == Zone::Park {
                *green += 1;
            } else if *green > 1 {
                *green -= 1;
            } else {
                parks.remove(&(z, x));
            }
        }
        let (chunk, offset) = tile.chunk_address();
        let entry = Arc::make_mut(&mut self.paint)
            .entry(chunk)
            .or_insert_with(|| Arc::new(PaintChunk([Zone::Unzoned; TILES_PER_CHUNK])));
        Arc::make_mut(entry).0[offset] = zone;
        true
    }

    /// Paint some ground and cut the lots there again. `built` tells where
    /// something stands: what does keeps its lot.
    pub fn paint(
        &mut self,
        map: &WorldMap,
        tiles: impl IntoIterator<Item = Tile>,
        zone: Zone,
        built: impl Fn(Cell) -> bool,
    ) -> Painted {
        let mut own = tiles.into_iter().collect::<Vec<_>>();
        own.retain(|&tile| self.dab(tile, zone));
        let own: BTreeSet<Tile> = own.into_iter().collect();
        let Some(bounds) = plot::around(own.iter().map(|t| t.middle())) else {
            return Painted::default();
        };
        let is_new = |p: Point| Tile::of(p).is_some_and(|tile| own.contains(&tile));
        let mut roads = BTreeSet::new();
        let mut count = 0;
        for id in self.net.near(bounds, OUT) {
            let blocks = self.squares.of(id).iter();
            let new = blocks.flat_map(|b| b.squares().map(|(column, row)| b.middle(column, row)));
            let new = new.filter(|&p| is_new(p)).count() as u32;
            if new > 0 {
                count += new;
                roads.insert(id);
            }
        }
        let mut cells = self.recut(map, &roads, built);
        let lots = self.plots.near(bounds, OUT);
        cells.extend(lots.filter(|(_, plot)| is_new(plot.door())).map(|l| l.0));
        cells.extend(own.iter().map(|tile| tile.cell()));
        by_rows(&mut cells);
        Painted {
            tiles: own.len() as u32,
            squares: count,
            cells,
        }
    }

    /// Cut the free ground beside some roads into lots again.
    fn recut(
        &mut self,
        map: &WorldMap,
        roads: &BTreeSet<u32>,
        built: impl Fn(Cell) -> bool,
    ) -> Vec<Cell> {
        let rules = LotRules {
            map,
            chunks: &self.chunks,
            paint: &self.paint,
            cut_off: &self.cut_off,
            sizes: &self.sizes,
            built,
        };
        self.plots.recut(&self.net, &self.squares, roads, &rules)
    }

    /// The ground for a building of some size, on zones that `on` allows, that is nearest
    /// to the first of some points with room near it, and the cell that it goes by.
    /// `built` tells where something stands that stays.
    pub(crate) fn room(
        &self,
        (map, nation): (&WorldMap, NationId),
        near: (&[Point], i64),
        size: [u8; 2],
        on: impl Fn(Zone) -> bool,
        built: impl Fn(Cell) -> bool,
    ) -> Option<(Cell, Plot)> {
        let rules = self.rules(map, built);
        (self.plots).room((&self.net, &self.squares), nation, near, size, (on, &rules))
    }

    /// Give a building the ground that [`Self::room`] found for it, and cut what is left
    /// around it into lots again. Returns the cells whose lots changed.
    pub(crate) fn take(
        &mut self,
        map: &WorldMap,
        site: (Cell, Plot),
        built: impl Fn(Cell) -> bool,
    ) -> Vec<Cell> {
        let mut plots = self.plots.clone();
        let rules = self.rules(map, built);
        let cells = plots.take((&self.net, &self.squares), site, &rules);
        self.plots = plots;
        cells
    }

    fn rules<'a, F: Fn(Cell) -> bool>(&'a self, map: &'a WorldMap, built: F) -> LotRules<'a, F> {
        LotRules {
            map,
            chunks: &self.chunks,
            paint: &self.paint,
            cut_off: &self.cut_off,
            sizes: &self.sizes,
            built,
        }
    }

    /// Cut the ground of a lot again that nothing stands on any more. Returns
    /// the cells whose lots changed.
    pub(crate) fn free(
        &mut self,
        map: &WorldMap,
        cell: Cell,
        built: impl Fn(Cell) -> bool,
    ) -> Vec<Cell> {
        let front = self.plots.at(cell).map(|plot| plot.front);
        let roads = front
            .map(|p| self.net.near([p, p], 200))
            .unwrap_or_default();
        self.recut(map, &roads.into_iter().collect(), built)
    }

    pub(crate) fn set(&mut self, cell: Cell, kind: CellUse) {
        if use_of(&self.chunks, cell) == kind {
            return;
        }
        let (chunk, offset) = cell.chunk_address();
        let entry = Arc::make_mut(&mut self.chunks)
            .entry(chunk)
            .or_insert_with(|| Arc::new(LandChunk([CellUse::Unzoned; CELLS_PER_CHUNK])));
        Arc::make_mut(entry).0[offset] = kind;
    }

    /// A road of its nation passes it, with room for a lot between.
    pub fn reachable(&self, cell: Cell) -> bool {
        self.plots.at(cell).is_some()
    }

    /// Cut every lot again that nothing stands on, in sizes of a scenario.
    fn resize(&mut self, map: &WorldMap, sizes: &LotSizes, built: impl Fn(Cell) -> bool) {
        if *self.sizes != *sizes {
            self.sizes = Arc::new(sizes.clone());
            let roads = self.net.iter().map(|(id, _)| id).collect();
            self.recut(map, &roads, built);
        }
    }

    /// The first roads of a map that has none.
    pub(crate) fn open(&mut self, map: &WorldMap, net: RoadNet, built: impl Fn(Cell) -> bool) {
        let boxes = boxes_along(&net, net.iter().map(|(id, _)| id));
        self.set_net(map, net, boxes, built);
    }

    /// Put other roads in place of those that are here. They differ within the
    /// `boxes`. The beds of roads and the lots beside them follow, and `built`
    /// tells where something stands.
    pub fn set_net(
        &mut self,
        map: &WorldMap,
        net: RoadNet,
        mut boxes: Vec<[Point; 2]>,
        built: impl Fn(Cell) -> bool,
    ) -> Changes {
        self.net = net;
        let cut_off = cut_off(&self.net);
        // Lots come and go along the whole road when it is joined or cut off.
        let turned = self.cut_off.symmetric_difference(&cut_off).copied();
        boxes.extend(boxes_along(&self.net, turned));
        if *self.cut_off != cut_off {
            self.cut_off = Arc::new(cut_off);
        }
        let mut cells: Vec<Cell> = (boxes.iter())
            .flat_map(|&b| net::cells_near(b, net::REACH))
            .collect();
        cells.sort_unstable_by_key(|c| c.chunk_address());
        cells.dedup();
        for cell in cells {
            let owner = map.land(cell).owner;
            let road = self.net.cover(cell).filter(|r| r.owner == owner);
            match road.map(|r| r.kind) {
                // A harbour keeps its ground, also where the road comes in.
                _ if self.at(cell) == CellUse::Square => {}
                Some(kind) => self.set(cell, CellUse::Road(kind)),
                None if use_of(&self.chunks, cell).is_paved() => self.set(cell, CellUse::Unzoned),
                None => {}
            }
        }
        let rules = LotRules {
            map,
            chunks: &self.chunks,
            paint: &self.paint,
            cut_off: &self.cut_off,
            sizes: &self.sizes,
            built,
        };
        let squares = &mut self.squares;
        self.plots.update(&self.net, squares, &boxes, &rules)
    }

    /// Lay the squares around a box that are missing, for a copy that came
    /// [without them](Self::from_view).
    pub fn lay_squares(&mut self, map: &WorldMap, around: [Point; 2]) {
        let rules = LotRules {
            map,
            chunks: &self.chunks,
            paint: &self.paint,
            cut_off: &self.cut_off,
            sizes: &self.sizes,
            built: |_: Cell| false,
        };
        self.squares.fill(&self.net, around, &rules);
    }

    /// The squares as they would lie if every road led to the town, to show what
    /// a road is good for before it is joined.
    pub fn squares_once_joined(&self, map: &WorldMap) -> Squares {
        let rules = LotRules {
            map,
            chunks: &self.chunks,
            paint: &self.paint,
            cut_off: &BTreeSet::new(),
            sizes: &self.sizes,
            built: |_: Cell| false,
        };
        let mut squares = self.squares.clone();
        let boxes = boxes_along(&self.net, self.cut_off.iter().copied());
        squares.update(&self.net, &boxes, &rules);
        squares
    }

    /// The ground to paint for some lots: the columns of squares that they stand
    /// on, as deep as they go. A bigger building may come of it.
    pub fn columns(&self, lots: &[Cell]) -> Vec<Tile> {
        let own: Vec<&Plot> = lots.iter().filter_map(|&c| self.plots.at(c)).collect();
        let Some(bounds) = plot::around(own.iter().map(|plot| plot.at)) else {
            return Vec::new();
        };
        let mut out = BTreeSet::new();
        for id in self.net.near(bounds, OUT) {
            for block in self.squares.of(id) {
                for column in 0..block.columns() {
                    let front = block.middle(column, 0);
                    if own.iter().any(|plot| plot.covers(front)) {
                        let rows = 0..block.deep(column);
                        out.extend(rows.flat_map(|row| block.square(column, row).tiles()));
                    }
                }
            }
        }
        out.into_iter().collect()
    }

    /// What a client knows of the land: the opening plan with the changes that
    /// its view lists. It has no squares until [`Self::lay_squares`] or a change
    /// of the roads lays those nearby.
    pub fn from_view(opening: &LandUse, view: &View) -> Self {
        let mut own = opening.clone();
        for row in &view.land {
            for run in &row.runs {
                let cells = (run.x..run.x + run.len).filter_map(|x| Cell::new(x, row.z));
                cells.for_each(|c| own.set(c, run.kind));
            }
        }
        for row in &view.zones {
            for &(x, len, zone) in &row.runs {
                let first = row.chunk * CHUNK_TILES + x;
                let tiles = (first..first + len).filter_map(|x| Tile::new(x, row.z));
                tiles.for_each(|tile| _ = own.dab(tile, zone));
            }
        }
        own.squares = Squares::default();
        for &id in &view.roads_gone {
            own.net.remove(id);
        }
        for r in &view.roads {
            own.net.restore(r.id, r.road);
        }
        for lot in &view.lots {
            own.plots.put(lot.cell, lot.plot);
        }
        own.cut_off = Arc::new(cut_off(&own.net));
        own
    }

    /// Take the squares of another copy that has the same roads. They follow
    /// from those, so this only saves the work of laying them again.
    pub fn share_squares(&mut self, other: &Self) {
        if self.net.iter().eq(other.net.iter()) && self.cut_off == other.cut_off {
            self.squares = other.squares.clone();
        }
    }

    /// Roads that `opening` does not have or has otherwise, and those of it
    /// that are gone, both by number.
    pub fn road_views(&self, opening: &LandUse) -> (Vec<RoadView>, Vec<u32>) {
        if self.net.is_same(&opening.net) {
            return Default::default();
        }
        let now = self.net.iter();
        let new = now.filter(|&(id, road)| opening.net.get(id) != Some(road));
        let old = opening.net.iter().map(|(id, _)| id);
        (
            new.map(|(id, &road)| RoadView { id, road }).collect(),
            old.filter(|&id| self.net.get(id).is_none()).collect(),
        )
    }

    /// Lots that `opening` does not have or has elsewhere, and those that are
    /// gone, by rows.
    pub fn lot_views(&self, opening: &LandUse) -> Vec<LotView> {
        let mut out: Vec<LotView> = self.plots.changed_from(&opening.plots);
        out.sort_unstable_by_key(|l| (l.cell.coordinates().1, l.cell.coordinates().0));
        out
    }

    /// Cells that a road or a square takes in only one of the two.
    fn other_uses(&self, old: &LandUse) -> Vec<Cell> {
        let keys = self.chunks.keys().chain(old.chunks.keys());
        let chunks: BTreeSet<usize> = keys.copied().collect();
        let mut out = Vec::new();
        for chunk in chunks {
            let [now, was] = [self, old].map(|l| l.chunks.get(&chunk));
            if let (Some(a), Some(b)) = (now, was)
                && Arc::ptr_eq(a, b)
            {
                continue;
            }
            let at = |c: Option<&Arc<LandChunk>>, k| c.map_or(CellUse::Unzoned, |c| c.at(k));
            let other = (0..CELLS_PER_CHUNK).filter(|&k| at(now, k) != at(was, k));
            out.extend(other.map(|k| Cell::from_address(chunk, k)));
        }
        by_rows(&mut out);
        out
    }

    /// Rows of tiles whose zones differ from `opening`, by Z and then by chunk.
    pub fn zone_rows(&self, opening: &LandUse) -> Vec<ZoneRow> {
        let keys = self.paint.keys().chain(opening.paint.keys());
        let chunks: BTreeSet<usize> = keys.copied().collect();
        let mut out = Vec::new();
        for chunk in chunks {
            let [now, was] = [self, opening].map(|l| l.paint.get(&chunk));
            if let (Some(a), Some(b)) = (now, was)
                && Arc::ptr_eq(a, b)
            {
                continue;
            }
            let at = |c: Option<&Arc<PaintChunk>>, k| c.map_or(Zone::Unzoned, |c| c.at(k));
            let (_, z0) = Tile::from_address(chunk, 0).coordinates();
            for z in 0..CHUNK_TILES {
                let mut runs: Vec<(u32, u32, Zone)> = Vec::new();
                for x in 0..CHUNK_TILES {
                    let k = (z * CHUNK_TILES + x) as usize;
                    let zone = at(now, k);
                    if zone == at(was, k) {
                        continue;
                    }
                    match runs.last_mut() {
                        Some((first, len, own)) if *own == zone && *first + *len == x => *len += 1,
                        _ => runs.push((x, 1, zone)),
                    }
                }
                if !runs.is_empty() {
                    let chunk = chunk as u32 % CHUNKS_PER_SIDE;
                    out.push(ZoneRow {
                        z: z0 + z,
                        chunk,
                        runs,
                    });
                }
            }
        }
        out.sort_unstable_by_key(|row| (row.z, row.chunk));
        out
    }

    /// Cells whose use or whose lot differs from `old`, by rows.
    pub(crate) fn changed_cells(&self, old: &LandUse) -> Vec<Cell> {
        let mut out = self.other_uses(old);
        out.extend(self.plots.changed_from(&old.plots).iter().map(|l| l.cell));
        by_rows(&mut out);
        out
    }

    /// Rows that differ from `opening`, by Z, each as runs of equal use.
    pub fn rows(&self, opening: &LandUse) -> Vec<LandRow> {
        let mut rows: Vec<LandRow> = Vec::new();
        for cell in self.other_uses(opening) {
            let ((x, z), kind) = (cell.coordinates(), use_of(&self.chunks, cell));
            if rows.last().is_none_or(|r| r.z != z) {
                let runs = Vec::new();
                rows.push(LandRow { z, runs });
            }
            let runs = &mut rows.last_mut().expect("pushed").runs;
            match runs.last_mut() {
                Some(run) if run.kind == kind && run.x + run.len == x => run.len += 1,
                _ => runs.push(LandRun { x, len: 1, kind }),
            }
        }
        rows
    }
}

/// What painting changed.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Painted {
    pub tiles: u32,
    pub squares: u32,
    /// The addresses of lots that came, went, moved or changed their zone, and
    /// the cells below the paint, by rows.
    pub cells: Vec<Cell>,
}

/// Each once.
fn by_rows(cells: &mut Vec<Cell>) {
    cells.sort_unstable_by_key(|c| (c.coordinates().1, c.coordinates().0));
    cells.dedup();
}

/// Roads from which no way leads to the oldest road of their nation. A way for
/// people on foot joins nothing.
fn cut_off(net: &RoadNet) -> BTreeSet<u32> {
    let mut oldest: BTreeMap<NationId, (u32, u32)> = BTreeMap::new();
    let mut out = BTreeSet::new();
    let roads = net.iter().filter(|(_, r)| r.kind != RoadKind::Path);
    for (id, road) in roads {
        out.insert(id);
        let first = oldest.entry(road.owner).or_insert((road.laid, id));
        *first = (*first).min((road.laid, id));
    }
    let mut open: Vec<u32> = oldest.into_values().map(|(_, id)| id).collect();
    open.retain(|id| out.remove(id));
    while let Some(id) = open.pop() {
        let curve = net.get(id).expect("reached").curve;
        for end in [curve.a, curve.c] {
            open.extend(net.at_node(end).iter().filter(|n| out.remove(n)));
        }
    }
    out
}

#[derive(Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ZoningRules {
    /// Per 16 metres of new street, from the treasury to administration.
    pub road_cell_minor: u64,
    /// Per zoning command. Zero makes zoning free.
    pub zone_minor: u64,
    /// The developer's allowance on every zoned parcel.
    pub risk_minor: u64,
    #[serde(default)]
    residential: Vec<OpeningZone>,
    #[serde(default)]
    commercial: Vec<OpeningZone>,
    #[serde(default)]
    industrial: Vec<OpeningZone>,
    #[serde(default)]
    lots: LotSizes,
    #[serde(skip)]
    pub opening: LandUse,
    /// The centre of each opening town, for ranking parcels.
    #[serde(skip)]
    centres: Vec<(u64, u64)>,
}

#[derive(Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct OpeningZone {
    nation_id: u32,
    min: [u32; 2],
    end: [u32; 2],
}

/// Developer order: highest land value for homes, then nearest the town
/// centre, then row-major. The first field is zero for other zones.
pub(crate) type Candidate = (u64, u64, u32, u32);

/// Zones that developers of homes build in, and those that firms do. Each has
/// its own set of lots. A lot where both may build is in two of them.
pub(crate) const HOMES: [CellUse; 4] = [
    CellUse::Residential(Density::Low),
    CellUse::Residential(Density::Medium),
    CellUse::Residential(Density::High),
    CellUse::Mixed,
];
const WORK: [CellUse; 4] = [
    CellUse::Commercial,
    CellUse::Offices,
    CellUse::Industrial,
    CellUse::Mixed,
];
const ZONES: usize = HOMES.len() + WORK.len();

/// Lots that developers may use, per nation and zone.
pub(crate) type Candidates = Vec<[BTreeSet<Candidate>; ZONES]>;

/// How closely homes stand in a zone, if they may.
pub(crate) fn density_in(zone: CellUse) -> Option<Density> {
    match zone {
        CellUse::Residential(density) => Some(density),
        CellUse::Mixed => Some(Density::Medium),
        _ => None,
    }
}

impl ZoningRules {
    /// Whether an opening rectangle of `nation` covers the cell.
    pub fn zones_at_opening(&self, nation: NationId, cell: Cell) -> bool {
        let (x, z) = cell.coordinates();
        [&self.residential, &self.commercial, &self.industrial]
            .into_iter()
            .flatten()
            .any(|zone| {
                zone.nation_id == nation.get()
                    && (zone.min[0]..zone.end[0]).contains(&x)
                    && (zone.min[1]..zone.end[1]).contains(&z)
            })
    }

    /// Listed rectangles take their zone, and empty lots their size.
    pub fn validate(
        &mut self,
        map: &WorldMap,
        towns: &[Town],
        mut opening: LandUse,
        founded_later: bool,
    ) -> Result<(), String> {
        if self.road_cell_minor == 0 {
            return Err("zoning: road_cell_minor must be positive".into());
        }
        self.road_cell_minor
            .checked_mul(crate::roads::LONGEST_BILL)
            .ok_or("zoning: road cost overflow")?;
        if !founded_later && towns.iter().any(Town::is_empty) {
            return Err(
                "zoning requires [founding], or a [town] with structures for every nation".into(),
            );
        }
        self.centres = towns.iter().map(Town::centre).collect();
        self.lots.validate()?;
        let built = |c: Cell| towns.iter().any(|t| t.at(c).is_some());
        opening.resize(map, &self.lots, built);
        for (name, zones, kind) in [
            // Homes of any size, as the land calls for.
            (
                "residential",
                &self.residential,
                Zone::Residential(Density::High),
            ),
            ("commercial", &self.commercial, Zone::Commercial),
            ("industrial", &self.industrial, Zone::Industrial),
        ] {
            for (k, zone) in zones.iter().enumerate() {
                let [x0, z0] = zone.min;
                let [x1, z1] = zone.end;
                if x0 >= x1 || z0 >= z1 || x1 > CELLS_PER_SIDE || z1 > CELLS_PER_SIDE {
                    return Err(format!("zoning.{name}[{k}]: invalid min/end cell bounds"));
                }
                let owner = NationId::new(zone.nation_id);
                let mut tiles = Vec::new();
                for z in z0..z1 {
                    for x in x0..x1 {
                        let cell = Cell::new(x, z).expect("validated zone");
                        if Some(map.land(cell).owner) != owner {
                            return Err(format!(
                                "zoning.{name}[{k}]: ({x}, {z}) is not nation {}'s land",
                                zone.nation_id
                            ));
                        }
                        tiles.extend(Tile::within(cell));
                    }
                }
                opening.paint(map, tiles, kind, built);
            }
        }
        self.opening = opening;
        Ok(())
    }

    /// Nearest first to the town of nation slot `i`, which is `n`.
    fn key(&self, i: usize, n: &Nation, cell: Cell) -> (u64, u32, u32) {
        let founded = n.founded.map(|f| f.at.coordinates());
        let (cx, cz) = founded.map_or(self.centres[i], |(x, z)| (x.into(), z.into()));
        let (x, z) = cell.coordinates();
        let d = u64::from(x).abs_diff(cx).pow(2) + u64::from(z).abs_diff(cz).pow(2);
        (d, z, x)
    }
}

impl Simulation {
    /// Every zoned cell of the opening plan, checked once.
    pub(super) fn index_candidates(&mut self) {
        let Some(rules) = &self.scenario.zoning else {
            return;
        };
        let opening = rules.opening.clone();
        for (cell, _) in opening.plots.iter() {
            if opening.at(cell) != CellUse::Unzoned {
                self.refresh_candidate(cell);
            }
        }
    }

    /// Re-check one parcel against the developer's conditions.
    pub(super) fn refresh_candidate(&mut self, cell: Cell) {
        let Some(rules) = &self.scenario.zoning else {
            return;
        };
        let map = &self.scenario.map;
        let land = map.land(cell);
        let i = map.slot(land.owner);
        let n = &self.nations[i];
        let zone = self.land_use.at(cell);
        let eligible =
            land.buildable && !self.scenario.stands(i, n, cell) && self.land_use.reachable(cell);
        let (d, z, x) = rules.key(i, n, cell);
        let (homes, work) = self.candidates[i].split_at_mut(HOMES.len());
        // A home lot's rank moves with its value, so drop the rank it held.
        if let Some(old) = self.home_ranks[i].remove(&(x, z)) {
            for set in &mut *homes {
                set.remove(&(old, d, z, x));
            }
        }
        if let Some(k) = HOMES.iter().position(|&own| eligible && own == zone) {
            let value = self.scenario.land_value(i, n, &self.land_use, cell);
            let rank = u64::MAX - value.value_ppm;
            self.home_ranks[i].insert((x, z), rank);
            homes[k].insert((rank, d, z, x));
        }
        for (own, set) in WORK.iter().zip(work) {
            if eligible && *own == zone {
                set.insert((0, d, z, x));
            } else {
                set.remove(&(0, d, z, x));
            }
        }
    }

    /// The housing developer's best lot in a zone.
    pub(super) fn first_home(&self, i: usize, zone: CellUse) -> Option<Cell> {
        let k = HOMES.iter().position(|&own| own == zone)?;
        self.first(i, k)
    }

    /// The firms' best lot in a zone.
    pub(super) fn first_work(&self, i: usize, zone: CellUse) -> Option<Cell> {
        let k = WORK.iter().position(|&own| own == zone)?;
        self.first(i, HOMES.len() + k)
    }

    /// Ground on land for shops for a store of the first of some sizes that there is room
    /// for, as near the centre as it goes. Empty lots make way, and so do shops that
    /// `may_go` tells.
    pub(super) fn ground_for_store(
        &self,
        i: usize,
        mut sizes: impl Iterator<Item = [u8; 2]>,
        may_go: impl Fn(Cell) -> bool,
    ) -> Option<(Cell, Plot)> {
        let rules = self.scenario.zoning.as_ref()?;
        let (map, n) = (&self.scenario.map, &self.nations[i]);
        let shops = WORK.iter().position(|&own| own == CellUse::Commercial)?;
        let empty = self.candidates[i][HOMES.len() + shops].iter();
        let empty = empty.map(|&(_, d, z, x)| (d, z, x));
        let old = n.workplaces.iter().filter(|w| may_go(w.cell));
        let mut near: Vec<_> = old.map(|w| rules.key(i, n, w.cell)).chain(empty).collect();
        near.sort_unstable();
        let plots = self.land_use.plots();
        let lots = near
            .iter()
            .filter_map(|&(_, z, x)| plots.at(Cell::new(x, z)?));
        let near: Vec<Point> = lots.map(|plot| plot.at).collect();
        let stays = |cell| self.scenario.stands(i, n, cell) && !may_go(cell);
        let on = |zone| zone == Zone::Commercial;
        sizes.find_map(|size| {
            let near = (&near[..], BESIDE);
            self.land_use.room((map, n.id), near, size, on, stays)
        })
    }

    /// A building that is on its way takes the ground that was found for it. What is left
    /// around it is cut into lots again.
    pub(super) fn take_lot(&mut self, i: usize, site: (Cell, Plot)) {
        let (scenario, n) = (&self.scenario, &self.nations[i]);
        let built = |cell| scenario.stands(i, n, cell);
        let mut cells = self.land_use.take(&scenario.map, site, built);
        cells.push(site.0);
        for cell in cells {
            self.refresh_candidate(cell);
        }
    }

    fn first(&self, i: usize, set: usize) -> Option<Cell> {
        self.candidates[i][set]
            .first()
            .map(|&(_, _, z, x)| Cell::new(x, z).expect("indexed cell"))
    }

    /// Paint what can be built on. What stands there stays, and empty ground is
    /// cut into lots of the size that the zone asks for.
    pub(super) fn set_zone(
        &mut self,
        tick: Tick,
        id: RequestId,
        nation: NationId,
        lots: Lots,
        zone: Zone,
    ) -> Result<(), Rejection> {
        let i = self.governor_slot(id.actor, nation)?;
        let rules = self
            .scenario
            .zoning
            .as_ref()
            .ok_or(Rejection::Unauthorized)?;
        let locked = |what| !self.scenario.unlocked(&self.nations[i], what);
        if Unlock::of(zone).is_some_and(locked) {
            return Err(Rejection::Locked);
        }
        let map = &self.scenario.map;
        let own = Land {
            owner: nation,
            buildable: true,
        };
        let mut tiles = lots.tiles();
        tiles.retain(|t| map.land(t.cell()) == own);
        if tiles.is_empty() {
            return Err(Rejection::NoEligibleSite);
        }
        let is_square = |t: &Tile| use_of(&self.land_use.chunks, t.cell()) == CellUse::Square;
        tiles.retain(|t| !is_square(t) && zone_of(&self.land_use.paint, *t) != zone);
        if tiles.is_empty() {
            return Err(Rejection::Unchanged);
        }
        let amount_minor = rules.zone_minor;
        let payment = AdministrationPayment::plan(&self.nations[i], amount_minor)?;

        payment.commit(&mut Arc::make_mut(&mut self.nations)[i]);
        let green = zone == Zone::Park
            || (tiles.iter()).any(|&t| zone_of(&self.land_use.paint, t) == Zone::Park);
        let (scenario, n) = (&self.scenario, &self.nations[i]);
        let painted = (self.land_use).paint(map, tiles, zone, |c| scenario.stands(i, n, c));
        for &cell in &painted.cells {
            self.refresh_candidate(cell);
        }
        if green {
            self.revalue_by_parks(i, lots.bounds());
        }
        if amount_minor > 0 {
            self.emit(tick, id, nation, Fact::AdministrationPaid { amount_minor });
        }
        let [min, max] = lots.bounds();
        self.emit(
            tick,
            id,
            nation,
            Fact::ZoneChanged {
                min,
                max,
                zone,
                squares: painted.squares,
            },
        );
        Ok(())
    }
}
