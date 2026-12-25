use ai::{Driver, finish_term, run_term};
use game_core::{
    calendar::TERM_END,
    commands::{ActorId, Rejection},
    grid::{Cell, CellUse, Density},
};
use simulation::{NEW_CITY_SCENARIO, Simulation, TERM_SCENARIO};

fn cell(x: u32, z: u32) -> Cell {
    Cell::new(x, z).unwrap()
}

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

/// Step 21: what a term adds is tall near the centre and low at the edges,
/// however much the town has grown.
fn assert_new_homes_thin_out(s: &simulation::Snapshot, id: game_core::NationId) {
    let (cx, cz) = s.town(id).unwrap().centre();
    // Up to 18 cells (290 m) from the centre, and beyond 30 cells (480 m).
    let (mut inner, mut outer) = (Vec::new(), Vec::new());
    for b in s.nation(id).unwrap().buildings.iter() {
        let (x, z) = b.cell.coordinates();
        let away = u64::from(x).abs_diff(cx).pow(2) + u64::from(z).abs_diff(cz).pow(2);
        if away < 18 * 18 {
            inner.push(b.slots);
        } else if away >= 30 * 30 {
            outer.push(b.slots);
        }
    }
    let mean = |v: &[u32]| v.iter().sum::<u32>() as usize / v.len();
    let (n, near, far) = (id.get(), mean(&inner), mean(&outer));
    let built = (inner.len(), outer.len());
    // The opening town leaves room for few of the larger lots near its centre.
    assert!(built.0 >= 5 && built.1 > 50, "nation {n}: {built:?}");
    assert!(near > 2 * far, "nation {n}: {near} homes near, {far} far");
    let blocks = outer.iter().filter(|&&slots| slots >= 20).count();
    assert!(blocks * 10 < outer.len(), "nation {n}: {blocks} blocks far");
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
                .any(|b| opening.at(b.cell) != CellUse::Residential(Density::High)),
            "nation {} built only on opening zones",
            id.get()
        );
        // Homes and services still find lots late in the term: a town that
        // fills its streets adds more.
        let late = TERM_END.get() - 2 * 3_650;
        let built = n.buildings.iter().map(|b| b.completed_at.get());
        assert!(
            built.max() > Some(late),
            "nation {} ran out of land",
            id.get()
        );
        assert!(n.coverage_ppm() > 500_000, "nation {}", id.get());
    }
    for &id in s.nations() {
        assert_new_homes_thin_out(&s, id);
    }
    let (was, now) = (opening.net(), s.land_use().net());
    assert!(now.len() > was.len());
    // New streets lead to the town, and everything that stands kept its lot.
    assert!(now.iter().all(|(id, _)| !s.land_use().is_cut_off(id)));
    for &id in s.nations() {
        let n = s.nation(id).unwrap();
        assert!(n.cleared.cells().next().is_none(), "nation {}", id.get());
        let homes = n.buildings.iter().map(|b| b.cell);
        let homes = homes.chain(n.workplaces.iter().map(|w| w.cell));
        assert!(homes.into_iter().all(|c| s.land_use().reachable(c)));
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
    let home = opening.nations()[0];
    let zoned =
        |x, z| opening.opening_land_use().at(cell(x, z)) == CellUse::Residential(Density::High);
    let lots = (0..500).flat_map(|z| (0..500).map(move |x| (x, z)));
    let lots = lots.filter(|&(x, z)| zoned(x, z)).count();
    while idle.snapshot().tick() < TERM_END {
        idle.step().unwrap();
    }
    let s = idle.snapshot();
    let after = s.nation(home).unwrap();
    // Every home it added stands in its opening zone.
    assert!(!after.buildings.is_empty() && after.buildings.len() <= lots);
    assert!(
        after
            .buildings
            .iter()
            .all(|b| opening.opening_land_use().at(b.cell) == CellUse::Residential(Density::High))
    );
    assert!(after.residents * 3 < 4 * opening.nation(home).unwrap().residents);
    assert!(s.demand(home).unwrap().homes > 100);
    assert_eq!(
        s.developer_decision(home),
        Some(simulation::DeveloperDecision::Wait(
            Rejection::NoEligibleSite
        ))
    );
}

/// Step 20: a nation nobody governs falls behind its rivals and loses people
/// to them, but does not empty.
#[test]
fn an_idle_nation_loses_people_to_governed_rivals() {
    let mut sim = Simulation::from_toml(TERM_SCENARIO, None).unwrap();
    let home = sim.snapshot().nations()[0];
    let opening = sim.snapshot().nation(home).unwrap().residents;
    let mut driver = Driver::all(&sim);
    let governor = sim.snapshot().nation(home).unwrap().governor.unwrap();
    driver.release(ActorId(governor)).unwrap();
    finish_term(&mut sim, &mut driver).unwrap();
    let s = sim.snapshot();
    let report = simulation::TermReport::new(&s).unwrap();
    let (last, rivals) = report.nations.split_last().unwrap();
    assert_eq!(last.id, home, "{report}");
    assert!(last.score.index_ppm + 50_000 < rivals[2].score.index_ppm);
    let [came, left] = last.moved;
    assert!(left > came + u64::from(opening) / 4, "{came} {left}");
    let residents = s.nation(home).unwrap().residents;
    assert!(
        residents > opening / 2 && residents < opening * 11 / 10,
        "{residents}"
    );
    // Governed nations reach the milestones that unlock something.
    for r in rivals {
        assert!(s.nation(r.id).unwrap().milestones.len() >= 2, "{report}");
    }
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

/// Four cities from one road each. None may stall for want of lots, and none
/// may leave the others behind.
#[test]
fn four_ai_nations_each_found_a_town_and_raise_a_city() {
    let (sim, driver) = run_term(NEW_CITY_SCENARIO, None).unwrap();
    let s = sim.snapshot();
    assert_eq!((s.tick(), driver.refused()), (TERM_END, 0));
    let residents: Vec<u32> = s
        .nations()
        .iter()
        .map(|&id| s.nation(id).unwrap().residents)
        .collect();
    let (least, most) = (residents.iter().min(), residents.iter().max());
    assert!(least > Some(&7_000), "{residents:?}");
    assert!(most.unwrap() * 2 < least.unwrap() * 3, "{residents:?}");
    let mut towers = 0;
    for &id in s.nations() {
        let n = s.nation(id).unwrap();
        assert_eq!(n.budget.unwrap().ended_at, None);
        assert!(n.milestones.len() >= 5, "nation {}", id.get());
        let uses = |zone: CellUse| {
            let homes = n.buildings.iter().map(|b| b.cell);
            let work = n.workplaces.iter().map(|w| w.cell);
            homes.chain(work).any(|c| s.land_use().at(c) == zone)
        };
        for density in [Density::Low, Density::Medium] {
            assert!(uses(CellUse::Residential(density)), "{density:?}");
        }
        towers += usize::from(uses(CellUse::Residential(Density::High)));
        assert!(uses(CellUse::Offices) && uses(CellUse::Commercial));
    }
    // The centre of one of them may be full before it may build high.
    assert!(towers >= 3, "{towers} with high homes");
}
