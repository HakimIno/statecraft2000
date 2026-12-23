//! Each rule fires in a constructed view and holds when its precondition fails.
use ai::{Static, decide};
use game_core::{
    NationId, Tick,
    commands::{ActorId, Command, Rejection, Service, Tax, Zone},
    grid::{Cell, Density},
    view::{DeveloperView, View},
};
use simulation::{GRID_SCENARIO, Simulation};

fn home() -> NationId {
    NationId::new(1).unwrap()
}

/// Nation 1's governor view after the first month, with quiet developers,
/// a treasury of eight months and coverage met.
fn setup() -> (Static, View) {
    let mut sim = Simulation::from_toml(GRID_SCENARIO, None).unwrap();
    while sim.snapshot().tick().get() < 300 {
        sim.step().unwrap();
    }
    let s = sim.snapshot();
    let mut view = s.view_for(Some(ActorId(s.nation(home()).unwrap().governor.unwrap())));
    let n = &mut view.nations[0];
    n.coverage_ppm = 1_000_000;
    let p = n.private.as_mut().unwrap();
    let pb = p.budget.as_mut().unwrap();
    pb.obligations_due_minor = 100_000;
    p.treasury_minor = 800_000;
    p.developer = Some(DeveloperView::Wait(Rejection::AlreadyPending));
    p.business = Some([None, None]);
    (Static::new(&s), view)
}

fn nation(view: &mut View) -> &mut game_core::view::NationView {
    &mut view.nations[0]
}

fn run(rules: &Static, view: &View) -> Vec<Command> {
    decide(rules, view, home())
}

#[test]
fn a_steady_nation_does_nothing() {
    let (rules, view) = setup();
    assert_eq!(run(&rules, &view), []);
}

#[test]
fn a_short_treasury_borrows_to_six_months_and_raises_income_tax() {
    let (rules, mut view) = setup();
    nation(&mut view).private.as_mut().unwrap().treasury_minor = 150_000;
    let rate = nation(&mut view).budget.unwrap().income_tax_ppm;
    assert_eq!(
        run(&rules, &view),
        [
            Command::Borrow {
                nation: home(),
                amount_minor: 450_000
            },
            Command::SetTaxRate {
                nation: home(),
                tax: Tax::Income,
                rate_ppm: rate + 20_000
            }
        ]
    );
    // Borrowing stops at 80% of the ceiling.
    let p = nation(&mut view).private.as_mut().unwrap();
    let ceiling = p.budget.unwrap().debt_ceiling_minor;
    nation(&mut view).budget.as_mut().unwrap().debt_minor = ceiling / 100 * 80;
    assert!(
        !run(&rules, &view)
            .iter()
            .any(|c| matches!(c, Command::Borrow { .. }))
    );
}

#[test]
fn a_crisis_raises_income_tax_unless_a_change_is_pending() {
    let (rules, mut view) = setup();
    nation(&mut view).budget.as_mut().unwrap().crisis_months = 1;
    let rate = nation(&mut view).budget.unwrap().income_tax_ppm;
    assert_eq!(
        run(&rules, &view),
        [Command::SetTaxRate {
            nation: home(),
            tax: Tax::Income,
            rate_ppm: rate + 20_000
        }]
    );
    let p = nation(&mut view).private.as_mut().unwrap();
    p.budget.as_mut().unwrap().income_tax.pending = Some((0, Tick::ZERO));
    assert_eq!(run(&rules, &view), []);
}

#[test]
fn surplus_repays_debt_before_cutting_income_tax() {
    let (rules, mut view) = setup();
    nation(&mut view).private.as_mut().unwrap().treasury_minor = 2_000_000;
    nation(&mut view).budget.as_mut().unwrap().debt_minor = 500_000;
    assert_eq!(
        run(&rules, &view),
        [Command::Repay {
            nation: home(),
            amount_minor: 500_000
        }]
    );
    // Above 24 months without debt.
    nation(&mut view).private.as_mut().unwrap().treasury_minor = 2_500_000;
    nation(&mut view).budget.as_mut().unwrap().debt_minor = 0;
    let rate = nation(&mut view).budget.unwrap().income_tax_ppm;
    assert_eq!(
        run(&rules, &view),
        [Command::SetTaxRate {
            nation: home(),
            tax: Tax::Income,
            rate_ppm: rate - 10_000
        }]
    );
}

#[test]
fn a_deficit_raises_income_tax_below_a_year_of_cover_and_blocks_cuts() {
    let (rules, mut view) = setup();
    let rate = nation(&mut view).budget.unwrap().income_tax_ppm;
    let budget = |view: &mut View| {
        nation(view)
            .private
            .as_mut()
            .unwrap()
            .budget
            .as_mut()
            .unwrap()
            .taxes_minor = 50_000
    };
    // Taxes fell short of the month's 100,000 with eight months in hand.
    budget(&mut view);
    assert_eq!(
        run(&rules, &view),
        [Command::SetTaxRate {
            nation: home(),
            tax: Tax::Income,
            rate_ppm: rate + 20_000
        }]
    );
    // More than a year in hand: hold.
    nation(&mut view).private.as_mut().unwrap().treasury_minor = 1_300_000;
    assert_eq!(run(&rules, &view), []);
    // Rich, but a deficit never cuts.
    nation(&mut view).private.as_mut().unwrap().treasury_minor = 2_500_000;
    assert_eq!(run(&rules, &view), []);
}

#[test]
fn the_permit_fee_follows_the_housing_developer() {
    let (rules, mut view) = setup();
    let fee = nation(&mut view).active_fee_minor.unwrap();
    nation(&mut view).private.as_mut().unwrap().developer =
        Some(DeveloperView::Wait(Rejection::BelowMargin));
    assert!(nation(&mut view).households > nation(&mut view).housing_slots);
    assert_eq!(
        run(&rules, &view),
        [Command::SetPermitFee {
            nation: home(),
            fee_minor: fee - 2_000
        }]
    );
    // Without unmet households a margin shortfall is not the fee's fault.
    let n = nation(&mut view);
    n.housing_slots = n.households;
    assert_eq!(run(&rules, &view), []);
    // Without demand the fee climbs back toward the opening fee, no further.
    let n = nation(&mut view);
    n.private.as_mut().unwrap().developer = Some(DeveloperView::Wait(Rejection::NoDemand));
    assert_eq!(run(&rules, &view), []);
    nation(&mut view).active_fee_minor = Some(fee - 3_000);
    assert_eq!(
        run(&rules, &view),
        [Command::SetPermitFee {
            nation: home(),
            fee_minor: fee - 1_000
        }]
    );
    let n = nation(&mut view);
    n.private.as_mut().unwrap().next_fee_change_at = Some(Tick::ZERO.checked_add(10_000).unwrap());
    assert_eq!(run(&rules, &view), []);
}

#[test]
fn developers_without_land_get_distinct_empty_blocks_nearest_the_centre() {
    let (rules, mut view) = setup();
    let p = nation(&mut view).private.as_mut().unwrap();
    let wait = Some(DeveloperView::Wait(Rejection::NoEligibleSite));
    p.developer = wait;
    p.business = Some([wait, wait]);
    let zones: Vec<_> = run(&rules, &view)
        .into_iter()
        .map(|c| match c {
            Command::SetZone { lots, zone, .. } => {
                let [min, max] = lots.bounds();
                (min, max, zone)
            }
            other => panic!("{other:?}"),
        })
        .collect();
    let block = |x, z| (Cell::new(x, z).unwrap(), Cell::new(x + 3, z + 3).unwrap());
    assert_eq!(zones.len(), 3);
    assert_eq!(
        zones.iter().map(|z| z.2).collect::<Vec<_>>(),
        [
            Zone::Residential(Density::High),
            Zone::Commercial,
            Zone::Industrial
        ]
    );
    // Opening structures fill the northern rows. The first empty blocks lie south of them.
    for &(min, max, _) in &zones {
        let (x, z) = min.coordinates();
        assert_eq!((min, max), block(x, z));
        assert_eq!((x - 60) % 5, 0);
        assert_eq!((z - 80) % 5, 0);
    }
    assert!(zones[0].0 != zones[1].0 && zones[1].0 != zones[2].0);
    // Waiting for any other reason zones nothing.
    let p = nation(&mut view).private.as_mut().unwrap();
    p.developer = Some(DeveloperView::Wait(Rejection::NoDemand));
    p.business = Some([None, Some(DeveloperView::Wait(Rejection::BelowMargin))]);
    assert_eq!(run(&rules, &view), []);
}

#[test]
fn a_clinic_needs_low_coverage_a_free_crew_and_a_year_of_reserves() {
    let (rules, mut view) = setup();
    nation(&mut view).coverage_ppm = 0;
    assert_eq!(run(&rules, &view), [], "eight months is not enough");
    nation(&mut view).private.as_mut().unwrap().treasury_minor = 2_350_000;
    let built = run(&rules, &view);
    let [Command::BuildService { cell, .. }] = built[..] else {
        panic!("{built:?}");
    };
    let s = Simulation::from_toml(GRID_SCENARIO, None)
        .unwrap()
        .snapshot();
    assert!(s.land_use().reachable(s.map(), cell));
    nation(&mut view)
        .private
        .as_mut()
        .unwrap()
        .public_works_busy = true;
    assert!(
        !run(&rules, &view)
            .iter()
            .any(|c| matches!(c, Command::BuildService { .. }))
    );
}

#[test]
fn a_hospital_replaces_the_clinic_once_unlocked_and_affordable() {
    let (rules, mut view) = setup();
    let built = |view: &View| {
        run(&rules, view).into_iter().find_map(|c| match c {
            Command::BuildService { service, .. } => Some(service),
            _ => None,
        })
    };
    nation(&mut view).coverage_ppm = 0;
    nation(&mut view).private.as_mut().unwrap().treasury_minor = 6_000_000;
    assert_eq!(built(&view), Some(Service::Clinic), "before the milestone");
    nation(&mut view).milestones = vec![Tick::ZERO];
    assert_eq!(built(&view), Some(Service::Hospital));
    // Enough for a clinic and a year of its staff, not for a hospital's.
    nation(&mut view).private.as_mut().unwrap().treasury_minor = 2_350_000;
    assert_eq!(built(&view), Some(Service::Clinic));
}

#[test]
fn the_relocation_grant_rises_with_reserves_and_stops_without_them() {
    let (rules, mut view) = setup();
    let grants = |view: &View| -> Vec<u64> {
        run(&rules, view)
            .into_iter()
            .filter_map(|c| match c {
                Command::SetRelocationGrant { grant_minor, .. } => Some(grant_minor),
                _ => None,
            })
            .collect()
    };
    nation(&mut view).private.as_mut().unwrap().treasury_minor = 1_300_000;
    assert_eq!(grants(&view), [], "before the milestone");
    nation(&mut view).milestones = vec![Tick::ZERO; 2];
    assert_eq!(grants(&view), [1_000]);
    let set = |view: &mut View, grant: u64, treasury: u64| {
        let n = nation(view);
        n.migration.as_mut().unwrap().grant_minor = grant;
        n.private.as_mut().unwrap().treasury_minor = treasury;
    };
    set(&mut view, 3_000, 1_300_000);
    assert_eq!(grants(&view), [], "at the largest grant");
    set(&mut view, 2_000, 800_000);
    assert_eq!(grants(&view), [], "eight months holds");
    set(&mut view, 2_000, 0);
    let p = nation(&mut view).private.as_mut().unwrap();
    // Borrowing would refill the treasury first.
    p.budget.as_mut().unwrap().debt_ceiling_minor = 0;
    p.treasury_minor = 200_000;
    assert_eq!(grants(&view), [0]);
    let p = nation(&mut view).private.as_mut().unwrap();
    p.grant.as_mut().unwrap().pending = Some((0, Tick::ZERO));
    assert_eq!(grants(&view), [], "one change at a time");
}

#[test]
fn another_actors_view_or_an_ended_term_yields_nothing() {
    let (rules, mut view) = setup();
    nation(&mut view).private.as_mut().unwrap().treasury_minor = 0;
    let mut public = view.clone();
    public.nations[0].private = None;
    assert_eq!(run(&rules, &public), []);
    assert_eq!(decide(&rules, &view, NationId::new(2).unwrap()), []);
    assert!(!run(&rules, &view).is_empty());
    nation(&mut view).budget.as_mut().unwrap().ended_at = Some(Tick::ZERO);
    assert_eq!(run(&rules, &view), []);
}

#[test]
fn a_released_seat_stops_deciding_and_the_others_continue() {
    let mut sim = Simulation::from_toml(GRID_SCENARIO, None).unwrap();
    let mut driver = ai::Driver::all(&sim);
    let s = sim.snapshot();
    let actor = |id: u32| {
        ActorId(
            s.nation(NationId::new(id).unwrap())
                .unwrap()
                .governor
                .unwrap(),
        )
    };
    assert_eq!(driver.release(actor(2)), NationId::new(2));
    assert_eq!(driver.release(actor(2)), None, "already released");
    assert_eq!(driver.seats().len(), 3);
    while sim.snapshot().tick().get() < 3_601 {
        sim.step().unwrap();
        driver.after_step(&mut sim);
    }
    // Nation 2's governor never submitted; the AI governors of the others did.
    assert_eq!(sim.next_sequence(actor(2)), Some(1));
    for id in [1, 3, 4] {
        assert!(sim.next_sequence(actor(id)).unwrap() > 1, "nation {id}");
    }
}
