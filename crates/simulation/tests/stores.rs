//! Large stores: those that firms build on the ground of several shops once a town keeps
//! them, and those that a governor chooses and places.
use game_core::{
    NationId,
    commands::{ActorId, Command, Fact, Rejection, Request, Sector, Store, Work, Zone},
    curve::Point,
    grid::{Cell, CellUse, Density},
    lots::Lots,
    net::middle,
    road::{Course, RoadKind},
};
use simulation::{NEW_CITY_SCENARIO, Simulation, Snapshot, StructureState};

const LOW: Zone = Zone::Residential(Density::Low);
/// Before the gate of nation 1, and where the road from there ends.
const TOWN: (u32, u32) = (24, 85);
const END: (u32, u32) = (32, 85);

fn c(x: u32, z: u32) -> Cell {
    Cell::new(x, z).unwrap()
}

fn at(x: u32, z: u32) -> Point {
    middle(c(x, z))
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
    let course = Course::straight(at(from.0, from.1), at(to.0, to.1)).unwrap();
    let (nation, kind) = (home(), RoadKind::Street);
    let road = Command::BuildRoad {
        nation,
        course,
        kind,
    };
    order(sim, road).unwrap();
}

fn place(store: Store, at: Point) -> Command {
    let nation = home();
    Command::BuildStore { nation, store, at }
}

/// The played scenario, with some text of it changed.
fn scenario(changes: &[(&str, &str)]) -> String {
    let mut text = NEW_CITY_SCENARIO.to_owned();
    for (from, to) in changes {
        assert!(text.contains(from), "{from}");
        text = text.replacen(from, to, 1);
    }
    text
}

/// A town with a street of houses to the south, and none of its other lots zoned.
fn town(text: &str) -> Simulation {
    let mut sim = Simulation::from_toml(text, None).unwrap();
    let (nation, at) = (home(), c(TOWN.0, TOWN.1));
    order(&mut sim, Command::FoundTown { nation, at }).unwrap();
    street(&mut sim, END, (32, 110));
    zone(&mut sim, (30, 90), (34, 110), LOW);
    sim
}

/// Every account and every wage that is held back, over all nations.
fn money(s: &Snapshot) -> u64 {
    let of = |&id: &NationId| {
        let n = s.nation(id).unwrap();
        let b = n.budget.unwrap();
        let held = n.projects.iter().map(|p| p.escrow);
        let held = held.chain(n.business_projects.iter().map(|p| p.escrow));
        let held = held.chain(n.public_projects.iter().map(|p| p.escrow));
        n.treasury_minor
            + n.administration_minor
            + n.households_minor
            + n.developer_minor
            + n.supplier_minor
            + b.employers_minor
            + b.creditors_minor
            + held.map(|e| e.wages_minor).sum::<u64>()
    };
    s.nations().iter().map(of).sum()
}

/// No two lots share ground, and whatever stands has its own.
fn assert_lots(s: &Snapshot) {
    let plots = s.land_use().plots();
    for (cell, plot) in plots.iter() {
        let under: Vec<Cell> = plots.under(plot).collect();
        assert_eq!(under, [cell], "tick {}", s.tick().get());
    }
    let n = s.nation(home()).unwrap();
    for w in n.workplaces.iter() {
        assert!(plots.at(w.cell).is_some(), "{:?}", w.cell);
    }
    assert_eq!(n.jobs, n.workplaces.iter().map(|w| w.jobs).sum::<u32>());
}

const KEPT: &str = "residents_per_job = 12, shops_stay_ticks = 3650";

#[test]
fn a_town_that_keeps_a_store_gets_one_on_the_ground_of_several_lots() {
    let mut sim = town(&scenario(&[(KEPT, "residents_per_job = 2")]));
    let cash = money(&sim.snapshot());
    zone(&mut sim, (25, 82), (34, 88), Zone::Commercial);
    let (mut started, mut opened) = (0, 0);
    while sim.snapshot().tick().get() < 5_000 {
        sim.step().unwrap();
        let s = sim.snapshot();
        assert_eq!(money(&s), cash, "tick {}", s.tick().get());
        for event in sim.events().iter().filter(|e| e.nation == home()) {
            match event.fact {
                Fact::WorkplaceStarted { cell, .. } => {
                    let n = s.nation(home()).unwrap();
                    let own = n.business_projects.iter().find(|p| p.cell == cell);
                    let plot = s.land_use().plots().at(cell).unwrap();
                    assert_eq!(s.land_use().at(cell), CellUse::Commercial);
                    assert_lots(&s);
                    if own.unwrap().jobs == 10 {
                        assert!(plot.size[0] <= 4 && plot.size[1] <= 3, "{plot:?}");
                        continue;
                    }
                    started += 1;
                    assert_eq!(own.unwrap().jobs, 40);
                    assert!([[4, 4], [6, 5], [5, 4]].contains(&plot.size), "{plot:?}");
                    // One at a time, and no more than the people keep.
                    let stores = n.business_projects.iter().filter(|p| p.jobs == 40);
                    assert_eq!(stores.count(), 1);
                    let stores = n.workplaces.iter().filter(|w| w.jobs == 40).count();
                    assert!((stores as u32 + 1) * 40 * 2 <= n.residents);
                }
                Fact::WorkplaceCompleted { jobs: 40, cell, .. } => {
                    opened += 1;
                    assert!(matches!(
                        s.world_view().parcel(cell).occupant.unwrap().state,
                        StructureState::Firm {
                            sector: Sector::Commerce,
                            jobs: 40,
                            offices: false,
                            store: None,
                            ..
                        }
                    ));
                }
                Fact::ShopsReplaced { .. } => panic!("shops stay where no time is given"),
                _ => {}
            }
        }
    }
    assert!(opened >= 1 && started >= opened, "{started} {opened}");
    let shops = sim.snapshot().nation(home()).unwrap().workplaces.clone();
    assert!(shops.iter().any(|w| w.jobs == 10), "shops go up as well");
}

#[test]
fn shops_that_stood_long_enough_make_way_for_a_store() {
    let kept = "residents_per_job = 4, shops_stay_ticks = 300";
    let mut sim = town(&scenario(&[(KEPT, kept)]));
    let cash = money(&sim.snapshot());
    // Shops fill it before there are people enough for a store.
    zone(&mut sim, (25, 82), (29, 88), Zone::Commercial);
    let mut replaced = 0;
    while sim.snapshot().tick().get() < 3_000 {
        let before = sim.snapshot();
        sim.step().unwrap();
        let s = sim.snapshot();
        assert_eq!(money(&s), cash, "tick {}", s.tick().get());
        for event in sim.events().iter().filter(|e| e.nation == home()) {
            let Fact::ShopsReplaced { cell, shops, jobs } = event.fact else {
                continue;
            };
            replaced += shops;
            assert_eq!(jobs, 10 * shops);
            let was = before.nation(home()).unwrap();
            let ground = *s.land_use().plots().at(cell).unwrap();
            let under = before.land_use().plots().under(&ground);
            let gone = under.filter_map(|cell| was.workplace_at(cell));
            let gone: Vec<_> = gone.collect();
            assert_eq!(gone.len(), shops as usize);
            for shop in gone {
                assert!(s.tick().get() - shop.completed_at.get() >= 300);
                assert_eq!((shop.jobs, shop.store), (10, None));
            }
            assert_lots(&s);
        }
    }
    assert!(replaced >= 2, "{replaced}");
    let saved = sim.checkpoint().unwrap();
    let again = Simulation::from_checkpoint(saved.scenario(), &saved).unwrap();
    assert_eq!(again.snapshot(), sim.snapshot());
}

#[test]
fn a_governor_places_a_store_that_traders_run() {
    let mut sim = town(NEW_CITY_SCENARIO);
    let cash = money(&sim.snapshot());
    let before = sim.snapshot();
    let plan = before.plan_store(home(), Store::Showroom, at(29, 83));
    let (cell, plot) = plan.site.unwrap();
    assert_eq!((plan.outcome, plot.size), (Ok(()), [3, 3]));
    assert_eq!(plan.price_minor, 24 * 1_500 + 26_000);
    assert!(plot.at.distance(at(29, 83)) < 3_000, "{plot:?}");
    order(&mut sim, place(Store::Showroom, at(29, 83))).unwrap();
    let s = sim.snapshot();
    let (n, was) = (s.nation(home()).unwrap(), before.nation(home()).unwrap());
    assert_eq!(n.treasury_minor, was.treasury_minor - plan.price_minor);
    assert_eq!(s.land_use().plots().at(cell), Some(&plot));
    assert_lots(&s);
    let store = Store::Showroom;
    let work = Work::Store { store, cell };
    let started = sim.events().iter().map(|e| e.fact);
    let finish_at = started
        .into_iter()
        .find_map(|fact| match fact {
            Fact::WorksStarted {
                work: own,
                finish_at,
                ..
            } if own == work => Some(finish_at),
            _ => None,
        })
        .unwrap();
    // Nothing else goes up there meanwhile, whatever the land is zoned for.
    zone(&mut sim, (26, 82), (32, 84), LOW);
    while sim.snapshot().tick() < finish_at {
        let parcel = sim.snapshot().world_view().parcel(cell);
        let state = parcel.occupant.unwrap().state;
        assert!(matches!(state, StructureState::UnderConstruction { .. }));
        sim.step().unwrap();
        assert_eq!(money(&sim.snapshot()), cash);
    }
    let done = sim.events().iter().any(|e| {
        let wages_paid_minor = 26_000;
        e.fact
            == Fact::WorksCompleted {
                work,
                wages_paid_minor,
            }
    });
    assert!(done);
    let s = sim.snapshot();
    let n = s.nation(home()).unwrap();
    let own = n.workplace_at(cell).unwrap();
    assert_eq!((own.sector, own.jobs), (Sector::Commerce, 20));
    assert_eq!((own.store, own.offices), (Some(store), false));
    // It counts for the property tax like what firms build.
    assert_eq!(own.output_minor, plan.price_minor);
    assert_lots(&s);
    let saved = sim.checkpoint().unwrap();
    let again = Simulation::from_checkpoint(saved.scenario(), &saved).unwrap();
    assert_eq!(again.snapshot(), s);

    // Pulling it down pays its traders, and others may build there.
    let nation = home();
    let paid = n.budget.unwrap().employers_minor;
    order(&mut sim, Command::Demolish { nation, cell }).unwrap();
    let s = sim.snapshot();
    let n = s.nation(home()).unwrap();
    assert_eq!(n.workplace_at(cell), None);
    assert!(n.budget.unwrap().employers_minor >= paid + own.output_minor);
    assert_eq!(money(&s), cash);
    assert_lots(&s);
    let free: Vec<Cell> = s.land_use().plots().under(&plot).collect();
    let empty = |&cell: &Cell| s.world_view().parcel(cell).occupant.is_none();
    assert!(!free.is_empty() && free.iter().all(empty));
}

#[test]
fn a_store_needs_free_ground_beside_a_road_and_a_town_that_is_large_enough() {
    let mut sim = town(NEW_CITY_SCENARIO);
    let refused = |sim: &mut Simulation, store, p: Point| {
        let before = sim.snapshot();
        let planned = before.plan_store(home(), store, p).outcome.unwrap_err();
        assert_eq!(order(sim, place(store, p)), Err(planned));
        let (was, is) = (before.land_use().plots(), sim.snapshot());
        assert!(was.changed_from(is.land_use().plots()).is_empty());
        planned
    };
    let far = at(70, 70);
    for store in [Store::Walkup, Store::Showroom] {
        assert_eq!(
            refused(&mut sim, store, far),
            Rejection::NoEligibleSite,
            "no road"
        );
    }
    for store in [Store::Parade, Store::Department, Store::Mall] {
        assert_eq!(refused(&mut sim, store, at(29, 83)), Rejection::Locked);
    }
    // The goal that it waits for has a name, and what is open waits for none.
    let s = sim.snapshot();
    let goal = |store| s.store_goal(home(), store).map(|g| (g.name, g.residents));
    assert_eq!(goal(Store::Mall), Some(("Large Town", 4_000)));
    assert_eq!(goal(Store::Parade), Some(("Village", 400)));
    assert_eq!(goal(Store::Walkup), None);
    // What stands there stays: the next one goes beside it.
    let mut lots = Vec::new();
    for _ in 0..3 {
        let site = sim
            .snapshot()
            .plan_store(home(), Store::Walkup, at(29, 83))
            .site;
        order(&mut sim, place(Store::Walkup, at(29, 83))).unwrap();
        lots.push(site.unwrap());
        assert_lots(&sim.snapshot());
    }
    for (i, (cell, plot)) in lots.iter().enumerate() {
        let others = lots[..i].iter();
        assert!(others.clone().all(|o| o.0 != *cell && !o.1.overlaps(plot)));
    }
    // Ground that is kept green stays green.
    zone(&mut sim, (24, 80), (34, 90), Zone::Park);
    let s = sim.snapshot();
    let site = s.plan_store(home(), Store::Walkup, at(29, 87)).site;
    assert!(site.is_none_or(|(_, plot)| s.land_use().zone_at(plot.at) != Zone::Park));
}

#[test]
fn the_treasury_and_the_crew_limit_what_a_governor_places() {
    let poor = scenario(&[("treasury_minor = 2000000", "treasury_minor = 60000")]);
    let mut sim = Simulation::from_toml(&poor, None).unwrap();
    let (nation, gate) = (home(), c(TOWN.0, TOWN.1));
    order(&mut sim, Command::FoundTown { nation, at: gate }).unwrap();
    let showroom = place(Store::Showroom, at(29, 83));
    assert_eq!(order(&mut sim, showroom), Err(Rejection::InsufficientFunds));
    let mut sim = town(NEW_CITY_SCENARIO);
    for _ in 0..simulation::LONGEST_QUEUE {
        order(&mut sim, place(Store::Walkup, at(32, 100))).unwrap();
    }
    let more = place(Store::Walkup, at(32, 100));
    assert_eq!(order(&mut sim, more), Err(Rejection::QueueFull));
    // The crew finishes them one after another.
    let s = sim.snapshot();
    let works = &s.nation(home()).unwrap().public_projects;
    let in_turn = works.windows(2).all(|p| p[1].started_at == p[0].finish_at);
    assert!(in_turn);
}

#[test]
fn definitions_of_stores_are_checked() {
    let refuses = |from: &str, to: &str, says: &str| {
        let error = Simulation::from_toml(&scenario(&[(from, to)]), None).err();
        let error = error.expect(says);
        assert!(error.contains(says), "{error}");
    };
    refuses("walkup = {", "castle = {", "castle");
    refuses("{ lot = [2, 3]", "{ lot = [2, 7]", "a lot is 2 to 8");
    refuses(
        "{ lot = [2, 3], jobs = 16",
        "{ lot = [2, 3], jobs = 0",
        "must be positive",
    );
    refuses("lots = [[4, 4],", "lots = [[4, 9],", "sizes of lots");
    refuses(
        "terms = { jobs = 40",
        "terms = { jobs = 10",
        "more jobs than a shop",
    );
    refuses(
        "residents_per_job = 12",
        "residents_per_job = 0",
        "must be positive",
    );
}
