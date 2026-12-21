use ai::{Driver, finish_term, run_term};
use game_core::{
    calendar::TERM_END,
    commands::{ActorId, Rejection},
    grid::CellUse,
};
use simulation::{Simulation, TERM_SCENARIO};

/// Applied and rejected receipts of every AI request.
fn outcomes(sim: &Simulation, driver: &Driver) -> (u64, Vec<Rejection>) {
    let (mut applied, mut rejected) = (0, Vec::new());
    for &(_, actor) in driver.seats() {
        for sequence in 1..sim.next_sequence(actor).unwrap() {
            match sim.receipt(actor, sequence).unwrap().outcome {
                Ok(()) => applied += 1,
                Err(reason) => rejected.push(reason),
            }
        }
    }
    (applied, rejected)
}

#[test]
fn four_ai_nations_finish_the_term_and_build_on_land_they_zoned() {
    let (sim, driver) = run_term(TERM_SCENARIO, None).unwrap();
    let s = sim.snapshot();
    assert_eq!(s.tick(), TERM_END);
    assert_eq!(driver.seats().len(), 4);
    assert_eq!(driver.refused(), 0);
    let (applied, rejected) = outcomes(&sim, &driver);
    println!("applied {applied} rejected {rejected:?}");
    assert!(applied > 40, "{applied}");
    assert!(rejected.len() * 20 <= applied as usize, "{rejected:?}");
    let report = simulation::TermReport::new(&s).unwrap();
    assert_eq!(report.tick, TERM_END);
    assert!(report.nations.iter().all(|r| r.ended_at.is_none()));
    let opening = s.opening_land_use();
    for &id in s.nations() {
        let n = s.nation(id).unwrap();
        let b = n.budget.unwrap();
        assert_eq!(b.ended_at, None, "nation {}", id.get());
        assert!(!n.clinics.is_empty());
        assert!(
            n.buildings
                .iter()
                .any(|b| opening.at(b.cell) != CellUse::Residential),
            "nation {} built only on opening zones",
            id.get()
        );
    }
}

/// Step 18: nations that keep zoning grow all term; one that never zones
/// stops when its opening land is full, and its demand says so.
#[test]
fn zoning_nations_double_while_an_idle_one_waits_for_land() {
    let (sim, _) = run_term(TERM_SCENARIO, None).unwrap();
    let opening = Simulation::from_toml(TERM_SCENARIO, None)
        .unwrap()
        .snapshot();
    let s = sim.snapshot();
    for &id in s.nations() {
        let (before, after) = (opening.nation(id).unwrap(), s.nation(id).unwrap());
        assert!(
            after.residents * 2 > before.residents * 3,
            "nation {}: {} -> {}",
            id.get(),
            before.residents,
            after.residents
        );
    }

    let mut idle = Simulation::from_toml(TERM_SCENARIO, None).unwrap();
    while idle.snapshot().tick() < TERM_END {
        idle.step().unwrap();
    }
    let s = idle.snapshot();
    let home = s.nations()[0];
    let (before, after) = (opening.nation(home).unwrap(), s.nation(home).unwrap());
    assert!(after.residents.abs_diff(before.residents) * 20 < before.residents);
    assert!(s.demand(home).unwrap().homes > 100);
    assert_eq!(
        s.developer_decision(home),
        Some(simulation::DeveloperDecision::Wait(
            Rejection::NoEligibleSite
        ))
    );
}

#[test]
fn ai_terms_repeat_exactly_and_resume_from_a_checkpoint() {
    let (a, _) = run_term(TERM_SCENARIO, Some(7)).unwrap();
    let (b, _) = run_term(TERM_SCENARIO, Some(7)).unwrap();
    assert_eq!(a.snapshot(), b.snapshot());
    assert_eq!(a.checkpoint().unwrap(), b.checkpoint().unwrap());

    let mut sim = Simulation::from_toml(TERM_SCENARIO, Some(7)).unwrap();
    let mut driver = Driver::all(&sim);
    while sim.snapshot().tick().get() < 30_150 {
        sim.step().unwrap();
        driver.after_step(&mut sim);
    }
    let saved = sim.checkpoint().unwrap();
    let mut resumed = Simulation::from_checkpoint(TERM_SCENARIO, &saved).unwrap();
    let mut fresh = Driver::all(&resumed);
    finish_term(&mut resumed, &mut fresh).unwrap();
    assert_eq!(resumed.snapshot(), a.snapshot());
}

#[test]
fn a_seat_is_only_taken_for_the_listed_nations() {
    let sim = Simulation::from_toml(TERM_SCENARIO, None).unwrap();
    let s = sim.snapshot();
    let driver = Driver::new(ai::Static::new(&s), &s.nations()[1..]);
    let seated: Vec<_> = driver.seats().iter().map(|&(n, _)| n).collect();
    assert_eq!(seated, s.nations()[1..]);
    assert!(
        driver
            .seats()
            .iter()
            .all(|&(n, a)| Some(a) == s.nation(n).unwrap().governor.map(ActorId))
    );
}
