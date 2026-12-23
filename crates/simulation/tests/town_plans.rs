//! Step 21: drawn towns and villages, and homes sized by the value of the land.
use game_core::{
    grid::{Cell, CellUse},
    road::RoadKind,
};
use simulation::{Simulation, Snapshot, TERM_SCENARIO, Use};
use std::collections::BTreeSet;

fn open(text: &str) -> Result<Simulation, String> {
    Simulation::from_toml(text, None)
}

fn opening() -> Snapshot {
    open(TERM_SCENARIO).unwrap().snapshot()
}

fn slots(use_: Use) -> Option<u32> {
    match use_ {
        Use::Housing { slots } => Some(slots),
        Use::Work { .. } => None,
    }
}

#[test]
fn every_town_is_one_street_network_of_single_lanes() {
    let s = opening();
    let land_use = s.opening_land_use();
    for &id in s.nations() {
        let town = s.town(id).unwrap();
        let streets: BTreeSet<_> = town.streets().map(Cell::coordinates).collect();
        assert!((600..1200).contains(&streets.len()), "{}", streets.len());
        for &(x, z) in &streets {
            let cell = Cell::new(x, z).unwrap();
            assert!(town.is_street(cell) && town.at(cell).is_none());
            assert_eq!(land_use.at(cell), CellUse::Road(RoadKind::Street));
            let square = [(x + 1, z), (x, z + 1), (x + 1, z + 1)];
            assert!(
                !square.iter().all(|c| streets.contains(c)),
                "nation {}: streets double up at ({x}, {z})",
                id.get()
            );
        }
        // Every village can be reached from the town by road.
        let mut reached = BTreeSet::new();
        let mut next = vec![*streets.first().unwrap()];
        while let Some((x, z)) = next.pop() {
            if reached.insert((x, z)) {
                let around = Cell::new(x, z).unwrap().neighbours();
                next.extend(
                    around
                        .map(Cell::coordinates)
                        .filter(|c| streets.contains(c)),
                );
            }
        }
        assert_eq!(reached.len(), streets.len(), "nation {}", id.get());
    }
}

#[test]
fn buildings_front_a_street_and_shrink_away_from_the_centre() {
    let s = opening();
    for &id in s.nations() {
        let n = s.nation(id).unwrap();
        let town = s.town(id).unwrap();
        assert_eq!(town.slots(), u64::from(n.housing_slots));
        assert_eq!(town.jobs(), u64::from(n.jobs));
        let (cx, cz) = town.centre();
        let mut sizes = BTreeSet::new();
        let (mut tall, mut small) = (Vec::new(), Vec::new());
        for o in town.iter() {
            assert!(o.cell.neighbours().any(|c| town.is_street(c)));
            assert_eq!(s.opening_land_use().at(o.cell), CellUse::Unzoned);
            let (x, z) = o.cell.coordinates();
            let away = u64::from(x).abs_diff(cx).pow(2) + u64::from(z).abs_diff(cz).pow(2);
            if let Some(slots) = slots(o.use_) {
                sizes.insert(slots);
                if slots >= 20 {
                    tall.push(away);
                } else if slots == 1 {
                    small.push(away);
                }
            }
        }
        assert!(sizes.len() >= 4, "{sizes:?}");
        // Homes for one household outnumber apartment buildings.
        assert!(small.len() > 2 * tall.len());
        tall.sort_unstable();
        small.sort_unstable();
        assert!(4 * tall[tall.len() / 2] < small[small.len() / 2]);
        assert!(tall.last() < small.last());
    }
}

/// Land value falls from the centre to the villages, and the homes a lot calls
/// for shrink with it.
#[test]
fn dear_land_calls_for_towers_and_cheap_land_for_houses() {
    let s = opening();
    for &id in s.nations() {
        let town = s.town(id).unwrap();
        let (cx, cz) = town.centre();
        let away = |c: Cell| {
            let (x, z) = c.coordinates();
            u64::from(x).abs_diff(cx).pow(2) + u64::from(z).abs_diff(cz).pow(2)
        };
        let mut lots: Vec<_> = town
            .streets()
            .flat_map(Cell::neighbours)
            .filter(|&c| !town.is_street(c))
            .collect();
        lots.sort_by_key(|&c| (away(c), c.coordinates()));
        let value = |c| s.land_value(c).unwrap().value_ppm;
        let slots = |c| s.housing_at(c).unwrap().slots;
        let (centre, edge) = (lots[0], *lots.last().unwrap());
        assert!(value(centre) > value(edge));
        assert!(slots(centre) >= 20 && slots(edge) == 2);
        let mut sizes: Vec<_> = lots.iter().map(|&c| slots(c)).collect();
        sizes.sort_unstable();
        sizes.dedup();
        assert!(sizes.len() >= 3, "nation {}: {sizes:?}", id.get());
    }
}

/// The project takes the size, crew, time and cost its lot calls for.
#[test]
fn a_project_is_the_building_its_lot_calls_for() {
    let mut sim = open(TERM_SCENARIO).unwrap();
    let mut sizes = BTreeSet::new();
    let mut seen = BTreeSet::new();
    for _ in 0..6000 {
        let before = sim.snapshot();
        sim.step().unwrap();
        let after = sim.snapshot();
        for &id in after.nations() {
            for p in &after.nation(id).unwrap().projects {
                if p.started_at != after.tick() || !seen.insert(p.id) {
                    continue;
                }
                let t = before.housing_at(p.cell).unwrap();
                assert_eq!((p.slots, p.workers), (t.slots, t.workers));
                assert_eq!(p.escrow.material_units, t.material_units);
                assert_eq!(p.finish_at.get() - p.started_at.get(), t.duration_ticks);
                let fee = before.nation(id).unwrap().permit_fee.unwrap().active_minor;
                let standard = after.housing_project_slots().unwrap();
                assert_eq!(p.fee_minor, fee * u64::from(t.slots) / u64::from(standard));
                sizes.insert(t.slots);
            }
        }
    }
    assert!(sizes.len() >= 2, "{sizes:?}");
}

#[test]
fn housing_types_are_checked_at_load() {
    let types = TERM_SCENARIO.find("[[housing.types]]").unwrap();
    for (old, new, reason) in [
        ("min_value_ppm = 0", "min_value_ppm = 1", "rise from 0"),
        ("min_value_ppm = 860000", "min_value_ppm = 0", "rise from 0"),
        ("slots = 2\n", "slots = 0\n", "positive"),
        ("duration_ticks = 300", "duration_ticks = 0", "positive"),
        (
            "expected_per_slot_minor = 3700",
            "expected_per_slot_minor = 9223372036854775807",
            "overflow",
        ),
    ] {
        let mut text = TERM_SCENARIO.to_string();
        let at = types + text[types..].find(old).expect(old);
        text.replace_range(at..at + old.len(), new);
        let err = open(&text).err().unwrap_or_default();
        assert!(err.contains(reason), "{new}: {err}");
    }
    // Sizes follow land value, so the scenario must have one.
    let mut text = TERM_SCENARIO.to_string();
    let (start, end) = (
        text.find("# Homes are worth more").unwrap(),
        text.find("# Every 30 days").unwrap(),
    );
    text.replace_range(start..end, "");
    let err = open(&text).err().unwrap_or_default();
    assert!(err.contains("housing.types require"), "{err}");
}
