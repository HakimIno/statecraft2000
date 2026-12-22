use game_core::{
    NationId,
    commands::{ActorId, Command, Fact, Rejection, Request, Service, Work, Zone},
    grid::{Cell, CellUse},
};
use simulation::{BUDGET_INTERVAL, Simulation, Snapshot, StructureState, TERM_SCENARIO};

fn cell(x: u32, z: u32) -> Cell {
    Cell::new(x, z).unwrap()
}

fn home() -> NationId {
    NationId::new(1).unwrap()
}

fn governor() -> ActorId {
    ActorId(101.try_into().unwrap())
}

fn order(sim: &mut Simulation, command: Command) -> u64 {
    let sequence = sim.next_sequence(governor()).unwrap();
    let execute_at = sim.snapshot().tick().next().unwrap();
    let request = Request {
        sequence,
        execute_at,
        command,
    };
    sim.submit(governor(), request).unwrap();
    sequence
}

fn outcome(sim: &Simulation, sequence: u64) -> Result<(), Rejection> {
    sim.receipt(governor(), sequence).unwrap().outcome
}

fn run_to(sim: &mut Simulation, tick: u64) {
    while sim.snapshot().tick().get() < tick {
        sim.step().unwrap();
    }
}

fn clinic(x: u32, z: u32) -> Command {
    Command::BuildService {
        nation: home(),
        service: Service::Clinic,
        cell: cell(x, z),
    }
}

/// Every account on the map, including both kinds of escrow.
fn money(s: &Snapshot) -> u128 {
    s.nations()
        .iter()
        .map(|&id| {
            let n = s.nation(id).unwrap();
            let b = n.budget.unwrap();
            [
                n.treasury_minor,
                n.administration_minor,
                n.households_minor,
                n.developer_minor,
                n.supplier_minor,
                b.employers_minor,
                b.creditors_minor,
                n.projects.iter().map(|p| p.escrow.wages_minor).sum::<u64>(),
                n.public_project.map_or(0, |p| p.escrow.wages_minor),
                n.business_projects
                    .iter()
                    .map(|p| p.escrow.wages_minor)
                    .sum::<u64>(),
            ]
            .into_iter()
            .map(u128::from)
            .sum::<u128>()
        })
        .sum()
}

// (71, 120) touches the opening road at z = 119 and lies outside the town.
const SITE: (u32, u32) = (71, 120);

#[test]
fn a_clinic_is_funded_built_staffed_and_serves_residents() {
    let mut sim = Simulation::from_toml(TERM_SCENARIO, None).unwrap();
    let opening = money(&sim.snapshot());
    let before = sim.snapshot().nation(home()).unwrap().clone();
    let c = order(&mut sim, clinic(SITE.0, SITE.1));
    sim.step().unwrap();
    assert_eq!(outcome(&sim, c), Ok(()));
    let started = sim.snapshot().tick().get();
    let work = Work::Service {
        service: Service::Clinic,
        cell: cell(SITE.0, SITE.1),
    };
    let facts: Vec<_> = sim.events().iter().map(|e| e.fact).collect();
    assert_eq!(
        facts,
        [Fact::WorksStarted {
            work,
            materials_minor: 60 * 1500,
            wages_minor: 60_000,
            workers: 12,
            finish_at: game_core::Tick::ZERO.checked_add(started + 1800).unwrap(),
        }]
    );
    let s = sim.snapshot();
    let n = s.nation(home()).unwrap();
    assert_eq!(n.treasury_minor, before.treasury_minor - 150_000);
    assert_eq!(n.stock.units, before.stock.units - 60);
    assert_eq!(n.employment().construction, 12);
    let parcel = s.world_view().parcel(cell(SITE.0, SITE.1));
    assert!(matches!(
        parcel.occupant.map(|o| o.state),
        Some(StructureState::UnderConstruction { .. })
    ));
    // One public project at a time.
    let second = order(&mut sim, clinic(SITE.0 + 1, SITE.1));
    sim.step().unwrap();
    assert_eq!(outcome(&sim, second), Err(Rejection::AlreadyPending));

    let mut households_before = 0;
    while sim.snapshot().tick().get() < started + 1800 + 2 * BUDGET_INTERVAL.get() {
        sim.step().unwrap();
        let s = sim.snapshot();
        assert_eq!(money(&s), opening, "tick {}", s.tick().get());
        if s.tick().get() == started + 1800 {
            let facts: Vec<_> = sim.events().iter().map(|e| e.fact).collect();
            assert!(facts.contains(&Fact::WorksCompleted {
                work,
                wages_paid_minor: 60_000
            }));
            households_before = s.nation(home()).unwrap().households_minor;
        }
    }
    let s = sim.snapshot();
    let n = s.nation(home()).unwrap();
    assert!(n.public_project.is_none());
    assert_eq!(n.clinics.len(), 1);
    assert_eq!(
        n.employment().construction,
        n.projects.iter().map(|p| p.workers).sum::<u32>()
            + n.business_projects.iter().map(|p| p.workers).sum::<u32>()
    );
    let expected = 3000 * 1_000_000 / u64::from(n.residents);
    assert_eq!(n.coverage_ppm(), expected);
    let m = n.budget.unwrap().last_month;
    assert_eq!((m.staff_due, m.staff_paid), (80_000, 80_000));
    assert!(households_before > 0);
    let view = &s.view_for(None).nations[0];
    assert_eq!((view.clinics, view.coverage_ppm), (1, expected));
    assert!(matches!(
        s.world_view()
            .parcel(cell(SITE.0, SITE.1))
            .occupant
            .map(|o| o.state),
        Some(StructureState::Clinic { capacity: 3000, .. })
    ));
}

#[test]
fn clinics_lower_deaths_and_stop_serving_in_a_crisis() {
    let mut plain = Simulation::from_toml(TERM_SCENARIO, None).unwrap();
    let mut served = Simulation::from_toml(TERM_SCENARIO, None).unwrap();
    order(&mut served, clinic(SITE.0, SITE.1));
    let end = 3653 * 3;
    run_to(&mut plain, end);
    run_to(&mut served, end);
    let deaths = |sim: &Simulation| {
        let s = sim.snapshot();
        s.nation(home()).unwrap().demography.unwrap().vital.deaths
    };
    assert!(
        deaths(&served) < deaths(&plain),
        "{} vs {}",
        deaths(&served),
        deaths(&plain)
    );
    // In a crisis the clinic still stands but serves nobody.
    let mut s = served.snapshot().nation(home()).unwrap().clone();
    assert!(s.coverage_ppm() > 0);
    if let Some(b) = &mut s.budget {
        b.crisis_months = 1;
    }
    assert_eq!(s.coverage_ppm(), 0);
}

#[test]
fn clinic_sites_must_be_vacant_reachable_and_owned() {
    let mut sim = Simulation::from_toml(TERM_SCENARIO, None).unwrap();
    let road = order(
        &mut sim,
        Command::BuildRoad {
            nation: home(),
            min: cell(70, 120),
            max: cell(70, 124),
        },
    );
    sim.step().unwrap();
    assert_eq!(outcome(&sim, road), Ok(()));
    // The road crew holds the only public project slot until it finishes.
    let busy = order(&mut sim, clinic(SITE.0, SITE.1));
    sim.step().unwrap();
    assert_eq!(outcome(&sim, busy), Err(Rejection::AlreadyPending));
    // Zoning skips cells under road works.
    let rezone = order(
        &mut sim,
        Command::SetZone {
            nation: home(),
            min: cell(70, 122),
            max: cell(70, 122),
            zone: Zone::Residential,
        },
    );
    sim.step().unwrap();
    assert_eq!(outcome(&sim, rezone), Err(Rejection::Unchanged));
    assert_eq!(
        sim.snapshot().land_use().at(cell(70, 122)),
        CellUse::RoadWorks
    );
    run_to(&mut sim, 200);
    assert_eq!(sim.snapshot().land_use().at(cell(70, 122)), CellUse::Road);
    let town = sim
        .snapshot()
        .town(home())
        .unwrap()
        .iter()
        .next()
        .unwrap()
        .cell;
    let (tx, tz) = town.coordinates();
    let cases = [
        (clinic(70, 122), Rejection::Occupied),
        (clinic(tx, tz), Rejection::Occupied),
        (clinic(71, 140), Rejection::NotConnected),
        (clinic(600, 120), Rejection::NoEligibleSite),
    ];
    for (command, reason) in cases {
        let before = sim.snapshot();
        let r = order(&mut sim, command);
        sim.step().unwrap();
        assert_eq!(outcome(&sim, r), Err(reason), "{command:?}");
        let after = sim.snapshot();
        assert_eq!(
            after.nation(home()).unwrap().treasury_minor,
            before.nation(home()).unwrap().treasury_minor
        );
        assert!(after.nation(home()).unwrap().public_project.is_none());
    }
}

#[test]
fn the_developer_never_builds_on_a_clinic_lot() {
    let mut sim = Simulation::from_toml(TERM_SCENARIO, None).unwrap();
    // The zoned block's nearest lot to the town, taken by a clinic.
    let mut probe = Simulation::from_toml(TERM_SCENARIO, None).unwrap();
    order(
        &mut probe,
        Command::SetPermitFee {
            nation: home(),
            fee_minor: 2000,
        },
    );
    run_to(&mut probe, 3_500);
    let first = probe
        .snapshot()
        .nation(home())
        .unwrap()
        .buildings
        .iter()
        .next()
        .unwrap()
        .cell;
    let (x, z) = first.coordinates();
    let c = order(&mut sim, clinic(x, z));
    order(
        &mut sim,
        Command::SetPermitFee {
            nation: home(),
            fee_minor: 2000,
        },
    );
    run_to(&mut sim, 3_500);
    assert_eq!(outcome(&sim, c), Ok(()));
    let s = sim.snapshot();
    let n = s.nation(home()).unwrap();
    assert!(n.clinic_at(first).is_some());
    assert!(n.buildings.iter().all(|b| b.cell != first));
    assert!(n.projects.iter().all(|p| p.cell != first));
}

#[test]
fn public_works_replay_from_a_checkpoint() {
    let mut sim = Simulation::from_toml(TERM_SCENARIO, None).unwrap();
    order(&mut sim, clinic(SITE.0, SITE.1));
    run_to(&mut sim, 1_000);
    let saved = sim.checkpoint().unwrap();
    let json = serde_json::to_string(&saved).unwrap();
    assert!(json.contains("\"public_project\""));
    let mut resumed = Simulation::from_checkpoint(TERM_SCENARIO, &saved).unwrap();
    run_to(&mut sim, 2_500);
    run_to(&mut resumed, 2_500);
    assert_eq!(resumed.snapshot(), sim.snapshot());
    let later = sim.checkpoint().unwrap();
    let json = serde_json::to_string(&later).unwrap();
    assert!(json.contains("\"clinics\""));
    let tampered = json.replacen("\"capacity\":3000", "\"capacity\":30000", 1);
    let forged: simulation::Checkpoint = serde_json::from_str(&tampered).unwrap();
    assert!(Simulation::from_checkpoint(TERM_SCENARIO, &forged).is_err());
}

#[test]
fn invalid_public_works_fail_at_load_time() {
    let cases = [
        ("workers = 12", "workers = 0", "positive"),
        (
            "death_reduction_ppm = 300000",
            "death_reduction_ppm = 1000001",
            "at most",
        ),
        (
            "road_wage_per_cell_minor = 4000",
            "road_wage_per_cell_minor = 18446744073709551615",
            "overflow",
        ),
    ];
    for (from, to, expect) in cases {
        let text = TERM_SCENARIO.replacen(from, to, 1);
        let err = Simulation::from_toml(&text, None).err().unwrap();
        assert!(err.contains(expect), "{err}");
    }
    let start = TERM_SCENARIO.find("# Developers build only").unwrap();
    let end = TERM_SCENARIO.find("# Opening homes").unwrap();
    let mut without_zoning = TERM_SCENARIO.to_string();
    without_zoning.replace_range(start..end, "");
    let err = Simulation::from_toml(&without_zoning, None).err().unwrap();
    assert!(err.contains("requires"), "{err}");
}
