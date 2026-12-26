//! Whole games on maps that were made for them. A map takes some seconds, so every
//! test asks several things of one.
use ai::{Driver, finish_term};
use game_core::{
    NationId,
    calendar::TERM_END,
    grid::{CELLS_PER_SIDE, Cell},
};
use simulation::{
    Checkpoint, Ground, NEW_CITY_SCENARIO, Relief, Riches, Simulation, Strength, TermReport, Wealth,
};
use worldgen::{Country, Form, Setup, World, is_own};

fn setup(form: Option<Form>, riches: Riches, own: &[(u32, Strength)], seed: u64) -> Setup {
    let country = |&(id, strength): &(u32, Strength)| Country {
        id: NationId::new(id).unwrap(),
        strength,
    };
    Setup {
        form,
        riches,
        countries: own.iter().map(country).collect(),
        seed,
    }
}

fn build(setup: &Setup) -> World {
    setup.build(&|_| true).unwrap()
}

fn open(world: &World) -> Simulation {
    let seed = Some(world.opening.seed());
    Simulation::on(&world.scenario, world.map.clone(), seed).unwrap()
}

/// What a session on this map must always have.
fn assert_playable(setup: &Setup, world: &World) {
    assert!(is_own(&world.scenario));
    let view = &world.opening;
    let ids: Vec<NationId> = setup.countries.iter().map(|c| c.id).collect();
    assert_eq!(view.nations(), ids);
    for &id in &ids {
        let room = view.map().counts(id).unwrap().buildable;
        assert!(room >= 9_800, "nation {}: {room} cells", id.get());
        assert!(view.promising_site(id).is_some(), "nation {}", id.get());
    }
    // The open sea goes all the way round.
    let map = view.relief();
    let last = CELLS_PER_SIDE - 1;
    for k in 0..CELLS_PER_SIDE {
        for (x, z) in [(k, 0), (k, last), (0, k), (last, k)] {
            let ground = map.ground(Cell::new(x, z).unwrap());
            assert_ne!(ground, Ground::Open, "{x}, {z}");
        }
    }
}

/// The game goes on from a save as it would have without one.
fn assert_saves(sim: &mut Simulation, scenario: &str) {
    let saved = sim.checkpoint().unwrap();
    let text = serde_json::to_string(&saved).unwrap();
    // A save must stay small enough to write between two frames.
    assert!(text.len() < 4_000_000, "{} bytes", text.len());
    let read: Checkpoint = serde_json::from_str(&text).unwrap();
    let mut again = Simulation::from_checkpoint(scenario, &read).unwrap();
    assert_eq!(again.snapshot(), sim.snapshot());
    assert_eq!(again.snapshot().relief(), sim.snapshot().relief());
    for _ in 0..400 {
        again.step().unwrap();
        sim.step().unwrap();
    }
    assert_eq!(again.snapshot(), sim.snapshot());
    // One digit of the map less, or more.
    let at = text.find("\"map\":\"").unwrap() + 7;
    for changed in [
        format!("{}{}", &text[..at], &text[at + 1..]),
        format!("{}A{}", &text[..at], &text[at..]),
        format!("{}!{}", &text[..at], &text[at + 1..]),
    ] {
        let read: Checkpoint = serde_json::from_str(&changed).unwrap();
        assert!(Simulation::from_checkpoint(scenario, &read).is_err());
    }
}

/// AI governors of every country play the whole term.
fn play(world: &World) -> Simulation {
    let mut sim = open(world);
    let mut driver = Driver::all(&sim);
    finish_term(&mut sim, &mut driver).unwrap();
    let s = sim.snapshot();
    assert_eq!((s.tick(), driver.refused()), (TERM_END, 0));
    let residents = |&id: &NationId| s.nation(id).unwrap().residents;
    let residents: Vec<u32> = s.nations().iter().map(residents).collect();
    println!("{residents:?}");
    // Most towns end with about 8,000. The mines on their small islands have the least.
    assert!(residents.iter().all(|&n| n > 4_000), "{residents:?}");
    sim
}

#[test]
fn four_countries_share_a_continent() {
    use Strength::{Farms, Fishing, Mines, Mixed};
    let own = [(1, Mixed), (2, Fishing), (3, Mines), (4, Farms)];
    let setup = setup(Some(Form::Continent), Riches::Balanced, &own, 3);
    let world = build(&setup);
    assert_playable(&setup, &world);
    // Each has more of what it is good at than one that is not.
    let nature = world.opening.nature();
    let much = |wealth, slot: usize| {
        let land = world.opening.map().counts(setup.countries[slot].id);
        f64::from(nature.shares(wealth)[slot]) / f64::from(land.unwrap().total)
    };
    let stone = nature.wealth().find(|w| matches!(w, Wealth::Deposit(_)));
    assert!(much(stone.unwrap(), 2) > much(stone.unwrap(), 3));
    assert!(much(Wealth::Soil, 3) > much(Wealth::Soil, 2));
    assert!(nature.shares(Wealth::Fish)[1] > nature.shares(Wealth::Fish)[2]);
    play(&world);
}

/// Nation 2 used to close its harbour in with houses and stop at 600 residents.
#[test]
fn a_town_that_its_own_houses_close_in_grows_on() {
    use Strength::{Farms, Fishing, Mines, Woods};
    let own = [(1, Woods), (2, Farms), (3, Mines), (4, Fishing)];
    let setup = setup(Some(Form::Peninsulas), Riches::Balanced, &own, 7);
    let mut sim = open(&build(&setup));
    let mut driver = Driver::all(&sim);
    while sim.snapshot().tick().get() < 20_000 {
        sim.step().unwrap();
        driver.after_step(&mut sim);
    }
    let view = sim.snapshot();
    let ids = view.nations().iter();
    let residents: Vec<_> = ids.map(|&n| view.nation(n).unwrap().residents).collect();
    assert!(residents.iter().all(|&n| n > 1_200), "{residents:?}");
}

#[test]
fn islands_lie_apart_and_a_game_on_them_is_saved() {
    use Strength::{Farms, Fishing, Mines};
    // Nations keep their numbers, and with them their colour and their style.
    let own = [(1, Mines), (2, Fishing), (4, Farms)];
    let setup = setup(Some(Form::Islands), Riches::Uneven, &own, 42);
    let world = build(&setup);
    assert_playable(&setup, &world);
    let map: &Relief = world.opening.relief();
    let dry = |x: u32, z: u32| {
        let cell = Cell::new(x, z).unwrap();
        (map.ground(cell) != Ground::Water).then(|| map.owner(cell))
    };
    for z in 1..CELLS_PER_SIDE {
        for x in 1..CELLS_PER_SIDE {
            let Some(own) = dry(x, z) else { continue };
            for there in [dry(x - 1, z), dry(x, z - 1)].into_iter().flatten() {
                assert_eq!(own, there, "two countries meet at {x}, {z}");
            }
        }
    }
    let mut sim = play(&world);
    assert_eq!(TermReport::new(&sim.snapshot()).unwrap().nations.len(), 3);
    assert_eq!(sim.again().snapshot(), world.opening);
    // Halfway, as the term cannot go on after its end.
    sim = open(&world);
    let mut driver = Driver::all(&sim);
    while sim.snapshot().tick().get() < 6_000 {
        sim.step().unwrap();
        driver.after_step(&mut sim);
    }
    assert_saves(&mut sim, &world.scenario);
}

#[test]
fn two_countries_lie_around_an_inland_sea_and_a_number_always_gives_the_same() {
    let own = [(2, Strength::Woods), (3, Strength::Mixed)];
    let setup = setup(Some(Form::InlandSea), Riches::Scarce, &own, 8);
    let (world, again) = std::thread::scope(|scope| {
        let other = scope.spawn(|| build(&setup));
        (build(&setup), other.join().unwrap())
    });
    assert_eq!(world.map, again.map);
    assert_eq!(world.opening, again.opening);
    assert_playable(&setup, &world);
    play(&world);
}

#[test]
fn a_country_plays_alone_on_a_peninsula() {
    let own = [(4, Strength::Woods)];
    let setup = setup(Some(Form::Peninsulas), Riches::Plenty, &own, 8);
    let world = build(&setup);
    assert_playable(&setup, &world);
    let sim = play(&world);
    let report = TermReport::new(&sim.snapshot()).unwrap();
    assert_eq!(report.nations.len(), 1);
    assert_eq!(report.nations[0].score.rank, 1);
}

#[test]
fn the_drawn_map_takes_all_four_and_nobody_waits_for_a_map_they_left() {
    let all: Vec<_> = (1..=4).map(|id| (id, Strength::Mixed)).collect();
    let drawn = setup(None, Riches::Plenty, &all, 5);
    let world = build(&drawn);
    assert!(world.map.is_none());
    assert_playable(&drawn, &world);
    // It would leave land without an owner.
    assert!(
        setup(None, Riches::Plenty, &all[..3], 5)
            .build(&|_| true)
            .is_err()
    );
    let stopped = setup(Some(Form::Continent), Riches::Plenty, &all, 5);
    assert!(stopped.build(&|_| false).is_err());
}

#[test]
fn only_scenarios_that_a_setup_writes_count_as_its_own() {
    let mut texts = Vec::new();
    for form in [None, Some(Form::Islands)] {
        for riches in Riches::CHOICES {
            for strength in Strength::ALL {
                let own = [(1, strength), (3, Strength::Mixed)];
                texts.push(setup(form, riches, &own, 0).scenario());
            }
        }
    }
    assert!(texts.iter().all(|t| is_own(t)));
    assert!(!is_own(NEW_CITY_SCENARIO), "it names no strengths");
    // Another rule, in the same words.
    let text = &texts[0];
    let digit = text.rfind(|c: char| c.is_ascii_digit()).unwrap();
    let other = if &text[digit..=digit] == "1" {
        "2"
    } else {
        "1"
    };
    let forged = format!("{}{other}{}", &text[..digit], &text[digit + 1..]);
    assert!(!is_own(&forged));
    assert!(!is_own("") && !is_own("map = \"own\""));
}

#[test]
fn a_session_and_its_map_go_together() {
    let own = [(1, Strength::Mixed)];
    let text = setup(Some(Form::Islands), Riches::Plenty, &own, 0).scenario();
    assert!(Simulation::on(&text, None, Some(1)).is_err());
    let sea = simulation::FOUR_SEAS.clone();
    assert!(Simulation::on(NEW_CITY_SCENARIO, Some(sea.clone()), None).is_err());
    // Three of its countries are not in the scenario.
    assert!(Simulation::on(&text, Some(sea), Some(1)).is_err());
    for (from, to) in [("\"mixed\"", "\"lucky\""), ("\"plenty\"", "\"endless\"")] {
        assert!(text.contains(from));
        let bad = text.replacen(from, to, 1);
        assert!(Simulation::on(&bad, None, Some(1)).is_err());
    }
}
