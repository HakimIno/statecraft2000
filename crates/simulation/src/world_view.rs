//! Read-only local world queries. No renderer, asset, account or transport state.
use crate::{Building, Land, Opening, OpeningId, Project, Snapshot, Use};
use game_core::{
    NationId, Tick,
    commands::{RequestId, Service, Store},
    grid::{Cell, CellUse},
};

/// Opening structures come from the scenario. Built ones keep their request ID
/// from project to finished building.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum StructureId {
    Opening(OpeningId),
    Request(RequestId),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Structure {
    pub id: StructureId,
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
    /// Housing. Opening homes report completion at tick zero.
    Completed {
        completed_at: Tick,
        slots: u32,
        level: u8,
    },
    Workplace {
        jobs: u32,
    },
    /// A public clinic or hospital.
    Clinic {
        service: Service,
        completed_at: Tick,
        capacity: u32,
    },
    /// A workplace that firms run.
    Firm {
        sector: game_core::commands::Sector,
        completed_at: Tick,
        jobs: u32,
        /// Its people work at desks.
        offices: bool,
        /// The building that a governor chose.
        store: Option<Store>,
    },
}

impl Structure {
    fn project(owner: NationId, p: Project) -> Self {
        Self {
            owner,
            cell: p.cell,
            id: StructureId::Request(p.id),
            state: StructureState::UnderConstruction {
                started_at: p.started_at,
                finish_at: p.finish_at,
                workers: p.workers,
            },
        }
    }

    fn firm(owner: NationId, w: &crate::Workplace) -> Self {
        Self {
            owner,
            cell: w.cell,
            id: StructureId::Request(w.id),
            state: StructureState::Firm {
                sector: w.sector,
                completed_at: w.completed_at,
                jobs: w.jobs,
                offices: w.offices,
                store: w.store,
            },
        }
    }

    fn firm_works(owner: NationId, p: crate::WorkplaceProject) -> Self {
        Self {
            owner,
            cell: p.cell,
            id: StructureId::Request(p.id),
            state: StructureState::UnderConstruction {
                started_at: p.started_at,
                finish_at: p.finish_at,
                workers: p.workers,
            },
        }
    }

    fn clinic(owner: NationId, c: &crate::Clinic) -> Self {
        Self {
            owner,
            cell: c.cell,
            id: StructureId::Request(c.id),
            state: StructureState::Clinic {
                service: c.service,
                completed_at: c.completed_at,
                capacity: c.capacity,
            },
        }
    }

    fn public_works(owner: NationId, p: crate::PublicProject) -> Self {
        Self {
            owner,
            cell: p.work.cell(),
            id: StructureId::Request(p.id),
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
            id: StructureId::Request(b.id),
            state: StructureState::Completed {
                completed_at: b.completed_at,
                slots: b.slots,
                level: b.level,
            },
        }
    }

    fn opening(o: &Opening) -> Self {
        Self {
            owner: o.id.nation,
            cell: o.cell,
            id: StructureId::Opening(o.id),
            state: match o.use_ {
                Use::Housing { slots } => StructureState::Completed {
                    completed_at: Tick::ZERO,
                    slots,
                    level: if slots <= 2 {
                        1
                    } else if slots <= 7 {
                        2
                    } else {
                        3
                    },
                },
                Use::Work { jobs } => StructureState::Workplace { jobs },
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
    pub planned: CellUse,
    /// A road of the nation passes it, with room for a lot between.
    pub reachable: bool,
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
        let town = self.0.town(land.owner).expect("validated territory");
        let occupant = n
            .projects
            .iter()
            .find(|p| p.cell == cell)
            .map(|&p| Structure::project(n.id, p))
            .or_else(|| n.buildings.at(cell).map(|b| Structure::building(n.id, b)))
            .or_else(|| n.clinic_at(cell).map(|c| Structure::clinic(n.id, c)))
            .or_else(|| {
                let own = n.public_projects.iter().find(|p| p.work.cell() == cell);
                own.map(|&p| Structure::public_works(n.id, p))
            })
            .or_else(|| n.workplace_at(cell).map(|w| Structure::firm(n.id, w)))
            .or_else(|| {
                n.business_projects
                    .iter()
                    .find(|p| p.cell == cell)
                    .map(|&p| Structure::firm_works(n.id, p))
            })
            .or_else(|| (town.at(cell).filter(|_| !n.cleared.has(cell))).map(Structure::opening));
        Parcel {
            cell,
            land,
            occupant,
            planned: self.0.land_use().at(cell),
            reachable: self.0.land_use().reachable(cell),
        }
    }

    /// Nation order. Within a nation: opening structures, then completed
    /// buildings, each in local row-major order, then housing projects in
    /// request order, then clinics in completion order, the public projects, then
    /// firms' workplaces in completion order and their projects in request order.
    /// Chunks may cross borders. Out-of-range indices yield an empty iterator.
    pub fn structures_in_chunk(&self, chunk: usize) -> impl Iterator<Item = Structure> + '_ {
        self.0
            .nations
            .iter()
            .zip(&self.0.scenario.towns)
            .flat_map(move |(n, town)| {
                let active = n
                    .projects
                    .iter()
                    .filter(move |p| p.cell.chunk_address().0 == chunk)
                    .map(move |&p| Structure::project(n.id, p));
                town.in_chunk(chunk)
                    .filter(|o| !n.cleared.has(o.cell))
                    .map(Structure::opening)
                    .chain(
                        n.buildings
                            .in_chunk(chunk)
                            .map(move |b| Structure::building(n.id, b)),
                    )
                    .chain(active)
                    .chain(
                        n.clinics
                            .iter()
                            .filter(move |c| c.cell.chunk_address().0 == chunk)
                            .map(move |c| Structure::clinic(n.id, c)),
                    )
                    .chain(
                        n.public_projects
                            .iter()
                            .filter(move |p| p.work.cell().chunk_address().0 == chunk)
                            .map(move |&p| Structure::public_works(n.id, p)),
                    )
                    .chain(
                        n.workplaces
                            .iter()
                            .filter(move |w| w.cell.chunk_address().0 == chunk)
                            .map(move |w| Structure::firm(n.id, w)),
                    )
                    .chain(
                        n.business_projects
                            .iter()
                            .filter(move |p| p.cell.chunk_address().0 == chunk)
                            .map(move |&p| Structure::firm_works(n.id, p)),
                    )
            })
    }
}
