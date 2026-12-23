//! A term that starts from open land: forty households without a home, a town
//! that the player founds, and nothing that builds itself before the zones.
use game_core::{
    NationId,
    commands::{ActorId, Command, Rejection, Request, Sector, Service, Zone},
    grid::{Cell, CellUse, Density},
    lots::Lots,
    road::{RoadKind, RoadPath},
};
use simulation::{
    Checkpoint, DeveloperDecision, NEW_CITY_SCENARIO, Simulation, Snapshot, TERM_SCENARIO, Unlock,
};

const LOW: Zone = Zone::Residential(Density::Low);
const MEDIUM: Zone = Zone::Residential(Density::Medium);

fn c(x: u32, z: u32) -> Cell {
    Cell::new(x, z).unwrap()
}

fn home() -> NationId {
    NationId::new(1).unwrap()
}

/// Submit for the next tick, step, and return the receipt's outcome.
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

/// Zone every free cell of a rectangle.
fn zone(sim: &mut Simulation, from: (u32, u32), to: (u32, u32), zone: Zone) {
    let lots = Lots::between(c(from.0, from.1), c(to.0, to.1)).unwrap();
    let nation = home();
    order(sim, Command::SetZone { nation, lots, zone }).unwrap();
}

fn street(sim: &mut Simulation, from: (u32, u32), to: (u32, u32)) {
    let command = Command::BuildRoad {
        nation: home(),
        path: RoadPath::straight(c(from.0, from.1), c(to.0, to.1)).unwrap(),
        kind: RoadKind::Street,
    };
    order(sim, command).unwrap();
}

fn run_to(sim: &mut Simulation, tick: u64) {
    while sim.snapshot().tick().get() < tick {
        sim.step().unwrap();
    }
}

fn built(s: &Snapshot) -> usize {
    let n = s.nation(home()).unwrap();
    n.buildings.len() + n.projects.len() + n.workplaces.len() + n.business_projects.len()
}

/// The town hall of nation 1 in these tests.
const HALL: (u32, u32) = (82, 96);

fn found(at: (u32, u32)) -> Command {
    Command::FoundTown {
        nation: home(),
        at: c(at.0, at.1),
    }
}

/// Nation 1 has its square, a street around it and four that leave.
fn new_city(text: &str) -> Simulation {
    let mut sim = Simulation::from_toml(text, None).unwrap();
    order(&mut sim, found(HALL)).unwrap();
    sim
}

/// A scenario in which every zone is open from the start.
fn unlocked() -> String {
    let mut text = NEW_CITY_SCENARIO.to_owned();
    for what in ["medium_homes", "offices", "high_homes"] {
        let line = format!("unlocks = \"{what}\"\n");
        assert!(text.contains(&line), "{what}");
        text = text.replace(&line, "");
    }
    text
}

#[test]
fn a_nation_has_no_town_until_its_governor_founds_one() {
    let mut sim = Simulation::from_toml(NEW_CITY_SCENARIO, None).unwrap();
    let s = sim.snapshot();
    for &id in s.nations() {
        let n = s.nation(id).unwrap();
        assert_eq!((n.residents, n.housing_slots), (120, 0));
        assert_eq!((n.unmet_households(), n.founded), (40, None));
        assert_eq!(s.town_centre(id), None);
    }
    assert!(s.land_use().rows(&Default::default()).is_empty());
    // There is nothing to join a road to, and a lot without one stays empty.
    let path = RoadPath::straight(c(82, 92), c(92, 92)).unwrap();
    let road = s.plan_road(home(), &path, RoadKind::Street);
    assert_eq!(road.outcome, Err(Rejection::NotConnected));
    zone(&mut sim, (75, 89), (89, 103), LOW);
    run_to(&mut sim, 600);
    assert_eq!(built(&sim.snapshot()), 0);
    // A town takes its place on them.
    order(&mut sim, found(HALL)).unwrap();
    run_to(&mut sim, 1_200);
    let s = sim.snapshot();
    assert_eq!(s.town_centre(home()), Some(c(HALL.0, HALL.1)));
    assert!(built(&s) > 0);
}

#[test]
fn a_town_is_a_square_with_a_street_around_it_and_four_that_leave() {
    let mut sim = Simulation::from_toml(NEW_CITY_SCENARIO, None).unwrap();
    let (nation, hall) = (home(), c(HALL.0, HALL.1));
    let before = sim.snapshot();
    let survey = before.survey(nation, hall).unwrap();
    assert_eq!(survey.outcome, Ok(()));
    order(&mut sim, found(HALL)).unwrap();
    let s = sim.snapshot();
    let laid = |planned| survey.cells.iter().filter(move |c| c.1 == planned).count();
    assert_eq!(laid(CellUse::Square), 9);
    assert_eq!(laid(CellUse::Road(RoadKind::Street)), 16 + 4 * 5);
    for &(cell, planned) in &survey.cells {
        assert_eq!(s.land_use().at(cell), planned);
    }
    // Founding is free. The streets cost their upkeep from now on.
    let money = |s: &Snapshot| s.nation(nation).unwrap().treasury_minor;
    assert_eq!(money(&s), money(&before));
    // Nothing takes the square, and no zone or road lies on it.
    let service = Command::BuildService {
        nation,
        service: Service::Clinic,
        cell: c(82, 95),
    };
    assert_eq!(order(&mut sim, service), Err(Rejection::Occupied));
    let lots = Lots::between(c(81, 95), c(83, 97)).unwrap();
    let zoned = Command::SetZone {
        nation,
        lots,
        zone: LOW,
    };
    assert_eq!(order(&mut sim, zoned), Err(Rejection::Unchanged));
    let across = RoadPath::straight(c(81, 96), c(83, 96)).unwrap();
    let s = sim.snapshot();
    let road = s.plan_road(nation, &across, RoadKind::Street);
    assert_eq!(road.outcome, Err(Rejection::Occupied));
    // It keeps its street, but not the ways out.
    let ring = RoadPath::straight(c(81, 94), c(83, 94)).unwrap();
    assert_eq!(
        s.plan_removal(nation, &ring).outcome,
        Err(Rejection::CutsOff)
    );
    let exit = RoadPath::straight(c(82, 89), c(82, 93)).unwrap();
    assert_eq!(s.plan_removal(nation, &exit).outcome, Ok(()));
    // A nation has one town, and a save remembers where.
    assert_eq!(order(&mut sim, found((82, 120))), Err(Rejection::Unchanged));
    let saved = sim.checkpoint().unwrap();
    let again = Simulation::from_checkpoint(NEW_CITY_SCENARIO, &saved).unwrap();
    assert_eq!(again.snapshot(), sim.snapshot());
    let other = saved_with(&saved, "\"at\":[82,96]", "\"at\":[82,97]");
    assert!(Simulation::from_checkpoint(NEW_CITY_SCENARIO, &other).is_err());
}

fn saved_with(saved: &Checkpoint, from: &str, to: &str) -> Checkpoint {
    let text = serde_json::to_string(saved).unwrap();
    assert!(text.contains(from), "{from}");
    serde_json::from_str(&text.replacen(from, to, 1)).unwrap()
}

#[test]
fn a_town_needs_level_dry_ground_of_its_own() {
    let mut sim = Simulation::from_toml(NEW_CITY_SCENARIO, None).unwrap();
    let s = sim.snapshot();
    // Along a line from the hills of nation 1 out to sea.
    let mut seen = std::collections::BTreeSet::new();
    for z in 0..400 {
        let survey = s.survey(home(), c(82, z)).unwrap();
        let open =
            |cell: &Cell| s.map().land(*cell).owner == home() && s.map().land(*cell).buildable;
        if survey.outcome.is_ok() {
            assert!(survey.cells.iter().all(|(c, _)| open(c)), "{z}");
        }
        // Streets stop at the water, and never go on behind it.
        assert!(survey.cells.iter().skip(25).all(|(c, _)| open(c)), "{z}");
        seen.insert(format!("{:?}", survey.outcome));
    }
    assert!(
        seen.contains("Ok(())") && seen.contains("Err(Cramped)"),
        "{seen:?}"
    );
    assert_eq!(order(&mut sim, found((82, 0))), Err(Rejection::Cramped));
    let abroad = s.promising_site(s.nations()[1]).unwrap().coordinates();
    assert_eq!(
        order(&mut sim, found(abroad)),
        Err(Rejection::NoEligibleSite)
    );
    assert_eq!(sim.snapshot().nation(home()).unwrap().founded, None);
}

#[test]
fn every_nation_has_a_good_place_to_begin() {
    let s = Simulation::from_toml(NEW_CITY_SCENARIO, None)
        .unwrap()
        .snapshot();
    for &id in s.nations() {
        let at = s.promising_site(id).unwrap();
        let survey = s.survey(id, at).unwrap();
        assert_eq!(survey.outcome, Ok(()));
        assert!(
            survey.open_ppm > 700_000,
            "{} {}",
            id.get(),
            survey.open_ppm
        );
        assert_eq!(s.promising_site(id), Some(at));
    }
    let given = Simulation::from_toml(TERM_SCENARIO, None)
        .unwrap()
        .snapshot();
    assert_eq!(given.promising_site(home()), None);
    assert!(given.survey(home(), c(82, 96)).is_none());
    assert!(given.town_centre(home()).is_some());
}

#[test]
fn homes_by_the_water_are_worth_more() {
    let s = Simulation::from_toml(NEW_CITY_SCENARIO, None)
        .unwrap()
        .snapshot();
    let dry = s.land_value(c(82, 96)).unwrap();
    assert_eq!((dry.water, dry.value_ppm), (false, 800_000));
    let map = s.map();
    let line = (0..400).map(|z| c(82, z));
    let shore: Vec<Cell> = line
        .filter(|&c| map.land(c).buildable && c.neighbours().any(|n| map.is_water(n)))
        .collect();
    assert!(!shore.is_empty());
    for cell in shore {
        let value = s.land_value(cell).unwrap();
        assert_eq!((value.water, value.value_ppm), (true, 880_000));
    }
    // Straight out from the water, the view ends after the sixth cell.
    let far = |cell: Cell| {
        let (x, z) = cell.coordinates();
        (1..12).find(|&i| {
            let sides = [(x + i, z), (x - i, z), (x, z + i), (x, z - i)];
            sides.into_iter().any(|(x, z)| map.is_water(c(x, z)))
        })
    };
    let mut met = 0;
    for z in 40..200 {
        for x in 20..200 {
            let water = s.land_value(c(x, z)).unwrap().water;
            match far(c(x, z)) {
                Some(1..=6) => assert!(water, "({x}, {z})"),
                None => met += u32::from(!water),
                _ => {}
            }
        }
    }
    assert!(met > 10_000, "{met}");
}

#[test]
fn houses_then_shops_go_up_where_the_player_zones_them() {
    let mut sim = new_city(NEW_CITY_SCENARIO);
    zone(&mut sim, (75, 89), (82, 103), LOW);
    zone(&mut sim, (83, 89), (89, 103), Zone::Commercial);
    run_to(&mut sim, 1_800);
    let s = sim.snapshot();
    let n = s.nation(home()).unwrap();
    assert!(n.buildings.len() >= 10, "{}", n.buildings.len());
    for b in n.buildings.iter() {
        assert_eq!(s.land_use().at(b.cell), CellUse::from(LOW));
        assert!(b.slots <= 6, "small houses, not {} homes", b.slots);
    }
    assert!(!n.workplaces.is_empty());
    for w in n.workplaces.iter() {
        assert_eq!(s.land_use().at(w.cell), CellUse::Commercial);
        assert_eq!((w.sector, w.jobs), (Sector::Commerce, 10));
    }
    // Work brings families, a few at a time.
    run_to(&mut sim, 3_600);
    let residents = sim.snapshot().nation(home()).unwrap().residents;
    assert!((130..1_000).contains(&residents), "{residents}");
}

#[test]
fn denser_homes_and_offices_wait_for_the_city_to_grow() {
    let mut sim = new_city(NEW_CITY_SCENARIO);
    let nation = home();
    let lots = Lots::between(c(82, 88), c(84, 92)).unwrap();
    for closed in [MEDIUM, Zone::Residential(Density::High), Zone::Offices] {
        let command = Command::SetZone {
            nation,
            lots,
            zone: closed,
        };
        let before = sim.snapshot();
        assert_eq!(order(&mut sim, command), Err(Rejection::Locked));
        assert_eq!(
            before.land_use().at(c(83, 91)),
            sim.snapshot().land_use().at(c(83, 91))
        );
    }
    let s = sim.snapshot();
    let goals = s.goals(nation);
    let counts: Vec<u64> = goals.iter().map(|g| g.residents).collect();
    assert_eq!(counts, [400, 1_000, 2_200, 4_000, 7_000, 12_000]);
    assert_eq!(goals[0].unlocks, Some(Unlock::MediumHomes));
    assert!(goals.iter().all(|g| g.reached_at.is_none()));
}

#[test]
fn apartments_wait_until_the_land_is_worth_enough() {
    let mut sim = new_city(&unlocked());
    let lot = c(83, 91);
    zone(&mut sim, (75, 89), (89, 93), MEDIUM);
    run_to(&mut sim, 600);
    let s = sim.snapshot();
    assert_eq!(built(&s), 0);
    assert_eq!(
        s.developer_decision(home()),
        Some(DeveloperDecision::Wait(Rejection::LandTooCheap))
    );
    assert_eq!(s.housing_at(lot), None);
    // The player answers: shops bring jobs near, and jobs lift the land.
    zone(&mut sim, (83, 95), (89, 103), Zone::Commercial);
    zone(&mut sim, (75, 95), (81, 103), LOW);
    street(&mut sim, (82, 104), (82, 124));
    zone(&mut sim, (81, 104), (83, 124), LOW);
    run_to(&mut sim, 7_300);
    let s = sim.snapshot();
    let n = s.nation(home()).unwrap();
    let blocks = n.buildings.iter().filter(|b| b.slots == 20).count();
    assert!(blocks > 0, "land worth {:?}", s.land_value(lot));
    let on = |b: &&simulation::Building| s.land_use().at(b.cell) == CellUse::from(MEDIUM);
    assert_eq!(n.buildings.iter().filter(on).count(), blocks);
}

#[test]
fn offices_hold_many_more_jobs_than_shops() {
    let mut sim = new_city(&unlocked());
    street(&mut sim, (82, 104), (82, 124));
    zone(&mut sim, (75, 95), (83, 124), LOW);
    zone(&mut sim, (75, 89), (81, 94), Zone::Commercial);
    zone(&mut sim, (83, 89), (89, 94), Zone::Offices);
    run_to(&mut sim, 7_300);
    let s = sim.snapshot();
    let n = s.nation(home()).unwrap();
    let jobs = |zone: CellUse| -> Vec<u32> {
        let own = n.workplaces.iter();
        own.filter(|w| s.land_use().at(w.cell) == zone)
            .map(|w| w.jobs)
            .collect()
    };
    let (shops, offices) = (jobs(CellUse::Commercial), jobs(CellUse::Offices));
    assert!(!shops.is_empty() && shops.iter().all(|&j| j == 10));
    assert!(!offices.is_empty() && offices.iter().all(|&j| j == 60));
}

#[test]
fn definitions_that_mix_two_ways_are_refused() {
    let refuses = |from: &str, to: &str, says: &str| {
        assert!(NEW_CITY_SCENARIO.contains(from), "{from}");
        let text = NEW_CITY_SCENARIO.replacen(from, to, 1);
        let error = Simulation::from_toml(&text, None).err().expect(says);
        assert!(error.contains(says), "{error}");
    };
    refuses("density = \"low\"\n", "", "a density or none");
    refuses(
        "residents = 400\n",
        "residents_ppm = 2000000\n",
        "all of them",
    );
    refuses(
        "residents = 400\n",
        "residents = 100\n",
        "above every opening",
    );
    refuses("residents = 1000\n", "residents = 300\n", "must rise");
    refuses("unlocks = \"offices\"", "unlocks = \"high_homes\"", "twice");
    refuses("exit_cells = 5\n", "exit_cells = 0\n", "exit_cells");
    refuses("[founding]\nexit_cells = 5\n", "", "[founding]");
    refuses("water_ppm = 80000\n", "", "water_radius_cells");
}
