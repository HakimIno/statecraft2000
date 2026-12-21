use game_core::{
    Tick,
    grid::{CHUNK_COUNT, Cell},
};
use simulation::{DEFAULT_SCENARIO, Simulation, StructureState};

#[test]
fn parcel_selection_and_chunk_views_agree_across_borders_and_resume() {
    // All four sites fall in chunk 312 around the four-way border.
    let input = DEFAULT_SCENARIO
        .replace("initial_minor = 10000", "initial_minor = 2000")
        .replace("[100, 100]", "[499, 489]")
        .replace("[600, 100]", "[500, 489]")
        .replace("[100, 600]", "[499, 500]")
        .replace("[600, 600]", "[500, 500]");
    let mut sim = Simulation::from_toml(&input, None).unwrap();
    let first = sim.snapshot();
    let cell = Cell::new(499, 489).unwrap();
    let chunk = cell.chunk_address().0;
    assert_eq!(chunk, 312);
    assert!(first.world_view().parcel(cell).occupant.is_none());
    assert!(
        !first
            .world_view()
            .parcel(Cell::new(499, 490).unwrap())
            .land
            .buildable
    );
    for _ in 0..21 {
        sim.step().unwrap();
    }
    let started = sim.snapshot();
    let sites: Vec<_> = started.world_view().structures_in_chunk(chunk).collect();
    assert_eq!(sites.len(), 4);
    for (s, &owner) in sites.iter().zip(started.nations()) {
        assert_eq!(s.owner, owner);
        let parcel = started.world_view().parcel(s.cell);
        assert_eq!(parcel.occupant, Some(*s));
        assert_eq!(parcel.land.owner, owner);
        assert!(matches!(
            s.state,
            StructureState::UnderConstruction { workers: 8, .. }
        ));
    }
    assert_eq!(
        started
            .world_view()
            .structures_in_chunk(CHUNK_COUNT)
            .count(),
        0
    );
    for _ in 21..101 {
        sim.step().unwrap();
    }
    let saved = sim.checkpoint().unwrap();
    let finished = Simulation::from_checkpoint(&input, &saved)
        .unwrap()
        .snapshot();
    let view = finished.world_view();
    assert_eq!(view.tick(), Tick::ZERO.checked_add(101).unwrap());
    let homes: Vec<_> = view.structures_in_chunk(chunk).collect();
    assert_eq!(homes.len(), 4);
    for (before, after) in sites.iter().zip(&homes) {
        assert_eq!(before.id, after.id);
        assert_eq!(before.cell, after.cell);
        assert_eq!(view.parcel(before.cell).occupant, Some(*after));
        assert!(matches!(
            after.state,
            StructureState::Completed { slots: 10, .. }
        ));
    }
    assert!(first.world_view().parcel(cell).occupant.is_none());
    assert_eq!(started.world_view().parcel(cell).occupant, Some(sites[0]));
    assert_eq!(sim.snapshot(), finished);
}

#[test]
fn blocked_low_risk_land_is_filtered_before_ranking() {
    let input = DEFAULT_SCENARIO
        .replace("initial_minor = 10000", "initial_minor = 2000")
        .replace("[100, 100]", "[100, 490]");
    let mut sim = Simulation::from_toml(&input, None).unwrap();
    for _ in 0..21 {
        sim.step().unwrap();
    }
    let snapshot = sim.snapshot();
    let world = snapshot.world_view();
    assert!(
        world
            .parcel(Cell::new(100, 490).unwrap())
            .occupant
            .is_none()
    );
    assert!(
        world
            .parcel(Cell::new(110, 100).unwrap())
            .occupant
            .is_some()
    );
}

#[test]
fn opening_structures_share_chunks_with_built_housing_in_contract_order() {
    use simulation::{StructureId, Use};
    let input = DEFAULT_SCENARIO.replace("initial_minor = 10000", "initial_minor = 2000");
    let mut sim = Simulation::from_toml(&input, None).unwrap();
    let opening = sim.snapshot();
    let home = opening.nations()[0];
    let town = opening.town(home).unwrap();
    let workplace = town
        .iter()
        .find(|o| matches!(o.use_, Use::Work { .. }))
        .unwrap();
    let parcel = opening.world_view().parcel(workplace.cell);
    let occupant = parcel.occupant.unwrap();
    assert_eq!(occupant.id, StructureId::Opening(workplace.id));
    assert_eq!(occupant.state, StructureState::Workplace { jobs: 50 });
    assert!(
        parcel.land.buildable,
        "permission and occupancy are independent"
    );

    let site = Cell::new(100, 100).unwrap();
    let chunk = site.chunk_address().0;
    for _ in 0..141 {
        sim.step().unwrap();
    }
    let done = sim.snapshot();
    let local: Vec<_> = done.world_view().structures_in_chunk(chunk).collect();
    let built = local
        .iter()
        .position(|s| matches!(s.id, StructureId::Request(_)))
        .unwrap();
    assert_eq!(local[built].cell, site);
    assert_eq!(built, town.in_chunk(chunk).count(), "openings come first");
    assert!(
        local[..built]
            .iter()
            .all(|s| matches!(s.id, StructureId::Opening(_)))
    );
    assert_eq!(
        done.nation(home).unwrap().housing_slots as u64,
        town.slots() + 10,
        "slots reconcile with every home on the map"
    );
}
