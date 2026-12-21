//! Read-only local world queries. No renderer, asset, account or transport state.
use crate::{Building, Land, Project, Snapshot};
use game_core::{NationId, Tick, commands::RequestId, grid::Cell};

/// The same gameplay identity spans the project and its finished building.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Structure {
    pub id: RequestId,
    pub owner: NationId,
    pub cell: Cell,
    pub state: StructureState,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StructureState {
    UnderConstruction {
        started_at: Tick,
        finish_at: Tick,
        workers: u32,
    },
    Completed {
        completed_at: Tick,
        slots: u32,
    },
}

impl Structure {
    fn project(owner: NationId, p: Project) -> Self {
        Self {
            owner,
            cell: p.cell,
            id: p.id,
            state: StructureState::UnderConstruction {
                started_at: p.started_at,
                finish_at: p.finish_at,
                workers: p.workers,
            },
        }
    }

    fn building(owner: NationId, b: &Building) -> Self {
        Self {
            owner,
            cell: b.cell,
            id: b.id,
            state: StructureState::Completed {
                completed_at: b.completed_at,
                slots: b.slots,
            },
        }
    }
}

/// A parcel currently spans one cell. Permission and occupancy are independent.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Parcel {
    pub cell: Cell,
    pub land: Land,
    pub occupant: Option<Structure>,
}

#[derive(Clone, Copy)]
pub struct WorldView<'a>(&'a Snapshot);

impl Snapshot {
    pub fn world_view(&self) -> WorldView<'_> {
        WorldView(self)
    }
}

impl WorldView<'_> {
    pub fn tick(&self) -> Tick {
        self.0.tick()
    }

    pub fn parcel(&self, cell: Cell) -> Parcel {
        let land = self.0.map().land(cell);
        let n = self.0.nation(land.owner).expect("validated territory");
        let occupant = n
            .project
            .filter(|p| p.cell == cell)
            .map(|p| Structure::project(n.id, p))
            .or_else(|| n.buildings.at(cell).map(|b| Structure::building(n.id, b)));
        Parcel {
            cell,
            land,
            occupant,
        }
    }

    /// Nation order, then completed cells in row-major order, then a current project.
    /// Chunks may cross borders. Out-of-range indices yield an empty iterator.
    pub fn structures_in_chunk(&self, chunk: usize) -> impl Iterator<Item = Structure> + '_ {
        self.0.nations.iter().flat_map(move |n| {
            let active = n
                .project
                .filter(|p| p.cell.chunk_address().0 == chunk)
                .map(|p| Structure::project(n.id, p));
            n.buildings
                .in_chunk(chunk)
                .map(move |b| Structure::building(n.id, b))
                .chain(active)
        })
    }
}
