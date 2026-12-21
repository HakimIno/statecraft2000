use crate::{Nation, Project};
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
        if self.towns[i].at(cell).is_some()
            || nation.buildings.at(cell).is_some()
            || nation.project.is_some_and(|p| p.cell == cell)
        {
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
    buildable: [bool; CELLS_PER_CHUNK],
}

#[derive(Eq, PartialEq)]
pub struct WorldMap {
    pub(crate) ids: [NationId; 4],
    chunks: Box<[Chunk]>,
    counts: [LandCounts; 4],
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

#[derive(Default, Clone, Copy, Debug, Eq, PartialEq)]
pub struct LandCounts {
    pub total: u32,
    pub buildable: u32,
}

impl WorldMap {
    pub(crate) fn load(ids: [NationId; 4], regions: &[Region]) -> Result<Self, String> {
        let empty = Chunk {
            owners: [UNCLAIMED; CELLS_PER_CHUNK],
            buildable: [false; CELLS_PER_CHUNK],
        };
        let mut chunks = vec![empty; CHUNK_COUNT].into_boxed_slice();
        let mut counts = [LandCounts::default(); 4];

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
                    data.buildable[offset] = region.buildable;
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
        })
    }

    pub fn land(&self, cell: Cell) -> Land {
        let (chunk, offset) = cell.chunk_address();
        let data = &self.chunks[chunk];
        Land {
            owner: self.ids[data.owners[offset] as usize],
            buildable: data.buildable[offset],
        }
    }

    /// Position in the nation table of a validated owner.
    pub(crate) fn slot(&self, owner: NationId) -> usize {
        self.ids
            .iter()
            .position(|&id| id == owner)
            .expect("validated territory")
    }

    pub fn counts(&self, owner: NationId) -> Option<LandCounts> {
        self.ids
            .iter()
            .position(|&id| id == owner)
            .map(|i| self.counts[i])
    }
}
