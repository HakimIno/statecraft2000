//! Organic residential evolution (Lv.1 -> Lv.2 -> Lv.3) and market
//! redevelopment of older buildings when land value or zoning rises.
use game_core::{
    NationId,
    commands::{ActorId, Command, Fact, Rejection, Request, Service, Zone},
    grid::{Cell, Density},
    lots::Lots,
    net::middle,
    road::{Course, RoadKind},
};
use simulation::{NEW_CITY_SCENARIO, Simulation, StructureState};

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

#[test]
fn starter_homes_evolve_organically_from_level_1_to_level_3_with_conserved_cash() {
    let scenario = unlocked_scenario();
    let mut sim = Simulation::from_toml(&scenario, None).unwrap();
    let initial_cash = total_cash(&sim.snapshot());
    order(
        &mut sim,
        Command::FoundTown {
            nation: home(),
            at: c(TOWN.0, TOWN.1),
        },
    )
    .unwrap();
    // Lay a pioneer residential street away from jobs -> homes start at Lv.1.
    street(&mut sim, END, (32, 102));
    zone(&mut sim, (31, 88), (33, 102), LOW);

    let mut reached_l1 = false;
    while sim.snapshot().tick().get() < 700 {
        sim.step().unwrap();
        assert_eq!(total_cash(&sim.snapshot()), initial_cash);
        let s = sim.snapshot();
        if s.nation(home())
            .unwrap()
            .buildings
            .iter()
            .any(|b| b.level == 1)
        {
            reached_l1 = true;
        }
    }
    assert!(reached_l1, "pioneer homes should start at Lv.1");
    let s = sim.snapshot();
    assert!(
        s.nation(home())
            .unwrap()
            .buildings
            .iter()
            .all(|b| b.level == 1),
        "without jobs/parks/clinics, pioneer homes stay Lv.1"
    );

    // Now add shops, parks and a clinic so local land value climbs above Lv.2 and Lv.3.
    street(&mut sim, END, (42, 85));
    zone(&mut sim, (25, 83), (33, 87), Zone::Commercial);
    zone(&mut sim, (34, 88), (38, 102), Zone::Park);
    order(
        &mut sim,
        Command::BuildService {
            nation: home(),
            service: Service::Clinic,
            cell: c(36, 86),
        },
    )
    .unwrap();

    let mut upgrades_to_2 = 0u32;
    let mut upgrades_to_3 = 0u32;
    while sim.snapshot().tick().get() < 6_500 {
        sim.step().unwrap();
        for ev in sim.events() {
            if let Fact::HousingUpgraded {
                old_level,
                new_level,
                added_slots,
                ..
            } = ev.fact
            {
                assert_eq!(new_level, old_level + 1);
                assert_eq!(added_slots, 1);
                if new_level == 2 {
                    upgrades_to_2 += 1;
                } else if new_level == 3 {
                    upgrades_to_3 += 1;
                }
            }
        }
        assert_eq!(
            total_cash(&sim.snapshot()),
            initial_cash,
            "cash must stay conserved at tick {}",
            sim.snapshot().tick().get()
        );
    }

    assert!(upgrades_to_2 > 0, "homes should evolve from Lv.1 to Lv.2");
    assert!(
        upgrades_to_3 > 0,
        "prime homes should evolve from Lv.2 to Lv.3"
    );

    let s = sim.snapshot();
    let n = s.nation(home()).unwrap();
    let l3 = n
        .buildings
        .iter()
        .find(|b| b.level == 3)
        .expect("at least one Lv.3 home");
    assert!(l3.slots >= 4, "upgraded Lv.3 home adds slots: {l3:?}");
    let parcel = s.world_view().parcel(l3.cell);
    assert!(matches!(
        parcel.occupant.unwrap().state,
        StructureState::Completed { level: 3, .. }
    ));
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
    refuses("level2_value_ppm = 890000", "level2_value_ppm = 0");
    refuses("level2_value_ppm = 890000", "level2_value_ppm = 1020000");
    refuses("min_age_ticks = 300", "min_age_ticks = 0");
    refuses("max_upgrades_per_month = 4", "max_upgrades_per_month = 0");
}
