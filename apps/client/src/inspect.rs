//! Parcel inspection text. Re-queried from each snapshot so a stale selection
//! always reports current state.
use game_core::grid::{Cell, CellUse};
use simulation::{DeveloperDecision, Snapshot, StructureId, StructureState};

pub fn describe(snapshot: &Snapshot, cell: Cell) -> String {
    let view = snapshot.world_view();
    let tick = view.tick().get();
    let parcel = view.parcel(cell);
    let (x, z) = cell.coordinates();
    let owner = parcel.land.owner;
    let mut text = format!(
        "Tick {tick} | cell ({x}, {z}) chunk {} | nation {} | {}",
        cell.chunk_address().0,
        owner.get(),
        if parcel.land.buildable {
            "buildable"
        } else {
            "not buildable"
        }
    );
    match parcel.planned {
        CellUse::Road => text.push_str(" | road"),
        CellUse::RoadWorks => text.push_str(" | road under construction"),
        CellUse::Residential if parcel.reachable => text.push_str(" | zoned for homes"),
        CellUse::Residential => text.push_str(" | zoned for homes, no road"),
        CellUse::Commercial if parcel.reachable => text.push_str(" | zoned for shops"),
        CellUse::Commercial => text.push_str(" | zoned for shops, no road"),
        CellUse::Industrial if parcel.reachable => text.push_str(" | zoned for industry"),
        CellUse::Industrial => text.push_str(" | zoned for industry, no road"),
        CellUse::Unzoned => {}
    }
    match parcel.occupant {
        None => text.push_str(" | vacant"),
        Some(s) => {
            let id = match s.id {
                StructureId::Request(r) => format!("request {}:{}", r.actor.0, r.sequence),
                StructureId::Opening(o) => format!("opening {}", o.index),
            };
            text.push_str(&match s.state {
                StructureState::UnderConstruction {
                    started_at,
                    finish_at,
                    workers,
                } => format!(
                    " | under construction {}/{} ticks | {workers} workers | {id}",
                    tick.saturating_sub(started_at.get()),
                    finish_at.get() - started_at.get()
                ),
                StructureState::Completed { slots, .. }
                    if matches!(s.id, StructureId::Opening(_)) =>
                {
                    format!(" | housing | {slots} slots | {id}")
                }
                StructureState::Completed {
                    completed_at,
                    slots,
                } => format!(
                    " | housing completed at tick {} | {slots} slots | {id}",
                    completed_at.get()
                ),
                StructureState::Workplace { jobs } => format!(" | workplace | {jobs} jobs | {id}"),
                StructureState::Firm {
                    sector,
                    completed_at,
                    jobs,
                } => format!(
                    " | {} workplace opened at tick {} | {jobs} jobs | {id}",
                    crate::ui::sector_name(sector),
                    completed_at.get()
                ),
                StructureState::Clinic {
                    completed_at,
                    capacity,
                } => format!(
                    " | clinic opened at tick {} | serves {capacity} residents | {id}",
                    completed_at.get()
                ),
            });
        }
    }
    if let Some(n) = snapshot.nation(owner) {
        text.push_str(&format!(" | unmet households {}", n.unmet_households()));
    }
    match snapshot.developer_decision(owner) {
        Some(DeveloperDecision::Propose { cell: c, .. }) => {
            let (px, pz) = c.coordinates();
            text.push_str(&format!(" | developer proposes ({px}, {pz})"));
        }
        Some(DeveloperDecision::Wait(reason)) => {
            let decision = crate::governor::decision_text(Some(DeveloperDecision::Wait(reason)));
            text.push_str(&format!(" | developer {decision}"));
        }
        None => {}
    }
    text
}
