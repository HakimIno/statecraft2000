//! Roads of any course and width, the order book of the crews, and removal.
use game_core::{
    NationId,
    commands::{ActorId, Command, Fact, Rejection, Request, Service},
    grid::{Cell, CellUse},
    road::{RoadKind, RoadPath},
};
use simulation::{
    GRID_SCENARIO, LONGEST_BRIDGE, LONGEST_QUEUE, RoadStep, Simulation, Snapshot, TERM_SCENARIO,
};

const STREET: RoadKind = RoadKind::Street;
const AVENUE: RoadKind = RoadKind::Avenue;

fn cell(x: u32, z: u32) -> Cell {
    Cell::new(x, z).unwrap()
}

fn home() -> NationId {
    NationId::new(1).unwrap()
}

fn governor() -> ActorId {
    ActorId(101.try_into().unwrap())
}

fn game() -> Simulation {
    Simulation::from_toml(GRID_SCENARIO, None).unwrap()
}

/// Straight from corner to corner of the course.
fn course(points: &[(u32, u32)]) -> RoadPath {
    let legs = points.windows(2).flat_map(|leg| {
        let [a, b] = [leg[0], leg[1]].map(|(x, z)| cell(x, z));
        RoadPath::straight(a, b)
            .unwrap()
            .cells()
            .collect::<Vec<_>>()
    });
    RoadPath::through(legs).unwrap()
}

fn build(points: &[(u32, u32)], kind: RoadKind) -> Command {
    Command::BuildRoad {
        nation: home(),
        path: course(points),
        kind,
    }
}

fn remove(points: &[(u32, u32)]) -> Command {
    Command::RemoveRoad {
        nation: home(),
        path: course(points),
    }
}

fn clinic(x: u32, z: u32) -> Command {
    Command::BuildService {
        nation: home(),
        service: Service::Clinic,
        cell: cell(x, z),
    }
}

/// Order for the next tick, take that step and give the answer.
fn order(sim: &mut Simulation, command: Command) -> Result<(), Rejection> {
    let sequence = sim.next_sequence(governor()).unwrap();
    let execute_at = sim.snapshot().tick().next().unwrap();
    let request = Request {
        sequence,
        execute_at,
        command,
    };
    sim.submit(governor(), request).unwrap();
    sim.step().unwrap();
    sim.receipt(governor(), sequence).unwrap().outcome
}

fn run_to(sim: &mut Simulation, tick: u64) {
    while sim.snapshot().tick().get() < tick {
        sim.step().unwrap();
    }
}

fn at(sim: &Simulation, x: u32, z: u32) -> CellUse {
    sim.snapshot().land_use().at(cell(x, z))
}

fn treasury(s: &Snapshot) -> u64 {
    s.nation(home()).unwrap().treasury_minor
}

#[test]
fn a_bent_and_slanting_road_is_one_order_that_opens_the_lots_beside_it() {
    let mut sim = game();
    let points = [(70, 119), (70, 124), (80, 130), (84, 140)];
    let path = course(&points);
    assert_eq!(order(&mut sim, build(&points, STREET)), Ok(()));
    let ordered = sim.snapshot().tick().get();
    // The first cell is a street of the town already.
    let new = path.length() - 1;
    let project = sim.snapshot().nation(home()).unwrap().public_projects[0];
    assert_eq!(
        project.finish_at.get(),
        ordered + 20 * u64::from(new),
        "two days a cell"
    );
    run_to(&mut sim, project.finish_at.get());
    let s = sim.snapshot();
    assert!(
        path.cells()
            .all(|c| s.land_use().at(c) == CellUse::Road(STREET))
    );
    assert!(s.land_use().reachable(s.map(), cell(75, 128)));
}

#[test]
fn a_wider_road_costs_more_to_build_and_to_keep() {
    let mut last = (0, 0, 0);
    for kind in RoadKind::ALL {
        let mut sim = game();
        let s = sim.snapshot();
        let plan = s.plan_road(home(), &course(&[(70, 120), (70, 129)]), kind);
        assert_eq!((plan.changed, plan.outcome), (10, Ok(())));
        assert_eq!(
            order(&mut sim, build(&[(70, 120), (70, 129)], kind)),
            Ok(())
        );
        assert_eq!(treasury(&s) - treasury(&sim.snapshot()), plan.cost_minor);
        run_to(&mut sim, 900);
        assert_eq!(at(&sim, 70, 125), CellUse::Road(kind));
        let kept = sim.snapshot().nation(home()).unwrap().budget.unwrap();
        let now = (plan.cost_minor, plan.ticks, kept.last_month.upkeep_due);
        assert!(now.0 > last.0 && now.1 > last.1 && now.2 > last.2);
        last = now;
    }
}

#[test]
fn a_road_stays_open_while_it_is_made_wider_and_is_never_made_narrower() {
    let mut sim = game();
    let s = sim.snapshot();
    let street = [(74, 105), (74, 108)];
    let plan = s.plan_road(home(), &course(&street), AVENUE);
    assert!(plan.steps.iter().all(|&(_, s)| s == RoadStep::Widen));
    let lot = cell(75, 107);
    assert!(s.land_use().reachable(s.map(), lot));
    assert_eq!(order(&mut sim, build(&street, AVENUE)), Ok(()));
    let widening = CellUse::Widening {
        from: STREET,
        to: AVENUE,
    };
    assert_eq!(at(&sim, 74, 107), widening);
    let s = sim.snapshot();
    assert!(s.land_use().reachable(s.map(), lot));
    // Upkeep follows the road that is open.
    run_to(&mut sim, 300);
    assert_eq!(at(&sim, 74, 107), CellUse::Road(AVENUE));
    assert_eq!(
        order(&mut sim, build(&street, STREET)),
        Err(Rejection::Unchanged)
    );
    // A new road that starts on a street leaves that street as it is.
    assert_eq!(
        order(&mut sim, build(&[(75, 119), (75, 122)], AVENUE)),
        Ok(())
    );
    assert_eq!(at(&sim, 75, 119), CellUse::Road(STREET));
    assert_eq!(at(&sim, 75, 120), CellUse::RoadWorks(AVENUE));
}

#[test]
fn a_road_keeps_its_distance_from_another() {
    let mut sim = game();
    // Along the southern street, one row below it.
    let beside = [(70, 120), (74, 120)];
    assert_eq!(
        order(&mut sim, build(&beside, STREET)),
        Err(Rejection::TooClose)
    );
    // A turn within two cells of itself would be a yard as well.
    let hairpin = [(70, 120), (70, 125), (71, 125), (71, 121)];
    assert_eq!(
        order(&mut sim, build(&hairpin, STREET)),
        Err(Rejection::TooClose)
    );
    // A slanting road is a staircase. Another may start in the corner of a step.
    let slanting = [(75, 120), (80, 125)];
    assert_eq!(order(&mut sim, build(&slanting, STREET)), Ok(()));
    let path = course(&slanting);
    let step = path.cells().nth(4).unwrap().coordinates();
    let corner = (step.0 + 1, step.1);
    let corner = if path.cells().any(|c| c.coordinates() == corner) {
        (step.0, step.1 - 1)
    } else {
        corner
    };
    let away = [corner, (corner.0 + 4, corner.1)];
    assert_eq!(order(&mut sim, build(&away, STREET)), Ok(()));
    // One row of lots between them is enough.
    let apart = [(70, 120), (70, 121), (62, 121)];
    assert_eq!(order(&mut sim, build(&apart, STREET)), Ok(()));
}

#[test]
fn each_crew_works_on_its_orders_in_turn() {
    let mut sim = game();
    let roads = [
        [(70, 120), (70, 124)],
        // From the end of the road that is still under construction.
        [(70, 125), (74, 125)],
        [(75, 120), (75, 121)],
    ];
    for road in &roads {
        assert_eq!(order(&mut sim, build(road, STREET)), Ok(()));
    }
    // The clinic does not wait for the roads, and a second one waits for it.
    assert_eq!(order(&mut sim, clinic(78, 120)), Ok(()));
    assert_eq!(order(&mut sim, clinic(79, 120)), Ok(()));
    let s = sim.snapshot();
    let n = s.nation(home()).unwrap();
    let times: Vec<_> = n
        .public_projects
        .iter()
        .map(|p| (p.started_at.get(), p.finish_at.get()))
        .collect();
    assert_eq!(
        times,
        [(1, 101), (101, 201), (201, 241), (4, 1_804), (1_804, 3_604)]
    );
    let crews: u32 = 2 * 12;
    let others = n.projects.iter().map(|p| p.workers).sum::<u32>()
        + n.business_projects.iter().map(|p| p.workers).sum::<u32>();
    assert_eq!(n.employment().construction, crews + others);
    run_to(&mut sim, 200);
    assert_eq!(at(&sim, 70, 124), CellUse::Road(STREET));
    assert_eq!(at(&sim, 74, 125), CellUse::RoadWorks(STREET));
    run_to(&mut sim, 3_604);
    let s = sim.snapshot();
    let n = s.nation(home()).unwrap();
    assert!(n.public_projects.is_empty());
    assert_eq!(n.clinics.len(), 2);
}

#[test]
fn a_wider_order_over_waiting_works_replaces_them_and_is_built_once() {
    let mut sim = game();
    let road = [(70, 120), (70, 129)];
    assert_eq!(order(&mut sim, build(&road, STREET)), Ok(()));
    assert_eq!(
        order(&mut sim, build(&[(70, 125), (70, 129)], AVENUE)),
        Ok(())
    );
    run_to(&mut sim, 201);
    assert_eq!(at(&sim, 70, 124), CellUse::Road(STREET));
    assert_eq!(at(&sim, 70, 126), CellUse::RoadWorks(AVENUE));
    run_to(&mut sim, 401);
    assert_eq!(at(&sim, 70, 126), CellUse::Road(AVENUE));
    assert!(
        sim.snapshot()
            .nation(home())
            .unwrap()
            .public_projects
            .is_empty()
    );
}

#[test]
fn a_crew_takes_only_so_many_orders() {
    let mut sim = Simulation::from_toml(GRID_SCENARIO, None).unwrap();
    for i in 0..LONGEST_QUEUE as u32 {
        let road = [(70, 120 + 2 * i), (70, 121 + 2 * i)];
        assert_eq!(order(&mut sim, build(&road, STREET)), Ok(()));
    }
    let more = [(75, 120), (75, 121)];
    assert_eq!(
        order(&mut sim, build(&more, STREET)),
        Err(Rejection::QueueFull)
    );
    run_to(&mut sim, 41);
    assert_eq!(order(&mut sim, build(&more, STREET)), Ok(()));
}

#[test]
fn a_road_can_be_taken_up_unless_something_needs_it() {
    let mut sim = game();
    let road = [(70, 120), (70, 129)];
    assert_eq!(order(&mut sim, build(&road, STREET)), Ok(()));
    assert_eq!(
        order(&mut sim, remove(&road)),
        Err(Rejection::AlreadyPending),
        "the crew is still at it"
    );
    run_to(&mut sim, 201);
    let before = sim.snapshot();
    let upkeep = |s: &Snapshot| {
        s.nation(home())
            .unwrap()
            .budget
            .unwrap()
            .last_month
            .upkeep_due
    };
    // The middle would leave the far end on its own.
    assert_eq!(
        order(&mut sim, remove(&[(70, 124), (70, 125)])),
        Err(Rejection::CutsOff)
    );
    assert_eq!(order(&mut sim, remove(&[(70, 125), (70, 129)])), Ok(()));
    let facts: Vec<_> = sim.events().iter().map(|e| e.fact).collect();
    assert_eq!(
        facts,
        [
            Fact::AdministrationPaid {
                amount_minor: 5_000
            },
            Fact::RoadRemoved { cells: 5 }
        ]
    );
    let s = sim.snapshot();
    assert_eq!(treasury(&before) - treasury(&s), 5_000);
    assert_eq!(at(&sim, 70, 127), CellUse::Unzoned);
    assert_eq!(at(&sim, 70, 124), CellUse::Road(STREET));
    assert!(!s.land_use().reachable(s.map(), cell(71, 128)));
    run_to(&mut sim, 300);
    let with_five = upkeep(&sim.snapshot());
    // A clinic on its only road keeps that road.
    assert_eq!(order(&mut sim, clinic(71, 124)), Ok(()));
    assert_eq!(
        order(&mut sim, remove(&[(70, 122), (70, 124)])),
        Err(Rejection::CutsOff)
    );
    // Homes of the opening town stand on this one.
    assert_eq!(
        order(&mut sim, remove(&[(60, 85), (60, 95)])),
        Err(Rejection::CutsOff)
    );
    assert_eq!(
        order(&mut sim, remove(&[(90, 130), (90, 131)])),
        Err(Rejection::Unchanged),
        "no road there"
    );
    assert_eq!(with_five % 500, 0);
}

#[test]
fn a_loop_may_lose_one_side() {
    let mut sim = game();
    let ring = [(71, 119), (71, 125), (77, 125), (77, 119)];
    assert_eq!(order(&mut sim, build(&ring, STREET)), Ok(()));
    run_to(&mut sim, 1_000);
    assert_eq!(order(&mut sim, remove(&[(73, 125), (75, 125)])), Ok(()));
    assert_eq!(at(&sim, 72, 125), CellUse::Road(STREET));
}

/// A preview asks the same rules, so it must give the answer and the price
/// that the order then gets, on the real map with rivers, hills and homes.
#[test]
fn a_plan_answers_as_the_order_does() {
    let mut sim = Simulation::from_toml(TERM_SCENARIO, None).unwrap();
    let start = sim.snapshot();
    let (cx, cz) = start.town(home()).unwrap().centre();
    let mut seed = 7_u32;
    let mut pick = |n: u32| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) % n
    };
    let (mut taken, mut refused) = (0, std::collections::BTreeSet::new());
    for i in 0..800 {
        let mut point = || (cx as u32 - 60 + pick(120), cz as u32 - 60 + pick(120));
        let (a, b) = (point(), point());
        let near = (b.0.min(a.0 + 14), b.1.min(a.1 + 14));
        let path = course(&[a, near]);
        let kind = RoadKind::ALL[i % 3];
        let s = sim.snapshot();
        let (plan, command) = if i % 4 == 3 {
            let command = Command::RemoveRoad {
                nation: home(),
                path,
            };
            (s.plan_removal(home(), &path), command)
        } else {
            let command = Command::BuildRoad {
                nation: home(),
                path,
                kind,
            };
            (s.plan_road(home(), &path, kind), command)
        };
        let answer = order(&mut sim, command);
        assert_eq!(answer, plan.outcome, "{command:?}");
        let ours = sim
            .events()
            .iter()
            .filter(|e| e.request.actor == governor());
        let paid: u64 = ours
            .map(|e| match e.fact {
                Fact::AdministrationPaid { amount_minor } => amount_minor,
                Fact::WorksStarted {
                    materials_minor,
                    wages_minor,
                    ..
                } => materials_minor + wages_minor,
                _ => 0,
            })
            .sum();
        let price = if answer.is_ok() { plan.cost_minor } else { 0 };
        assert_eq!(paid, price, "{command:?}");
        match answer {
            Ok(()) => taken += 1,
            Err(reason) => {
                refused.insert(format!("{reason:?}"));
            }
        }
        let next = sim.snapshot().tick().get() + 40;
        run_to(&mut sim, next);
    }
    assert!(taken > 15, "{taken}");
    for reason in [
        "NoEligibleSite",
        "Occupied",
        "NotConnected",
        "CutsOff",
        "TooClose",
    ] {
        assert!(refused.contains(reason), "{reason} not in {refused:?}");
    }
}

#[test]
fn waiting_works_and_removals_replay_from_a_checkpoint() {
    let mut sim = game();
    let road = [(70, 119), (72, 128), (80, 126)];
    assert_eq!(order(&mut sim, build(&road, AVENUE)), Ok(()));
    assert_eq!(
        order(&mut sim, build(&[(75, 119), (75, 122)], RoadKind::Lane)),
        Ok(())
    );
    run_to(&mut sim, 900);
    assert_eq!(order(&mut sim, remove(&[(75, 121), (75, 122)])), Ok(()));
    assert_eq!(
        order(&mut sim, build(&[(75, 120), (75, 124)], STREET)),
        Ok(())
    );
    let saved = sim.checkpoint().unwrap();
    let json = serde_json::to_string(&saved).unwrap();
    let read: simulation::Checkpoint = serde_json::from_str(&json).unwrap();
    let mut resumed = Simulation::from_checkpoint(GRID_SCENARIO, &read).unwrap();
    run_to(&mut sim, 1_500);
    run_to(&mut resumed, 1_500);
    assert_eq!(resumed.snapshot(), sim.snapshot());
}

/// The real map, with a road from the town down to the lake south of it.
fn lakeside() -> Simulation {
    let mut sim = Simulation::from_toml(TERM_SCENARIO, None).unwrap();
    let down = [(81, 135), (81, 140), (73, 140), (73, 145)];
    assert_eq!(order(&mut sim, build(&down, STREET)), Ok(()));
    sim
}

/// Over eight cells of the lake.
const ACROSS: [(u32, u32); 2] = [(73, 145), (73, 156)];

fn why(sim: &Simulation, points: &[(u32, u32)], kind: RoadKind) -> Rejection {
    let plan = sim.snapshot().plan_road(home(), &course(points), kind);
    plan.outcome.unwrap_err()
}

#[test]
fn a_road_over_water_is_a_bridge_that_costs_more() {
    let mut sim = lakeside();
    let s = sim.snapshot();
    let plan = s.plan_road(home(), &course(&ACROSS), STREET);
    assert_eq!((plan.outcome, plan.changed), (Ok(()), 11));
    assert_eq!(plan.bridge_metres, 8 * 16);
    let land = s.plan_road(home(), &course(&[(73, 140), (62, 140)]), STREET);
    assert_eq!((land.changed, land.bridge_metres), (11, 0));
    assert!(plan.cost_minor > 3 * land.cost_minor && plan.ticks > 2 * land.ticks);

    assert_eq!(order(&mut sim, build(&ACROSS, STREET)), Ok(()));
    assert_eq!(treasury(&s) - treasury(&sim.snapshot()), plan.cost_minor);
    assert_eq!(at(&sim, 73, 150), CellUse::RoadWorks(STREET));
    let upkeep = |sim: &Simulation| {
        let n = *sim
            .snapshot()
            .nation(home())
            .unwrap()
            .budget
            .as_ref()
            .unwrap();
        n.last_month.upkeep_due
    };
    run_to(&mut sim, 600);
    let before = upkeep(&sim);
    run_to(&mut sim, 1_500);
    assert_eq!(at(&sim, 73, 150), CellUse::Road(STREET));
    // Eight cells of bridge, three on land.
    assert_eq!(upkeep(&sim) - before, 8 * 1_200 + 3 * 300);
    // The far shore is open now, but nobody can live off the bridge itself.
    let s = sim.snapshot();
    assert!(s.land_use().reachable(s.map(), cell(74, 156)));
    let beside = [(68, 144), (68, 156)];
    assert_eq!(
        order(&mut sim, build(&[(73, 144), (68, 144)], STREET)),
        Ok(())
    );
    assert_eq!(order(&mut sim, build(&beside, STREET)), Ok(()));
    run_to(&mut sim, 3_500);
    let s = sim.snapshot();
    assert_eq!(s.land_use().at(cell(68, 146)), CellUse::Road(STREET));
    assert!(!s.land_use().reachable(s.map(), cell(67, 146)));

    // Bridges replay as every order does.
    let saved = sim.checkpoint().unwrap();
    let resumed = Simulation::from_checkpoint(TERM_SCENARIO, &saved).unwrap();
    assert_eq!(resumed.snapshot(), sim.snapshot());
}

#[test]
fn a_bridge_goes_from_shore_to_shore_without_a_junction() {
    let mut sim = lakeside();
    let to = |points: &[(u32, u32)]| why(&sim, points, STREET);
    assert_eq!(to(&[(73, 145), (73, 150)]), Rejection::NoLanding);
    // It may bend, but not wander.
    let wide = [(70, 145), (70, 152), (76, 152), (76, 145)];
    let wide: Vec<_> = [(73, 145)].into_iter().chain(wide).collect();
    assert_eq!(to(&wide), Rejection::BridgeTooLong);
    let west = [(73, 145), (73, 149), (60, 149), (60, 140)];
    assert_eq!(to(&west), Rejection::BridgeTooLong);
    assert_eq!(LONGEST_BRIDGE, 192);
    // It is painted wrong only over the water.
    let plan = sim.snapshot().plan_road(home(), &course(&west), STREET);
    for (c, step) in plan.steps {
        let wrong = matches!(step, RoadStep::Refused(_));
        assert_eq!(wrong, sim.snapshot().map().is_water(c), "{c:?}");
    }

    assert_eq!(order(&mut sim, build(&ACROSS, STREET)), Ok(()));
    // Nothing crosses it or meets it, in the water or on the shore beside it.
    let north = [(73, 144), (70, 144), (70, 147), (76, 147), (76, 144)];
    assert_eq!(why(&sim, &north, STREET), Rejection::TooClose);
    run_to(&mut sim, 1_500);
    // It is made wider and taken up as a whole.
    let part = [(73, 145), (73, 149)];
    assert_eq!(why(&sim, &part, AVENUE), Rejection::NoLanding);
    assert_eq!(why(&sim, &ACROSS, STREET), Rejection::Unchanged);
    assert_eq!(order(&mut sim, build(&ACROSS, AVENUE)), Ok(()));
    run_to(&mut sim, 3_000);
    assert_eq!(at(&sim, 73, 149), CellUse::Road(AVENUE));
    for part in [&part[..], &[(73, 145), (73, 145)], &[(73, 150), (73, 156)]] {
        assert_eq!(order(&mut sim, remove(part)), Err(Rejection::NoLanding));
    }
    let whole = [(73, 146), (73, 156)];
    assert_eq!(order(&mut sim, remove(&whole)), Ok(()));
    assert_eq!(at(&sim, 73, 149), CellUse::Unzoned);
}

#[test]
fn a_bridge_reaches_as_far_when_it_slants() {
    let sim = lakeside();
    let s = sim.snapshot();
    // From dry cells of the north shore, at many angles.
    let (mut straight, mut slanting) = (0, 0);
    for (x, z) in (60..125)
        .step_by(3)
        .flat_map(|x| (145..153).map(move |z| (x, z)))
    {
        for (dx, dz) in (0..=24)
            .step_by(3)
            .flat_map(|dx| (8..14).map(move |dz| (dx, dz)))
        {
            let path = course(&[(x, z), (x + dx, z + dz)]);
            let plan = s.plan_road(home(), &path, STREET);
            let refused = |r| plan.steps.iter().any(|s| s.1 == RoadStep::Refused(r));
            if refused(Rejection::BridgeTooLong) || refused(Rejection::NoLanding) {
                continue;
            }
            // One that touches the shore on its way is several bridges.
            let wet = |c: &Cell| s.map().is_water(*c);
            let cells: Vec<_> = path.cells().collect();
            let runs = cells
                .chunk_by(|a, b| wet(a) == wet(b))
                .filter(|r| wet(&r[0]));
            if runs.count() == 1 && plan.bridge_metres > 0 {
                assert!(plan.bridge_metres <= LONGEST_BRIDGE, "{plan:?}");
                let best = if dx > 5 { &mut slanting } else { &mut straight };
                *best = plan.bridge_metres.max(*best);
            }
        }
    }
    assert!(straight > 140 && slanting > 160, "{straight} {slanting}");
}
