//! Roads, the lots beside them and zones: the only part of the map a command
//! can change. Chunks are shared between snapshots and copied only when a
//! command writes.
use crate::{
    Land, Nation, Simulation, Unlock, WorldMap, economy::AdministrationPayment, town::Town,
};
use game_core::{
    NationId, Tick,
    commands::{Fact, Rejection, RequestId, Zone},
    curve::Point,
    grid::{CELLS_PER_CHUNK, CELLS_PER_SIDE, Cell, CellUse, Density},
    lots::Lots,
    net::{self, RoadNet},
    plot::{self, Changes, Plots},
    road::RoadKind,
    view::{LandRow, LandRun, LotView, RoadView, View},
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

/// The roads, and what the land beside them is for. Unzoned unless a chunk
/// records otherwise.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LandUse {
    chunks: Arc<Chunks>,
    net: RoadNet,
    plots: Plots,
    /// Roads that do not lead to the oldest road of their nation. They have no
    /// lots yet.
    cut_off: Arc<BTreeSet<u32>>,
}

type Chunks = BTreeMap<usize, Arc<LandChunk>>;

fn use_of(chunks: &Chunks, cell: Cell) -> CellUse {
    let (chunk, offset) = cell.chunk_address();
    let own = chunks.get(&chunk);
    own.map_or(CellUse::Unzoned, |c| c.0[offset])
}

/// Lots go to land that its own nation can build on.
struct LotRules<'a, F> {
    map: &'a WorldMap,
    chunks: &'a Chunks,
    cut_off: &'a BTreeSet<u32>,
    built: F,
}

impl<F: Fn(Cell) -> bool> plot::Rules for LotRules<'_, F> {
    fn owner(&self, cell: Cell) -> Option<NationId> {
        let land = self.map.land(cell);
        let lot = land.buildable && use_of(self.chunks, cell) != CellUse::Square;
        lot.then_some(land.owner)
    }
    fn keeps(&self, cell: Cell) -> bool {
        (self.built)(cell)
    }
    fn serves(&self, road: u32) -> bool {
        !self.cut_off.contains(&road)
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
    pub fn at(&self, cell: Cell) -> CellUse {
        use_of(&self.chunks, cell)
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

    /// The shared chunk, if any cell in it was ever planned. Its identity
    /// changes whenever a cell in it changes, so callers may cache by it.
    pub fn chunk(&self, chunk: usize) -> Option<&Arc<LandChunk>> {
        self.chunks.get(&chunk)
    }

    pub(crate) fn set(&mut self, cell: Cell, kind: CellUse) {
        if self.at(cell) == kind {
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
                None if self.at(cell).is_paved() => self.set(cell, CellUse::Unzoned),
                None => {}
            }
        }
        let rules = LotRules {
            map,
            chunks: &self.chunks,
            cut_off: &self.cut_off,
            built,
        };
        self.plots.update(&self.net, &boxes, &rules)
    }

    /// What a client knows of the land: the opening plan with the changes that
    /// its view lists.
    pub fn from_view(opening: &LandUse, view: &View) -> Self {
        let mut own = opening.clone();
        for row in &view.land {
            for run in &row.runs {
                let cells = (run.x..run.x + run.len).filter_map(|x| Cell::new(x, row.z));
                cells.for_each(|c| own.set(c, run.kind));
            }
        }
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

    /// Cells whose use differs from `old`.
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
        out.sort_unstable_by_key(|c| (c.coordinates().1, c.coordinates().0));
        out
    }

    /// Cells whose use or whose lot differs from `old`, by rows.
    pub(crate) fn changed_cells(&self, old: &LandUse) -> Vec<Cell> {
        let mut out = self.other_uses(old);
        out.extend(self.plots.changed_from(&old.plots).iter().map(|l| l.cell));
        out.sort_unstable_by_key(|c| (c.coordinates().1, c.coordinates().0));
        out.dedup();
        out
    }

    /// Rows that differ from `opening`, by Z, each as runs of equal use.
    pub fn rows(&self, opening: &LandUse) -> Vec<LandRow> {
        let mut rows: Vec<LandRow> = Vec::new();
        for cell in self.other_uses(opening) {
            let ((x, z), kind) = (cell.coordinates(), self.at(cell));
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
    #[serde(skip)]
    pub opening: LandUse,
    /// The centre of each opening town, for ranking parcels.
    #[serde(skip)]
    centres: [(u64, u64); 4],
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

/// How many sets of lots there are, homes of every density first.
const ZONES: usize = HOMES + 3;
const HOMES: usize = Density::ALL.len();

/// Lots that developers may use, per nation and zone.
pub(crate) type Candidates = [[BTreeSet<Candidate>; ZONES]; 4];

/// The set that a zoned cell belongs to.
fn zone_index(kind: CellUse) -> Option<usize> {
    match kind {
        CellUse::Residential(density) => Some(density as usize),
        CellUse::Commercial => Some(HOMES),
        CellUse::Offices => Some(HOMES + 1),
        CellUse::Industrial => Some(HOMES + 2),
        CellUse::Unzoned | CellUse::Square | CellUse::Road(_) => None,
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

    /// Listed rectangles take their zone except where a road of the opening
    /// plan runs.
    pub fn validate(
        &mut self,
        map: &WorldMap,
        towns: &[Town; 4],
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
        for (i, town) in towns.iter().enumerate() {
            self.centres[i] = town.centre();
        }
        for (name, zones, kind) in [
            // Homes of any size, as the land calls for.
            (
                "residential",
                &self.residential,
                CellUse::Residential(Density::High),
            ),
            ("commercial", &self.commercial, CellUse::Commercial),
            ("industrial", &self.industrial, CellUse::Industrial),
        ] {
            for (k, zone) in zones.iter().enumerate() {
                let [x0, z0] = zone.min;
                let [x1, z1] = zone.end;
                if x0 >= x1 || z0 >= z1 || x1 > CELLS_PER_SIDE || z1 > CELLS_PER_SIDE {
                    return Err(format!("zoning.{name}[{k}]: invalid min/end cell bounds"));
                }
                let owner = NationId::new(zone.nation_id);
                for z in z0..z1 {
                    for x in x0..x1 {
                        let cell = Cell::new(x, z).expect("validated zone");
                        if Some(map.land(cell).owner) != owner {
                            return Err(format!(
                                "zoning.{name}[{k}]: ({x}, {z}) is not nation {}'s land",
                                zone.nation_id
                            ));
                        }
                        if !opening.at(cell).is_paved() {
                            opening.set(cell, kind);
                        }
                    }
                }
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
        for (&chunk, data) in opening.chunks.iter() {
            for (offset, &kind) in data.0.iter().enumerate() {
                if zone_index(kind).is_some() {
                    self.refresh_candidate(Cell::from_address(chunk, offset));
                }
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
        let zone = zone_index(self.land_use.at(cell));
        let eligible = land.buildable
            && zone.is_some()
            && !self.scenario.stands(i, n, cell)
            && self.land_use.reachable(cell);
        let (d, z, x) = rules.key(i, n, cell);
        // A home lot's rank moves with its value, so drop the rank it held.
        if let Some(old) = self.home_ranks[i].remove(&(x, z)) {
            for homes in &mut self.candidates[i][..HOMES] {
                homes.remove(&(old, d, z, x));
            }
        }
        let rank = if eligible && zone < Some(HOMES) {
            let rank = u64::MAX - self.scenario.land_value(i, n, cell).value_ppm;
            self.home_ranks[i].insert((x, z), rank);
            rank
        } else {
            0
        };
        for (k, set) in self.candidates[i].iter_mut().enumerate() {
            let key = (rank, d, z, x);
            if eligible && zone == Some(k) {
                set.insert(key);
            } else if k >= HOMES {
                set.remove(&(0, d, z, x));
            }
        }
    }

    /// The developer's best lot in a zone.
    pub(super) fn first_candidate(&self, i: usize, kind: CellUse) -> Option<Cell> {
        let k = zone_index(kind)?;
        self.candidates[i][k]
            .first()
            .map(|&(_, _, z, x)| Cell::new(x, z).expect("indexed cell"))
    }

    /// All lots or none. Roads and the town square among them stay as they are.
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
        let target = CellUse::from(zone);
        let own = Land {
            owner: nation,
            buildable: true,
        };
        if lots.cells().any(|c| self.scenario.map.land(c) != own) {
            return Err(Rejection::NoEligibleSite);
        }
        let now = |cell| self.land_use.at(cell);
        let differs = |&c: &Cell| !now(c).is_public() && now(c) != target;
        let changed: Vec<Cell> = lots.cells().filter(differs).collect();
        if changed.is_empty() {
            return Err(Rejection::Unchanged);
        }
        let amount_minor = rules.zone_minor;
        let payment = AdministrationPayment::plan(&self.nations[i], amount_minor)?;

        payment.commit(&mut Arc::make_mut(&mut self.nations)[i]);
        for &cell in &changed {
            self.land_use.set(cell, target);
            self.refresh_candidate(cell);
        }
        if amount_minor > 0 {
            self.emit(tick, id, nation, Fact::AdministrationPaid { amount_minor });
        }
        let [min, max] = lots.bounds();
        let cells = changed.len() as u32;
        self.emit(
            tick,
            id,
            nation,
            Fact::ZoneChanged {
                min,
                max,
                zone,
                cells,
            },
        );
        Ok(())
    }
}
