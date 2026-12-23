//! Step 20: milestones that unlock a hospital and the relocation grant, and
//! households that move toward the nation that lives best.
use game_core::{
    NationId, Tick,
    commands::{ActorId, Command, Fact, Rejection, Request, Service, Tax, Zone},
    grid::{Cell, Density},
    lots::Lots,
};
use simulation::{BUDGET_INTERVAL, GRID_SCENARIO, Simulation, Snapshot, StructureState, Unlock};

const MONTH: u64 = BUDGET_INTERVAL.get();
/// Touches the opening road at z = 119, outside the town.
const SITE: (u32, u32) = (71, 120);

fn nation(id: u32) -> NationId {
    NationId::new(id).unwrap()
}

fn governor(id: u32) -> ActorId {
    ActorId((100 + id).try_into().unwrap())
}

/// Submit for the next tick, step, and return the receipt's outcome.
fn order(sim: &mut Simulation, id: u32, command: Command) -> Result<(), Rejection> {
    let sequence = sim.next_sequence(governor(id)).unwrap();
    let request = Request {
        sequence,
        execute_at: sim.snapshot().tick().next().unwrap(),
        command,
    };
    sim.submit(governor(id), request).unwrap();
    sim.step().unwrap();
    sim.receipt(governor(id), sequence).unwrap().outcome
}

fn run_to(sim: &mut Simulation, tick: u64) {
    while sim.snapshot().tick().get() < tick {
        sim.step().unwrap();
    }
}

fn hospital() -> Command {
    Command::BuildService {
        nation: nation(1),
        service: Service::Hospital,
        cell: Cell::new(SITE.0, SITE.1).unwrap(),
    }
}

fn grant(id: u32, grant_minor: u64) -> Command {
    Command::SetRelocationGrant {
        nation: nation(id),
        grant_minor,
    }
}

fn income_tax(id: u32, rate_ppm: u64) -> Command {
    Command::SetTaxRate {
        nation: nation(id),
        tax: Tax::Income,
        rate_ppm,
    }
}

/// Zone the empty half of a nation's town for homes and shops, so it grows
/// and has room for people who move.
fn open_land(sim: &mut Simulation, id: u32) {
    let (dx, dz) = [(0, 0), (500, 0), (0, 500), (500, 500)][id as usize - 1];
    let corner = |x: u32, z: u32| Cell::new(x + dx, z + dz).unwrap();
    let homes = Zone::Residential(Density::High);
    for (x, zone) in [(60, homes), (80, Zone::Commercial)] {
        let set = Command::SetZone {
            nation: nation(id),
            lots: Lots::between(corner(x, 105), corner(x + 19, 118)).unwrap(),
            zone,
        };
        assert_eq!(order(sim, id, set), Ok(()));
    }
}

/// The first two milestones come 1% and 2% above the opening residents.
fn easy() -> String {
    GRID_SCENARIO
        .replacen("residents_ppm = 1200000", "residents_ppm = 1010000", 1)
        .replacen("residents_ppm = 1500000", "residents_ppm = 1020000", 1)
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

#[test]
fn milestones_unlock_in_order_and_are_kept_when_people_leave() {
    let mut sim = Simulation::from_toml(&easy(), None).unwrap();
    let goals = |s: &Snapshot| -> Vec<(String, u64, Option<Tick>)> {
        s.goals(nation(1))
            .iter()
            .map(|g| (g.name.to_owned(), g.residents, g.reached_at))
            .collect()
    };
    let s = sim.snapshot();
    assert_eq!(
        goals(&s),
        [
            ("Town".into(), 12_120, None),
            ("City".into(), 12_240, None),
            ("Metropolis".into(), 30_000, None)
        ]
    );
    // Both are closed before their milestones.
    assert_eq!(order(&mut sim, 1, hospital()), Err(Rejection::Locked));
    assert_eq!(order(&mut sim, 1, grant(1, 1_000)), Err(Rejection::Locked));
    let treasury = s.nation(nation(1)).unwrap().treasury_minor;
    let after = sim.snapshot();
    assert_eq!(after.nation(nation(1)).unwrap().treasury_minor, treasury);

    while !sim.snapshot().unlocked(nation(1), Unlock::Hospital) {
        sim.step().unwrap();
        assert!(sim.snapshot().tick().get() < 24 * MONTH, "never reached");
    }
    let s = sim.snapshot();
    let n = s.nation(nation(1)).unwrap();
    assert!(n.residents >= 12_120);
    assert!(s.tick().is_due(BUDGET_INTERVAL), "checked once a month");
    assert_eq!(n.milestones[0], s.tick());
    assert_eq!(goals(&s)[0].2, Some(s.tick()));
    let view = s.view_for(None);
    assert_eq!(view.nations[0].milestones, n.milestones, "public");
    let reached = n.milestones.clone();

    // Ruinous taxes send people to growing rivals. What it reached stays.
    assert_eq!(order(&mut sim, 1, income_tax(1, 400_000)), Ok(()));
    for rival in 2..=4 {
        open_land(&mut sim, rival);
    }
    let start = sim.snapshot().tick().get();
    run_to(&mut sim, start + 60 * MONTH);
    let s = sim.snapshot();
    let n = s.nation(nation(1)).unwrap();
    assert!(n.residents < 12_120, "{}", n.residents);
    assert_eq!(n.milestones[..reached.len()], reached[..]);
    assert!(s.unlocked(nation(1), Unlock::Hospital));
}

#[test]
fn a_hospital_serves_as_many_as_four_clinics_on_one_lot() {
    let mut sim = Simulation::from_toml(&easy(), None).unwrap();
    while !sim.snapshot().unlocked(nation(1), Unlock::Hospital) {
        sim.step().unwrap();
    }
    let opening = money(&sim.snapshot());
    assert_eq!(order(&mut sim, 1, hospital()), Ok(()));
    let started = sim.snapshot().tick().get();
    let p = sim.snapshot().nation(nation(1)).unwrap().public_projects[0];
    assert_eq!(p.finish_at.get(), started + 3_600);
    assert_eq!(p.escrow.wages_minor, 400_000);
    run_to(&mut sim, started + 3_600 + MONTH);
    let s = sim.snapshot();
    assert_eq!(money(&s), opening);
    let n = s.nation(nation(1)).unwrap();
    assert_eq!(n.clinics.len(), 1);
    let served = 12_000 * 1_000_000 / u64::from(n.residents);
    assert_eq!(n.coverage_ppm(), served.min(1_000_000));
    assert_eq!(n.budget.unwrap().last_month.staff_due, 240_000);
    let parcel = s
        .world_view()
        .parcel(Cell::new(SITE.0, SITE.1).unwrap())
        .occupant;
    assert!(matches!(
        parcel.unwrap().state,
        StructureState::Clinic {
            service: Service::Hospital,
            capacity: 12_000,
            ..
        }
    ));
}

#[test]
fn households_leave_a_nation_whose_taxes_lower_its_living_standard() {
    let run = |rate: u64| {
        let mut sim = Simulation::from_toml(GRID_SCENARIO, None).unwrap();
        order(&mut sim, 1, income_tax(1, rate)).unwrap();
        for id in 1..=4 {
            open_land(&mut sim, id);
        }
        run_to(&mut sim, 48 * MONTH);
        sim.snapshot()
    };
    let (low, high) = (run(50_000), run(400_000));
    let left = |s: &Snapshot| {
        let v = s.nation(nation(1)).unwrap().demography.unwrap().vital;
        v.left_for_nations
    };
    assert!(
        left(&high) > left(&low) + 100,
        "{} vs {}",
        left(&high),
        left(&low)
    );
    assert!(high.living_standard(nation(1)) < low.living_standard(nation(1)));
    let residents = |s: &Snapshot| s.nation(nation(1)).unwrap().residents;
    assert!(residents(&high) * 10 < residents(&low) * 9);

    // The views name where people came from, and agree with the snapshot.
    let view = high.view_for(None);
    let mut from_home = 0;
    for (i, n) in view.nations.iter().enumerate() {
        let m = n.migration.as_ref().unwrap();
        let moved = high.moved_in(n.id);
        assert_eq!(moved[i], 0, "nobody moves to their own nation");
        assert_eq!(
            m.moved_in.iter().map(|m| m.residents).sum::<u32>(),
            moved.iter().sum::<u32>()
        );
        assert_eq!(Some(m.living_standard_minor), high.living_standard(n.id));
        from_home += moved[0];
    }
    assert!(from_home > 0);
}

#[test]
fn a_grant_draws_households_and_the_treasury_pays_for_each() {
    let start = |amount: Option<u64>| {
        let mut sim = Simulation::from_toml(&easy(), None).unwrap();
        open_land(&mut sim, 1);
        while !sim.snapshot().unlocked(nation(1), Unlock::RelocationGrant) {
            sim.step().unwrap();
        }
        if let Some(amount) = amount {
            assert_eq!(order(&mut sim, 1, grant(1, amount)), Ok(()));
        }
        sim
    };
    let mut granted = start(Some(3_000));
    let facts: Vec<_> = granted.events().iter().map(|e| e.fact).collect();
    let effective_at = granted.snapshot().tick().checked_add(300).unwrap();
    assert!(facts.contains(&Fact::RelocationGrantScheduled {
        old_minor: 0,
        new_minor: 3_000,
        effective_at
    }));
    assert_eq!(
        order(&mut granted, 1, grant(1, 1_000)),
        Err(Rejection::AlreadyPending)
    );
    run_to(&mut granted, effective_at.get());
    assert!(granted.events().iter().any(|e| e.fact
        == Fact::RelocationGrantActivated {
            old_minor: 0,
            new_minor: 3_000
        }));
    let opening = money(&granted.snapshot());
    let mut paid = 0;
    let before = granted.snapshot();
    let arrived = |s: &Snapshot| {
        let v = s.nation(nation(1)).unwrap().demography.unwrap().vital;
        v.arrived_from_nations
    };
    let first = arrived(&before);
    let end = before.tick().get() + 24 * MONTH;
    while granted.snapshot().tick().get() < end {
        granted.step().unwrap();
        let s = granted.snapshot();
        if s.tick().is_due(BUDGET_INTERVAL) {
            assert_eq!(money(&s), opening);
            paid += s
                .nation(nation(1))
                .unwrap()
                .budget
                .unwrap()
                .last_month
                .grants;
        }
    }
    let came = arrived(&granted.snapshot()) - first;
    assert!(came > 0);
    // Three people to a household. Displaced households get no grant.
    assert!(paid > 0 && paid <= came / 3 * 3_000, "{paid} for {came}");
    let mut plain = start(None);
    run_to(&mut plain, end);
    assert!(arrived(&granted.snapshot()) > arrived(&plain.snapshot()));
}

/// The grant counts only in a month the treasury can pay it to everyone the
/// nation has room for.
#[test]
fn a_grant_the_treasury_cannot_pay_draws_nobody() {
    // What the grant adds to pay, in months with room for several households.
    let above_pay = |grant: u64| -> Vec<u64> {
        let text = GRID_SCENARIO.replacen(
            "initial_minor = 0, min_minor = 0, max_minor = 3000,",
            &format!("initial_minor = {grant}, min_minor = 0, max_minor = 100000000,"),
            1,
        );
        assert_ne!(text, GRID_SCENARIO);
        let mut sim = Simulation::from_toml(&text, None).unwrap();
        open_land(&mut sim, 1);
        // Before the first month closes there is no pay to compare.
        run_to(&mut sim, MONTH - 1);
        assert_eq!(sim.snapshot().living_standard(nation(1)), Some(0));
        let mut added = Vec::new();
        for month in 1..=36 {
            run_to(&mut sim, month * MONTH);
            let s = sim.snapshot();
            let n = s.nation(nation(1)).unwrap();
            let homes = n.housing_slots.saturating_sub(n.households);
            if homes < 4 || n.jobs < n.workers + 8 {
                continue;
            }
            let m = n.budget.unwrap().last_month;
            let pay = (m.wages_paid - m.income_tax) / u64::from(n.households);
            added.push(s.living_standard(nation(1)).unwrap() - pay);
        }
        added
    };
    let small = above_pay(3_000);
    assert!(!small.is_empty() && small.iter().all(|&a| a == 250));
    let huge = above_pay(100_000_000);
    assert!(!huge.is_empty() && huge.iter().all(|&a| a == 0));
}

#[test]
fn milestones_grants_and_migration_replay_from_a_checkpoint() {
    let text = easy();
    let mut sim = Simulation::from_toml(&text, None).unwrap();
    while !sim.snapshot().unlocked(nation(1), Unlock::RelocationGrant) {
        sim.step().unwrap();
    }
    order(&mut sim, 1, grant(1, 2_000)).unwrap();
    let start = sim.snapshot().tick().get();
    run_to(&mut sim, start + 100);
    let saved = sim.checkpoint().unwrap();
    let json = serde_json::to_string(&saved).unwrap();
    assert!(json.contains("\"milestones\"") && json.contains("\"relocation_grant\""));
    let mut resumed = Simulation::from_checkpoint(&text, &saved).unwrap();
    run_to(&mut sim, start + 12 * MONTH);
    run_to(&mut resumed, start + 12 * MONTH);
    assert_eq!(resumed.snapshot(), sim.snapshot());
    let reached = sim.snapshot().nation(nation(1)).unwrap().milestones[0].get();
    let forged = json.replacen(
        &format!("\"milestones\":[{reached}"),
        &format!("\"milestones\":[{}", reached - MONTH),
        1,
    );
    assert_ne!(forged, json);
    let forged: simulation::Checkpoint = serde_json::from_str(&forged).unwrap();
    assert!(Simulation::from_checkpoint(&text, &forged).is_err());
}

#[test]
fn a_scenario_without_the_tables_has_no_goals_or_grant() {
    let mut sim = Simulation::new(42);
    let s = sim.snapshot();
    assert!(s.goals(nation(1)).is_empty());
    assert_eq!(s.living_standard(nation(1)), None);
    assert_eq!(s.view_for(None).nations[0].migration, None);
    assert_eq!(
        order(&mut sim, 1, grant(1, 1_000)),
        Err(Rejection::Unauthorized)
    );
    assert_eq!(order(&mut sim, 1, hospital()), Err(Rejection::Unauthorized));
}

#[test]
fn invalid_goals_and_migration_fail_at_load_time() {
    let cases = [
        ("residents_ppm = 1200000", "residents_ppm = 1000000", "rise"),
        ("residents_ppm = 1500000", "residents_ppm = 1200000", "rise"),
        ("name = \"Town\"", "name = \" \"", "name"),
        (
            "unlocks = \"relocation_grant\"",
            "unlocks = \"hospital\"",
            "twice",
        ),
        ("hospital = {", "# hospital = {", "no rules"),
        (
            "relocation_ppm = 200000",
            "relocation_ppm = 1000001",
            "at most",
        ),
        (
            "abroad_lead_ppm = 500000",
            "abroad_lead_ppm = 0",
            "positive",
        ),
        ("grant_months = 12", "grant_months = 0", "positive"),
        ("max_minor = 3000,", "max_minor = 0,", "migration.grant"),
        ("capacity = 12000", "capacity = 0", "positive"),
    ];
    for (from, to, expect) in cases {
        let text = GRID_SCENARIO.replacen(from, to, 1);
        assert_ne!(text, GRID_SCENARIO, "{from}");
        let err = Simulation::from_toml(&text, None).err().unwrap();
        assert!(err.contains(expect), "{from}: {err}");
    }
}
