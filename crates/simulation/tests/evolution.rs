//! Houses that get better as their people earn more, and older buildings that make
//! way for larger ones when land value or zoning rises.
use game_core::{
    NationId,
    commands::{ActorId, Command, Fact, Rejection, Request, Service, Tax, Zone},
    grid::{Cell, Density},
    lots::Lots,
    net::middle,
    road::{Course, RoadKind},
};
use simulation::{
    Building, EvolutionRules, Lack, NEW_CITY_SCENARIO, Simulation, StructureState, TOP_LEVEL,
};

const LOW: Zone = Zone::Residential(Density::Low);
const MEDIUM: Zone = Zone::Residential(Density::Medium);
const TOWN: (u32, u32) = (24, 85);
const END: (u32, u32) = (32, 85);

fn c(x: u32, z: u32) -> Cell {
    Cell::new(x, z).unwrap()
}

fn home() -> NationId {
    NationId::new(1).unwrap()
}

fn order(sim: &mut Simulation, command: Command) -> Result<(), Rejection> {
    let governor = ActorId(101.try_into().unwrap());
    let sequence = sim.next_sequence(governor).unwrap();
    let request = Request {
        sequence,
        execute_at: sim.snapshot().tick().next().unwrap(),
        command,
    };
    sim.submit(governor, request).unwrap();
    sim.step().unwrap();
    sim.receipt(governor, sequence).unwrap().outcome
}

fn zone(sim: &mut Simulation, from: (u32, u32), to: (u32, u32), zone: Zone) {
    let lots = Lots::between(c(from.0, from.1), c(to.0, to.1)).unwrap();
    let nation = home();
    order(sim, Command::SetZone { nation, lots, zone }).unwrap();
}

fn street(sim: &mut Simulation, from: (u32, u32), to: (u32, u32)) {
    let [a, b] = [from, to].map(|(x, z)| middle(c(x, z)));
    let course = Course::straight(a, b).unwrap();
    order(
        sim,
        Command::BuildRoad {
            nation: home(),
            course,
            kind: RoadKind::Street,
        },
    )
    .unwrap();
}

fn unlocked_scenario() -> String {
    let mut text = NEW_CITY_SCENARIO.to_owned();
    let from = text.find("[[milestones]]").unwrap();
    let to = text.find("[par]").unwrap();
    text.replace_range(from..to, "");
    text
}

/// Total nation cash across every closed account plus in-flight escrows.
fn total_cash(s: &simulation::Snapshot) -> u64 {
    s.nations()
        .iter()
        .map(|&id| {
            let n = s.nation(id).unwrap();
            let b = n.budget.unwrap();
            let wages: u64 = n
                .projects
                .iter()
                .map(|p| p.escrow.wages_minor)
                .chain(n.business_projects.iter().map(|p| p.escrow.wages_minor))
                .chain(n.public_projects.iter().map(|p| p.escrow.wages_minor))
                .sum();
            n.treasury_minor
                + n.administration_minor
                + n.developer_minor
                + n.supplier_minor
                + n.households_minor
                + b.employers_minor
                + b.creditors_minor
                + wages
        })
        .sum()
}

/// A town with a street of houses, shops, offices, a park and a clinic. Offices only
/// where told.
fn town(text: &str, offices: bool) -> Simulation {
    let mut sim = Simulation::from_toml(text, None).unwrap();
    let (nation, at) = (home(), c(TOWN.0, TOWN.1));
    order(&mut sim, Command::FoundTown { nation, at }).unwrap();
    street(&mut sim, END, (32, 102));
    zone(&mut sim, (31, 88), (33, 102), LOW);
    street(&mut sim, END, (42, 85));
    zone(&mut sim, (25, 83), (33, 87), Zone::Commercial);
    let east = if offices {
        Zone::Offices
    } else {
        Zone::Commercial
    };
    zone(&mut sim, (38, 83), (42, 87), east);
    zone(&mut sim, (34, 90), (38, 102), Zone::Park);
    let (service, cell) = (Service::Clinic, c(36, 86));
    let clinic = Command::BuildService {
        nation,
        service,
        cell,
    };
    order(&mut sim, clinic).unwrap();
    sim
}

/// Every upgrade up to a tick: from which level, and the pay that led to it. Money
/// is only ever moved.
fn upgrades_until(sim: &mut Simulation, tick: u64) -> Vec<(u8, u64)> {
    let cash = total_cash(&sim.snapshot());
    let mut out = Vec::new();
    while sim.snapshot().tick().get() < tick {
        sim.step().unwrap();
        for ev in sim.events() {
            if let Fact::HousingUpgraded {
                old_level,
                new_level,
                pay_minor,
                cost_minor,
                ..
            } = ev.fact
            {
                assert_eq!(new_level, old_level + 1);
                assert!(cost_minor > 0);
                out.push((old_level, pay_minor));
            }
        }
        assert_eq!(total_cash(&sim.snapshot()), cash);
    }
    out
}

fn steps(sim: &Simulation) -> EvolutionRules {
    sim.snapshot().evolution_rules().copied().unwrap()
}

#[test]
fn houses_grow_to_the_top_as_their_people_find_work_in_offices() {
    // Land as dear as the highest level asks for needs a larger town than this one.
    let text = unlocked_scenario();
    let dear = "value_ppm = 1250000";
    assert!(text.contains(dear));
    let mut sim = town(&text.replace(dear, "value_ppm = 1100000"), true);
    let rules = steps(&sim);
    let mut begun = Vec::new();
    while sim.snapshot().tick().get() < 1_200 {
        sim.step().unwrap();
        let s = sim.snapshot();
        let homes = s.nation(home()).unwrap().buildings.iter();
        begun.extend(homes.filter(|b| b.completed_at == s.tick()).copied());
    }
    assert!(!begun.is_empty());
    assert!(begun.iter().all(|b| b.level == 1), "every house begins low");

    let slots = |s: &simulation::Snapshot| -> u32 {
        let n = s.nation(home()).unwrap();
        n.buildings.iter().map(|b| b.slots).sum()
    };
    let all = upgrades_until(&mut sim, 40_000);
    for from in 1..TOP_LEVEL {
        assert!(all.iter().any(|&(old, _)| old == from), "none from {from}");
    }
    for &(old, pay) in &all {
        assert!(pay >= rules.after(old).unwrap().pay_minor, "{old} at {pay}");
    }

    let s = sim.snapshot();
    let n = s.nation(home()).unwrap();
    assert!(n.office_jobs() > 0);
    assert_eq!(
        slots(&s),
        n.housing_slots,
        "a better house has no more homes"
    );
    let best = n.buildings.iter().find(|b| b.level == TOP_LEVEL).unwrap();
    assert!(best.is_house() && best.living.savings_minor == 0);
    let state = s.world_view().parcel(best.cell).occupant.unwrap().state;
    let StructureState::Completed { level, .. } = state else {
        panic!("{state:?}")
    };
    assert_eq!(level, TOP_LEVEL);
    assert_eq!(s.outlook(best.cell).unwrap().next, None);
}

/// Detached houses stay where they are while the land around grows dear enough for rows,
/// and rows for apartments only.
#[test]
fn no_house_makes_way_for_a_row_of_houses() {
    let mut sim = town(&unlocked_scenario(), true);
    let mut detached = Vec::new();
    for month in 1..=100 {
        while sim.snapshot().tick().get() < month * 300 {
            sim.step().unwrap();
            for ev in sim.events() {
                assert!(
                    !matches!(ev.fact, Fact::HousingRedeveloped { .. }),
                    "{:?}",
                    ev.fact
                );
            }
        }
        let s = sim.snapshot();
        let n = s.nation(home()).unwrap();
        for &cell in &detached {
            assert_eq!(n.buildings.at(cell).map(|b| b.slots), Some(2), "{cell:?}");
        }
        let pairs = n.buildings.iter().filter(|b| b.slots == 2);
        detached = pairs.map(|b| b.cell).collect();
    }
    let s = sim.snapshot();
    let dear = |&&cell: &&Cell| s.land_value(cell).unwrap().value_ppm >= 1_000_000;
    assert!(
        detached.iter().filter(dear).count() > 0,
        "none of {} detached houses stands on land for rows",
        detached.len()
    );
}

/// Shops alone keep people at work, but no higher than what a shop pays for.
#[test]
fn without_offices_houses_wait_for_better_pay() {
    let mut sim = town(&unlocked_scenario(), false);
    let all = upgrades_until(&mut sim, 25_000);
    assert!(all.iter().any(|&(old, _)| old == 2), "{all:?}");
    let s = sim.snapshot();
    let n = s.nation(home()).unwrap();
    assert_eq!(n.office_jobs(), 0);
    let houses = || n.buildings.iter().filter(|b| b.is_house());
    assert!(houses().all(|b| b.level <= 3));
    let lacks = |b: &Building| s.outlook(b.cell).unwrap().lacks();
    assert!(
        houses().any(|b| b.level == 3 && lacks(b) == Some(Lack::Pay)),
        "the panel says why"
    );
}

/// A high income tax takes away what a better house would cost.
#[test]
fn a_high_income_tax_keeps_houses_small() {
    let highest = |tax: u64| {
        let mut sim = town(&unlocked_scenario(), false);
        let nation = home();
        let (tax, rate_ppm) = (Tax::Income, tax);
        let order_tax = Command::SetTaxRate {
            nation,
            tax,
            rate_ppm,
        };
        order(&mut sim, order_tax).unwrap();
        upgrades_until(&mut sim, 12_000);
        let s = sim.snapshot();
        let n = s.nation(home()).unwrap();
        n.buildings.iter().map(|b| b.level).max().unwrap()
    };
    assert!(highest(350_000) < highest(0));
}

/// The people in all homes, and those at work, are never more than the nation has.
#[test]
fn homes_share_out_the_people_and_the_work_there_is() {
    let mut sim = town(&unlocked_scenario(), true);
    for month in 1..=100 {
        while sim.snapshot().tick().get() < month * 300 {
            sim.step().unwrap();
        }
        let s = sim.snapshot();
        let n = s.nation(home()).unwrap();
        let sum = |of: fn(&simulation::Living) -> u32| -> u32 {
            n.buildings.iter().map(|b| of(&b.living)).sum()
        };
        assert_eq!(sum(|l| l.households), n.households.min(n.housing_slots));
        assert!(sum(|l| l.workers) <= n.workers);
        assert!(sum(|l| l.employed) <= n.employment().employed());
        assert!(sum(|l| l.in_offices) <= n.office_jobs());
        for b in n.buildings.iter() {
            let l = b.living;
            assert!(l.households <= b.slots && l.employed <= l.workers);
            assert!(l.in_offices <= l.employed);
            // Employers who ran out of money pay nobody, whoever works for them.
            let paid = n.budget.unwrap().last_month.wages_paid > 0;
            assert_eq!(l.pay_minor > 0, l.employed > 0 && paid, "{l:?}");
        }
    }
}

#[test]
fn upzoned_built_neighbourhood_redevelops_and_replays_from_checkpoint() {
    let scenario = unlocked_scenario();
    let mut sim = Simulation::from_toml(&scenario, None).unwrap();
    order(
        &mut sim,
        Command::FoundTown {
            nation: home(),
            at: c(TOWN.0, TOWN.1),
        },
    )
    .unwrap();
    // Build a compact Low-density neighbourhood plus shops so demand and land value rise.
    street(&mut sim, END, (32, 95));
    zone(&mut sim, (31, 88), (33, 95), LOW);
    zone(&mut sim, (25, 83), (33, 87), Zone::Commercial);
    zone(&mut sim, (34, 88), (38, 95), Zone::Park);

    // Wait for initial low-density homes to complete and age past min_age_ticks.
    while sim.snapshot().tick().get() < 1_600 {
        sim.step().unwrap();
    }
    let before = sim.snapshot();
    let low_cells: Vec<Cell> = before
        .nation(home())
        .unwrap()
        .buildings
        .iter()
        .filter(|b| b.slots <= 6)
        .map(|b| b.cell)
        .collect();
    assert!(
        !low_cells.is_empty(),
        "initial low-density homes must exist"
    );

    // Upzone the ALREADY-BUILT residential strip directly to Medium density (no vacant Medium lots).
    zone(&mut sim, (31, 88), (33, 95), MEDIUM);
    // Add more shops/offices so housing demand & land value stay strong.
    street(&mut sim, (32, 85), (42, 85));
    zone(&mut sim, (34, 83), (42, 87), Zone::Commercial);

    let mut redeveloped = Vec::new();
    while sim.snapshot().tick().get() < 7_000 {
        sim.step().unwrap();
        for ev in sim.events() {
            if let Fact::HousingRedeveloped {
                cell,
                old_slots,
                new_slots,
            } = ev.fact
            {
                assert!(new_slots >= old_slots * 2);
                redeveloped.push((cell, old_slots, new_slots));
            }
        }
        if !redeveloped.is_empty() && sim.snapshot().tick().get() >= 3_500 {
            break;
        }
    }
    assert!(
        !redeveloped.is_empty(),
        "upzoned built homes should organically redevelop into larger buildings"
    );

    // Checkpoint roundtrip must reproduce identical post-redevelopment state.
    let saved = sim.checkpoint().unwrap();
    let resumed = Simulation::from_checkpoint(&scenario, &saved).unwrap();
    assert_eq!(resumed.snapshot(), sim.snapshot());
}

#[test]
fn invalid_evolution_rules_are_rejected() {
    let refuses = |from: &str, to: &str| {
        assert!(NEW_CITY_SCENARIO.contains(from), "missing {from}");
        let bad = NEW_CITY_SCENARIO.replacen(from, to, 1);
        let err = Simulation::from_toml(&bad, None).err().expect("must fail");
        assert!(err.contains("housing.evolution"), "{err}");
    };
    refuses("saving_ppm = 100000", "saving_ppm = 0");
    refuses("material_ppm = 500000", "material_ppm = 1000001");
    refuses("min_age_ticks = 300", "min_age_ticks = 0");
    refuses("pay_minor = 1400", "pay_minor = 800");
    refuses("value_ppm = 1100000, s", "value_ppm = 900000, s");
    refuses("savings_minor = 1200", "savings_minor = 0");
    let pay = "office_wage_minor = 1800";
    let less = NEW_CITY_SCENARIO.replacen(pay, "office_wage_minor = 900", 1);
    let err = Simulation::from_toml(&less, None).err().unwrap();
    assert!(err.contains("office_wage_minor"), "{err}");
}
