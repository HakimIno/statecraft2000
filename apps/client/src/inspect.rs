//! Parcel inspection text. Re-queried from each snapshot so a stale selection
//! always reports current state.
use crate::format::{date, grouped, progress};
use crate::governor::{Kind, rejection_text, zone_status};
use crate::lang::{self, Lang, t};
use crate::models::Country;
use crate::portraits::Picture;
use crate::ui::{road_name, store_name, wealth_name, zone_name};
use crate::zones;
use game_core::{
    NationId, Tick,
    commands::{Rejection, Sector, Service, Zone},
    grid::{Cell, CellUse},
};
use simulation::{
    DeveloperDecision, Ground, Lack, MOST_IN_A_HOUSE, Snapshot, StructureId, StructureState,
    TOP_LEVEL, Wealth,
};

/// What stands on a parcel. None where nothing does, and for the few old
/// offices that have no building model.
pub fn picture(snapshot: &Snapshot, cell: Cell) -> Option<Picture> {
    let parcel = snapshot.world_view().parcel(cell);
    match (parcel.occupant, parcel.planned) {
        (Some(s), _) if matches!(s.state, StructureState::UnderConstruction { .. }) => {
            Some(Picture::Site)
        }
        (Some(s), _) => crate::companies::look(&s).map(|l| Picture::Building(l.model)),
        (None, CellUse::Square) => {
            let own = Country::of(parcel.land.owner);
            Some(Picture::Building(crate::harbour::terminal(own)))
        }
        (None, plan) => plan.road().map(Picture::Road),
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
        Some(s) => {
            let mut facts = structure(&s, view.tick());
            facts.extend(people(snapshot, cell));
            facts
        }
        None if parcel.planned.is_paved() => Vec::new(),
        None if parcel.planned == CellUse::Square => harbour(snapshot, owner),
        None => vec![t!("lot.vacant").into()],
    };
    match snapshot.map().ground(cell) {
        Ground::Open => {}
        // A quay stands over water too.
        _ if parcel.planned == CellUse::Square => {}
        Ground::Water if parcel.planned.is_paved() => facts.push(t!("lot.bridge").into()),
        // Nothing is vacant about water or a mountainside.
        Ground::Water => facts = vec![t!("lot.water").into()],
        Ground::Steep => facts = vec![t!("lot.steep").into()],
        Ground::Reserved => facts.push(t!("lot.protected").into()),
    }
    if parcel.occupant.is_none() && !parcel.planned.is_public() {
        facts.extend(nature(snapshot, cell));
    }
    let zone = zones::zone_of(parcel.planned).filter(|&z| z != Zone::Unzoned);
    if let Some(zone) = zone {
        let name = t!("lot.zoned", zone = zone_name(zone));
        facts.push(match zone {
            Zone::Park => t!("lot.park").into(),
            _ if parcel.reachable => name,
            _ => t!("lot.no_road", zone = name),
        });
    }
    if let CellUse::Road(kind) = parcel.planned {
        facts.push(road_name(kind).into());
    }
    // Where homes could go, say what they would be worth and why.
    let homes = matches!(zone, None | Some(Zone::Residential(_) | Zone::Mixed));
    if parcel.land.buildable
        && homes
        && !parcel.planned.is_public()
        && let Some(v) = snapshot.land_value(cell)
    {
        facts.push(t!("lot.value", percent = v.value_ppm / 10_000));
        facts.push(t!("lot.jobs_near", n = v.jobs));
        if v.water {
            facts.push(t!("lot.water_near").into());
        }
        if v.park {
            facts.push(t!("lot.park_near").into());
        }
        if v.clinic {
            facts.push(t!("lot.clinic_near").into());
        }
        if v.industry {
            facts.push(t!("lot.industry_near").into());
        }
        match (parcel.occupant, snapshot.housing_at(cell)) {
            (None, Some(kind)) => facts.push(t!("lot.suits", n = kind.slots)),
            (None, None) if zone.is_some() => facts.push(t!("lot.too_cheap").into()),
            _ => {}
        }
    }
    let kind = zone.and_then(Kind::of);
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

/// What the ground holds by nature, where that is worth a word.
fn nature(snapshot: &Snapshot, cell: Cell) -> Vec<String> {
    const MUCH: u8 = 128;
    let nature = snapshot.nature();
    let mut facts = Vec::new();
    for (wealth, text) in [
        (Wealth::Forest, t!("lot.forest")),
        (Wealth::Soil, t!("lot.soil")),
        (Wealth::FreshWater, t!("lot.fresh_water")),
        (Wealth::Fish, t!("lot.fish")),
    ] {
        if nature.at(wealth, cell) >= MUCH {
            facts.push(text.into());
        }
    }
    if let Some(d) = nature.deposit(cell) {
        let what = wealth_name(Wealth::Deposit(d.resource));
        facts.push(t!("lot.deposit", what = what, units = d.units));
        let (quality, access) = (u32::from(d.quality), u32::from(d.access));
        facts.push(t!("lot.deposit_is", quality = quality, access = access));
    }
    facts
}

/// The harbour with the goals that made it grow.
fn harbour(snapshot: &Snapshot, owner: NationId) -> Vec<String> {
    let nation = snapshot.nation(owner);
    let Some((n, town)) = nation.and_then(|n| Some((n, n.founded?))) else {
        return Vec::new();
    };
    let since = t!("lot.founded", date = date(town.tick));
    let goals = t!("lot.harbour_grows", n = n.milestones.len());
    vec![t!("lot.harbour").into(), since, goals]
}

/// What the people of a home earn, and what keeps a house from its next level.
fn people(snapshot: &Snapshot, cell: Cell) -> Vec<String> {
    let Some(home) = snapshot.outlook(cell) else {
        return Vec::new();
    };
    let l = home.living;
    if l.households == 0 {
        return vec![t!("lot.nobody_home").into()];
    }
    let mut out = vec![
        t!("lot.household_pay", pay = grouped(l.pay_minor)),
        t!(
            "lot.at_work",
            employed = l.employed,
            workers = l.workers,
            offices = l.in_offices
        ),
    ];
    let Some(next) = home.next else {
        return out;
    };
    let level = u32::from(home.level) + 1;
    out.push(match home.lacks() {
        Some(Lack::Pay | Lack::People) => {
            t!("lot.next_pay", level = level, pay = grouped(next.pay_minor))
        }
        Some(Lack::Place) => {
            let percent = next.value_ppm.div_ceil(10_000);
            t!("lot.next_place", level = level, percent = percent)
        }
        Some(Lack::Savings) => {
            let percent = l.savings_minor * 100 / next.savings_minor;
            t!("lot.next_savings", level = level, percent = percent)
        }
        None => t!("lot.next_ready", level = level),
    });
    out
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
            level,
        } => {
            let mut out = vec![t!("lot.homes", n = slots)];
            if slots <= MOST_IN_A_HOUSE && matches!(s.id, StructureId::Request(_)) {
                let (level, top) = (u32::from(level), u32::from(TOP_LEVEL));
                out.push(t!("lot.level", level = level, top = top));
            }
            out.push(match s.id {
                StructureId::Opening(_) => t!("lot.from_start").into(),
                StructureId::Request(_) => t!("lot.built", date = date(completed_at)),
            });
            out
        }
        StructureState::Workplace { jobs } => {
            vec![t!("lot.workplace", n = jobs), t!("lot.from_start").into()]
        }
        StructureState::Firm {
            sector,
            completed_at,
            jobs,
            offices,
            store,
        } => vec![
            match (sector, store) {
                (Sector::Industry, _) => t!("lot.industry", n = jobs),
                (_, Some(store)) => t!("lot.store", store = store_name(store), n = jobs),
                _ if offices => t!("lot.offices", n = jobs),
                _ => t!("lot.shops", n = jobs),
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
        CellUse::Unzoned => {}
        CellUse::Square => text.push_str(" | harbour"),
        zone => {
            let road = if parcel.reachable { "" } else { ", no road" };
            text.push_str(&format!(" | zoned, {zone:?}{road}"));
        }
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
                    level,
                } => format!(
                    " | housing completed at tick {} | {slots} slots | level {level} | {id}",
                    completed_at.get()
                ),
                StructureState::Workplace { jobs } => format!(" | workplace | {jobs} jobs | {id}"),
                StructureState::Firm {
                    sector,
                    completed_at,
                    jobs,
                    offices,
                    store,
                } => format!(
                    " | {} workplace opened at tick {} | {jobs} jobs{} | {id}",
                    match sector {
                        Sector::Commerce if offices => "office",
                        Sector::Commerce => "commerce",
                        Sector::Industry => "industry",
                    },
                    completed_at.get(),
                    store.map_or(String::new(), |s| format!(" | {s:?}")),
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
    fn open_ground_says_what_it_holds() {
        let s = Simulation::from_toml(simulation::NEW_CITY_SCENARIO, None)
            .unwrap()
            .snapshot();
        let d = s.nature().deposits()[0];
        assert_eq!(d.resource, simulation::RESOURCES.named("stone").unwrap().id);
        let facts = lot(&s, d.at).facts;
        let units = crate::format::grouped(d.units);
        let says = [
            format!("Stone in the ground: {units} tonnes"),
            format!("Purity {}% · Easy to reach {}%", d.quality, d.access),
        ];
        assert!(says.iter().all(|line| facts.contains(line)), "{facts:?}");
        // Nothing is said of the harbour's quay or a street.
        let mut wooded = (0..1_000_000).step_by(997).filter_map(|i| {
            let cell = Cell::new(i % 1000, i / 1000)?;
            let thick = s.nature().at(Wealth::Forest, cell) >= 128;
            (thick && s.map().ground(cell) == Ground::Open).then_some(cell)
        });
        let facts = lot(&s, wooded.next().unwrap()).facts;
        assert!(facts.contains(&"Thick forest".to_owned()), "{facts:?}");
    }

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
            assert_eq!(lot(&s, Cell::new(x, z).unwrap()).facts[0], why);
        }
    }
}
