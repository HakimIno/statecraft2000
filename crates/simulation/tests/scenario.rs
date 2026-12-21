use game_core::{
    NationId,
    grid::{Cell, WorldPosition},
};
use simulation::{DEFAULT_SCENARIO, Simulation};

#[test]
fn every_cell_matches_the_fixture_across_chunk_and_nation_borders() {
    let view = Simulation::new(42).snapshot();
    let mut totals = [0; 4];
    let mut eligible = [0; 4];
    for z in 0..1000 {
        for x in 0..1000 {
            let cell = Cell::new(x, z).unwrap();
            assert_eq!(cell.origin().cell(), cell);
            let land = view.map().land(cell);
            let slot = (x / 500 + 2 * (z / 500)) as usize;
            assert_eq!(land.owner, view.nations()[slot]);
            assert_eq!(land.buildable, z % 500 < 490);
            totals[slot] += 1;
            eligible[slot] += u32::from(land.buildable);
        }
    }
    for (i, &id) in view.nations().iter().enumerate() {
        let counts = view.map().counts(id).unwrap();
        assert_eq!((counts.total, counts.buildable), (totals[i], eligible[i]));
        assert_eq!((counts.total, counts.buildable), (250_000, 245_000));
    }
    assert!(view.map().counts(NationId::new(99).unwrap()).is_none());
}

#[test]
fn opening_data_survives_stepping_without_copying_the_grid() {
    let mut sim = Simulation::from_toml(DEFAULT_SCENARIO, None).unwrap();
    let view = sim.snapshot();
    assert_eq!(view.seed(), 42);
    assert_eq!(view.material().price_minor, 1500);
    let first = view.nation(view.nations()[0]).unwrap();
    assert_eq!(
        (first.residents, first.households, first.workers),
        (12000, 4000, 7200)
    );
    assert_eq!((first.jobs, first.housing_slots), (6800, 3800));
    assert_eq!(
        (
            first.treasury_minor,
            first.developer_minor,
            first.supplier_minor,
            first.households_minor
        ),
        (150000000, 5000000, 800000, 20000000)
    );
    assert_eq!(first.stock.material, view.material().key);
    assert_eq!(first.stock.units, 1600);
    sim.step().unwrap();
    let after = sim.snapshot();
    assert!(std::ptr::eq(view.map(), after.map()));
    assert_eq!(after.nation(first.id), Some(first));
}

#[test]
fn territory_uses_stable_ids_independent_of_input_order() {
    let text = DEFAULT_SCENARIO
        .replace("id = 1\n", "id = 91\n")
        .replace("owner = 1\n", "owner = 91\n");
    let view = Simulation::from_toml(&text, None).unwrap().snapshot();
    assert_eq!(view.nations()[0].get(), 2);
    let id = view
        .map()
        .land(WorldPosition::from_cm(799999, 0).unwrap().cell())
        .owner;
    assert_eq!(id.get(), 91);
    assert_eq!(view.nation(id).unwrap().residents, 12000);
}

fn rejects(from: &str, to: &str, reason: &str) {
    let text = DEFAULT_SCENARIO.replacen(from, to, 1);
    assert_ne!(text, DEFAULT_SCENARIO);
    let Err(message) = Simulation::from_toml(&text, None) else {
        panic!("accepted invalid change: {to}");
    };
    assert!(message.contains(reason), "expected {reason}, got {message}");
}

#[test]
fn rejects_ambiguous_or_incomplete_territory() {
    rejects("owner = 1", "owner = 99", "unknown nation");
    rejects("min = [0, 490]", "min = [0, 489]", "overlapping");
    rejects("min = [0, 490]", "min = [0, 491]", "unclaimed");
    rejects("end = [500, 490]", "end = [1001, 490]", "bounds");
    rejects("end = [500, 490]", "end = [0, 490]", "bounds");
    let text = DEFAULT_SCENARIO.replace("owner = 4", "owner = 1");
    assert!(matches!(Simulation::from_toml(&text, None), Err(e) if e.contains("no territory")));
}

#[test]
fn rejects_invalid_nations_references_and_amounts() {
    rejects("schema_version = 1", "schema_version = 2", "schema_version");
    rejects("\nid = 1", "\nid = 2", "duplicate");
    rejects("\nid = 1", "\nid = 0", "positive");
    rejects("workers = 7200", "workers = 12001", "workers");
    rejects("households = 4000", "households = 0", "households");
    rejects("units = 1600", "units = -1", "units");
    rejects(
        "treasury_minor = 150000000",
        "treasury_minor = -1",
        "treasury_minor",
    );
    rejects("price_minor = 1500", "price_minor = 0", "price_minor");
    rejects(
        "price_minor = 1500",
        "price_minor = 9223372036854775807",
        "overflow",
    );
    rejects(
        "key = \"construction_material\"",
        "key = \"other\"",
        "stock.material",
    );
    rejects("jobs = 6800", "jobs = 6800\ntypo = 1", "typo");
}

#[test]
fn requires_four_nations_and_representable_opening_balances() {
    let (before_last, last) = DEFAULT_SCENARIO.rsplit_once("[[nations]]").unwrap();
    let (_, regions) = last.split_once("[[regions]]").unwrap();
    let document = format!("{before_last}[[regions]]{regions}");
    assert!(Simulation::from_toml(&document, None).is_err());
    let overflow = DEFAULT_SCENARIO
        .replace(
            "treasury_minor = 150000000",
            "treasury_minor = 9223372036854775807",
        )
        .replace(
            "developer_minor = 5000000",
            "developer_minor = 9223372036854775807",
        );
    assert!(
        matches!(Simulation::from_toml(&overflow, None), Err(e) if e.contains("balance total overflow"))
    );
}
