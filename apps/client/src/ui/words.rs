//! Facts, requests and names in a player's words.
use crate::{
    format::{date, grouped},
    governor,
    host::{PlayerRequest, Status},
    lang::{self, Lang, t},
    saves::Slot,
    tools,
};
use game_core::{
    commands::{Command, Fact, Rejection, Sector, Service, Store, Tax, Work, Zone},
    grid::{Cell, Density},
    road::RoadKind,
    view::Component,
};
use simulation::Unlock;

pub fn fact_text(fact: &Fact) -> String {
    let money = |v: u64| grouped(v);
    match *fact {
        Fact::AdministrationPaid { amount_minor } => {
            t!("event.administration", amount = amount_minor)
        }
        Fact::PermitFeeScheduled {
            new_minor,
            effective_at,
            ..
        } => scheduled(t!("housing.fee"), money(new_minor), date(effective_at)),
        Fact::PermitFeeActivated { new_minor, .. } => active(t!("housing.fee"), money(new_minor)),
        Fact::HousingStarted { cell, workers, .. } => {
            let (x, z) = cell.coordinates();
            t!("event.homes_started", x = x, z = z, n = workers)
        }
        Fact::HousingCompleted {
            cell,
            slots,
            unmet_households,
            ..
        } => {
            let (x, z) = cell.coordinates();
            let homes = t!("event.homes_completed", x = x, z = z, n = slots);
            match unmet_households {
                0 => homes,
                n => t!("event.homes_wanted", homes = homes, n = n),
            }
        }
        Fact::HousingUpgraded {
            cell,
            new_level,
            pay_minor,
            ..
        } => {
            let (x, z) = cell.coordinates();
            t!(
                "event.homes_upgraded",
                x = x,
                z = z,
                level = u32::from(new_level),
                pay = grouped(pay_minor)
            )
        }
        Fact::HousingRedeveloped {
            cell,
            old_slots,
            new_slots,
        } => {
            let (x, z) = cell.coordinates();
            t!(
                "event.homes_redeveloped",
                x = x,
                z = z,
                old = old_slots,
                new = new_slots
            )
        }
        Fact::TownFounded { .. } => t!("event.founded").into(),
        Fact::RoadBuilt { kind, metres, .. } => {
            t!("event.road_built", road = road_name(kind), n = metres)
        }
        Fact::RoadChanged { kind, metres, .. } => {
            t!("event.road_changed", road = road_name(kind), n = metres)
        }
        Fact::RoadRemoved { metres } => t!("event.road_removed", n = metres),
        Fact::Demolished { homes, jobs, .. } => match (homes, jobs) {
            (0, 0) => t!("event.demolished").into(),
            (0, n) => t!("event.demolished_jobs", n = n),
            (n, _) => t!("event.demolished_homes", n = n),
        },
        Fact::WorkplaceStarted {
            sector, finish_at, ..
        } => match sector {
            Sector::Commerce => t!("event.shops_started", date = date(finish_at)),
            Sector::Industry => t!("event.industry_started", date = date(finish_at)),
        },
        Fact::WorkplaceCompleted { sector, jobs, .. } => match sector {
            Sector::Commerce => t!("event.shops_opened", n = jobs),
            Sector::Industry => t!("event.industry_opened", n = jobs),
        },
        Fact::ShopsReplaced { shops, .. } => t!("event.shops_replaced", n = shops),
        Fact::MaterialImported {
            from,
            units,
            amount_minor,
        } => t!(
            "event.imported",
            units = units,
            nation = from.get(),
            amount = amount_minor
        ),
        Fact::WorksStarted {
            work, finish_at, ..
        } => t!(
            "event.works_started",
            work = work_name(work),
            date = date(finish_at)
        ),
        Fact::WorksCompleted { work, .. } => t!("event.works_completed", work = work_name(work)),
        Fact::TaxRateScheduled {
            tax,
            new_ppm,
            effective_at,
            ..
        } => scheduled(tax_name(tax), percent(new_ppm), date(effective_at)),
        Fact::TaxRateActivated { tax, new_ppm, .. } => active(tax_name(tax), percent(new_ppm)),
        Fact::RelocationGrantScheduled {
            new_minor,
            effective_at,
            ..
        } => scheduled(t!("grant.heading"), money(new_minor), date(effective_at)),
        Fact::RelocationGrantActivated { new_minor, .. } => {
            active(t!("grant.heading"), money(new_minor))
        }
        Fact::Borrowed {
            amount_minor,
            debt_minor,
        } => t!("event.borrowed", amount = amount_minor, debt = debt_minor),
        Fact::Repaid {
            amount_minor,
            debt_minor,
        } => t!("event.repaid", amount = amount_minor, debt = debt_minor),
        Fact::ZoneChanged { zone, squares, .. } => match zone {
            Zone::Unzoned => t!("event.unzoned", n = squares),
            zone => t!("event.zoned", zone = zone_name(zone), n = squares),
        },
    }
}

fn scheduled(what: &str, value: String, date: String) -> String {
    t!("event.scheduled", what = what, value = value, date = date)
}

fn active(what: &str, value: String) -> String {
    t!("event.active", what = what, value = value)
}

/// One line for the list of orders.
pub fn command_text(command: &Command) -> String {
    let between = |[a, b]: [Cell; 2], cells: u64| {
        let ((x1, z1), (x2, z2)) = (a.coordinates(), b.coordinates());
        t!("order.area", x1 = x1, z1 = z1, x2 = x2, z2 = z2, n = cells)
    };
    match *command {
        Command::SetPermitFee { fee_minor, .. } => t!("order.fee", amount = fee_minor),
        Command::ProposeHousing { cell, .. } => {
            let (x, z) = cell.coordinates();
            t!("order.homes", x = x, z = z)
        }
        Command::BuildRoad { kind, .. } => t!("order.road", road = road_name(kind)),
        Command::ChangeRoad {
            kind, turn: false, ..
        } => t!("order.change_road", road = road_name(kind)),
        Command::ChangeRoad { turn: true, .. } => t!("order.turn_road").into(),
        Command::Demolish { .. } => t!("order.demolish").into(),
        Command::FoundTown { .. } => t!("order.found").into(),
        Command::RemoveRoad { .. } => t!("order.remove_road").into(),
        Command::SetTaxRate { tax, rate_ppm, .. } => {
            t!("order.tax", tax = tax_name(tax), rate = percent(rate_ppm))
        }
        Command::Borrow { amount_minor, .. } => t!("order.borrow", amount = amount_minor),
        Command::Repay { amount_minor, .. } => t!("order.repay", amount = amount_minor),
        Command::ProposeWorkplace { cell, sector, .. } => {
            let (x, z) = cell.coordinates();
            match sector {
                Sector::Commerce => t!("order.shops", x = x, z = z),
                Sector::Industry => t!("order.industry", x = x, z = z),
            }
        }
        Command::BuildService { service, cell, .. } => work_name(Work::Service { service, cell }),
        Command::BuildStore { store, .. } => t!("order.store", store = store_name(store)),
        Command::SetRelocationGrant { grant_minor, .. } => {
            t!("order.grant", amount = grant_minor)
        }
        Command::SetZone { lots, zone, .. } => {
            let area = between(lots.bounds(), lots.tiles().len() as u64 / 4);
            match zone {
                Zone::Unzoned => t!("order.unzone", area = area),
                zone => t!("order.zone", zone = zone_name(zone), area = area),
            }
        }
    }
}

/// An order that cannot be, and why.
pub fn refusal_text(command: &Command, reason: Rejection) -> String {
    let answer = t!("answer.refused", why = governor::rejection_text(reason));
    t!(
        "records.line",
        order = command_text(command),
        answer = answer
    )
}

/// An order and what became of it.
pub fn request_text(r: &PlayerRequest) -> String {
    let answer = match r.status {
        Status::Queued => t!("answer.queued", date = date(r.execute_at)),
        Status::Applied => t!(
            "answer.accepted",
            date = r.resolved_at.map_or_else(String::new, date)
        ),
        Status::Refused(reason) | Status::Rejected(reason) => {
            return refusal_text(&r.command, reason);
        }
    };
    t!(
        "records.line",
        order = command_text(&r.command),
        answer = answer
    )
}

pub fn tax_name(tax: Tax) -> &'static str {
    match tax {
        Tax::Income => t!("tax.income"),
        Tax::Property => t!("tax.property"),
    }
}

pub fn score_name(component: Component) -> &'static str {
    match component {
        Component::Homes => t!("score.homes"),
        Component::Jobs => t!("score.jobs"),
        Component::Income => t!("score.income"),
        Component::Finances => t!("score.finances"),
    }
}

pub fn unlock_name(what: Unlock) -> &'static str {
    match what {
        Unlock::Hospital => t!("unlock.hospital"),
        Unlock::RelocationGrant => t!("unlock.grant"),
        Unlock::MediumHomes => t!("unlock.medium_homes"),
        Unlock::HighHomes => t!("unlock.high_homes"),
        Unlock::Offices => t!("unlock.offices"),
    }
}

/// A milestone, which the scenario names in English.
pub fn goal_name(name: &str) -> &str {
    let key = name.to_lowercase().replace(' ', "_");
    lang::find(&format!("milestone.{key}")).unwrap_or(name)
}

pub fn work_name(work: Work) -> String {
    match work {
        Work::Service { service, cell } => {
            let (x, z) = cell.coordinates();
            match service {
                Service::Clinic => t!("works.clinic", x = x, z = z),
                Service::Hospital => t!("works.hospital", x = x, z = z),
            }
        }
        Work::Store { store, cell } => {
            let (x, z) = cell.coordinates();
            t!("works.store", store = store_name(store), x = x, z = z)
        }
    }
}

pub fn store_name(store: Store) -> &'static str {
    match store {
        Store::Walkup => t!("store.walkup"),
        Store::Showroom => t!("store.showroom"),
        Store::Parade => t!("store.parade"),
        Store::Terraces => t!("store.terraces"),
        Store::Department => t!("store.department"),
        Store::Rotunda => t!("store.rotunda"),
        Store::Arcade => t!("store.arcade"),
        Store::Mall => t!("store.mall"),
    }
}

/// Shorter, for a tile.
pub fn store_tile(store: Store) -> &'static str {
    match store {
        Store::Walkup => t!("store.walkup_tile"),
        Store::Showroom => t!("store.showroom_tile"),
        Store::Parade => t!("store.parade_tile"),
        Store::Terraces => t!("store.terraces_tile"),
        Store::Department => t!("store.department_tile"),
        Store::Rotunda => t!("store.rotunda_tile"),
        Store::Arcade => t!("store.arcade_tile"),
        Store::Mall => t!("store.mall_tile"),
    }
}

pub fn store_note(store: Store) -> &'static str {
    match store {
        Store::Walkup => t!("store.walkup_note"),
        Store::Showroom => t!("store.showroom_note"),
        Store::Parade => t!("store.parade_note"),
        Store::Terraces => t!("store.terraces_note"),
        Store::Department => t!("store.department_note"),
        Store::Rotunda => t!("store.rotunda_note"),
        Store::Arcade => t!("store.arcade_note"),
        Store::Mall => t!("store.mall_note"),
    }
}

pub fn road_name(kind: RoadKind) -> &'static str {
    match kind {
        RoadKind::Path => t!("road.path"),
        RoadKind::Track => t!("road.track"),
        RoadKind::Lane => t!("road.lane"),
        RoadKind::Street => t!("road.street"),
        RoadKind::OneWay => t!("road.one_way"),
        RoadKind::Green => t!("road.green"),
        RoadKind::Market => t!("road.market"),
        RoadKind::Avenue => t!("road.avenue"),
        RoadKind::OneWayAvenue => t!("road.one_way_avenue"),
        RoadKind::BusAvenue => t!("road.bus_avenue"),
        RoadKind::ParkAvenue => t!("road.park_avenue"),
        RoadKind::Boulevard => t!("road.boulevard"),
        RoadKind::Expressway => t!("road.expressway"),
        RoadKind::Carriageway => t!("road.carriageway"),
        RoadKind::Ramp => t!("road.ramp"),
    }
}

/// What goes up in a zone.
pub fn zone_name(zone: Zone) -> &'static str {
    match zone {
        Zone::Residential(Density::Low) => t!("zone.low"),
        Zone::Residential(Density::Medium) => t!("zone.medium"),
        Zone::Residential(Density::High) => t!("zone.high"),
        Zone::Mixed => t!("zone.mixed"),
        Zone::Commercial => t!("zone.shops"),
        Zone::Offices => t!("zone.offices"),
        Zone::Industrial => t!("zone.industry"),
        Zone::Park => t!("zone.park"),
        Zone::Unzoned => t!("zone.none"),
    }
}

pub fn tool_name(tool: tools::Tool) -> &'static str {
    use tools::Tool;
    match tool {
        Tool::Road(kind) => road_name(kind),
        Tool::Bulldoze => t!("tool.bulldoze"),
        Tool::Zone(zone) => zone_name(zone),
        Tool::Store(store) => store_name(store),
        Tool::Service(Service::Clinic) => t!("tool.clinic"),
        Tool::Service(Service::Hospital) => t!("tool.hospital"),
    }
}

/// Parts per million as a percentage with two decimals.
pub fn percent(ppm: u64) -> String {
    format!("{}.{:02}%", ppm / 10_000, ppm % 10_000 / 100)
}

/// `3 of 5`.
pub fn part_of(part: u64, whole: u64) -> String {
    t!("amount.of", part = part, whole = whole)
}

pub fn paid(paid: u64, due: u64) -> String {
    if paid == due {
        grouped(paid)
    } else {
        part_of(paid, due)
    }
}

pub fn slot_text(number: usize, slot: &Slot) -> String {
    match slot {
        Slot::Empty => t!("slot.empty", number = number),
        Slot::Saved { nation, at } => t!(
            "slot.saved",
            number = number,
            nation = nation.get(),
            date = date(*at)
        ),
        Slot::Unreadable(_) => t!("slot.unreadable", number = number),
    }
}

pub fn locked_text(name: &str, residents: u64) -> String {
    t!("goal.locked", goal = goal_name(name), residents = residents)
}

/// A rank inside a sentence: `1st`, `2nd`, `3rd`, `4th` in English.
pub fn place(n: u32) -> String {
    match lang::current() {
        Lang::English => {
            let suffix = match (n % 100, n % 10) {
                (11..=13, _) => "th",
                (_, 1) => "st",
                (_, 2) => "nd",
                (_, 3) => "rd",
                _ => "th",
            };
            format!("{n}{suffix}")
        }
        // The sentence says that it is a rank.
        Lang::Thai => n.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::{NationId, lots::Lots};

    #[test]
    fn ranks_read_naturally() {
        let ranks: Vec<_> = [1, 2, 3, 4, 11, 12, 21].map(place).into();
        assert_eq!(ranks, ["1st", "2nd", "3rd", "4th", "11th", "12th", "21st"]);
        assert_eq!(lang::with(Lang::Thai, || place(2)), "2");
    }

    #[test]
    fn an_order_reads_the_same_in_each_language() {
        let c = |x, z| Cell::new(x, z).unwrap();
        let zone = Command::SetZone {
            nation: NationId::new(1).unwrap(),
            lots: Lots::between(c(10, 10), c(10, 30)).unwrap(),
            zone: Zone::Commercial,
        };
        assert_eq!(
            command_text(&zone),
            "Zone (10, 10)–(10, 30), 84 squares: Shops"
        );
        lang::with(Lang::Thai, || {
            let says = command_text(&zone);
            assert_eq!(says, "กำหนดเขตร้านค้า (10, 10)–(10, 30) รวม 84 ช่อง");
            assert_eq!(goal_name("City"), "นคร");
            assert_eq!(goal_name("Unheard of"), "Unheard of");
        });
    }
}
