use game_core::{
    NationId, Tick,
    commands::{ActorId, Command, Fact, Rejection, Request},
    grid::Cell,
};
use simulation::{DEFAULT_SCENARIO, DeveloperDecision, Nation, Simulation};

/// Totals-only scenario for tests that tune capacities freely. The town only
/// realizes the same totals as buildings and is covered by its own tests.
fn without_town() -> String {
    let start = DEFAULT_SCENARIO
        .find("# Opening homes and workplaces")
        .unwrap();
    let end = DEFAULT_SCENARIO.find("# Stocks are whole units").unwrap();
    let mut text = DEFAULT_SCENARIO.to_string();
    text.replace_range(start..end, "");
    text
}

fn home() -> NationId {
    NationId::new(1).unwrap()
}
fn actor(id: u32) -> ActorId {
    ActorId(id.try_into().unwrap())
}
fn tick(n: u64) -> Tick {
    Tick::ZERO.checked_add(n).unwrap()
}

fn change(sim: &mut Simulation, fee_minor: u64) {
    sim.submit(
        actor(101),
        Request {
            sequence: 1,
            execute_at: tick(1),
            command: Command::SetPermitFee {
                nation: home(),
                fee_minor,
            },
        },
    )
    .unwrap();
}

fn advance(sim: &mut Simulation, steps: u64) {
    for _ in 0..steps {
        sim.step().unwrap();
    }
}

fn conserved(n: &Nation) -> (u64, u32, u32, u32) {
    let wages = n.projects.iter().map(|p| p.escrow.wages_minor).sum::<u64>();
    let materials = n
        .projects
        .iter()
        .map(|p| p.escrow.material_units)
        .sum::<u32>();
    let consumed = n
        .buildings
        .iter()
        .map(|b| b.materials_consumed)
        .sum::<u32>();
    let cash = n.treasury_minor
        + n.administration_minor
        + n.developer_minor
        + n.supplier_minor
        + n.households_minor
        + wages;
    assert_eq!(
        n.workers,
        n.employment().employed() + n.employment().available
    );
    (
        cash,
        n.stock.units + materials + consumed,
        n.residents,
        n.households,
    )
}

#[test]
fn policy_opens_a_profitable_project_and_all_flows_balance_each_step() {
    let mut baseline = Simulation::new(42);
    let mut sim = Simulation::new(42);
    let opening = sim.snapshot();
    change(&mut sim, 2000);
    let mut starts = 0;
    let mut finishes = 0;
    for t in 1..=200 {
        baseline.step().unwrap();
        sim.step().unwrap();
        let control = baseline.snapshot();
        let view = sim.snapshot();
        for &id in opening.nations() {
            let initial = opening.nation(id).unwrap();
            let current = view.nation(id).unwrap();
            assert_eq!(conserved(current), conserved(initial));
            assert_eq!(control.nation(id).unwrap(), initial);
            if id != home() {
                assert_eq!(current, initial);
            }
        }
        if t >= 20 {
            assert_eq!(
                control.developer_decision(home()),
                Some(DeveloperDecision::Wait(Rejection::BelowMargin))
            );
        }
        let n = view.nation(home()).unwrap();
        if t == 60 {
            assert_eq!(
                view.developer_decision(home()),
                Some(DeveloperDecision::Propose {
                    cell: Cell::new(100, 100).unwrap(),
                    margin_minor: 5000,
                    execute_at: tick(61)
                })
            );
            assert!(sim.receipt(actor(201), 60).is_none());
        }
        if t < 61 {
            assert!(n.projects.is_empty());
            assert_eq!(n.stock.units, 1600);
            assert_eq!(n.developer_minor, 5000000);
        } else if t < 141 {
            let p = n.projects[0];
            assert_eq!(p.cell.coordinates(), (100, 100));
            assert_eq!((p.started_at, p.finish_at), (tick(61), tick(141)));
            assert_eq!((p.escrow.material_units, p.escrow.wages_minor), (16, 8000));
            assert_eq!(n.employment().employed(), 6808);
            assert_eq!(n.developer_minor, 4966000);
            assert_eq!(n.treasury_minor, 149997000);
            assert_eq!(n.supplier_minor, 824000);
            assert_eq!(n.stock.units, 1584);
        } else {
            assert!(n.projects.is_empty());
            assert_eq!(n.employment().employed(), 6800);
            assert_eq!(n.buildings.len(), 1);
            let building = n.buildings[0];
            assert_eq!(building.id, sim.receipt(actor(201), 60).unwrap().id);
            assert_eq!(building.completed_at, tick(141));
            assert_eq!(building.output_minor, 32000);
            assert_eq!((n.housing_slots, n.unmet_households()), (3810, 190));
            assert_eq!(n.households_minor, 20008000);
        }
        if t < 141 {
            assert!(n.buildings.is_empty());
            assert_eq!(n.households_minor, 20000000);
            assert_eq!(n.unmet_households(), 200);
        }
        for e in sim.events() {
            match e.fact {
                Fact::HousingStarted { .. } => {
                    assert_eq!(t, 61);
                    starts += 1;
                }
                Fact::HousingCompleted { .. } => {
                    assert_eq!(t, 141);
                    finishes += 1;
                }
                _ => {}
            }
        }
    }
    assert_eq!((starts, finishes), (1, 1));
    assert_eq!(opening.nation(home()).unwrap().housing_slots, 3800);
}

#[test]
fn lower_fees_cannot_override_market_or_site_constraints() {
    for (from, to, reason) in [
        (
            "developer_minor = 5000000",
            "developer_minor = 33999",
            Rejection::InsufficientFunds,
        ),
        (
            "units = 1600",
            "units = 15",
            Rejection::InsufficientMaterials,
        ),
        ("jobs = 6800", "jobs = 7193", Rejection::InsufficientWorkers),
        (
            "housing_slots = 3800",
            "housing_slots = 4000",
            Rejection::NoDemand,
        ),
        (
            "housing_slots = 3800",
            "housing_slots = 3999",
            Rejection::BelowMargin,
        ),
        (
            "buildable = true",
            "buildable = false",
            Rejection::NoEligibleSite,
        ),
    ] {
        let text = without_town().replacen(from, to, 1);
        let mut sim = Simulation::from_toml(&text, None).unwrap();
        change(&mut sim, 2000);
        advance(&mut sim, 41);
        let activated = sim.snapshot();
        advance(&mut sim, 159);
        let view = sim.snapshot();
        assert_eq!(
            view.developer_decision(home()),
            Some(DeveloperDecision::Wait(reason)),
            "{from}"
        );
        assert_eq!(view.nation(home()), activated.nation(home()));
    }
}

#[test]
fn authorization_and_rate_are_rechecked_before_start() {
    // The proposal at tick 20 looks viable. A higher fee activates on its due tick.
    let text = DEFAULT_SCENARIO
        .replace("initial_minor = 10000", "initial_minor = 2000")
        .replace("delay_ticks = 40", "delay_ticks = 20");
    let mut sim = Simulation::from_toml(&text, None).unwrap();
    let forged = Request {
        sequence: 20,
        execute_at: tick(21),
        command: Command::ProposeHousing {
            nation: home(),
            cell: Cell::new(100, 100).unwrap(),
        },
    };
    for issuer in [actor(101), actor(201)] {
        assert_eq!(sim.submit(issuer, forged), Err(Rejection::Unauthorized));
    }
    change(&mut sim, 10000);
    advance(&mut sim, 20);
    let before = sim.snapshot();
    assert!(matches!(
        before.developer_decision(home()),
        Some(DeveloperDecision::Propose { .. })
    ));
    sim.step().unwrap();
    assert_eq!(
        sim.receipt(actor(201), 20).unwrap().outcome,
        Err(Rejection::BelowMargin)
    );
    let view = sim.snapshot();
    let n = view.nation(home()).unwrap();
    assert!(n.projects.is_empty());
    assert_eq!(n.developer_minor, 5000000);
    assert_eq!(n.stock.units, 1600);
    // The other three nations retain the low fee and approve their own projects.
    assert_eq!(sim.events().len(), 4);
    assert_eq!(sim.events()[0].nation, home());
    for (event, &id) in sim.events()[1..].iter().zip(&view.nations()[1..]) {
        assert_eq!(event.nation, id);
        assert!(matches!(
            event.fact,
            Fact::HousingStarted {
                fee_minor: 2000,
                ..
            }
        ));
    }
    assert!(matches!(
        sim.events()[0].fact,
        Fact::PermitFeeActivated { .. }
    ));
}

#[test]
fn ongoing_work_keeps_locked_terms_then_occupied_sites_are_skipped() {
    let text = DEFAULT_SCENARIO.replace("initial_minor = 10000", "initial_minor = 2000");
    let mut sim = Simulation::from_toml(&text, None).unwrap();
    change(&mut sim, 3000);
    advance(&mut sim, 41);
    let work = sim.snapshot();
    assert_eq!(work.nation(home()).unwrap().projects[0].fee_minor, 2000);
    assert_eq!(
        work.nation(home())
            .unwrap()
            .permit_fee
            .unwrap()
            .active_minor,
        3000
    );
    advance(&mut sim, 60);
    assert_eq!(sim.snapshot().nation(home()).unwrap().buildings.len(), 1);
    advance(&mut sim, 100);
    assert_eq!(
        sim.snapshot().developer_decision(home()),
        Some(DeveloperDecision::Wait(Rejection::BelowMargin))
    );
    assert!(work.nation(home()).unwrap().buildings.is_empty());
}

#[test]
fn cooldown_and_tie_break_are_stable_and_no_site_is_reused() {
    let text = DEFAULT_SCENARIO
        .replace("initial_minor = 10000", "initial_minor = 2000")
        .replace("risk_minor = 2000", "risk_minor = 1000");
    let mut a = Simulation::from_toml(&text, None).unwrap();
    let mut b = Simulation::from_toml(&text, None).unwrap();
    for t in 1..=400 {
        a.step().unwrap();
        b.step().unwrap();
        assert_eq!(a.events(), b.events());
        if t == 180 {
            assert!(a.snapshot().nation(home()).unwrap().projects.is_empty());
        }
        if t == 181 {
            assert!(!a.snapshot().nation(home()).unwrap().projects.is_empty());
        }
    }
    let v = a.snapshot();
    assert_eq!(v, b.snapshot());
    for &id in v.nations() {
        let n = v.nation(id).unwrap();
        assert_eq!(n.buildings.len(), 2);
        assert_ne!(n.buildings[0].cell, n.buildings[1].cell);
        assert_eq!(
            v.developer_decision(id),
            Some(DeveloperDecision::Wait(Rejection::NoEligibleSite))
        );
    }
    assert_eq!(
        v.nation(home()).unwrap().buildings[0].cell.coordinates(),
        (100, 100)
    );
}

#[test]
fn deadline_overflow_preserves_the_last_authored_refusal_for_v1_replay() {
    // Only the first site clears the margin. Its cooldown deadline overflows.
    let input = DEFAULT_SCENARIO
        .replace("initial_minor = 10000", "initial_minor = 3000")
        .replace(
            "duration_ticks = 80",
            "duration_ticks = 9223372036854775807",
        )
        .replace(
            "cooldown_ticks = 80",
            "cooldown_ticks = 9223372036854775807",
        )
        .replacen("risk_minor = 2000", "risk_minor = 500", 1)
        .replacen("risk_minor = 1000", "risk_minor = 1500", 1);
    let mut sim = Simulation::from_toml(&input, None).unwrap();
    advance(&mut sim, 20);
    assert_eq!(
        sim.snapshot().developer_decision(home()),
        Some(DeveloperDecision::Wait(Rejection::BelowMargin))
    );
}

#[test]
fn indexed_decisions_match_full_evaluation_across_pages_and_resume() {
    let mut sites = Vec::new();
    let mut grant = String::from("sites = [");
    for i in (0..80).rev() {
        let x = (i % 10) * 41;
        let z = (i / 10) * 70;
        let risk = u64::from(i * 7 % 5) * 500;
        sites.push((Cell::new(x, z).unwrap(), risk));
        grant.push_str(&format!("{{cell=[{x},{z}],risk_minor={risk}}},"));
    }
    grant.push(']');
    let original = DEFAULT_SCENARIO
        .lines()
        .find(|s| s.starts_with("sites ="))
        .unwrap();
    let input = DEFAULT_SCENARIO
        .replacen(original, &grant, 1)
        .replace("initial_minor = 10000", "initial_minor = 2000")
        .replace("housing_slots = 3800", "housing_slots = 0")
        .replace("duration_ticks = 80", "duration_ticks = 1")
        .replace("cooldown_ticks = 80", "cooldown_ticks = 1");
    let mut sim = Simulation::from_toml(&input, Some(42)).unwrap();
    let mut built = Vec::new();
    for round in 1..=71 {
        advance(&mut sim, 20);
        let view = sim.snapshot();
        let best = sites
            .iter()
            .copied()
            .filter(|(cell, _)| view.map().land(*cell).buildable && !built.contains(cell))
            .map(|(cell, risk)| (cell, 40_000 - 34_000 - risk))
            .max_by_key(|(cell, margin)| {
                let (x, z) = cell.coordinates();
                (*margin, std::cmp::Reverse((z, x)))
            });
        let expected = match best {
            Some((cell, margin_minor)) => {
                built.push(cell);
                DeveloperDecision::Propose {
                    cell,
                    margin_minor,
                    execute_at: tick(round * 20 + 1),
                }
            }
            None => DeveloperDecision::Wait(Rejection::NoEligibleSite),
        };
        assert_eq!(view.developer_decision(home()), Some(expected));
        if round == 65 {
            sim = Simulation::from_checkpoint(&input, &sim.checkpoint().unwrap()).unwrap();
        }
    }
    assert_eq!(built.len(), 70);
    assert!(
        sim.snapshot()
            .nation(home())
            .unwrap()
            .buildings
            .iter()
            .map(|b| b.cell)
            .eq(built)
    );
}

#[test]
fn invalid_development_definitions_fail_at_load_time() {
    for (from, to) in [
        ("duration_ticks = 80", "duration_ticks = 0"),
        ("workers = 8\n", "workers = 0\n"),
        ("actor = 201", "actor = 101"),
        ("actor = 201", "actor = 202"),
        ("[110, 100]", "[100, 100]"),
        ("[110, 100]", "[600, 100]"),
        ("[110, 100]", "[1000, 100]"),
        (
            "wage_per_worker_minor = 1000",
            "wage_per_worker_minor = 9223372036854775807",
        ),
    ] {
        let text = DEFAULT_SCENARIO.replacen(from, to, 1);
        assert!(Simulation::from_toml(&text, None).is_err(), "{from}");
    }
}
