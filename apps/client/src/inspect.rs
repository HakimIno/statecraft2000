//! Parcel inspection text. Re-queried from each snapshot so a stale selection
//! always reports current state.
use crate::format::{date, days, grouped};
use crate::governor::{Kind, zone_status};
use crate::portraits::Picture;
use game_core::{
    commands::{Sector, Service},
    grid::{Cell, CellUse},
};
use simulation::{DeveloperDecision, LandValue, Snapshot, StructureId, StructureState};

/// What stands on a parcel. None where nothing does, and for the few old
/// offices that have no building model.
pub fn picture(snapshot: &Snapshot, cell: Cell) -> Option<Picture> {
    let parcel = snapshot.world_view().parcel(cell);
    match (parcel.occupant, parcel.planned) {
        (Some(s), _) if matches!(s.state, StructureState::UnderConstruction { .. }) => {
            Some(Picture::Site)
        }
        (Some(s), _) => crate::scene::style(&s).map(Picture::Building),
        (None, CellUse::Road | CellUse::RoadWorks) => Some(Picture::Road),
        (None, _) => None,
    }
}

/// The parcel in a player's words, for the panel: its name, what stands there,
/// then its zone and value. `describe` keeps the
/// technical record for logs and captures.
pub fn summary(snapshot: &Snapshot, cell: Cell) -> String {
    let view = snapshot.world_view();
    let tick = view.tick().get();
    let parcel = view.parcel(cell);
    let owner = parcel.land.owner;
    let (x, z) = cell.coordinates();
    let mut lines = vec![format!("Lot ({x}, {z}) · Nation {}", owner.get())];
    if !parcel.land.buildable {
        lines.push("Protected land: nothing can be built here".into());
    }
    let (zone, kind) = match parcel.planned {
        CellUse::Road => (Some("Road"), None),
        CellUse::RoadWorks => (Some("Road under construction"), None),
        CellUse::Residential => (Some("Zoned for homes"), Some(Kind::Homes)),
        CellUse::Commercial => (Some("Zoned for shops"), Some(Kind::Shops)),
        CellUse::Industrial => (Some("Zoned for industry"), Some(Kind::Industry)),
        CellUse::Unzoned => (None, None),
    };
    if let Some(zone) = zone {
        lines.push(if kind.is_some() && !parcel.reachable {
            format!("{zone}, but no road touches it: developers skip it")
        } else {
            zone.into()
        });
    }
    // Where homes could go, say what they would be worth and why.
    if parcel.land.buildable
        && matches!(parcel.planned, CellUse::Residential | CellUse::Unzoned)
        && let Some(v) = snapshot.land_value(cell)
    {
        lines.push(land_value(&v));
        if let (None, Some(kind)) = (parcel.occupant, snapshot.housing_at(cell)) {
            lines.push(format!("Suits a building of {} homes", kind.slots));
        }
    }
    let Some(s) = parcel.occupant else {
        if !matches!(parcel.planned, CellUse::Road | CellUse::RoadWorks) {
            lines.insert(1, "Vacant".into());
        }
        if let Some(kind) = kind
            && parcel.reachable
        {
            let decision = match kind {
                Kind::Homes => snapshot.developer_decision(owner),
                Kind::Shops => snapshot.business_decision(owner, Sector::Commerce),
                Kind::Industry => snapshot.business_decision(owner, Sector::Industry),
            };
            lines.push(zone_status(kind, decision).0.into());
        }
        return lines.join("\n");
    };
    let opening = matches!(s.id, StructureId::Opening(_));
    let state = match s.state {
        StructureState::UnderConstruction {
            started_at,
            finish_at,
            workers,
        } => format!(
            "Under construction: {} of {} · {workers} workers",
            days(tick.saturating_sub(started_at.get())),
            days(finish_at.get() - started_at.get())
        ),
        StructureState::Completed { slots, .. } if opening => {
            format!("Homes for {slots} households · opening town")
        }
        StructureState::Completed {
            completed_at,
            slots,
        } => format!(
            "Homes for {slots} households · built {}",
            date(completed_at)
        ),
        StructureState::Workplace { jobs } => format!("Workplace with {jobs} jobs · opening town"),
        StructureState::Firm {
            sector,
            completed_at,
            jobs,
        } => format!(
            "{} with {jobs} jobs · opened {}",
            match sector {
                Sector::Commerce => "Shops",
                Sector::Industry => "Industry",
            },
            date(completed_at)
        ),
        StructureState::Clinic {
            service,
            completed_at,
            capacity,
        } => format!(
            "{} serving {} residents · opened {}",
            match service {
                Service::Clinic => "Clinic",
                Service::Hospital => "Hospital",
            },
            grouped(u64::from(capacity)),
            date(completed_at)
        ),
    };
    lines.insert(1, state);
    lines.join("\n")
}

fn land_value(v: &LandValue) -> String {
    let mut text = format!(
        "Land value for homes {}% · {} jobs within reach",
        v.value_ppm / 10_000,
        grouped(u64::from(v.jobs))
    );
    if v.clinic {
        text.push_str(" · clinic nearby");
    }
    if v.industry {
        text.push_str(" · beside industry");
    }
    text
}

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
                    service,
                    completed_at,
                    capacity,
                } => format!(
                    " | {} opened at tick {} | serves {capacity} residents | {id}",
                    crate::ui::service_name(service),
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

#[cfg(test)]
mod tests {
    use super::*;
    use simulation::{Simulation, TERM_SCENARIO};

    #[test]
    fn a_vacant_lot_says_what_its_value_calls_for() {
        let s = Simulation::from_toml(TERM_SCENARIO, None)
            .unwrap()
            .snapshot();
        // An open lot in nation 1's town, and open country far from any job.
        for (x, z, homes) in [(84, 84, 20), (200, 200, 2)] {
            let text = summary(&s, Cell::new(x, z).unwrap());
            let line = format!("Suits a building of {homes} homes");
            assert!(text.contains(&line), "{text}");
        }
        // A street suits none.
        let street = summary(&s, Cell::new(80, 98).unwrap());
        assert!(!street.contains("Suits"), "{street}");
    }
}
