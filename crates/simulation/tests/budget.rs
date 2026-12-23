use game_core::{
    NationId,
    commands::{ActorId, Command, Fact, Rejection, Request, Tax, Zone},
    grid::{Cell, Density},
    lots::Lots,
};
use simulation::{BUDGET_INTERVAL, DeveloperDecision, GRID_SCENARIO, Simulation, Snapshot};

fn nation(id: u32) -> NationId {
    NationId::new(id).unwrap()
}

fn governor(id: u32) -> ActorId {
    ActorId((100 + id).try_into().unwrap())
}

fn order(sim: &mut Simulation, id: u32, command: Command) -> u64 {
    let actor = governor(id);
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

fn outcome(sim: &Simulation, id: u32, sequence: u64) -> Result<(), Rejection> {
    sim.receipt(governor(id), sequence).unwrap().outcome
}

fn run_to(sim: &mut Simulation, tick: u64) {
    while sim.snapshot().tick().get() < tick {
        sim.step().unwrap();
    }
}

fn tax(id: u32, tax: Tax, rate_ppm: u64) -> Command {
    Command::SetTaxRate {
        nation: nation(id),
        tax,
        rate_ppm,
    }
}

fn borrow(id: u32, amount_minor: u64) -> Command {
    Command::Borrow {
        nation: nation(id),
        amount_minor,
    }
}

fn repay(id: u32, amount_minor: u64) -> Command {
    Command::Repay {
        nation: nation(id),
        amount_minor,
    }
}

/// Every account on the map, including money held in project escrow.
fn money(s: &Snapshot) -> u128 {
    s.nations()
        .iter()
        .map(|&id| {
            let n = s.nation(id).unwrap();
            let b = n.budget.unwrap();
            [
                n.treasury_minor,
                n.administration_minor,
                n.households_minor,
                n.developer_minor,
                n.supplier_minor,
                b.employers_minor,
                b.creditors_minor,
                n.projects.iter().map(|p| p.escrow.wages_minor).sum::<u64>(),
                n.public_projects
                    .iter()
                    .map(|p| p.escrow.wages_minor)
                    .sum::<u64>(),
                n.business_projects
                    .iter()
                    .map(|p| p.escrow.wages_minor)
                    .sum::<u64>(),
            ]
            .into_iter()
            .map(u128::from)
            .sum::<u128>()
        })
        .sum()
}

#[test]
fn money_is_conserved_every_tick_through_taxes_rent_debt_and_roads() {
    let mut sim = Simulation::from_toml(GRID_SCENARIO, None).unwrap();
    let opening = money(&sim.snapshot());
    order(
        &mut sim,
        1,
        Command::SetPermitFee {
            nation: nation(1),
            fee_minor: 2000,
        },
    );
    order(&mut sim, 1, borrow(1, 4_000_000));
    order(
        &mut sim,
        1,
        Command::SetZone {
            nation: nation(1),
            lots: Lots::between(Cell::new(60, 100).unwrap(), Cell::new(91, 119).unwrap()).unwrap(),
            zone: Zone::Residential(Density::High),
        },
    );
    order(&mut sim, 2, tax(2, Tax::Income, 0));
    while sim.snapshot().tick().get() < 3653 * 8 {
        if sim.snapshot().tick().get() == 3000 {
            order(&mut sim, 1, repay(1, 1_000_000));
            order(&mut sim, 1, tax(1, Tax::Property, 50_000));
        }
        sim.step().unwrap();
        assert_eq!(
            money(&sim.snapshot()),
            opening,
            "{:?}",
            sim.snapshot().tick()
        );
    }
    let s = sim.snapshot();
    let home = s.nation(nation(1)).unwrap();
    let b = home.budget.unwrap();
    assert!(home.buildings.len() >= 6, "{}", home.buildings.len());
    assert_eq!(b.property_tax.active_minor, 50_000);
    assert!(b.last_month.rent > 0 && b.last_month.property_tax > 0);
    assert!(b.debt_minor > 0 && b.debt_minor < 4_000_000);
    // Nation 2 collected no income tax, fell into crisis and lost its term.
    let other = s.nation(nation(2)).unwrap().budget.unwrap();
    assert!(other.ended_at.is_some());
}

#[test]
fn a_month_pays_wages_withholds_tax_and_pays_upkeep() {
    let mut sim = Simulation::from_toml(GRID_SCENARIO, None).unwrap();
    let before = sim.snapshot();
    run_to(&mut sim, BUDGET_INTERVAL.get());
    let after = sim.snapshot();
    let (n0, n) = (
        before.nation(nation(1)).unwrap(),
        after.nation(nation(1)).unwrap(),
    );
    let m = n.budget.unwrap().last_month;
    let regular = u64::from(n.employment().regular);
    assert_eq!(m.wages_due, regular * 1000);
    assert_eq!(m.wages_paid, m.wages_due);
    assert_eq!(m.income_tax, m.wages_paid / 10);
    assert_eq!(m.rent, 0, "only opening homes, which are owner-occupied");
    let roads = before.town(nation(1)).unwrap().streets().count() as u64;
    assert_eq!(m.upkeep_due, roads * 500);
    assert_eq!(m.upkeep_paid, m.upkeep_due);
    assert_eq!((m.interest_due, m.shortfall()), (0, 0));
    // Homes and workplaces started in the first month, all still under way,
    // paid their permit fees.
    assert!(!n.projects.is_empty() && !n.business_projects.is_empty());
    let fees: u64 = n.projects.iter().map(|p| p.fee_minor).sum::<u64>()
        + n.business_projects.iter().map(|p| p.fee_minor).sum::<u64>();
    assert_eq!(
        n.treasury_minor,
        n0.treasury_minor + m.income_tax - m.upkeep_paid + fees
    );
    assert_eq!(n.budget.unwrap().revenue[11], m.income_tax);
    // Between months only permit fees of newly started projects arrive.
    run_to(&mut sim, BUDGET_INTERVAL.get() + 1);
    let later = sim.snapshot();
    let l = later.nation(nation(1)).unwrap();
    let started = later.tick();
    let new_fees: u64 = l
        .projects
        .iter()
        .filter(|p| p.started_at == started)
        .map(|p| p.fee_minor)
        .chain(
            l.business_projects
                .iter()
                .filter(|p| p.started_at == started)
                .map(|p| p.fee_minor),
        )
        .sum();
    assert_eq!(l.treasury_minor, n.treasury_minor + new_fees);
}

#[test]
fn tax_changes_follow_the_fee_schedule_rules() {
    let mut sim = Simulation::from_toml(GRID_SCENARIO, None).unwrap();
    let a = order(&mut sim, 1, tax(1, Tax::Income, 150_000));
    let b = order(&mut sim, 1, tax(1, Tax::Income, 200_000));
    let c = order(&mut sim, 1, tax(1, Tax::Property, 900_000));
    sim.step().unwrap();
    assert_eq!(outcome(&sim, 1, a), Ok(()));
    assert_eq!(outcome(&sim, 1, b), Err(Rejection::AlreadyPending));
    assert_eq!(outcome(&sim, 1, c), Err(Rejection::FeeOutOfRange));
    let facts: Vec<_> = sim.events().iter().map(|e| e.fact).collect();
    assert_eq!(
        facts[1],
        Fact::TaxRateScheduled {
            tax: Tax::Income,
            old_ppm: 100_000,
            new_ppm: 150_000,
            effective_at: game_core::Tick::ZERO.checked_add(301).unwrap()
        }
    );
    run_to(&mut sim, 300);
    let rate = |s: &Snapshot| s.nation(nation(1)).unwrap().budget.unwrap().income_tax;
    assert_eq!(
        rate(&sim.snapshot()).active_minor,
        100_000,
        "month 1 at the old rate"
    );
    sim.step().unwrap();
    assert_eq!(rate(&sim.snapshot()).active_minor, 150_000);
    assert!(matches!(
        sim.events()[0].fact,
        Fact::TaxRateActivated {
            tax: Tax::Income,
            ..
        }
    ));
    let d = order(&mut sim, 1, tax(1, Tax::Income, 120_000));
    sim.step().unwrap();
    assert_eq!(outcome(&sim, 1, d), Err(Rejection::Cooldown));
    assert_eq!(
        sim.snapshot().view_for(None).nations[0]
            .budget
            .unwrap()
            .income_tax_ppm,
        150_000
    );
}

#[test]
fn borrowing_stays_under_the_ceiling_and_repayment_is_clamped() {
    let mut sim = Simulation::from_toml(GRID_SCENARIO, None).unwrap();
    let ceiling = sim.snapshot().debt_ceiling(nation(1)).unwrap();
    assert_eq!(ceiling, 10_000_000, "no tax revenue yet");
    let too_much = order(&mut sim, 1, borrow(1, ceiling + 1));
    let zero = order(&mut sim, 1, borrow(1, 0));
    let fine = order(&mut sim, 1, borrow(1, 6_000_000));
    let nothing = order(&mut sim, 4, repay(4, 5));
    sim.step().unwrap();
    assert_eq!(outcome(&sim, 1, too_much), Err(Rejection::DebtLimit));
    assert_eq!(outcome(&sim, 1, zero), Err(Rejection::Unchanged));
    assert_eq!(outcome(&sim, 1, fine), Ok(()));
    assert_eq!(outcome(&sim, 4, nothing), Err(Rejection::Unchanged));
    let n = sim.snapshot().nation(nation(1)).unwrap().clone();
    assert_eq!(n.treasury_minor, 11_000_000);
    assert_eq!(n.budget.unwrap().debt_minor, 6_000_000);
    // Twelve months of taxes raise the ceiling.
    run_to(&mut sim, BUDGET_INTERVAL.get() * 12);
    let s = sim.snapshot();
    let b = s.nation(nation(1)).unwrap().budget.unwrap();
    let yearly: u64 = b.revenue.iter().sum();
    assert_eq!(s.debt_ceiling(nation(1)), Some(10_000_000 + 2 * yearly));
    assert_eq!(b.debt_minor, 6_000_000, "interest was paid, not added");
    assert!(b.creditors_minor > 200_000_000 - 6_000_000);
    let back = order(&mut sim, 1, repay(1, u64::MAX));
    sim.step().unwrap();
    assert_eq!(outcome(&sim, 1, back), Ok(()));
    let b = sim.snapshot().nation(nation(1)).unwrap().budget.unwrap();
    assert_eq!(b.debt_minor, 0, "repayment stops at the debt");
}

#[test]
fn a_year_of_unpaid_obligations_ends_only_that_nations_term() {
    let mut sim = Simulation::from_toml(GRID_SCENARIO, None).unwrap();
    order(&mut sim, 1, tax(1, Tax::Income, 0));
    order(&mut sim, 1, tax(1, Tax::Property, 0));
    let mut first_crisis = None;
    let mut ended = None;
    while ended.is_none() {
        sim.step().unwrap();
        let s = sim.snapshot();
        let b = s.nation(nation(1)).unwrap().budget.unwrap();
        if b.crisis_months == 1 && first_crisis.is_none() {
            first_crisis = Some(s.tick().get());
            let refused = order(&mut sim, 1, borrow(1, 1_000));
            sim.step().unwrap();
            assert_eq!(outcome(&sim, 1, refused), Err(Rejection::FiscalCrisis));
        }
        ended = b.ended_at;
    }
    let first = first_crisis.unwrap();
    assert_eq!(ended.unwrap().get(), first + 11 * BUDGET_INTERVAL.get());
    let s = sim.snapshot();
    let n = s.nation(nation(1)).unwrap();
    assert_eq!(n.treasury_minor, 0);
    assert_eq!(s.view_for(None).nations[0].budget.unwrap().ended_at, ended);
    // The governor is powerless, even at admission, and the developer stops.
    let request = Request {
        sequence: sim.next_sequence(governor(1)).unwrap(),
        execute_at: s.tick().next().unwrap(),
        command: tax(1, Tax::Income, 100_000),
    };
    assert_eq!(sim.submit(governor(1), request), Err(Rejection::TermEnded));
    run_to(&mut sim, s.tick().get() + 40);
    let s = sim.snapshot();
    assert_eq!(
        s.developer_decision(nation(1)),
        Some(DeveloperDecision::Wait(Rejection::TermEnded))
    );
    for other in 2..=4 {
        assert!(
            s.nation(nation(other))
                .unwrap()
                .budget
                .unwrap()
                .ended_at
                .is_none()
        );
    }
    let ok = order(&mut sim, 2, borrow(2, 1_000));
    sim.step().unwrap();
    assert_eq!(outcome(&sim, 2, ok), Ok(()));
}

#[test]
fn budget_state_replays_from_a_checkpoint_and_old_saves_still_load() {
    let mut sim = Simulation::from_toml(GRID_SCENARIO, None).unwrap();
    order(&mut sim, 1, borrow(1, 2_000_000));
    order(&mut sim, 1, tax(1, Tax::Income, 120_000));
    run_to(&mut sim, 5_000);
    let saved = sim.checkpoint().unwrap();
    let json = serde_json::to_string(&saved).unwrap();
    assert!(json.contains("\"budget\""));
    let mut resumed = Simulation::from_checkpoint(GRID_SCENARIO, &saved).unwrap();
    run_to(&mut sim, 7_000);
    run_to(&mut resumed, 7_000);
    assert_eq!(resumed.snapshot(), sim.snapshot());
    let tampered = json.replacen("\"debt_minor\":", "\"debt_minor\":1", 1);
    let forged: simulation::Checkpoint = serde_json::from_str(&tampered).unwrap();
    assert!(Simulation::from_checkpoint(GRID_SCENARIO, &forged).is_err());
    let plain = Simulation::new(42).checkpoint().unwrap();
    assert!(
        !serde_json::to_string(&plain)
            .unwrap()
            .contains("\"budget\"")
    );
}

#[test]
fn invalid_budget_definitions_fail_at_load_time() {
    let start = GRID_SCENARIO.find("# Every 30 days").unwrap();
    let end = GRID_SCENARIO.find("[population]").unwrap();
    let mut without = GRID_SCENARIO.to_string();
    without.replace_range(start..end, "");
    for (text, reason) in [
        (without, "require a [budget] table"),
        (
            GRID_SCENARIO.replacen("max_ppm = 400000", "max_ppm = 1000001", 1),
            "at most 1000000",
        ),
        (
            GRID_SCENARIO.replacen("crisis_months = 12", "crisis_months = 0", 1),
            "crisis_months must be positive",
        ),
        (
            GRID_SCENARIO.replacen("initial_ppm = 100000", "initial_ppm = 500000", 1),
            "budget.income_tax: invalid range",
        ),
        (
            GRID_SCENARIO.replacen(
                "creditors_minor = 200000000",
                "creditors_minor = 18446744073709551615",
                1,
            ),
            "overflow",
        ),
    ] {
        let err = Simulation::from_toml(&text, None).err().unwrap();
        assert!(err.contains(reason), "{reason}: {err}");
    }
}
