use game_core::{
    NationId,
    commands::{ActorId, Command, Fact, Rejection, Request, Sector},
};
use simulation::{BUDGET_INTERVAL, DeveloperDecision, GRID_SCENARIO, Simulation, Snapshot};

fn nation(id: u32) -> NationId {
    NationId::new(id).unwrap()
}

fn run_to(sim: &mut Simulation, tick: u64) {
    while sim.snapshot().tick().get() < tick {
        sim.step().unwrap();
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

/// Nation 1 opens with `units` of stock instead of 1,600.
fn with_stock(units: u32) -> String {
    GRID_SCENARIO.replacen(
        "stock = { material = \"construction_material\", units = 1600 }",
        &format!("stock = {{ material = \"construction_material\", units = {units} }}"),
        1,
    )
}

fn units(s: &Snapshot, id: u32) -> u32 {
    s.nation(nation(id)).unwrap().stock.units
}

#[test]
fn a_nation_without_stock_imports_from_the_cheapest_neighbour() {
    let text = with_stock(0);
    let mut sim = Simulation::from_toml(&text, None).unwrap();
    let opening = money(&sim.snapshot());
    let mut import = None;
    while import.is_none() {
        let before = sim.snapshot();
        sim.step().unwrap();
        assert_eq!(money(&sim.snapshot()), opening);
        let facts: Vec<_> = sim
            .events()
            .iter()
            .filter(|e| e.nation == nation(1))
            .map(|e| e.fact)
            .collect();
        if let Some(i) = facts
            .iter()
            .position(|f| matches!(f, Fact::MaterialImported { .. }))
        {
            assert!(i > 0, "after the start fact");
            assert!(matches!(facts[i - 1], Fact::HousingStarted { .. }));
            import = Some((facts[i], before));
        }
    }
    let (fact, before) = import.unwrap();
    // The first housing project buys first. All prices start equal, so
    // nation ID breaks the tie.
    assert_eq!(
        fact,
        Fact::MaterialImported {
            from: nation(2),
            units: 24,
            amount_minor: 24 * 1500
        }
    );
    let after = sim.snapshot();
    assert_eq!(units(&after, 1), 0);
    // Nation 2 may also have bought for itself in the same tick.
    assert!(units(&after, 2) <= units(&before, 2) - 24);
    // The month records the import for the buyer and the export for the seller.
    let month = BUDGET_INTERVAL.get();
    run_to(&mut sim, month);
    let s = sim.snapshot();
    let m1 = s.nation(nation(1)).unwrap().budget.unwrap().last_month;
    let m2 = s.nation(nation(2)).unwrap().budget.unwrap().last_month;
    // Everything nation 1 used was bought abroad, nation 2 first.
    assert!(m1.imported >= 24 && m1.used == m1.imported);
    assert!(m2.exported >= 24);
    assert!(m2.material_sales >= 24 * 1500);
}

#[test]
fn nothing_is_built_when_the_whole_map_lacks_material() {
    let mut text = GRID_SCENARIO.to_string();
    for units in [1600, 1500, 1800, 1300] {
        text = text.replacen(
            &format!("stock = {{ material = \"construction_material\", units = {units} }}"),
            "stock = { material = \"construction_material\", units = 0 }",
            1,
        );
    }
    let mut sim = Simulation::from_toml(&text, None).unwrap();
    run_to(&mut sim, 100);
    let s = sim.snapshot();
    assert_eq!(
        s.business_decision(nation(1), Sector::Commerce),
        Some(DeveloperDecision::Wait(Rejection::InsufficientMaterials))
    );
    assert!(s.nation(nation(1)).unwrap().business_projects.is_empty());
}

#[test]
fn prices_rise_when_short_and_fall_in_glut() {
    // Nation 1 runs out at once: far short of cover. Nation 2 holds ten
    // times its opening stock, far more than 120 months of use.
    let text = with_stock(50).replacen(
        "stock = { material = \"construction_material\", units = 1500 }",
        "stock = { material = \"construction_material\", units = 15000 }",
        1,
    );
    assert_ne!(text, with_stock(50));
    let mut sim = Simulation::from_toml(&text, None).unwrap();
    let rules_floor = sim.snapshot().trade_rules().unwrap().min_price_minor;
    let price = |sim: &Simulation, id| sim.snapshot().material_price(nation(id));
    run_to(&mut sim, BUDGET_INTERVAL.get() - 1);
    assert_eq!(price(&sim, 1), 1500);
    run_to(&mut sim, BUDGET_INTERVAL.get());
    assert_eq!(price(&sim, 1), 1515, "1% up while short");
    assert_eq!(price(&sim, 2), 1485, "1% down in glut");
    run_to(&mut sim, 12 * BUDGET_INTERVAL.get());
    assert_eq!(price(&sim, 2), rules_floor);
    assert!(price(&sim, 1) > 1515);
    let view = sim.snapshot().view_for(None);
    assert_eq!(view.nations[0].material_price_minor, Some(price(&sim, 1)));
    // Without trade there is no posted price.
    let plain = Simulation::new(42).snapshot();
    assert_eq!(plain.view_for(None).nations[0].material_price_minor, None);
}

/// A price that held while nothing was built kept projects below their
/// margin, so nothing was ever built again.
#[test]
fn an_unused_stock_gets_cheaper_until_building_pays_again() {
    // Nation 1 opens short of material with a prohibitive permit fee, so its
    // price climbs on the first projects and then nobody buys.
    let mut sim = Simulation::from_toml(&with_stock(150), None).unwrap();
    let governor = ActorId(101.try_into().unwrap());
    let request = Request {
        sequence: 1,
        execute_at: sim.snapshot().tick().next().unwrap(),
        command: Command::SetPermitFee {
            nation: nation(1),
            fee_minor: 50_000,
        },
    };
    sim.submit(governor, request).unwrap();
    let used = |sim: &Simulation| -> u64 {
        let b = sim.snapshot().nation(nation(1)).unwrap().budget.unwrap();
        b.material_use.iter().sum()
    };
    run_to(&mut sim, 6 * BUDGET_INTERVAL.get());
    while used(&sim) > 0 {
        sim.step().unwrap();
    }
    let (idle_since, price) = (
        sim.snapshot().tick().get(),
        sim.snapshot().material_price(nation(1)),
    );
    let floor = sim.snapshot().trade_rules().unwrap().min_price_minor;
    assert!(price > floor, "{price}");
    assert!(units(&sim.snapshot(), 1) > 0);
    run_to(&mut sim, idle_since + 12 * BUDGET_INTERVAL.get());
    let later = sim.snapshot().material_price(nation(1));
    assert_eq!(used(&sim), 0);
    assert!(later < price, "{later} after {price}");
}

#[test]
fn trade_replays_from_a_checkpoint() {
    let text = with_stock(0);
    let mut sim = Simulation::from_toml(&text, None).unwrap();
    run_to(&mut sim, 1_000);
    let saved = sim.checkpoint().unwrap();
    let price = sim.snapshot().material_price(nation(1));
    let json = serde_json::to_string(&saved).unwrap();
    assert!(json.contains("\"posted_price_minor\""));
    let mut resumed = Simulation::from_checkpoint(&text, &saved).unwrap();
    run_to(&mut sim, 2_000);
    run_to(&mut resumed, 2_000);
    assert_eq!(resumed.snapshot(), sim.snapshot());
    let tampered = json.replacen(
        &format!("\"posted_price_minor\":{price}"),
        &format!("\"posted_price_minor\":{}", price + 1),
        1,
    );
    assert_ne!(tampered, json);
    let forged: simulation::Checkpoint = serde_json::from_str(&tampered).unwrap();
    assert!(Simulation::from_checkpoint(&text, &forged).is_err());
}

#[test]
fn invalid_trade_definitions_fail_at_load_time() {
    let cases = [
        (
            "price_step_ppm = 10000",
            "price_step_ppm = 0",
            "price_step_ppm",
        ),
        (
            "min_price_minor = 1450",
            "min_price_minor = 1600",
            "min_price_minor",
        ),
        (
            "max_price_minor = 3000",
            "max_price_minor = 1400",
            "max_price_minor",
        ),
        (
            "max_price_minor = 3000",
            "max_price_minor = 18446744073709551615",
            "overflow",
        ),
    ];
    for (from, to, expect) in cases {
        let text = GRID_SCENARIO.replacen(from, to, 1);
        assert_ne!(text, GRID_SCENARIO, "{from}");
        let err = Simulation::from_toml(&text, None).err().unwrap();
        assert!(err.contains(expect), "{from}: {err}");
    }
    let start = GRID_SCENARIO.find("# Firms build").unwrap();
    let end = GRID_SCENARIO.find("# Each nation posts").unwrap();
    let mut text = GRID_SCENARIO.to_string();
    text.replace_range(start..end, "");
    let err = Simulation::from_toml(&text, None).err().unwrap();
    assert!(err.contains("trade requires"), "{err}");
}
