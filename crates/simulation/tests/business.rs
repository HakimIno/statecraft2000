use game_core::{
    NationId,
    commands::{ActorId, Command, Fact, Rejection, Request, Sector, Tax},
    grid::{Cell, CellUse},
};
use simulation::{BUDGET_INTERVAL, DeveloperDecision, GRID_SCENARIO, Simulation, Snapshot};

fn home() -> NationId {
    NationId::new(1).unwrap()
}

fn actor(id: u32) -> ActorId {
    ActorId(id.try_into().unwrap())
}

fn run_to(sim: &mut Simulation, tick: u64) {
    while sim.snapshot().tick().get() < tick {
        sim.step().unwrap();
    }
}

fn request(sim: &Simulation, who: ActorId, command: Command) -> Request {
    Request {
        sequence: sim.next_sequence(who).unwrap(),
        execute_at: sim.snapshot().tick().next().unwrap(),
        command,
    }
}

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

/// Industry wants material as soon as anything is used.
fn eager_industry() -> String {
    GRID_SCENARIO.replacen(
        "target_cover_months = 60",
        "target_cover_months = 100000",
        1,
    )
}

#[test]
fn commerce_builds_where_idle_workers_would_fill_jobs_and_money_is_conserved() {
    let mut sim = Simulation::from_toml(GRID_SCENARIO, None).unwrap();
    let opening = money(&sim.snapshot());
    let jobs = sim.snapshot().nation(home()).unwrap().jobs;
    let mut started = None;
    let mut completed = None;
    while sim.snapshot().tick().get() < 3653 * 2 {
        sim.step().unwrap();
        let s = sim.snapshot();
        assert_eq!(money(&s), opening, "tick {}", s.tick().get());
        for e in sim.events().iter().filter(|e| e.nation == home()) {
            match e.fact {
                Fact::WorkplaceStarted {
                    cell,
                    sector,
                    fee_minor,
                    materials_minor,
                    wages_minor,
                    workers,
                    ..
                } if started.is_none() => {
                    assert_eq!(sector, Sector::Commerce);
                    assert_eq!(s.land_use().at(cell), CellUse::Commercial);
                    assert_eq!(
                        (fee_minor, materials_minor, wages_minor, workers),
                        (10_000, 40 * 1500, 20_000, 20)
                    );
                    started = Some(cell);
                }
                Fact::WorkplaceCompleted { cell, jobs, .. } if completed.is_none() => {
                    assert_eq!(Some(cell), started);
                    assert_eq!(jobs, 50);
                    completed = Some(s.tick());
                }
                _ => {}
            }
        }
    }
    let s = sim.snapshot();
    let n = s.nation(home()).unwrap();
    let built = n.workplaces.len() as u32;
    let count = |sector| n.workplaces.iter().filter(|w| w.sector == sector).count() as u32;
    let shops = count(Sector::Commerce);
    assert!(shops >= 1 && completed.is_some());
    // Housing uses material fast enough that industry builds too.
    assert_eq!(n.jobs, jobs + 50 * shops + 20 * count(Sector::Industry));
    // The first site is the nearest commercial lot that a road reaches.
    let first = n.workplaces[0].cell;
    assert_eq!(Some(first), started);
    assert!(s.world_view().parcel(first).reachable);
    // Once idle workers are gone, new jobs would stand empty.
    assert_eq!(n.employment().available, 0);
    assert_eq!(
        s.business_decision(home(), Sector::Commerce),
        Some(DeveloperDecision::Wait(Rejection::BelowMargin))
    );
    let view = &s.view_for(None).nations[0];
    assert_eq!(view.workplaces, built);
}

#[test]
fn industry_builds_when_stock_runs_short_then_produces_and_pays_its_workers() {
    let text = eager_industry();
    let mut sim = Simulation::from_toml(&text, None).unwrap();
    let opening = money(&sim.snapshot());
    // Commerce's first workplace uses material; industry follows once it is done.
    run_to(&mut sim, 4_200);
    let s = sim.snapshot();
    assert_eq!(money(&s), opening);
    let n = s.nation(home()).unwrap();
    let industrial: Vec<_> = n
        .workplaces
        .iter()
        .filter(|w| w.sector == Sector::Industry)
        .collect();
    assert!(!industrial.is_empty());
    assert!(
        industrial
            .iter()
            .all(|w| s.land_use().at(w.cell) == CellUse::Industrial)
    );
    // Workers fill industrial jobs first. Each makes one unit a month.
    run_to(
        &mut sim,
        (4_200 / BUDGET_INTERVAL.get() + 1) * BUDGET_INTERVAL.get(),
    );
    let s = sim.snapshot();
    let n = s.nation(home()).unwrap();
    let m = n.budget.unwrap().last_month;
    let jobs = u64::from(n.industry_jobs());
    assert_eq!(m.produced, jobs);
    assert_eq!(m.industry_wages_due, jobs * 1000);
    assert!(m.industry_wages_paid > 0);
    assert!(m.wages_paid >= m.industry_wages_paid);
}

#[test]
fn only_business_developers_propose_workplaces_and_ended_terms_stop_them() {
    let mut sim = Simulation::from_toml(GRID_SCENARIO, None).unwrap();
    let cell = Cell::new(80, 100).unwrap();
    let propose = Command::ProposeWorkplace {
        nation: home(),
        cell,
        sector: Sector::Commerce,
    };
    let governor = actor(101);
    let r = request(&sim, governor, propose);
    assert_eq!(sim.submit(governor, r), Err(Rejection::Unauthorized));
    let foreign = actor(302);
    let r = request(&sim, foreign, propose);
    assert_eq!(sim.submit(foreign, r), Err(Rejection::Unauthorized));
    // A business developer cannot use governor powers.
    let fee = Command::SetPermitFee {
        nation: home(),
        fee_minor: 2000,
    };
    let r = request(&sim, actor(301), fee);
    assert_eq!(sim.submit(actor(301), r), Err(Rejection::Unauthorized));
    // Without taxes the term ends; firms then stop too.
    for tax in [Tax::Income, Tax::Property] {
        let command = Command::SetTaxRate {
            nation: home(),
            tax,
            rate_ppm: 0,
        };
        let r = request(&sim, governor, command);
        sim.submit(governor, r).unwrap();
    }
    while sim
        .snapshot()
        .nation(home())
        .unwrap()
        .budget
        .unwrap()
        .ended_at
        .is_none()
    {
        sim.step().unwrap();
    }
    let ended = sim.snapshot().tick().get();
    run_to(&mut sim, ended + 40);
    let s = sim.snapshot();
    for sector in [Sector::Commerce, Sector::Industry] {
        assert_eq!(
            s.business_decision(home(), sector),
            Some(DeveloperDecision::Wait(Rejection::TermEnded))
        );
    }
}

#[test]
fn workplaces_replay_from_a_checkpoint_and_tampering_is_caught() {
    let text = eager_industry();
    let mut sim = Simulation::from_toml(&text, None).unwrap();
    run_to(&mut sim, 4_000);
    let saved = sim.checkpoint().unwrap();
    let json = serde_json::to_string(&saved).unwrap();
    assert!(json.contains("\"workplaces\""));
    assert!(json.contains("\"business_decisions\""));
    let mut resumed = Simulation::from_checkpoint(&text, &saved).unwrap();
    run_to(&mut sim, 5_000);
    run_to(&mut resumed, 5_000);
    assert_eq!(resumed.snapshot(), sim.snapshot());
    let tampered = json.replacen("\"jobs\":50", "\"jobs\":500", 1);
    assert_ne!(tampered, json);
    let forged: simulation::Checkpoint = serde_json::from_str(&tampered).unwrap();
    assert!(Simulation::from_checkpoint(&text, &forged).is_err());
    let plain = Simulation::new(42).checkpoint().unwrap();
    let plain = serde_json::to_string(&plain).unwrap();
    assert!(!plain.contains("\"business_decisions\":") && !plain.contains("\"workplaces\":"));
}

#[test]
fn rezoning_moves_where_firms_build() {
    let mut sim = Simulation::from_toml(GRID_SCENARIO, None).unwrap();
    let governor = actor(101);
    // Shops in the block south of the residential zone instead.
    let block = |x| Command::SetZone {
        nation: home(),
        min: Cell::new(x, 100).unwrap(),
        max: Cell::new(x + 3, 103).unwrap(),
        zone: game_core::commands::Zone::Unzoned,
    };
    let r = request(&sim, governor, block(80));
    sim.submit(governor, r).unwrap();
    let shops = Command::SetZone {
        nation: home(),
        min: Cell::new(90, 100).unwrap(),
        max: Cell::new(93, 103).unwrap(),
        zone: game_core::commands::Zone::Commercial,
    };
    let r = request(&sim, governor, shops);
    sim.submit(governor, r).unwrap();
    run_to(&mut sim, 100);
    let s = sim.snapshot();
    let n = s.nation(home()).unwrap();
    let p = *n.business_projects.first().expect("commerce is building");
    let (x, _) = p.cell.coordinates();
    assert!((90..94).contains(&x), "{:?}", p.cell);
}

#[test]
fn invalid_business_definitions_fail_at_load_time() {
    let cases = [
        ("actor = 301", "actor = 201", "duplicate"),
        ("actor = 302", "actor = 101", "duplicate"),
        ("units_per_worker = 1", "units_per_worker = 0", "positive"),
        (
            "sales_cover_ppm = 900000",
            "sales_cover_ppm = 1000001",
            "at most",
        ),
        (
            "commerce = { jobs = 50,",
            "commerce = { jobs = 0,",
            "business.commerce",
        ),
    ];
    for (from, to, expect) in cases {
        let text = GRID_SCENARIO.replacen(from, to, 1);
        assert_ne!(text, GRID_SCENARIO, "{from}");
        let err = Simulation::from_toml(&text, None).err().unwrap();
        assert!(err.contains(expect), "{from}: {err}");
    }
    let start = GRID_SCENARIO.find("# Every 30 days").unwrap();
    let end = GRID_SCENARIO.find("# The treasury builds").unwrap();
    let mut without_budget = GRID_SCENARIO.to_string();
    without_budget.replace_range(start..end, "");
    let without_budget = without_budget.replace("employers_minor", "# employers_minor");
    let without_budget = without_budget.replace("creditors_minor", "# creditors_minor");
    let start = without_budget.find("# The treasury builds").unwrap();
    let end = without_budget.find("# Firms build").unwrap();
    let mut text = without_budget.clone();
    text.replace_range(start..end, "");
    let err = Simulation::from_toml(&text, None).err().unwrap();
    assert!(err.contains("business requires"), "{err}");
}
