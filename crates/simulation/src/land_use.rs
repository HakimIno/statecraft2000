//! Roads and residential zones: the only part of the map a command can change.
//! Chunks are shared between snapshots and copied only when a command writes.
use crate::{Land, Nation, Simulation, WorldMap, economy::AdministrationPayment, town::Town};
use game_core::{
    NationId, Tick,
    commands::{Fact, Rejection, RequestId, Zone},
    grid::{Area, CELLS_PER_CHUNK, CELLS_PER_SIDE, Cell, CellUse},
    view::{LandRow, LandRun},
};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

/// Bound the work of one command. A road of 256 cells crosses four km.
pub const MAX_ROAD_CELLS: u64 = 256;
pub const MAX_ZONE_CELLS: u64 = 4096;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LandChunk([CellUse; CELLS_PER_CHUNK]);

impl LandChunk {
    /// Row-major offset inside the chunk.
    pub fn at(&self, offset: usize) -> CellUse {
        self.0[offset]
    }
}

/// Unzoned unless a chunk records otherwise.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LandUse {
    chunks: Arc<BTreeMap<usize, Arc<LandChunk>>>,
}

impl LandUse {
    pub fn at(&self, cell: Cell) -> CellUse {
        let (chunk, offset) = cell.chunk_address();
        self.chunks
            .get(&chunk)
            .map_or(CellUse::Unzoned, |c| c.0[offset])
    }

    /// The shared chunk, if any cell in it was ever planned. Its identity
    /// changes whenever a cell in it changes, so callers may cache by it.
    pub fn chunk(&self, chunk: usize) -> Option<&Arc<LandChunk>> {
        self.chunks.get(&chunk)
    }

    pub(crate) fn set(&mut self, cell: Cell, kind: CellUse) {
        let (chunk, offset) = cell.chunk_address();
        let entry = Arc::make_mut(&mut self.chunks)
            .entry(chunk)
            .or_insert_with(|| Arc::new(LandChunk([CellUse::Unzoned; CELLS_PER_CHUNK])));
        Arc::make_mut(entry).0[offset] = kind;
    }

    /// A side touches a road on the owner's land.
    pub fn reachable(&self, map: &WorldMap, cell: Cell) -> bool {
        let owner = map.land(cell).owner;
        cell.neighbours()
            .any(|n| self.at(n) == CellUse::Road && map.land(n).owner == owner)
    }

    /// Rows that differ from `opening`, by Z, each as runs of equal use.
    pub fn rows(&self, opening: &LandUse) -> Vec<LandRow> {
        let side = game_core::grid::CHUNK_SIDE;
        let per_row = CELLS_PER_SIDE / side;
        let mut cells: Vec<(u32, u32, CellUse)> = Vec::new();
        for (&chunk, data) in self.chunks.iter() {
            let before = opening.chunks.get(&chunk);
            if before.is_some_and(|b| Arc::ptr_eq(b, data)) {
                continue;
            }
            let (ox, oz) = (
                (chunk as u32 % per_row) * side,
                (chunk as u32 / per_row) * side,
            );
            for (offset, &kind) in data.0.iter().enumerate() {
                if before.map_or(CellUse::Unzoned, |b| b.0[offset]) != kind {
                    let offset = offset as u32;
                    cells.push((oz + offset / side, ox + offset % side, kind));
                }
            }
        }
        cells.sort_unstable_by_key(|&(z, x, _)| (z, x));
        let mut rows: Vec<LandRow> = Vec::new();
        for (z, x, kind) in cells {
            if rows.last().is_none_or(|r| r.z != z) {
                rows.push(LandRow {
                    z,
                    runs: Vec::new(),
                });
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

#[derive(Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ZoningRules {
    /// Per new road cell, from the treasury to administration.
    pub road_cell_minor: u64,
    /// Per zoning command.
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
    /// Each nation's town centre, for ranking parcels.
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

/// Candidate sets per nation: residential, commercial, industrial.
pub(crate) type Candidates = [[BTreeSet<Candidate>; 3]; 4];

/// The candidate set a zoned cell belongs to.
pub(crate) fn zone_index(kind: CellUse) -> Option<usize> {
    match kind {
        CellUse::Residential => Some(0),
        CellUse::Commercial => Some(1),
        CellUse::Industrial => Some(2),
        CellUse::Unzoned | CellUse::Road | CellUse::RoadWorks => None,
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

    /// Town streets and the gaps between town blocks become roads. Listed
    /// rectangles take their zone except where a road already runs.
    pub fn validate(
        &mut self,
        nations: &[Nation; 4],
        map: &WorldMap,
        towns: &[Town; 4],
    ) -> Result<(), String> {
        if self.road_cell_minor == 0 || self.zone_minor == 0 {
            return Err("zoning: road_cell_minor and zone_minor must be positive".into());
        }
        self.road_cell_minor
            .checked_mul(MAX_ROAD_CELLS)
            .ok_or("zoning: road cost overflow")?;
        if towns.iter().any(Town::is_empty) {
            return Err("zoning requires a [town] with structures for every nation".into());
        }
        let mut opening = LandUse::default();
        for (i, town) in towns.iter().enumerate() {
            for cell in town.streets() {
                if map.land(cell)
                    == (Land {
                        owner: nations[i].id,
                        buildable: true,
                    })
                {
                    opening.set(cell, CellUse::Road);
                }
            }
            self.centres[i] = town.centre();
        }
        for (name, zones, kind) in [
            ("residential", &self.residential, CellUse::Residential),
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
                        if opening.at(cell) != CellUse::Road {
                            opening.set(cell, kind);
                        }
                    }
                }
            }
        }
        self.opening = opening;
        Ok(())
    }

    pub fn key(&self, i: usize, cell: Cell) -> (u64, u32, u32) {
        let (cx, cz) = self.centres[i];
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
                    self.refresh_candidate(cell_of(chunk, offset));
                }
            }
        }
    }

    /// Road cells per nation in the opening plan.
    pub(super) fn count_roads(&mut self) {
        let opening = self.land_use.clone();
        for (&chunk, data) in opening.chunks.iter() {
            for (offset, &kind) in data.0.iter().enumerate() {
                if kind == CellUse::Road {
                    let owner = self.scenario.map.land(cell_of(chunk, offset)).owner;
                    self.road_cells[self.scenario.map.slot(owner)] += 1;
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
            && self.scenario.towns[i].at(cell).is_none()
            && n.vacant(cell)
            && self.land_use.reachable(map, cell);
        let (d, z, x) = rules.key(i, cell);
        // A home lot's rank moves with its value, so drop the rank it held.
        if let Some(old) = self.home_ranks[i].remove(&(x, z)) {
            self.candidates[i][0].remove(&(old, d, z, x));
        }
        let rank = if eligible && zone == Some(0) {
            let rank = u64::MAX - self.scenario.land_value(i, n, cell).value_ppm;
            self.home_ranks[i].insert((x, z), rank);
            rank
        } else {
            0
        };
        for (k, set) in self.candidates[i].iter_mut().enumerate() {
            let key = (if k == 0 { rank } else { 0 }, d, z, x);
            if eligible && zone == Some(k) {
                set.insert(key);
            } else if k > 0 {
                set.remove(&key);
            }
        }
    }

    /// The developer's best parcel in a zone under zoning.
    pub(super) fn first_candidate(&self, i: usize, kind: CellUse) -> Option<Cell> {
        let k = zone_index(kind)?;
        self.candidates[i][k]
            .first()
            .map(|&(_, _, z, x)| Cell::new(x, z).expect("indexed cell"))
    }

    pub(super) fn build_road(
        &mut self,
        tick: Tick,
        id: RequestId,
        nation: NationId,
        area: Area,
    ) -> Result<(), Rejection> {
        let i = self.governor_slot(id.actor, nation)?;
        let rules = self
            .scenario
            .zoning
            .as_ref()
            .ok_or(Rejection::Unauthorized)?;
        if area.cells_len() > MAX_ROAD_CELLS {
            return Err(Rejection::InvalidArea);
        }
        let n = &self.nations[i];
        let map = &self.scenario.map;
        let (mut new, mut connected) = (0_u32, false);
        for cell in area.cells() {
            if map.land(cell)
                != (Land {
                    owner: nation,
                    buildable: true,
                })
            {
                return Err(Rejection::NoEligibleSite);
            }
            if self.land_use.at(cell) == CellUse::Road {
                connected = true;
                continue;
            }
            if self.land_use.at(cell) == CellUse::RoadWorks
                || self.scenario.towns[i].at(cell).is_some()
                || !n.vacant(cell)
            {
                return Err(Rejection::Occupied);
            }
            new += 1;
        }
        if new == 0 {
            return Err(Rejection::Unchanged);
        }
        connected = connected
            || area
                .ring()
                .any(|c| self.land_use.at(c) == CellUse::Road && map.land(c).owner == nation);
        if !connected {
            return Err(Rejection::NotConnected);
        }
        // With public works a road is a treasury project with a build time.
        if self.scenario.public_works.is_some() {
            return self.start_road_works(tick, id, i, area, new);
        }
        // Bounded at load: MAX_ROAD_CELLS times the cell price cannot overflow.
        let amount_minor = rules.road_cell_minor * u64::from(new);
        let payment = AdministrationPayment::plan(n, amount_minor)?;

        payment.commit(&mut Arc::make_mut(&mut self.nations)[i]);
        for cell in area.cells() {
            self.land_use.set(cell, CellUse::Road);
        }
        self.road_cells[i] += new;
        for cell in area.cells().chain(area.ring()) {
            self.refresh_candidate(cell);
        }
        self.emit(tick, id, nation, Fact::AdministrationPaid { amount_minor });
        self.emit(
            tick,
            id,
            nation,
            Fact::RoadBuilt {
                min: area.min(),
                max: area.max(),
                cells: new,
            },
        );
        Ok(())
    }

    pub(super) fn set_zone(
        &mut self,
        tick: Tick,
        id: RequestId,
        nation: NationId,
        area: Area,
        zone: Zone,
    ) -> Result<(), Rejection> {
        let i = self.governor_slot(id.actor, nation)?;
        let rules = self
            .scenario
            .zoning
            .as_ref()
            .ok_or(Rejection::Unauthorized)?;
        if area.cells_len() > MAX_ZONE_CELLS {
            return Err(Rejection::InvalidArea);
        }
        let target = match zone {
            Zone::Unzoned => CellUse::Unzoned,
            Zone::Residential => CellUse::Residential,
            Zone::Commercial => CellUse::Commercial,
            Zone::Industrial => CellUse::Industrial,
        };
        let map = &self.scenario.map;
        let mut changed = 0_u32;
        for cell in area.cells() {
            if map.land(cell)
                != (Land {
                    owner: nation,
                    buildable: true,
                })
            {
                return Err(Rejection::NoEligibleSite);
            }
            let now = self.land_use.at(cell);
            if !is_road(now) && now != target {
                changed += 1;
            }
        }
        if changed == 0 {
            return Err(Rejection::Unchanged);
        }
        let amount_minor = rules.zone_minor;
        let payment = AdministrationPayment::plan(&self.nations[i], amount_minor)?;

        payment.commit(&mut Arc::make_mut(&mut self.nations)[i]);
        for cell in area.cells() {
            if !is_road(self.land_use.at(cell)) {
                self.land_use.set(cell, target);
                self.refresh_candidate(cell);
            }
        }
        self.emit(tick, id, nation, Fact::AdministrationPaid { amount_minor });
        self.emit(
            tick,
            id,
            nation,
            Fact::ZoneChanged {
                min: area.min(),
                max: area.max(),
                zone,
                cells: changed,
            },
        );
        Ok(())
    }
}

/// Built or under construction. Zoning skips both.
fn is_road(kind: CellUse) -> bool {
    matches!(kind, CellUse::Road | CellUse::RoadWorks)
}

fn cell_of(chunk: usize, offset: usize) -> Cell {
    let side = game_core::grid::CHUNK_SIDE;
    let per_row = CELLS_PER_SIDE / side;
    let (chunk, offset) = (chunk as u32, offset as u32);
    Cell::new(
        (chunk % per_row) * side + offset % side,
        (chunk / per_row) * side + offset / side,
    )
    .expect("chunk address inside map")
}
