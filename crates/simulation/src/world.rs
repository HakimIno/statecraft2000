use crate::{Ground, Living, Nation, Project, Relief, relief::Coast};
use game_core::{
    NationId, Tick,
    commands::{Rejection, RequestId},
    grid::{CELLS_PER_CHUNK, CELLS_PER_SIDE, CHUNK_COUNT, Cell},
};
use serde::Deserialize;

/// The originating request remains the stable ID after completion.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Building {
    pub id: RequestId,
    pub cell: Cell,
    pub completed_at: Tick,
    pub slots: u32,
    pub materials_consumed: u32,
    pub output_minor: u64,
    /// How good a house it is, from 1 to 5. Apartments stay at 1.
    pub level: u8,
    /// Its people. All zero without `[housing.evolution]`.
    pub living: Living,
}

impl crate::Scenario {
    /// `i` is the nation's slot. Opening lots are excluded from grants at load,
    /// but every occupant layer is still checked here.
    pub(crate) fn check_site(
        &self,
        i: usize,
        nation: &Nation,
        cell: Cell,
    ) -> Result<(), Rejection> {
        let land = self.map.land(cell);
        if land.owner != nation.id || !land.buildable {
            return Err(Rejection::NoEligibleSite);
        }
        if self.stands(i, nation, cell) {
            return Err(Rejection::Occupied);
        }
        Ok(())
    }
}

impl Nation {
    pub(crate) fn occupy(&mut self, p: Project) {
        self.buildings.insert(Building {
            id: p.id,
            cell: p.cell,
            completed_at: p.finish_at,
            slots: p.slots,
            materials_consumed: p.escrow.material_units,
            output_minor: p.materials_minor + p.escrow.wages_minor,
            level: 1,
            living: Living::default(),
        });
        self.housing_slots += p.slots;
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Region {
    owner: u32,
    min: [u32; 2],
    end: [u32; 2],
    buildable: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Land {
    pub owner: NationId,
    pub buildable: bool,
}

const UNCLAIMED: u8 = u8::MAX;

#[derive(Clone, Debug, Eq, PartialEq)]
struct Chunk {
    // Slots index the immutable nation table. They never escape as public IDs.
    owners: [u8; CELLS_PER_CHUNK],
    ground: [Ground; CELLS_PER_CHUNK],
}

#[derive(Eq, PartialEq)]
pub struct WorldMap {
    pub(crate) ids: Vec<NationId>,
    chunks: Box<[Chunk]>,
    counts: Vec<LandCounts>,
    /// Thirds of a cell from every cell to the nearest water, row by row.
    /// Empty without real ground.
    shore: Box<[u8]>,
    /// Where a harbour could lie, row by row. Empty without real ground.
    coast: Box<[Coast]>,
}

// Keep assertion failures readable even when two maps differ by a single cell.
impl std::fmt::Debug for WorldMap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WorldMap")
            .field("ids", &self.ids)
            .field("counts", &self.counts)
            .finish_non_exhaustive()
    }
}

/// Cells of a nation. On real ground its waters are left out.
#[derive(Default, Clone, Copy, Debug, Eq, PartialEq)]
pub struct LandCounts {
    pub total: u32,
    pub buildable: u32,
}

impl WorldMap {
    fn unclaimed() -> Box<[Chunk]> {
        let empty = Chunk {
            owners: [UNCLAIMED; CELLS_PER_CHUNK],
            ground: [Ground::Reserved; CELLS_PER_CHUNK],
        };
        vec![empty; CHUNK_COUNT].into_boxed_slice()
    }

    /// Real ground, with the borders and the water that its map gives.
    pub(crate) fn of(ids: Vec<NationId>, relief: &Relief) -> Result<Self, String> {
        let mut chunks = Self::unclaimed();
        let mut counts = vec![LandCounts::default(); ids.len()];
        // Few nations and many cells, so look each number up once.
        let mut slots = [None; 256];
        for (i, id) in ids.iter().enumerate() {
            if let Ok(number) = u8::try_from(id.get()) {
                slots[usize::from(number)] = Some(i);
            }
        }
        for z in 0..CELLS_PER_SIDE {
            for x in 0..CELLS_PER_SIDE {
                let cell = Cell::new(x, z).expect("inside the map");
                let number = relief.owner(cell);
                let slot = slots[usize::from(number)]
                    .ok_or_else(|| format!("map: land of an unknown nation {number}"))?;
                let ground = relief.ground(cell);
                let (chunk, offset) = cell.chunk_address();
                chunks[chunk].owners[offset] = slot as u8;
                chunks[chunk].ground[offset] = ground;
                // A nation's waters are no land of its own to count.
                if ground != Ground::Water {
                    counts[slot].total += 1;
                    counts[slot].buildable += u32::from(ground == Ground::Open);
                }
            }
        }
        if let Some(i) = counts.iter().position(|c| c.buildable == 0) {
            return Err(format!("map: nation {} has no land", ids[i].get()));
        }
        Ok(Self {
            ids,
            chunks,
            counts,
            shore: relief.shore().into(),
            coast: relief.coast().into(),
        })
    }

    /// Rectangles, for fixtures that test rules by cell.
    pub(crate) fn load(ids: Vec<NationId>, regions: &[Region]) -> Result<Self, String> {
        let mut chunks = Self::unclaimed();
        let mut counts = vec![LandCounts::default(); ids.len()];

        for (i, region) in regions.iter().enumerate() {
            let slot = ids
                .iter()
                .position(|id| id.get() == region.owner)
                .ok_or_else(|| format!("regions[{i}].owner: unknown nation {}", region.owner))?;
            let [x0, z0] = region.min;
            let [x1, z1] = region.end;
            if x0 >= x1 || z0 >= z1 || x1 > CELLS_PER_SIDE || z1 > CELLS_PER_SIDE {
                return Err(format!("regions[{i}]: invalid min/end cell bounds"));
            }
            for z in z0..z1 {
                for x in x0..x1 {
                    let (chunk, offset) =
                        Cell::new(x, z).expect("validated region").chunk_address();
                    let data = &mut chunks[chunk];
                    if data.owners[offset] != UNCLAIMED {
                        return Err(format!("regions[{i}]: overlapping claim at ({x}, {z})"));
                    }
                    data.owners[offset] = slot as u8;
                    data.ground[offset] = if region.buildable {
                        Ground::Open
                    } else {
                        Ground::Reserved
                    };
                }
            }
            let area = (x1 - x0) * (z1 - z0);
            counts[slot].total += area;
            if region.buildable {
                counts[slot].buildable += area;
            }
        }
        // Non-overlap plus exact area ensures every slot is initialized.
        if counts.iter().map(|c| c.total).sum::<u32>() != CELLS_PER_SIDE.pow(2) {
            return Err("regions: map contains unclaimed cells".into());
        }
        if let Some(i) = counts.iter().position(|c| c.total == 0) {
            return Err(format!("regions: nation {} has no territory", ids[i].get()));
        }
        Ok(Self {
            ids,
            chunks,
            counts,
            shore: Default::default(),
            coast: Default::default(),
        })
    }

    pub fn land(&self, cell: Cell) -> Land {
        let (chunk, offset) = cell.chunk_address();
        let data = &self.chunks[chunk];
        Land {
            owner: self.ids[data.owners[offset] as usize],
            buildable: data.ground[offset] == Ground::Open,
        }
    }

    /// Why a cell can be built on or not.
    pub fn ground(&self, cell: Cell) -> Ground {
        let (chunk, offset) = cell.chunk_address();
        self.chunks[chunk].ground[offset]
    }

    /// Only a bridge can stand here.
    pub fn is_water(&self, cell: Cell) -> bool {
        self.ground(cell) == Ground::Water
    }

    /// Whether a sea, a lake or a river comes within so many cells.
    pub fn water_within(&self, cell: Cell, cells: u32) -> bool {
        let (x, z) = cell.coordinates();
        let far = self.shore.get((z * CELLS_PER_SIDE + x) as usize);
        far.is_some_and(|&d| d < u8::MAX && u32::from(d) <= 3 * cells)
    }

    /// What the sea makes of a cell.
    pub(crate) fn coast(&self, cell: Cell) -> Coast {
        let (x, z) = cell.coordinates();
        let own = self.coast.get((z * CELLS_PER_SIDE + x) as usize);
        own.copied().unwrap_or(Coast::Inland)
    }

    /// Position in the nation table of a validated owner.
    pub(crate) fn slot(&self, owner: NationId) -> usize {
        self.ids
            .iter()
            .position(|&id| id == owner)
            .expect("validated territory")
    }

    /// How many nations share the map.
    pub(crate) fn nations(&self) -> usize {
        self.ids.len()
    }

    pub fn counts(&self, owner: NationId) -> Option<LandCounts> {
        self.ids
            .iter()
            .position(|&id| id == owner)
            .map(|i| self.counts[i])
    }
}
