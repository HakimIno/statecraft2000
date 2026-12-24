//! The lots beside the roads, where zones go. Most kinds of road have one row
//! of them on both sides, which follows their bends. The map shows them as
//! squares while the player holds a tool, and the zone tools paint them. Which
//! lots an order names is decided here; the simulation answers for them.
use crate::{
    review::Plan,
    roads::{Plot, Roads},
    scene::{Instance, LOT, Layer, VisualKey, boxed, cell_origin},
};
use game_core::{
    NationId,
    commands::Zone,
    curve::{dot, length},
    grid::{Area, Cell, CellUse},
    lots::Lots,
};
use simulation::Snapshot;
use std::collections::HashSet;

/// Metres from the middle of a square to its edge. Neighbours keep a gap.
const HALF: f32 = 7.6;
/// Bottom and top of a square, over the paving and below a planned road.
const LAYER: (f32, f32) = (0.004, 0.05);
/// How far a click fills the side of a road, in lots each way.
const FILL: usize = 8;

/// The zone of a cell that a zone can lie on.
pub fn zone_of(used: CellUse) -> Option<Zone> {
    Some(match used {
        CellUse::Unzoned => Zone::Unzoned,
        CellUse::Residential(density) => Zone::Residential(density),
        CellUse::Commercial => Zone::Commercial,
        CellUse::Offices => Zone::Offices,
        CellUse::Industrial => Zone::Industrial,
        CellUse::Road(_) | CellUse::Square => return None,
    })
}

/// The zone of a lot that lies beside a road. `None` for all other ground.
fn beside_road(snapshot: &Snapshot, cell: Cell) -> Option<Zone> {
    let land = snapshot.land_use();
    let zone = zone_of(land.at(cell))?;
    (snapshot.map().land(cell).buildable && land.reachable(cell)).then_some(zone)
}

/// Whether two lots lie side by side along the same road.
fn follows(snapshot: &Snapshot, a: Cell, b: Cell) -> bool {
    /// Square centimetres between the middles of two such lots, at most.
    const NEAR: i64 = 2_000 * 2_000;
    let plots = snapshot.land_use().plots();
    let (Some(a), Some(b)) = (plots.at(a), plots.at(b)) else {
        return false;
    };
    let (one, other) = (a.at.to(a.front), b.at.to(b.front));
    // Their fronts look nearly the same way, and at the same stretch of road.
    let turned = dot(one, other) * 5 > length(one) * length(other) * 4;
    turned && a.at.square(b.at) < NEAR && a.front.square(b.front) < NEAR
}

fn is_free(snapshot: &Snapshot, cell: Cell) -> bool {
    snapshot.world_view().parcel(cell).occupant.is_none()
}

/// A lot as a square of the map, turned as its building would be.
pub fn square(roads: &Roads, cell: Cell, key: VisualKey) -> Instance {
    let (x, z) = cell_origin(cell);
    let own = roads.plot(cell).unwrap_or(Plot {
        at: [x + LOT / 2.0, z + LOT / 2.0],
        turn: 0.0,
    });
    marked(own, key)
}

/// The square of a lot that may not be there yet.
pub fn marked(Plot { at, turn }: Plot, key: VisualKey) -> Instance {
    let mut square = boxed(
        [at[0] - HALF, LAYER.0, at[1] - HALF],
        [at[0] + HALF, LAYER.1, at[1] + HALF],
        key,
        Layer::Overlay,
    );
    square.turn = turn;
    square
}

/// The squares of one chunk: every zoned lot, and those still open for one.
pub fn squares(snapshot: &Snapshot, roads: &Roads, chunk: usize) -> Vec<Instance> {
    if snapshot.land_use().plots().chunk(chunk).is_none() {
        return Vec::new();
    }
    let cells = crate::land::chunk_area(chunk).cells();
    cells
        .filter_map(|cell| {
            let zone = beside_road(snapshot, cell)?;
            let shown = zone != Zone::Unzoned || is_free(snapshot, cell);
            shown.then(|| square(roads, cell, VisualKey::Lot { zone, lit: false }))
        })
        .collect()
}

/// Whether an order of the nation would change a lot. Buildings stay on the
/// land that they were built on.
fn paintable(snapshot: &Snapshot, nation: NationId, zone: Zone, cell: Cell) -> bool {
    snapshot.map().land(cell).owner == nation
        && beside_road(snapshot, cell).is_some_and(|now| now != zone)
        && is_free(snapshot, cell)
}

/// A drag: the lots in the rectangle between two cells, no larger than one
/// order may be.
pub fn within(snapshot: &Snapshot, nation: NationId, zone: Zone, from: Cell, to: Cell) -> Plan {
    let ((x0, z0), (x1, z1)) = (from.coordinates(), to.coordinates());
    let most = Lots::SIDE - 1;
    let near = |a: u32, b: u32| b.clamp(a.saturating_sub(most), a + most);
    let end = Cell::new(near(x0, x1), near(z0, z1)).unwrap_or(to);
    let frame = Area::spanning(from, end);
    let own = frame
        .cells()
        .filter(|&c| paintable(snapshot, nation, zone, c));
    Plan::Zone {
        zone,
        lots: Lots::of(own),
        frame: Some(frame),
    }
}

/// A click: the lot, and those beside it along the same side of the road that
/// have the same zone now.
pub fn along(snapshot: &Snapshot, nation: NationId, zone: Zone, at: Cell) -> Plan {
    let now = beside_road(snapshot, at);
    let same = |c: &Cell| beside_road(snapshot, *c) == now && paintable(snapshot, nation, zone, *c);
    let mut found: HashSet<Cell> = [at].into_iter().filter(same).collect();
    let mut edge = found.clone();
    for _ in 0..FILL {
        let near = edge
            .iter()
            .flat_map(|&c| crate::scene::neighbours(c, 2).map(move |n| (c, n)));
        edge = near
            .filter(|(c, n)| !found.contains(n) && same(n) && follows(snapshot, *c, *n))
            .map(|(_, n)| n)
            .collect();
        found.extend(&edge);
    }
    Plan::Zone {
        zone,
        lots: Lots::of(found),
        frame: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drafting::straight_road;
    use game_core::commands::Command;
    use game_core::grid::Density;
    use game_core::{commands::Request, road::RoadKind};
    use simulation::Simulation;

    fn c(x: u32, z: u32) -> Cell {
        Cell::new(x, z).unwrap()
    }

    /// The first nation has founded its town before (31, 119), with the sea to the
    /// west. Its road ends at (39, 119).
    fn new_city() -> Simulation {
        let mut sim = Simulation::from_toml(simulation::NEW_CITY_SCENARIO, None).unwrap();
        let nation = sim.snapshot().nations()[0];
        order(
            &mut sim,
            nation,
            Command::FoundTown {
                nation,
                at: c(31, 119),
            },
        );
        sim
    }

    fn order(sim: &mut Simulation, nation: NationId, command: Command) {
        let governor = sim.snapshot().nation(nation).unwrap().governor.unwrap();
        let actor = game_core::commands::ActorId(governor);
        let request = Request {
            sequence: sim.next_sequence(actor).unwrap(),
            execute_at: sim.snapshot().tick().next().unwrap(),
            command,
        };
        sim.submit(actor, request).unwrap();
        sim.step().unwrap();
    }

    /// The squares of the chunks around the town.
    fn shown(s: &Snapshot) -> Vec<Instance> {
        let mut roads = Roads::default();
        roads.refresh(s);
        let around = Area::spanning(c(21, 107), c(45, 131)).cells();
        let chunks: HashSet<usize> = around.map(|c| c.chunk_address().0).collect();
        let mut chunks: Vec<usize> = chunks.into_iter().collect();
        chunks.sort_unstable();
        let all = chunks.into_iter().flat_map(|i| squares(s, &roads, i));
        all.collect()
    }

    fn count(squares: &[Instance], of: Zone) -> usize {
        let key = VisualKey::Lot {
            zone: of,
            lit: false,
        };
        squares.iter().filter(|i| i.key == key).count()
    }

    #[test]
    fn a_founded_town_shows_open_lots_along_its_streets_and_more_with_each_road() {
        let mut sim = new_city();
        let before = shown(&sim.snapshot());
        assert!(before.len() > 13, "{}", before.len());
        assert_eq!(count(&before, Zone::Unzoned), before.len());
        // Lots along a road touch no more than at their edges.
        for (i, a) in before.iter().enumerate() {
            for b in &before[..i] {
                let far = (a.center[0] - b.center[0]).hypot(a.center[2] - b.center[2]);
                assert!(far > 2.0 * HALF - 1.0, "{far} m apart");
            }
        }
        // They are there as soon as the road is ordered.
        let nation = sim.snapshot().nations()[0];
        let road = straight_road(nation, c(39, 119), c(39, 132), RoadKind::Street);
        order(&mut sim, nation, road);
        let after = sim.snapshot();
        assert!(after.land_use().at(c(39, 127)).is_paved());
        let more = shown(&after).len();
        assert!(more >= before.len() + 12, "{more} after {}", before.len());
    }

    #[test]
    fn a_built_lot_keeps_its_colour_and_cannot_be_painted_again() {
        let mut sim = new_city();
        let nation = sim.snapshot().nations()[0];
        let road = straight_road(nation, c(39, 119), c(39, 132), RoadKind::Street);
        order(&mut sim, nation, road);
        let homes = Zone::Residential(Density::Low);
        let paint = |s: &Snapshot, zone| within(s, nation, zone, c(26, 112), c(40, 126));
        let lots = |plan: Plan| match plan {
            Plan::Zone { lots, .. } => lots.map_or(0, |l| l.count()),
            other => panic!("{other:?}"),
        };
        let first = paint(&sim.snapshot(), homes);
        let all = lots(first);
        assert!(all > 15);
        let paint_all = first.commands(nation, &sim.snapshot())[0];
        order(&mut sim, nation, paint_all);
        assert_eq!(
            lots(paint(&sim.snapshot(), homes)),
            0,
            "nothing would change"
        );
        for _ in 0..400 {
            sim.step().unwrap();
        }
        let s = sim.snapshot();
        let built = s.nation(nation).unwrap();
        let built = (built.buildings.len() + built.projects.len()) as u32;
        assert!(built > 0, "families move in");
        assert_eq!(lots(paint(&s, Zone::Commercial)), all - built);
        assert!(count(&shown(&s), homes) as u32 >= all);
        // Clearing leaves the land below buildings zoned.
        let clear = paint(&s, Zone::Unzoned).commands(nation, &s)[0];
        order(&mut sim, nation, clear);
        assert_eq!(count(&shown(&sim.snapshot()), homes) as u32, built);
    }

    #[test]
    fn a_click_fills_its_own_side_and_a_drag_is_as_large_as_an_order() {
        let mut sim = new_city();
        let (nation, other) = (sim.snapshot().nations()[0], sim.snapshot().nations()[1]);
        let at = sim.snapshot().promising_site(other).unwrap();
        let theirs = Command::FoundTown { nation: other, at };
        order(&mut sim, other, theirs);
        let road = straight_road(nation, c(39, 119), c(63, 119), RoadKind::Street);
        order(&mut sim, nation, road);
        let s = sim.snapshot();
        let of = |plan: Plan| match plan {
            Plan::Zone { lots, frame, .. } => (lots, frame),
            other => panic!("{other:?}"),
        };
        let (side, _) = of(along(&s, nation, Zone::Commercial, c(51, 118)));
        let side: Vec<Cell> = side.expect("lots by the road").cells().collect();
        let own = (51 - FILL as u32..=51 + FILL as u32).map(|x| c(x, 118));
        assert_eq!(side, own.collect::<Vec<_>>());
        assert_eq!(of(along(&s, nation, Zone::Commercial, c(46, 113))).0, None);
        // Another nation's roads are not the player's to zone.
        let ((x, z), zone) = (at.coordinates(), Zone::Commercial);
        let lots = |of_nation| {
            of(within(
                &s,
                of_nation,
                zone,
                c(x - 7, z - 7),
                c(x + 7, z + 7),
            ))
            .0
        };
        assert!(lots(other).is_some_and(|l| l.count() > 9));
        assert_eq!(lots(nation), None);
        let (lots, frame) = of(within(&s, nation, Zone::Commercial, c(31, 121), c(251, 43)));
        let frame = frame.unwrap();
        assert_eq!((frame.min(), frame.max()), (c(31, 90), c(62, 121)));
        let count = lots.unwrap().count();
        assert!(count > 15, "{count}");
    }
}
