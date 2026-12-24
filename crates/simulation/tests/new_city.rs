//! A term that starts from open land: forty households without a home, a town
//! that the player founds, and nothing that builds itself before the zones.
use game_core::{
    NationId,
    commands::{ActorId, Command, Rejection, Request, Sector, Service, Zone},
    grid::{Cell, CellUse, Density},
    lots::Lots,
    net::{cell_of, middle},
    road::{Course, Picked, RoadKind},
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

/// A straight road between the middles of two cells.
fn course(from: (u32, u32), to: (u32, u32)) -> Course {
    let [a, b] = [from, to].map(|(x, z)| middle(c(x, z)));
    Course::straight(a, b).unwrap()
}

fn street(sim: &mut Simulation, from: (u32, u32), to: (u32, u32)) {
    let command = Command::BuildRoad {
        nation: home(),
        course: course(from, to),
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

/// Before the gate of nation 1 in these tests, with the sea to the west. The
/// road from there ends at `END`. The one for lorries joins it at `JOINT`.
const TOWN: (u32, u32) = (31, 119);
const END: (u32, u32) = (39, 119);
const JOINT: (u32, u32) = (36, 119);

fn found(at: (u32, u32)) -> Command {
    Command::FoundTown {
        nation: home(),
        at: c(at.0, at.1),
    }
}

/// Nation 1 has its harbour and the road that leaves it.
fn new_city(text: &str) -> Simulation {
    let mut sim = Simulation::from_toml(text, None).unwrap();
    order(&mut sim, found(TOWN)).unwrap();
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
    let road = s.plan_road(home(), &course((33, 115), (43, 115)), RoadKind::Street);
    assert_eq!(road.outcome, Err(Rejection::NotConnected));
    zone(&mut sim, (31, 112), (40, 126), LOW);
    run_to(&mut sim, 600);
    assert_eq!(built(&sim.snapshot()), 0);
    // A town takes its place on them.
    order(&mut sim, found(TOWN)).unwrap();
    run_to(&mut sim, 1_200);
    let s = sim.snapshot();
    assert_eq!(s.town_centre(home()), Some(c(TOWN.0, TOWN.1)));
    assert!(built(&s) > 0);
}

#[test]
fn a_town_is_a_harbour_and_two_roads_that_the_player_takes_further() {
    let mut sim = Simulation::from_toml(NEW_CITY_SCENARIO, None).unwrap();
    let (nation, at) = (home(), c(TOWN.0, TOWN.1));
    let before = sim.snapshot();
    let survey = before.survey(nation, at).unwrap();
    assert_eq!(survey.outcome, Ok(()));
    let harbour = survey.harbour.unwrap();
    // Three quarters of a turn from the south: west.
    assert_eq!((u8::from(harbour.facing), harbour.depth), (12, 80));
    order(&mut sim, found(TOWN)).unwrap();
    let s = sim.snapshot();
    let founded = s.nation(nation).unwrap().founded.unwrap();
    assert_eq!((founded.at, founded.harbour), (at, harbour));
    // A harbour of 208 by 80 m, which lies on six cells across the shore.
    assert_eq!(survey.quay.len(), 13 * 6);
    for &cell in &survey.quay {
        assert_eq!(s.land_use().at(cell), CellUse::Square);
        assert!(!s.land_use().reachable(cell), "no lot lies there");
    }
    assert!(survey.quay.iter().any(|&c| s.map().is_water(c)));
    // A road from inside each gate into the land, and one on from where they meet.
    let land = s.land_use();
    let gates = land.net().iter();
    let gates = gates.filter(|(_, road)| {
        let ends = [road.curve.a, road.curve.c];
        ends.iter().any(|p| p.x == middle(at).x - 1_400)
    });
    assert_eq!((land.net().len(), gates.count()), (4, 2));
    let joint = middle(c(JOINT.0, JOINT.1));
    assert_eq!(land.net().at_node(joint).len(), 3);
    assert!(land.net().iter().all(|(id, _)| !land.is_cut_off(id)));
    for x in TOWN.0..=END.0 {
        assert_eq!(land.at(c(x, 119)), CellUse::Road(RoadKind::Street));
    }
    assert_eq!(land.at(c(TOWN.0 - 1, 119)), CellUse::Square, "the gate");
    let lots = land.plots().iter().count();
    assert!((14..24).contains(&lots), "{lots} lots to begin with");
    // Founding is free. The road costs its upkeep from now on.
    let money = |s: &Snapshot| s.nation(nation).unwrap().treasury_minor;
    assert_eq!(money(&s), money(&before));
    // Nothing takes the quay, and no zone lies on it.
    let dry = survey.quay.iter().find(|&&q| s.map().land(q).buildable);
    let dry = *dry.unwrap();
    let service = Command::BuildService {
        nation,
        service: Service::Clinic,
        cell: dry,
    };
    assert_eq!(order(&mut sim, service), Err(Rejection::Occupied));
    let lots = Lots::between(dry, dry).unwrap();
    let zoned = Command::SetZone {
        nation,
        lots,
        zone: LOW,
    };
    assert_eq!(order(&mut sim, zoned), Err(Rejection::Unchanged));
    // No road crosses it or runs close to it, nor a bridge the water where
    // ships lie.
    let s = sim.snapshot();
    let plan = |from, to| s.plan_road(nation, &course(from, to), RoadKind::Street);
    for (from, to) in [
        ((31, 119), (27, 122)),
        ((28, 112), (28, 126)),
        ((24, 112), (24, 126)),
    ] {
        let outcome = plan(from, to).outcome;
        assert_eq!(outcome, Err(Rejection::Occupied), "{from:?}");
    }
    // The road goes on from its end, and others leave it at its sides.
    for (from, to) in [(END, (50, 119)), (END, (39, 130)), ((35, 119), (35, 108))] {
        assert_eq!(plan(from, to).outcome, Ok(()), "{from:?}");
    }
    // It stays, and may become any road for cars, right up to the gate.
    let near = |s: &Snapshot, (x, z)| {
        let found = s.land_use().net().nearest(middle(c(x, z)), 200);
        Picked::of(found.map(|n| n.0)).unwrap()
    };
    let road = near(&s, (33, 119));
    let gone = |s: &Snapshot, road: &Picked| s.plan_removal(nation, road).outcome;
    assert_eq!(gone(&s, &road), Err(Rejection::CutsOff));
    let change = |kind| s.plan_change(nation, &road, kind, false).outcome;
    assert_eq!(change(RoadKind::Path), Err(Rejection::CutsOff));
    assert_eq!(change(RoadKind::Avenue), Ok(()));
    assert_eq!(change(RoadKind::Boulevard), Ok(()));
    // Once another road leaves it, only the part at the gate has to stay.
    street(&mut sim, (35, 119), (35, 108));
    let s = sim.snapshot();
    assert_eq!(gone(&s, &near(&s, (33, 119))), Err(Rejection::CutsOff));
    assert_eq!(gone(&s, &near(&s, (37, 119))), Ok(()));
    // A nation has one town, and a save remembers where.
    assert_eq!(order(&mut sim, found((32, 122))), Err(Rejection::Unchanged));
    let saved = sim.checkpoint().unwrap();
    let again = Simulation::from_checkpoint(NEW_CITY_SCENARIO, &saved).unwrap();
    assert_eq!(again.snapshot(), sim.snapshot());
    for (from, to) in [
        ("\"at\":[31,119]", "\"at\":[31,120]"),
        ("\"facing\":12", "\"facing\":11"),
    ] {
        let other = saved_with(&saved, from, to);
        assert!(Simulation::from_checkpoint(NEW_CITY_SCENARIO, &other).is_err());
    }
}

fn saved_with(saved: &Checkpoint, from: &str, to: &str) -> Checkpoint {
    let text = serde_json::to_string(saved).unwrap();
    assert!(text.contains(from), "{from}");
    serde_json::from_str(&text.replacen(from, to, 1)).unwrap()
}

#[test]
fn a_harbour_needs_a_low_shore_of_its_own_and_deep_water() {
    let mut sim = Simulation::from_toml(NEW_CITY_SCENARIO, None).unwrap();
    let s = sim.snapshot();
    let map = s.map();
    let level = |cell: Cell| {
        let (x, z) = cell.coordinates();
        let side = simulation::Relief::SIDE;
        let at = z as usize * side + x as usize;
        [at, at + 1, at + side, at + side + 1].map(|i| simulation::FOUR_SEAS.heights()[i])
    };
    // Along a line from the sea into the land of nation 1.
    let mut seen = std::collections::BTreeSet::new();
    for x in 0..90 {
        let survey = s.survey(home(), c(x, TOWN.1)).unwrap();
        let own = |cell: &Cell| map.land(*cell).owner == home();
        let open = |cell: &Cell| own(cell) && map.land(*cell).buildable;
        assert_eq!(survey.outcome.is_ok(), !survey.roads.is_empty(), "{x}");
        if survey.outcome.is_ok() {
            assert!(survey.quay.iter().all(own), "{x}");
            // Three metres above the sea at most.
            let low = |&cell: &Cell| level(cell).iter().all(|&h| h <= 30);
            assert!(survey.quay.iter().all(low), "{x}");
        }
        // All of the road lies on land that can be built on.
        if let Some(way) = survey.roads.first() {
            let lines: Vec<_> = way.curves().map(|c| c.line()).collect();
            let steps = lines.iter().flat_map(|line| line.steps(400));
            let mut cells = steps.filter_map(|(p, _)| cell_of(p));
            assert!(cells.all(|c| open(&c)), "{x}");
            let long: i64 = lines.iter().map(|line| line.length()).sum();
            assert_eq!(long / 100, 8 * 16 + 14, "{x}");
            assert_eq!(survey.roads.len(), 2, "{x}");
        }
        seen.insert(format!("{:?}", survey.outcome));
    }
    for outcome in ["Ok(())", "Err(Cramped)", "Err(NoCoast)"] {
        assert!(seen.contains(outcome), "{outcome} {seen:?}");
    }
    assert_eq!(order(&mut sim, found((82, 96))), Err(Rejection::NoCoast));
    let abroad = s.promising_site(s.nations()[1]).unwrap().coordinates();
    assert_eq!(
        order(&mut sim, found(abroad)),
        Err(Rejection::NoEligibleSite)
    );
    assert_eq!(sim.snapshot().nation(home()).unwrap().founded, None);
}

#[test]
fn a_harbour_is_found_for_a_place_beside_it() {
    let s = Simulation::from_toml(NEW_CITY_SCENARIO, None)
        .unwrap()
        .snapshot();
    let near = |x, z| s.harbour_near(home(), c(x, z));
    // A place that takes one is its own answer, and others lead to one nearby.
    assert_eq!(near(TOWN.0, TOWN.1), Some(c(TOWN.0, TOWN.1)));
    for (x, z) in [(45, 119), (27, 121), (36, 130)] {
        let (a, b) = near(x, z).unwrap().coordinates();
        let at = s.survey(home(), c(a, b)).unwrap();
        assert_eq!(at.outcome, Ok(()));
        assert!(a.abs_diff(x).pow(2) + b.abs_diff(z).pow(2) <= 24 * 24);
    }
    // Far from the sea there is none.
    assert_eq!(near(82, 96), None);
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
            survey.open_ppm > 500_000,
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
    zone(&mut sim, (34, 112), (40, 126), LOW);
    zone(&mut sim, (31, 112), (33, 126), Zone::Commercial);
    street(&mut sim, END, (39, 130));
    zone(&mut sim, (38, 121), (40, 130), LOW);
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
    let lots = Lots::between(c(33, 117), c(35, 121)).unwrap();
    for closed in [MEDIUM, Zone::Residential(Density::High), Zone::Offices] {
        let command = Command::SetZone {
            nation,
            lots,
            zone: closed,
        };
        let before = sim.snapshot();
        assert_eq!(order(&mut sim, command), Err(Rejection::Locked));
        assert_eq!(
            before.land_use().at(c(34, 118)),
            sim.snapshot().land_use().at(c(34, 118))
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
    let lot = c(40, 112);
    // Out of sight of the sea, which makes land dear.
    street(&mut sim, END, (39, 108));
    zone(&mut sim, (38, 108), (40, 116), MEDIUM);
    run_to(&mut sim, 600);
    let s = sim.snapshot();
    assert_eq!(built(&s), 0);
    assert_eq!(
        s.developer_decision(home()),
        Some(DeveloperDecision::Wait(Rejection::LandTooCheap))
    );
    assert_eq!(s.housing_at(lot), None);
    // The player answers: shops bring jobs near, and jobs lift the land.
    zone(&mut sim, (34, 117), (40, 121), Zone::Commercial);
    zone(&mut sim, (31, 118), (33, 120), LOW);
    street(&mut sim, END, (39, 138));
    zone(&mut sim, (38, 122), (40, 138), LOW);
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
    street(&mut sim, END, (39, 145));
    zone(&mut sim, (38, 121), (40, 145), LOW);
    zone(&mut sim, (31, 118), (34, 120), Zone::Commercial);
    zone(&mut sim, (35, 118), (40, 120), Zone::Offices);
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
    refuses("exit_cells = 8\n", "exit_cells = 0\n", "exit_cells");
    refuses("[founding]\nexit_cells = 8\n", "", "[founding]");
    refuses("water_ppm = 80000\n", "", "water_radius_cells");
}
