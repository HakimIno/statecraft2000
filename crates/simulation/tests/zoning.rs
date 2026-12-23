use game_core::{
    NationId, Tick,
    commands::{ActorId, Command, Fact, Rejection, Request, Work, Zone},
    grid::{Cell, CellUse, Density},
    lots::Lots,
    road::{RoadKind, RoadPath},
};
use simulation::{DeveloperDecision, GRID_SCENARIO, Simulation, Snapshot};

fn cell(x: u32, z: u32) -> Cell {
    Cell::new(x, z).unwrap()
}

fn home() -> NationId {
    NationId::new(1).unwrap()
}

fn governor() -> ActorId {
    ActorId(101.try_into().unwrap())
}

/// Submit for the next tick with the actor's next sequence.
fn order(sim: &mut Simulation, actor: ActorId, command: Command) -> u64 {
    let sequence = sim.next_sequence(actor).unwrap();
    let execute_at = sim.snapshot().tick().next().unwrap();
    let request = Request {
        sequence,
        execute_at,
        command,
    };
    sim.submit(actor, request).unwrap();
    sequence
}

const STREET: RoadKind = RoadKind::Street;
/// Homes of any size, as in the opening zones of the scenario.
const HOMES: Zone = Zone::Residential(Density::High);

fn road(a: Cell, b: Cell) -> Command {
    Command::BuildRoad {
        nation: home(),
        path: RoadPath::straight(a, b).unwrap(),
        kind: STREET,
    }
}

fn zone(min: Cell, max: Cell, zone: Zone) -> Command {
    Command::SetZone {
        nation: home(),
        lots: Lots::between(min, max).unwrap(),
        zone,
    }
}

fn outcome(sim: &Simulation, sequence: u64) -> Result<(), Rejection> {
    sim.receipt(governor(), sequence).unwrap().outcome
}

fn run_to(sim: &mut Simulation, tick: u64) {
    while sim.snapshot().tick().get() < tick {
        sim.step().unwrap();
    }
}

fn lowered() -> Simulation {
    let mut sim = Simulation::from_toml(GRID_SCENARIO, None).unwrap();
    order(
        &mut sim,
        governor(),
        Command::SetPermitFee {
            nation: home(),
            fee_minor: 2000,
        },
    );
    sim
}

fn usable(s: &Snapshot) -> Vec<(u32, u32)> {
    let view = s.world_view();
    (95..110)
        .flat_map(|z| (70..85).map(move |x| cell(x, z)))
        .map(|c| view.parcel(c))
        .filter(|p| {
            p.planned == CellUse::Residential(Density::High) && p.reachable && p.occupant.is_none()
        })
        .map(|p| p.cell.coordinates())
        .collect()
}

#[test]
fn the_opening_plan_turns_town_gaps_into_roads_and_zones_one_block() {
    let s = Simulation::from_toml(GRID_SCENARIO, None)
        .unwrap()
        .snapshot();
    let view = s.world_view();
    let town = s.town(home()).unwrap();
    assert!(
        town.streets()
            .all(|c| s.land_use().at(c) == CellUse::Road(STREET))
    );
    assert_eq!(town.streets().count(), 8 * 40 + 8 * 40 - 8 * 8);
    // A residential block of 4 × 4 lots: the 12 edge lots touch a road.
    let lots = usable(&s);
    assert_eq!(lots.len(), 12, "{lots:?}");
    assert!(!view.parcel(cell(76, 101)).reachable, "inner lot");
    assert_eq!(
        view.parcel(cell(76, 101)).planned,
        CellUse::Residential(Density::High)
    );
    assert!(view.parcel(cell(80, 100)).reachable);
    assert_eq!(view.parcel(cell(80, 100)).planned, CellUse::Commercial);
    assert_eq!(view.parcel(cell(85, 100)).planned, CellUse::Industrial);
    assert_eq!(view.parcel(cell(90, 100)).planned, CellUse::Unzoned);
    assert_eq!(s.view_for(None).land, []);
    // Fixtures without [zoning] have no roads or zones at all.
    let fixture = Simulation::new(42).snapshot();
    assert_eq!(fixture.land_use(), &simulation::LandUse::default());
}

#[test]
fn developers_build_only_on_reachable_zoned_lots_and_stop_when_they_run_out() {
    let mut sim = lowered();
    run_to(&mut sim, 36_530);
    let s = sim.snapshot();
    let n = s.nation(home()).unwrap();
    assert_eq!(n.buildings.len(), 12);
    let view = s.world_view();
    for b in n.buildings.iter() {
        let (x, z) = b.cell.coordinates();
        assert!((75..79).contains(&x) && (100..104).contains(&z));
        assert!(view.parcel(b.cell).reachable);
    }
    assert_eq!(
        s.developer_decision(home()),
        Some(DeveloperDecision::Wait(Rejection::NoEligibleSite))
    );
    // The first site is the usable lot nearest the town centre, then row-major.
    let opening = Simulation::from_toml(GRID_SCENARIO, None)
        .unwrap()
        .snapshot();
    let (cx, cz) = opening.town(home()).unwrap().centre();
    let nearest = usable(&opening)
        .into_iter()
        .min_by_key(|&(x, z)| {
            (
                u64::from(x).abs_diff(cx).pow(2) + u64::from(z).abs_diff(cz).pow(2),
                z,
                x,
            )
        })
        .unwrap();
    let first = n.buildings.iter().next().unwrap().cell;
    assert_eq!(first.coordinates(), nearest);
}

#[test]
fn a_new_road_opens_a_zoned_area_that_no_road_reached() {
    let mut sim = lowered();
    let away = zone(cell(60, 130), cell(69, 134), HOMES);
    let unzone = zone(cell(75, 100), cell(78, 103), Zone::Unzoned);
    let a = order(&mut sim, governor(), away);
    let c = order(&mut sim, governor(), unzone);
    run_to(&mut sim, 400);
    assert_eq!((outcome(&sim, a), outcome(&sim, c)), (Ok(()), Ok(())));
    assert_eq!(
        sim.snapshot().developer_decision(home()),
        Some(DeveloperDecision::Wait(Rejection::NoEligibleSite))
    );
    let before = sim.snapshot().nation(home()).unwrap().treasury_minor;
    // Material at the nation's posted price, which has moved since tick zero.
    let price = sim.snapshot().material_price(home());
    // Down from the gap row at z = 119, alongside the zoned rectangle. The
    // treasury builds it as public works: 15 cells, 20 ticks each.
    let r = order(&mut sim, governor(), road(cell(70, 120), cell(70, 134)));
    sim.step().unwrap();
    assert_eq!(outcome(&sim, r), Ok(()));
    let started = sim.snapshot().tick().get();
    let work = Work::Road {
        path: RoadPath::straight(cell(70, 120), cell(70, 134)).unwrap(),
        kind: STREET,
        cells: 15,
    };
    let facts: Vec<_> = sim.events().iter().map(|e| e.fact).collect();
    assert_eq!(
        facts,
        [Fact::WorksStarted {
            work,
            materials_minor: 15 * price,
            wages_minor: 15 * 4000,
            workers: 12,
            finish_at: Tick::ZERO.checked_add(started + 300).unwrap(),
        }]
    );
    let s = sim.snapshot();
    assert_eq!(
        s.nation(home()).unwrap().treasury_minor,
        before - 15 * price - 60_000
    );
    assert_eq!(s.land_use().at(cell(70, 127)), CellUse::RoadWorks(STREET));
    run_to(&mut sim, started + 299);
    assert_eq!(
        sim.snapshot().land_use().at(cell(70, 127)),
        CellUse::RoadWorks(STREET)
    );
    sim.step().unwrap();
    let facts: Vec<_> = sim.events().iter().map(|e| e.fact).collect();
    assert!(facts.contains(&Fact::WorksCompleted {
        work,
        wages_paid_minor: 60_000
    }));
    assert_eq!(
        sim.snapshot().land_use().at(cell(70, 127)),
        CellUse::Road(STREET)
    );
    run_to(&mut sim, 3_500);
    let n = sim.snapshot();
    let first = n
        .nation(home())
        .unwrap()
        .buildings
        .iter()
        .next()
        .unwrap()
        .cell;
    assert_eq!(first, cell(69, 130), "nearest reachable zoned lot");
}

#[test]
fn refused_map_commands_change_nothing() {
    let mut sim = Simulation::from_toml(GRID_SCENARIO, None).unwrap();
    run_to(&mut sim, 5);
    let foreign = road(cell(600, 120), cell(600, 125));
    let cases = [
        (road(cell(70, 140), cell(70, 145)), Rejection::NotConnected),
        (road(cell(70, 119), cell(72, 119)), Rejection::Unchanged),
        (road(cell(60, 79), cell(61, 80)), Rejection::Occupied),
        (foreign, Rejection::NoEligibleSite),
        (
            zone(cell(75, 100), cell(78, 103), HOMES),
            Rejection::Unchanged,
        ),
        (
            zone(cell(600, 120), cell(600, 125), HOMES),
            Rejection::NoEligibleSite,
        ),
    ];
    for (command, reason) in cases {
        let before = sim.snapshot();
        let sequence = order(&mut sim, governor(), command);
        sim.step().unwrap();
        assert_eq!(outcome(&sim, sequence), Err(reason), "{command:?}");
        let after = sim.snapshot();
        assert_eq!(after.land_use(), before.land_use());
        assert_eq!(after.nation(home()), before.nation(home()));
        assert!(sim.events().is_empty());
    }
    // Another nation's governor is refused at admission.
    let other = ActorId(102.try_into().unwrap());
    let request = Request {
        sequence: 1,
        execute_at: sim.snapshot().tick().next().unwrap(),
        command: road(cell(70, 120), cell(70, 121)),
    };
    assert_eq!(sim.submit(other, request), Err(Rejection::Unauthorized));
    // The fixture has no zoning rules: a governor's map command is rejected.
    let mut fixture = Simulation::new(42);
    let sequence = order(&mut fixture, governor(), road(cell(0, 0), cell(0, 0)));
    fixture.step().unwrap();
    assert_eq!(
        fixture.receipt(governor(), sequence).unwrap().outcome,
        Err(Rejection::Unauthorized)
    );
}

#[test]
fn map_changes_replay_from_a_checkpoint_and_tampering_is_detected() {
    let mut sim = lowered();
    order(
        &mut sim,
        governor(),
        zone(cell(60, 130), cell(69, 134), HOMES),
    );
    run_to(&mut sim, 200);
    order(&mut sim, governor(), road(cell(70, 120), cell(70, 134)));
    run_to(&mut sim, 4_000);
    let saved = sim.checkpoint().unwrap();
    let json = serde_json::to_string(&saved).unwrap();
    assert!(json.contains("\"land\""));
    let mut resumed = Simulation::from_checkpoint(GRID_SCENARIO, &saved).unwrap();
    run_to(&mut sim, 6_000);
    run_to(&mut resumed, 6_000);
    assert_eq!(resumed.snapshot(), sim.snapshot());

    let rows = sim.snapshot().view_for(None).land;
    assert_eq!(rows.first().unwrap().z, 120);
    assert_eq!(rows.len(), 15);
    assert_eq!(rows[10].runs.len(), 2, "zone run then road run at z = 130");

    let tampered = json.replacen("{\"Road\":\"Street\"}", "{\"Residential\":\"high\"}", 1);
    let forged: simulation::Checkpoint = serde_json::from_str(&tampered).unwrap();
    assert!(Simulation::from_checkpoint(GRID_SCENARIO, &forged).is_err());

    // Without map changes the field is omitted, so earlier saves still load.
    let plain = Simulation::new(42).checkpoint().unwrap();
    assert!(!serde_json::to_string(&plain).unwrap().contains("\"land\""));
}

#[test]
fn invalid_zoning_definitions_fail_at_load_time() {
    let with_area = GRID_SCENARIO.replacen(
        "actor = 201\n",
        "actor = 201\nsite_area = { min = [40, 60], end = [140, 160], risk_minor = 1000 }\n",
        1,
    );
    let foreign = GRID_SCENARIO.replacen("min = [575, 100]", "min = [475, 100]", 1);
    let free = GRID_SCENARIO.replacen("road_cell_minor = 20000", "road_cell_minor = 0", 1);
    let start = GRID_SCENARIO.find("[town]").unwrap();
    let end = GRID_SCENARIO.find("# Every 30 days").unwrap();
    let mut no_town = GRID_SCENARIO.to_string();
    no_town.replace_range(start..end, "");
    for (text, reason) in [
        (with_area, "cannot list sites"),
        (foreign, "is not nation 2's land"),
        (free, "must be positive"),
        (no_town, "requires [founding], or a [town]"),
    ] {
        let err = Simulation::from_toml(&text, None).err().unwrap();
        assert!(err.contains(reason), "{err}");
    }
}

#[test]
fn written_lots_read_back_and_bad_ones_are_refused() {
    let lots = Lots::of([cell(3, 4), cell(5, 4), cell(3, 6)]).unwrap();
    let text = serde_json::to_string(&lots).unwrap();
    assert_eq!(text, r#"{"corner":[3,4],"rows":[5,0,1]}"#);
    assert_eq!(serde_json::from_str::<Lots>(&text).unwrap(), lots);
    for bad in [
        r#"{"corner":[3,4],"rows":[]}"#,
        r#"{"corner":[3,4],"rows":[0]}"#,
        r#"{"corner":[3,4],"rows":[2]}"#,
        r#"{"corner":[3,4],"rows":[0,1]}"#,
        r#"{"corner":[999,4],"rows":[3]}"#,
    ] {
        assert!(serde_json::from_str::<Lots>(bad).is_err(), "{bad}");
    }
    let tall = format!(r#"{{"corner":[3,4],"rows":{:?}}}"#, [1; 33]);
    assert!(serde_json::from_str::<Lots>(&tall).is_err());
}
