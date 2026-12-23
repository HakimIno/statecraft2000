//! Parcel inspection text. Re-queried from each snapshot so a stale selection
//! always reports current state.
use crate::format::{date, progress};
use crate::governor::{Kind, rejection_text, zone_status};
use crate::lang::{self, Lang, t};
use crate::portraits::Picture;
use crate::ui::road_name;
use game_core::{
    NationId, Tick,
    commands::{Rejection, Sector, Service},
    grid::{Cell, CellUse},
};
use simulation::{DeveloperDecision, Ground, Snapshot, StructureId, StructureState};

/// What stands on a parcel. None where nothing does, and for the few old
/// offices that have no building model.
pub fn picture(snapshot: &Snapshot, cell: Cell) -> Option<Picture> {
    let parcel = snapshot.world_view().parcel(cell);
    match (parcel.occupant, parcel.planned) {
        (Some(s), _) if matches!(s.state, StructureState::UnderConstruction { .. }) => {
            Some(Picture::Site)
        }
        (Some(s), _) => crate::companies::look(&s).map(|l| Picture::Building(l.model)),
        (None, plan) => plan.planned_road().map(Picture::Road),
    }
}

/// The parcel in a player's words, for the panel. `describe` keeps the
/// technical record for logs and captures.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Lot {
    pub cell: Cell,
    pub owner: NationId,
    /// What stands there, then its zone and value.
    pub facts: Vec<String>,
}

pub fn lot(snapshot: &Snapshot, cell: Cell) -> Lot {
    let view = snapshot.world_view();
    let parcel = view.parcel(cell);
    let owner = parcel.land.owner;
    let mut facts = match parcel.occupant {
        Some(s) => structure(&s, view.tick()),
        None if parcel.planned.is_paved() => Vec::new(),
        None => vec![t!("lot.vacant").into()],
    };
    match snapshot.map().ground(cell) {
        Ground::Open => {}
        Ground::Water if parcel.planned.is_paved() => facts.push(t!("lot.bridge").into()),
        // Nothing is vacant about water or a mountainside.
        Ground::Water => facts = vec![t!("lot.water").into()],
        Ground::Steep => facts = vec![t!("lot.steep").into()],
        Ground::Reserved => facts.push(t!("lot.protected").into()),
    }
    let (zone, kind) = match parcel.planned {
        CellUse::Residential => (Some(t!("lot.homes_zone")), Some(Kind::Homes)),
        CellUse::Commercial => (Some(t!("lot.shops_zone")), Some(Kind::Shops)),
        CellUse::Industrial => (Some(t!("lot.industry_zone")), Some(Kind::Industry)),
        CellUse::Unzoned | CellUse::Road(_) | CellUse::RoadWorks(_) | CellUse::Widening { .. } => {
            (None, None)
        }
    };
    if let Some(zone) = zone {
        facts.push(if parcel.reachable {
            zone.into()
        } else {
            t!("lot.no_road", zone = zone)
        });
    }
    match parcel.planned {
        CellUse::Road(kind) => facts.push(road_name(kind).into()),
        CellUse::RoadWorks(kind) => facts.push(t!("road.works", road = road_name(kind))),
        CellUse::Widening { to, .. } => {
            facts.push(t!("road.widening", road = road_name(to)));
        }
        _ => {}
    }
    // Where homes could go, say what they would be worth and why.
    if parcel.land.buildable
        && matches!(parcel.planned, CellUse::Residential | CellUse::Unzoned)
        && let Some(v) = snapshot.land_value(cell)
    {
        facts.push(t!("lot.value", percent = v.value_ppm / 10_000));
        facts.push(t!("lot.jobs_near", n = v.jobs));
        if v.clinic {
            facts.push(t!("lot.clinic_near").into());
        }
        if v.industry {
            facts.push(t!("lot.industry_near").into());
        }
        if let (None, Some(kind)) = (parcel.occupant, snapshot.housing_at(cell)) {
            facts.push(t!("lot.suits", n = kind.slots));
        }
    }
    if let (None, Some(kind), true) = (parcel.occupant, kind, parcel.reachable) {
        let decision = match kind {
            Kind::Homes => snapshot.developer_decision(owner),
            Kind::Shops => snapshot.business_decision(owner, Sector::Commerce),
            Kind::Industry => snapshot.business_decision(owner, Sector::Industry),
        };
        facts.push(zone_status(kind, decision).0.into());
    }
    Lot { cell, owner, facts }
}

/// What a building is, then its crew or its age.
fn structure(s: &simulation::Structure, now: Tick) -> Vec<String> {
    let opened = |at: Tick| t!("lot.opened", date = date(at));
    match s.state {
        StructureState::UnderConstruction {
            started_at,
            finish_at,
            workers,
        } => {
            let done = now.get().saturating_sub(started_at.get());
            let progress = progress(done, finish_at.get() - started_at.get());
            vec![
                t!("lot.building", progress = progress),
                t!("lot.crew", n = workers),
            ]
        }
        StructureState::Completed {
            completed_at,
            slots,
        } => vec![
            t!("lot.homes", n = slots),
            match s.id {
                StructureId::Opening(_) => t!("lot.from_start").into(),
                StructureId::Request(_) => t!("lot.built", date = date(completed_at)),
            },
        ],
        StructureState::Workplace { jobs } => {
            vec![t!("lot.workplace", n = jobs), t!("lot.from_start").into()]
        }
        StructureState::Firm {
            sector,
            completed_at,
            jobs,
        } => vec![
            match sector {
                Sector::Commerce => t!("lot.shops", n = jobs),
                Sector::Industry => t!("lot.industry", n = jobs),
            },
            opened(completed_at),
        ],
        StructureState::Clinic {
            service,
            completed_at,
            capacity,
        } => vec![
            match service {
                Service::Clinic => t!("lot.clinic", n = capacity),
                Service::Hospital => t!("lot.hospital", n = capacity),
            },
            opened(completed_at),
        ],
    }
}

/// One line for logs and captures, always in English.
pub fn describe(snapshot: &Snapshot, cell: Cell) -> String {
    lang::with(Lang::English, || technical(snapshot, cell))
}

fn technical(snapshot: &Snapshot, cell: Cell) -> String {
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
        CellUse::Road(kind) => text.push_str(&format!(" | road, {kind:?}")),
        CellUse::RoadWorks(kind) => {
            text.push_str(&format!(" | road under construction, {kind:?}"));
        }
        CellUse::Widening { from, to } => {
            text.push_str(&format!(" | road, {from:?} widened to {to:?}"));
        }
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
                    match sector {
                        Sector::Commerce => "commerce",
                        Sector::Industry => "industry",
                    },
                    completed_at.get()
                ),
                StructureState::Clinic {
                    service,
                    completed_at,
                    capacity,
                } => format!(
                    " | {} opened at tick {} | serves {capacity} residents | {id}",
                    match service {
                        Service::Clinic => "clinic",
                        Service::Hospital => "hospital",
                    },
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
            let why = match reason {
                Rejection::AlreadyPending => "already building a project",
                Rejection::Cooldown => "cooling down after the last completion",
                Rejection::NoEligibleSite => "no eligible site left",
                other => rejection_text(other),
            };
            text.push_str(&format!(" | developer waiting: {why}"));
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
        for (x, z, homes) in [(84, 84, 20), (220, 60, 2)] {
            let facts = lot(&s, Cell::new(x, z).unwrap()).facts;
            let line = format!("Suits a building of {homes} homes");
            assert!(facts.contains(&line), "{facts:?}");
        }
        // A street suits none.
        let street = lot(&s, Cell::new(80, 98).unwrap()).facts;
        assert_eq!(street, ["Two-lane street"]);
        // Nor does what nobody can build on, which says why instead.
        for (x, z, why) in [
            (2, 2, "Water"),
            (200, 200, "Mountainside, too steep to build on"),
        ] {
            assert_eq!(lot(&s, Cell::new(x, z).unwrap()).facts, [why]);
        }
    }
}
