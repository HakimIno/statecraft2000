//! Roads as curves: what they open, cost and pull down, and what refuses them.
use game_core::{
    NationId,
    commands::{ActorId, Command, Fact, Rejection, Request, Service},
    curve::Point,
    grid::{Cell, CellUse},
    net::middle,
    plot::Flare,
    road::{Course, Picked, RoadKind},
};
use simulation::{
    GRID_SCENARIO, LONGEST_BRIDGE, LandUse, RoadPlan, Simulation, Snapshot, TERM_SCENARIO,
};

const STREET: RoadKind = RoadKind::Street;

fn cell(x: u32, z: u32) -> Cell {
    Cell::new(x, z).unwrap()
}

fn p((x, z): (u32, u32)) -> Point {
    middle(cell(x, z))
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

/// Straight from the middle of one cell to that of another.
fn straight(a: (u32, u32), b: (u32, u32)) -> Course {
    Course::straight(p(a), p(b)).unwrap()
}

fn build(course: Course, kind: RoadKind) -> Command {
    Command::BuildRoad {
        nation: home(),
        course,
        kind,
    }
}

fn change(roads: Picked, kind: RoadKind) -> Command {
    Command::ChangeRoad {
        nation: home(),
        roads,
        kind,
        turn: false,
    }
}

fn remove(roads: Picked) -> Command {
    Command::RemoveRoad {
        nation: home(),
        roads,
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

/// The road that passes a cell.
fn road_at(s: &Snapshot, at: (u32, u32)) -> u32 {
    s.land_use().net().nearest(p(at), 300).unwrap().0
}

fn picked(s: &Snapshot, at: &[(u32, u32)]) -> Picked {
    Picked::of(at.iter().map(|&at| road_at(s, at))).unwrap()
}

fn treasury(s: &Snapshot) -> u64 {
    s.nation(home()).unwrap().treasury_minor
}

fn upkeep(s: &Snapshot) -> u64 {
    let budget = s.nation(home()).unwrap().budget.unwrap();
    budget.last_month.upkeep_due
}

/// Every account on the map, with what is held for wages.
fn money(s: &Snapshot) -> u128 {
    let nation = |id: &NationId| {
        let n = s.nation(*id).unwrap();
        let b = n.budget.unwrap();
        let held = n.projects.iter().map(|p| p.escrow.wages_minor);
        let held = held.chain(n.public_projects.iter().map(|p| p.escrow.wages_minor));
        let held = held.chain(n.business_projects.iter().map(|p| p.escrow.wages_minor));
        let accounts = [
            n.treasury_minor,
            n.administration_minor,
            n.households_minor,
            n.developer_minor,
            n.supplier_minor,
            b.employers_minor,
            b.creditors_minor,
        ];
        accounts
            .into_iter()
            .chain(held)
            .map(u128::from)
            .sum::<u128>()
    };
    s.nations().iter().map(nation).sum()
}

#[test]
fn a_curved_road_is_open_at_once_and_so_are_the_lots_beside_it() {
    let mut sim = game();
    let bend = [p((71, 135)), p((85, 135))];
    let course = Course::new(p((70, 119)), &[bend], [0, 0]).unwrap();
    let before = sim.snapshot();
    assert_eq!(order(&mut sim, build(course, STREET)), Ok(()));
    let s = sim.snapshot();
    assert_eq!(s.nation(home()).unwrap().public_projects, []);
    let line = course.curves().next().unwrap().line();
    for (at, _) in line.steps(400) {
        let cell = game_core::net::cell_of(at).unwrap();
        let near = s.land_use().net().cover(cell);
        let paved = s.land_use().at(cell) == CellUse::Road(STREET);
        assert_eq!(near.is_some(), paved);
    }
    let lots = |s: &Snapshot| s.land_use().plots().iter().count();
    let more = lots(&s) - lots(&before);
    // Two sides of 350 m, without the start at the street of the town, and with
    // no gaps in the bend.
    assert!((40..=48).contains(&more), "{more}");
    // Most of them lean with the bend, for a guest as well.
    let plots = s.land_use().plots().iter();
    let leaning = plots.filter(|(_, lot)| lot.flare != Flare::default());
    assert!(leaning.count() > 24);
    let known = LandUse::from_view(&before.opening_land_use(), &s.view_for(None));
    assert_eq!(&known, s.land_use());
    // The street it leaves was cut in two there.
    let [old, new] = [&before, &s].map(|s| s.land_use().net().len());
    assert_eq!(new, old + 2);
    assert_eq!(s.land_use().net().at_node(p((70, 119))).len(), 3);
}

#[test]
fn a_larger_road_costs_more_to_build_and_to_keep() {
    let mut last = (0, 0);
    let mut worth = Vec::new();
    for kind in RoadKind::ALL {
        let mut sim = game();
        let s = sim.snapshot();
        let course = straight((70, 122), (70, 137));
        let plan = s.plan_road(home(), &course, kind);
        assert_eq!((plan.metres, plan.outcome), (240, Ok(())), "{kind:?}");
        assert_eq!(order(&mut sim, build(course, kind)), Ok(()));
        assert_eq!(treasury(&s) - treasury(&sim.snapshot()), plan.cost_minor);
        run_to(&mut sim, 301);
        let kept = upkeep(&sim.snapshot());
        worth.push((kind, plan.cost_minor, kept));
        let now = (plan.cost_minor, kept);
        if [
            RoadKind::Lane,
            STREET,
            RoadKind::Avenue,
            RoadKind::Boulevard,
        ]
        .contains(&kind)
        {
            assert!(now.0 > last.0 && now.1 > last.1, "{kind:?}");
            last = now;
        }
    }
    assert!(worth.iter().all(|w| w.1 <= worth[12].1), "{worth:?}");
}

/// Roads may lie anywhere. One that leads nowhere serves nobody yet.
#[test]
fn lots_come_with_the_way_to_the_town() {
    let mut sim = game();
    let away = straight((70, 130), (90, 134));
    assert_eq!(order(&mut sim, build(away, STREET)), Ok(()));
    let s = sim.snapshot();
    assert!(s.land_use().is_cut_off(road_at(&s, (70, 130))));
    assert_eq!(
        order(&mut sim, clinic(80, 133)),
        Err(Rejection::NotConnected)
    );
    // A way for people on foot does not change that, but a street does.
    let link = straight((70, 119), (70, 130));
    assert_eq!(order(&mut sim, build(link, RoadKind::Path)), Ok(()));
    assert!(!sim.snapshot().land_use().reachable(cell(80, 133)));
    let path = picked(&sim.snapshot(), &[(70, 125)]);
    assert_eq!(order(&mut sim, change(path, STREET)), Ok(()));
    assert!(sim.snapshot().land_use().reachable(cell(80, 133)));
    assert_eq!(order(&mut sim, clinic(80, 133)), Ok(()));
    // Now the clinic needs the whole way.
    let link = picked(&sim.snapshot(), &[(70, 125)]);
    assert_eq!(order(&mut sim, remove(link)), Err(Rejection::CutsOff));
}

#[test]
fn a_road_through_houses_pulls_them_down_for_a_price() {
    let mut sim = game();
    run_to(&mut sim, 45);
    let s = sim.snapshot();
    // Across four blocks of homes.
    let course = straight((61, 79), (82, 97));
    let plan = s.plan_road(home(), &course, STREET);
    assert_eq!(plan.outcome, Ok(()));
    assert!(plan.homes() >= 100, "{}", plan.homes());
    assert!(plan.razed.iter().all(|r| r.homes == 0 || r.paid_minor > 0));
    assert_eq!(order(&mut sim, build(course, STREET)), Ok(()));
    let gone: Vec<Fact> = sim.events().iter().map(|e| e.fact).collect();
    let gone = gone.iter().filter(|f| matches!(f, Fact::Demolished { .. }));
    assert_eq!(gone.count(), plan.razed.len());
    let now = sim.snapshot();
    let [a, b] = [&s, &now].map(|s| s.nation(home()).unwrap());
    assert_eq!(a.housing_slots - b.housing_slots, plan.homes());
    assert_eq!(a.jobs - b.jobs, plan.jobs());
    assert_eq!(a.treasury_minor - b.treasury_minor, plan.cost_minor);
    assert!(
        b.households_minor > a.households_minor,
        "they owned their homes"
    );
    assert_eq!(money(&s), money(&now));
    let view = now.world_view();
    for r in &plan.razed {
        assert_eq!(view.parcel(r.cell).occupant, None);
        let chunk = r.cell.chunk_address().0;
        assert!(view.structures_in_chunk(chunk).all(|o| o.cell != r.cell));
    }
    assert_eq!(now.view_for(None).cleared.len(), plan.razed.len());
    // Nobody else moved house.
    let town = s.town(home()).unwrap();
    for o in town.iter().filter(|o| !b.cleared.has(o.cell)) {
        let [was, is] = [&s, &now].map(|s| s.land_use().plots().at(o.cell).copied());
        assert!(was.is_none() || was == is, "{:?}", o.cell);
    }
    // The ground is free again, for the next house or the next road.
    run_to(&mut sim, 700);
    assert_eq!(money(&sim.snapshot()), money(&s));
}

#[test]
fn the_governor_pulls_down_what_stands_on_a_lot() {
    let mut sim = game();
    let demolish = |x, z| Command::Demolish {
        nation: home(),
        cell: cell(x, z),
    };
    let s = sim.snapshot();
    let first = s.town(home()).unwrap().iter().next().unwrap().cell;
    let (x, z) = first.coordinates();
    let (gone, fee) = s.plan_demolition(home(), first).unwrap();
    assert_eq!((gone.homes, gone.jobs), (10, 0));
    assert_eq!(order(&mut sim, demolish(x, z)), Ok(()));
    let now = sim.snapshot();
    assert_eq!(treasury(&s) - treasury(&now), gone.paid_minor + fee);
    assert_eq!(money(&s), money(&now));
    assert_eq!(order(&mut sim, demolish(x, z)), Err(Rejection::Unchanged));
    assert_eq!(
        order(&mut sim, demolish(600, 120)),
        Err(Rejection::NoEligibleSite)
    );
    // A clinic under construction. Its crew is paid and goes home.
    assert_eq!(order(&mut sim, clinic(71, 120)), Ok(()));
    assert_eq!(order(&mut sim, demolish(71, 120)), Ok(()));
    let n = sim.snapshot().nation(home()).unwrap().clone();
    assert!(n.public_projects.is_empty() && n.clinics.is_empty());
    assert_eq!(money(&sim.snapshot()), money(&s));
    run_to(&mut sim, 2_000);
    assert!(sim.snapshot().nation(home()).unwrap().clinics.is_empty());
    // It all comes back from a save.
    let saved = sim.checkpoint().unwrap();
    let mut again = Simulation::from_checkpoint(GRID_SCENARIO, &saved).unwrap();
    run_to(&mut sim, 2_400);
    run_to(&mut again, 2_400);
    assert_eq!(again.snapshot(), sim.snapshot());
}

#[test]
fn a_road_changes_its_kind_both_ways_and_turns() {
    let mut sim = game();
    // A block without houses to the south.
    let road = [(72, 119), (77, 119)];
    let s = sim.snapshot();
    let own = picked(&s, &road);
    let plan = s.plan_change(home(), &own, RoadKind::Boulevard, false);
    assert_eq!((plan.metres, plan.outcome), (160, Ok(())));
    assert_eq!(order(&mut sim, change(own, RoadKind::Boulevard)), Ok(()));
    let s = sim.snapshot();
    let kind = |s: &Snapshot| s.land_use().net().get(road_at(s, (72, 119))).unwrap().kind;
    assert_eq!(kind(&s), RoadKind::Boulevard);
    // The lots beside it stepped back.
    let plot = s.land_use().plots().at(cell(77, 120)).unwrap();
    assert_eq!(plot.at.distance(plot.front), RoadKind::Boulevard.front());
    assert_eq!(
        order(&mut sim, change(own, RoadKind::Boulevard)),
        Err(Rejection::Unchanged)
    );
    assert_eq!(order(&mut sim, change(own, RoadKind::OneWay)), Ok(()));
    let turn = Command::ChangeRoad {
        nation: home(),
        roads: own,
        kind: RoadKind::OneWay,
        turn: true,
    };
    let [a, b] = [&s, &sim.snapshot()].map(|s| s.land_use().net().get(own.ids()[0]).unwrap().curve);
    assert_eq!(a, b);
    let before = sim.snapshot();
    assert_eq!(order(&mut sim, turn), Ok(()));
    let now = sim.snapshot();
    assert_eq!(treasury(&before) - treasury(&now), 5_000, "only paper");
    let turned = now.land_use().net().get(own.ids()[0]).unwrap().curve;
    assert_eq!((turned.a, turned.c), (b.c, b.a));
    // Homes would lose their only way, where no street around the corner has
    // room for them.
    let cuts_off = |&(id, _): &(u32, &game_core::net::Segment)| {
        let own = Picked::of([id]).unwrap();
        let plan = now.plan_change(home(), &own, RoadKind::Expressway, false);
        plan.outcome == Err(Rejection::CutsOff)
    };
    let (homes, _) = now.land_use().net().iter().find(cuts_off).unwrap();
    let homes = Picked::of([homes]).unwrap();
    assert_eq!(
        order(&mut sim, change(homes, RoadKind::Expressway)),
        Err(Rejection::CutsOff)
    );
}

#[test]
fn a_road_can_be_taken_up_unless_something_needs_it() {
    let mut sim = game();
    assert_eq!(
        order(&mut sim, build(straight((70, 119), (70, 140)), STREET)),
        Ok(())
    );
    let before = sim.snapshot();
    let own = picked(&before, &[(70, 130)]);
    assert_eq!(order(&mut sim, remove(own)), Ok(()));
    let facts: Vec<_> = sim.events().iter().map(|e| e.fact).collect();
    let amount_minor = 5_000;
    assert_eq!(
        facts,
        [
            Fact::AdministrationPaid { amount_minor },
            Fact::RoadRemoved { metres: 336 }
        ]
    );
    let s = sim.snapshot();
    assert_eq!(treasury(&before) - treasury(&s), 5_000);
    assert_eq!(s.land_use().at(cell(70, 127)), CellUse::Unzoned);
    assert!(!s.land_use().reachable(cell(71, 128)));
    assert_eq!(
        order(&mut sim, remove(own)),
        Err(Rejection::NoEligibleSite),
        "gone"
    );
    // Homes of the opening town stand on this one.
    let homes = picked(&s, &[(64, 86)]);
    assert_eq!(order(&mut sim, remove(homes)), Err(Rejection::CutsOff));
    assert_eq!(sim.snapshot().land_use(), s.land_use());
}

/// A preview asks the same rules, so it must give the answer and the price
/// that the order then gets, on the real map with rivers, hills and homes. The
/// roads, lots and accounts stay in order whatever is asked.
#[test]
fn a_plan_answers_as_the_order_does() {
    let rich = TERM_SCENARIO.replacen("treasury_minor = ", "treasury_minor = 1", 1);
    let mut sim = Simulation::from_toml(&rich, None).unwrap();
    let start = sim.snapshot();
    let (cx, cz) = start.town(home()).unwrap().centre();
    let mut seed = 7_u32;
    let mut pick = |n: i32| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((seed >> 8) % n as u32) as i32
    };
    let (mut taken, mut refused) = (0, std::collections::BTreeSet::new());
    for i in 0..400 {
        let s = sim.snapshot();
        let kind = RoadKind::ALL[pick(15) as usize];
        let own = s.land_use().net().iter().filter(|(_, r)| r.owner == home());
        let ids: Vec<u32> = own.map(|(id, _)| id).collect();
        let some = Picked::of((0..1 + pick(3)).map(|_| ids[pick(ids.len() as i32) as usize]));
        let some = some.unwrap();
        let (plan, command): (RoadPlan, _) = match i % 6 {
            4 => (s.plan_removal(home(), &some), remove(some)),
            5 => (
                s.plan_change(home(), &some, kind, false),
                change(some, kind),
            ),
            _ => {
                let near = |v: u64, d: i32| v as i32 * 1_600 + d;
                let a = Point::new(
                    near(cx, pick(160_000) - 80_000),
                    near(cz, pick(160_000) - 80_000),
                );
                let mut by =
                    |o: Point, r: i32| Point::new(o.x + pick(2 * r) - r, o.z + pick(2 * r) - r);
                let end = by(a, 20_000);
                let legs = [[by(a.middle(end), 3_000), end]];
                // Roads of eight metres pass over the ground and join each other. Those
                // of three are too low for the one and too low for the other.
                let rise = [[0, 0], [3, 3], [0, 0], [8, 8]][i % 4];
                let course = Course::new(a, &legs, rise).unwrap();
                (s.plan_road(home(), &course, kind), build(course, kind))
            }
        };
        let answer = order(&mut sim, command);
        assert_eq!(answer, plan.outcome, "{command:?}");
        let now = sim.snapshot();
        assert_eq!(money(&s), money(&now), "{command:?}");
        match answer {
            Ok(()) => {
                taken += 1;
                assert_eq!(Some(now.land_use()), plan.land.as_ref());
            }
            Err(reason) => {
                assert_eq!(now.land_use(), s.land_use());
                refused.insert(format!("{reason:?}"));
            }
        }
        assert_eq!(answer.is_err() && reason_needs_place(plan.outcome), {
            answer.is_err() && reason_needs_place(plan.outcome) && plan.refused_at.is_some()
        });
        // Everything that stands and had a lot still has one.
        let n = now.nation(home()).unwrap();
        let town = now.town(home()).unwrap();
        let standing = town.iter().filter(|o| !n.cleared.has(o.cell));
        assert!(
            standing
                .into_iter()
                .all(|o| now.land_use().reachable(o.cell))
        );
    }
    assert!(taken > 60, "{taken}");
    for reason in ["CutsOff", "NoEligibleSite", "TooSharp", "TooLow"] {
        assert!(
            refused.contains(reason),
            "{reason} never came up: {refused:?}"
        );
    }
    let saved = sim.checkpoint().unwrap();
    let again = Simulation::from_checkpoint(&rich, &saved).unwrap();
    assert_eq!(again.snapshot(), sim.snapshot());
    // A client that knows the opening plan learns the same land from a view.
    let s = sim.snapshot();
    let known = LandUse::from_view(&start.opening_land_use(), &s.view_for(None));
    assert_eq!(&known, s.land_use());
}

/// Refusals that the player has to find on the map.
fn reason_needs_place(outcome: Result<(), Rejection>) -> bool {
    matches!(
        outcome,
        Err(Rejection::TooSharp | Rejection::TooClose | Rejection::TooLow)
    )
}

/// Straight ways over water near the town, from shore to shore, with the
/// metres of water between.
fn crossings(s: &Snapshot) -> Vec<(Point, Point, i64)> {
    let map = s.map();
    let (cx, cz) = s.town(home()).unwrap().centre();
    let mut out = Vec::new();
    let near = |v: u64| (v as u32).saturating_sub(120)..(v as u32 + 120).min(999);
    for z in near(cz).step_by(3) {
        let mut shore: Option<u32> = None;
        for x in near(cx) {
            let c = cell(x, z);
            if map.land(c).owner != home() {
                shore = None;
            } else if map.land(c).buildable {
                if let Some(a) = shore.filter(|a| x - a > 1) {
                    let wet = i64::from(x - a - 1) * 16;
                    out.push((p((a, z)), p((x, z)), wet));
                }
                shore = Some(x);
            } else if !map.is_water(c) {
                shore = None;
            }
        }
    }
    out
}

#[test]
fn a_bridge_goes_from_shore_to_shore_and_comes_down_as_a_whole() {
    let mut sim = Simulation::from_toml(TERM_SCENARIO, None).unwrap();
    let s = sim.snapshot();
    let all = crossings(&s);
    let long = i64::from(LONGEST_BRIDGE);
    let far = all.iter().find(|c| c.2 > long + 32);
    if let Some(&(a, b, _)) = far {
        let course = Course::straight(a, b).unwrap();
        let plan = s.plan_road(home(), &course, STREET);
        assert_eq!(plan.outcome, Err(Rejection::BridgeTooLong));
    }
    let fits = |c: &&(Point, Point, i64)| {
        let plan = s.plan_road(home(), &Course::straight(c.0, c.1).unwrap(), STREET);
        c.2 >= 48 && plan.outcome.is_ok() && plan.razed.is_empty()
    };
    let &(a, b, wet) = all.iter().find(fits).expect("a river to cross");
    let course = Course::straight(a, b).unwrap();
    let plan = s.plan_road(home(), &course, STREET);
    let hangs = i64::from(plan.bridge_metres);
    assert!((hangs - wet).abs() <= 16, "{hangs} of {wet}");
    let half = Course::straight(a, a.middle(b)).unwrap();
    let plan = s.plan_road(home(), &half, STREET);
    assert_eq!(plan.outcome, Err(Rejection::NoLanding));
    // In two pieces over the water, and up again in one.
    let legs = [
        [a.middle(a.middle(b)), a.middle(b)],
        [b.middle(a.middle(b)), b],
    ];
    let course = Course::new(a, &legs, [0, 0]).unwrap();
    assert_eq!(order(&mut sim, build(course, STREET)), Ok(()));
    let net = sim.snapshot().land_use().net().clone();
    let one = net.nearest(a.middle(a.middle(b)), 200).unwrap().0;
    let plan = sim
        .snapshot()
        .plan_removal(home(), &Picked::of([one]).unwrap());
    assert_eq!((plan.outcome, plan.roads.len()), (Ok(()), 2));
    // Nothing meets it over the water.
    let up = Point::new(a.middle(b).x, a.middle(b).z - 3_000);
    let side = Course::straight(a.middle(b), up).unwrap();
    let plan = sim.snapshot().plan_road(home(), &side, STREET);
    assert!(plan.outcome.is_err());
    // Nobody lives on it.
    let s = sim.snapshot();
    for (_, plot) in s.land_use().plots().iter() {
        let front = game_core::net::cell_of(plot.front).unwrap();
        assert!(!s.map().is_water(front));
    }
}

#[test]
fn a_raised_road_costs_as_a_bridge_and_has_no_lots() {
    let mut sim = game();
    let points = [p((70, 125)), p((80, 125))];
    let raised = Course::new(
        points[0],
        &[[points[0].middle(points[1]), points[1]]],
        [8, 8],
    );
    let raised = raised.unwrap();
    let s = sim.snapshot();
    let [low, high] =
        [straight((70, 125), (80, 125)), raised].map(|c| s.plan_road(home(), &c, STREET));
    assert_eq!((low.bridge_metres, high.bridge_metres), (0, 160));
    assert!(high.cost_minor > 3 * low.cost_minor);
    assert_eq!(order(&mut sim, build(raised, STREET)), Ok(()));
    // One on the ground passes below it.
    let below = straight((75, 119), (75, 135));
    assert_eq!(order(&mut sim, build(below, STREET)), Ok(()));
    let s = sim.snapshot();
    let ids = s.land_use().net().at_node(p((75, 125)));
    assert_eq!(ids, [], "no crossing");
    let beside = |(_, plot): (Cell, &game_core::plot::Plot)| {
        let id = s.land_use().net().nearest(plot.front, 60).unwrap().0;
        s.land_use().net().get(id).unwrap().is_raised()
    };
    assert!(!s.land_use().plots().iter().any(beside));
}

#[test]
fn an_order_lays_only_so_much_road() {
    let s = game().snapshot();
    let far = straight((5, 200), (300, 200));
    let plan = s.plan_road(home(), &far, STREET);
    assert_eq!(plan.outcome, Err(Rejection::TooLong));
    let all: Vec<u32> = s.land_use().net().iter().map(|(id, _)| id).collect();
    assert!(Picked::of(all.iter().copied()).is_none());
}
