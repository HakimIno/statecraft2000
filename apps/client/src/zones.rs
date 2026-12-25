//! The squares beside the roads, where zones go. They are eight metres wide,
//! lie up to six deep on both sides of a road and follow its bends. The map
//! shows them while the player holds a tool, and the zone tools paint them.
//! Which squares an order names is decided here; the simulation answers for
//! them and cuts the lots of buildings out of them.
use crate::{
    buildings::site::Ground,
    review::Plan,
    roads::{Plot, V2, metres},
    scene::{Instance, VisualKey, cell_at, flat},
};
use game_core::{
    NationId,
    commands::{Command, Zone},
    curve::{Point, cross, dot, length},
    grid::{CHUNK_SIDE, CellUse},
    lots::Lots,
    plot::{Plot as Lot, around},
    squares::{Block, OUT, SIDE},
};
use simulation::Snapshot;
use std::collections::{HashMap, HashSet};

/// Bottom and top of a square, over the paving and below a planned road.
pub const LAYER: [f32; 2] = [0.004, 0.05];
/// How far a click fills the side of a road, in centimetres each way.
const FILL: i64 = 16_000;
/// Metres along each side of the largest drag.
const WIDEST: f32 = 320.0;
/// Squares that share one draped rectangle: columns and rows. Turned any way,
/// it still fits the small corner of the shared grid.
const SHARED: [u8; 2] = [3, 2];
/// The same along a bend, where no two columns have the same shape.
const BENT: [u8; 2] = [1, 3];

/// The zone of a cell that a zone can lie on.
pub fn zone_of(used: CellUse) -> Option<Zone> {
    Some(match used {
        CellUse::Unzoned => Zone::Unzoned,
        CellUse::Residential(density) => Zone::Residential(density),
        CellUse::Commercial => Zone::Commercial,
        CellUse::Offices => Zone::Offices,
        CellUse::Industrial => Zone::Industrial,
        CellUse::Mixed => Zone::Mixed,
        CellUse::Park => Zone::Park,
        CellUse::Road(_) | CellUse::Square => return None,
    })
}

/// The lots with a building on them in some box, found by where they lie.
struct Built(HashMap<(i32, i32), Vec<Lot>>);

impl Built {
    fn of(snapshot: &Snapshot, within: [Point; 2]) -> Self {
        let world = snapshot.world_view();
        let near = snapshot.land_use().plots().near(within, OUT);
        let mut bins: HashMap<_, Vec<Lot>> = HashMap::new();
        for (_, lot) in near.filter(|&(cell, _)| world.parcel(cell).occupant.is_some()) {
            bins.entry(Self::bin(lot.at)).or_default().push(*lot);
        }
        Self(bins)
    }

    fn bin(p: Point) -> (i32, i32) {
        // As far as the corner of the largest lot is from its middle.
        const WIDE: i32 = 4_000;
        (p.x.div_euclid(WIDE), p.z.div_euclid(WIDE))
    }

    fn stands_on(&self, p: Point) -> bool {
        let (x, z) = Self::bin(p);
        let mut bins = (z - 1..=z + 1).flat_map(|z| (x - 1..=x + 1).map(move |x| (x, z)));
        bins.any(|bin| {
            let lots = self.0.get(&bin);
            lots.is_some_and(|lots| lots.iter().any(|lot| lot.covers(p)))
        })
    }
}

/// The blocks of squares that reach into a box.
fn blocks(snapshot: &Snapshot, [low, high]: [Point; 2]) -> impl Iterator<Item = &Block> {
    let land = snapshot.land_use();
    let near = land.net().near([low, high], OUT).into_iter();
    let own = near.flat_map(|id| land.squares().of(id));
    own.filter(move |block| {
        let [a, b] = block.bounds();
        a.x <= high.x && b.x >= low.x && a.z <= high.z && b.z >= low.z
    })
}

/// A few squares that look the same.
pub fn marked(plot: Plot, key: VisualKey) -> Instance {
    let mut own = flat(&plot, LAYER, key);
    // Where a road hardly bends their sides do not lean, but they are not eight
    // metres wide.
    if own.key == key && plot.size[0] % 8.0 != 0.0 {
        own.key = key.leaning([0.0; 2]);
    }
    own
}

fn box_of(chunk: usize) -> [Point; 2] {
    let (x, z) = crate::land::chunk_origin(chunk);
    let corner = |x: u32, z: u32| Point::new(x as i32 * 1_600, z as i32 * 1_600);
    [corner(x, z), corner(x + CHUNK_SIDE, z + CHUNK_SIDE)]
}

/// The blocks of squares that reach into a chunk.
pub fn blocks_in(snapshot: &Snapshot, chunk: usize) -> impl Iterator<Item = &Block> {
    blocks(snapshot, box_of(chunk))
}

/// The squares of one chunk: every zoned one, and those still open for a zone.
/// Neighbours that look the same share a rectangle.
pub fn squares(snapshot: &Snapshot, chunk: usize) -> Vec<Instance> {
    let land = snapshot.land_use();
    let here = |[x, z]: V2| cell_at(x, z).is_some_and(|c| c.chunk_address().0 == chunk);
    let built = Built::of(snapshot, box_of(chunk));
    let mut out = Vec::new();
    for block in blocks_in(snapshot, chunk) {
        // The zone that shows on a square, if any does.
        let shown = |column: usize, row: u8| {
            let at = (row < block.deep(column)).then(|| block.middle(column, row))?;
            let zone = land.zone_at(at);
            (zone != Zone::Unzoned || !built.stands_on(at)).then_some(zone)
        };
        let shared = if block.is_bent() { BENT } else { SHARED };
        for first in (0..block.columns()).step_by(shared[0].into()) {
            let columns = first..(first + usize::from(shared[0])).min(block.columns());
            for top in (0..game_core::squares::DEEP).step_by(shared[1].into()) {
                let rows = top..top + shared[1];
                let each: Vec<_> = (rows.clone())
                    .flat_map(|row| columns.clone().map(move |column| (column, row)))
                    .map(|(column, row)| (column, row, shown(column, row)))
                    .collect();
                let mut mark = |lot: Lot, zone| {
                    let plot = Plot::from(&lot);
                    if here(plot.at) {
                        out.push(marked(plot, VisualKey::Lot { zone, lit: false }));
                    }
                };
                let same = |zone: &Zone| each.iter().all(|(.., other)| *other == Some(*zone));
                if let Some(zone) = each[0].2.filter(same) {
                    let size = [columns.len() as u8, shared[1]];
                    mark(block.group(first, top, size), zone);
                    continue;
                }
                for &(column, row, zone) in &each {
                    if let Some(zone) = zone {
                        mark(block.square(column, row), zone);
                    }
                }
            }
        }
    }
    out
}

/// The squares around a tool, found by where they lie.
struct Field<'a> {
    snapshot: &'a Snapshot,
    nation: NationId,
    /// What the tool paints.
    zone: Zone,
    all: Vec<Lot>,
    bins: HashMap<(i32, i32), Vec<usize>>,
    built: Built,
}

impl<'a> Field<'a> {
    fn new(snapshot: &'a Snapshot, nation: NationId, zone: Zone, within: [Point; 2]) -> Self {
        let blocks = blocks(snapshot, within);
        let all: Vec<Lot> = blocks
            .flat_map(|b| b.squares().map(|(column, row)| b.square(column, row)))
            .collect();
        let mut bins: HashMap<_, Vec<usize>> = HashMap::new();
        for (i, square) in all.iter().enumerate() {
            bins.entry(Self::bin(square.at)).or_default().push(i);
        }
        Self {
            snapshot,
            nation,
            zone,
            all,
            bins,
            built: Built::of(snapshot, within),
        }
    }

    fn bin(p: Point) -> (i32, i32) {
        // Two squares that touch lie in bins that touch. Outside a sharp bend they are
        // almost twice as wide as elsewhere.
        const WIDE: i32 = 1_700;
        (p.x.div_euclid(WIDE), p.z.div_euclid(WIDE))
    }

    fn near(&self, p: Point) -> impl Iterator<Item = usize> + '_ {
        let (x, z) = Self::bin(p);
        let bins = (z - 1..=z + 1).flat_map(move |z| (x - 1..=x + 1).map(move |x| (x, z)));
        bins.filter_map(|bin| self.bins.get(&bin))
            .flatten()
            .copied()
    }

    /// The squares whose middle is no farther from a point than so many
    /// centimetres.
    fn within(&self, p: Point, reach: i32) -> impl Iterator<Item = usize> + '_ {
        let corner = |by: i32| Self::bin(Point::new(p.x + by, p.z + by));
        let (low, high) = (corner(-reach), corner(reach));
        let bins = (low.1..=high.1).flat_map(move |z| (low.0..=high.0).map(move |x| (x, z)));
        let near = bins.filter_map(|bin| self.bins.get(&bin)).flatten();
        let far = i64::from(reach).pow(2);
        near.copied()
            .filter(move |&i| self.all[i].at.square(p) <= far)
    }

    /// The square that shows at a point.
    fn at(&self, p: Point) -> Option<usize> {
        self.near(p).find(|&i| self.all[i].covers(p))
    }

    fn zone_now(&self, i: usize) -> Zone {
        self.snapshot.land_use().zone_at(self.all[i].at)
    }

    /// Whether an order of the nation would change a square. Buildings stay on
    /// the land that they were built on.
    fn is_paintable(&self, i: usize) -> bool {
        let at = self.all[i].at;
        let [x, z] = metres(at);
        let own = |c| self.snapshot.map().land(c).owner == self.nation;
        self.zone_now(i) != self.zone && cell_at(x, z).is_some_and(own) && !self.built.stands_on(at)
    }

    /// Whether two squares touch and look at the same stretch of road.
    fn follows(&self, a: usize, b: usize) -> bool {
        const NEAR: i64 = SIDE * SIDE * 9 / 5;
        let [a, b] = [a, b].map(|i| &self.all[i]);
        let (one, other) = (a.at.to(a.front), b.at.to(b.front));
        let turned = dot(one, other) * 5 > length(one) * length(other) * 4;
        // Along a bend they are wider or narrower than elsewhere.
        let wide = (a.across() + b.across()) / 2;
        let (gap, long) = (a.at.to(b.at), length(one).max(1));
        let (aside, away) = (cross(gap, one) / long, dot(gap, one) / long);
        turned && (aside * SIDE / wide).pow(2) + away.pow(2) < NEAR
    }

    fn plan(&self, squares: impl IntoIterator<Item = usize>, frame: Option<Ground>) -> Plan {
        let mut squares: Vec<usize> = squares.into_iter().collect();
        squares.sort_unstable();
        Plan::Zone {
            zone: self.zone,
            squares: squares.into_iter().map(|i| self.all[i]).collect(),
            frame,
        }
    }
}

fn point([x, z]: V2) -> Point {
    Point::new((x * 100.0) as i32, (z * 100.0) as i32)
}

/// The orders that paint some squares.
pub fn orders(nation: NationId, zone: Zone, squares: &[Lot]) -> Vec<Command> {
    let tiles = squares.iter().flat_map(Lot::tiles);
    let lots = Lots::of_tiles(tiles).into_iter();
    lots.map(|lots| Command::SetZone { nation, lots, zone })
        .collect()
}

/// A drag: the squares in the rectangle between two points. It lies as the
/// squares do where the drag began.
pub fn within(snapshot: &Snapshot, nation: NationId, zone: Zone, from: V2, to: V2) -> Plan {
    let start = Field::new(snapshot, nation, zone, [point(from); 2]);
    let turn = start
        .at(point(from))
        .map(|i| Plot::from(&start.all[i]).turn);
    let turn = turn.unwrap_or(0.0);
    let (s, c) = turn.sin_cos();
    let away = [to[0] - from[0], to[1] - from[1]];
    let [x, z] = [away[0] * c - away[1] * s, away[0] * s + away[1] * c];
    let [x, z] = [x, z].map(|v| v.clamp(-WIDEST, WIDEST));
    let frame = Ground {
        at: [
            from[0] + (x * c + z * s) / 2.0,
            from[1] + (z * c - x * s) / 2.0,
        ],
        turn,
        size: [x.abs(), z.abs()],
    };
    let corners = frame.points(WIDEST).map(point);
    let bounds = around(corners).expect("a frame has corners");
    let field = Field::new(snapshot, nation, zone, bounds);
    // One that is more than half inside belongs to it.
    let inside = (0..field.all.len()).filter(|&i| frame.covers(metres(field.all[i].at), 0.0));
    let own: Vec<usize> = inside.filter(|&i| field.is_paintable(i)).collect();
    field.plan(own, Some(frame))
}

/// A click: the square, and those beside it on the same side of the road that
/// have the same zone now.
pub fn along(snapshot: &Snapshot, nation: NationId, zone: Zone, at: V2) -> Plan {
    let at = point(at);
    let far = |by: i64| Point::new(at.x + by as i32, at.z + by as i32);
    let field = Field::new(snapshot, nation, zone, [far(-FILL), far(FILL)]);
    let first = field.at(at).filter(|&i| field.is_paintable(i));
    let now = first.map(|i| field.zone_now(i));
    let mut found: HashSet<usize> = first.into_iter().collect();
    let mut edge: Vec<usize> = first.into_iter().collect();
    while let Some(i) = edge.pop() {
        for near in field.near(field.all[i].at) {
            let own = !found.contains(&near)
                && field.follows(i, near)
                && field.all[near].at.square(at) < FILL * FILL
                && Some(field.zone_now(near)) == now
                && field.is_paintable(near);
            if own {
                found.insert(near);
                edge.push(near);
            }
        }
    }
    field.plan(found, None)
}

/// A stroke of a brush: the squares that the pointer passed, and those whose
/// middle came within its reach in metres.
pub fn stroke(snapshot: &Snapshot, nation: NationId, zone: Zone, path: &[V2], reach: f32) -> Plan {
    /// Metres from one look at the ground to the next.
    const STEP: f32 = 2.0;
    let Some([low, high]) = around(path.iter().copied().map(point)) else {
        let empty = Vec::new();
        return Plan::Zone {
            zone,
            squares: empty,
            frame: None,
        };
    };
    let reach = (reach * 100.0) as i32;
    let bounds = [(low, -reach), (high, reach)].map(|(p, by)| Point::new(p.x + by, p.z + by));
    let field = Field::new(snapshot, nation, zone, bounds);
    let mut found = HashSet::new();
    let mut look = |p: V2| {
        found.extend(field.at(point(p)));
        found.extend(field.within(point(p), reach));
    };
    look(path[0]);
    for pair in path.windows(2) {
        let [a, b] = [pair[0], pair[1]];
        let steps = ((b[0] - a[0]).hypot(b[1] - a[1]) / STEP).ceil().max(1.0) as u32;
        for k in 1..=steps {
            let t = k as f32 / steps as f32;
            look([0, 1].map(|i| a[i] + (b[i] - a[i]) * t));
        }
    }
    found.retain(|&i| field.is_paintable(i));
    field.plan(found, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{drafting::straight_road, roads::Roads, scene};
    use game_core::{
        commands::Request,
        grid::{Area, Cell, Density},
        plot::USUAL,
        road::{Course, RoadKind},
    };
    use simulation::Simulation;
    use std::collections::BTreeSet;

    fn c(x: u32, z: u32) -> Cell {
        Cell::new(x, z).unwrap()
    }

    /// The first nation has founded its town before (24, 85), with the sea to the
    /// west. Its road ends at (32, 85).
    fn new_city() -> Simulation {
        let mut sim = Simulation::from_toml(simulation::NEW_CITY_SCENARIO, None).unwrap();
        let nation = sim.snapshot().nations()[0];
        let at = c(24, 85);
        order(&mut sim, nation, Command::FoundTown { nation, at });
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

    fn carry_out(sim: &mut Simulation, nation: NationId, plan: Plan) {
        for command in plan.commands(nation, &sim.snapshot()) {
            order(sim, nation, command);
        }
    }

    fn of(plan: Plan) -> (Vec<Lot>, Option<Ground>) {
        match plan {
            Plan::Zone { squares, frame, .. } => (squares, frame),
            other => panic!("{other:?}"),
        }
    }

    /// Metres of a cell given with its fractions.
    fn m(x: f32, z: f32) -> V2 {
        [x * 16.0, z * 16.0]
    }

    /// The chunks around the harbour.
    fn land_around() -> BTreeSet<usize> {
        let around = Area::spanning(c(14, 73), c(38, 97)).cells();
        around.map(|c| c.chunk_address().0).collect()
    }

    /// The squares of the chunks around the harbour.
    fn shown(s: &Snapshot) -> Vec<Instance> {
        let chunks = land_around().into_iter();
        chunks.flat_map(|i| squares(s, i)).collect()
    }

    /// How many squares of a zone they show.
    fn count(shown: &[Instance], of: Zone) -> usize {
        let key = VisualKey::Lot {
            zone: of,
            lit: false,
        };
        let own = shown.iter().filter(|i| i.key.upright() == key);
        let squares = own.map(|i| {
            // Along a bend it is one column of them, as wide as that is.
            let columns = if i.key == key { i.half[0] / 4.0 } else { 1.0 };
            columns * i.half[2] / 4.0
        });
        squares.sum::<f32>().round() as usize
    }

    #[test]
    fn a_founded_town_shows_open_squares_along_its_streets_and_more_with_each_road() {
        let mut sim = new_city();
        let before = shown(&sim.snapshot());
        let open = count(&before, Zone::Unzoned);
        assert!(open > 200, "{open}");
        // Rectangles are shared, and no part of one lies in another.
        assert!(before.len() * 5 < open * 2, "{} for {open}", before.len());
        let plots: Vec<Plot> = (before.iter())
            .map(|i| Plot {
                size: [2.0 * i.half[0], 2.0 * i.half[2]],
                ..Plot::pad([i.center[0], i.center[2]], i.turn)
            })
            .collect();
        for (i, a) in plots.iter().enumerate() {
            assert!(a.size[0].hypot(a.size[1]) < 32.0, "it fits the shared grid");
            for b in &plots[..i] {
                assert!(!b.covers(a.at, -1.0), "{a:?} lies in {b:?}");
            }
        }
        // They are there as soon as the road is ordered.
        let nation = sim.snapshot().nations()[0];
        let road = straight_road(nation, c(32, 85), c(32, 98), RoadKind::Street);
        order(&mut sim, nation, road);
        let after = sim.snapshot();
        assert!(after.land_use().at(c(32, 93)).is_paved());
        assert!(count(&shown(&after), Zone::Unzoned) >= open + 60);
    }

    #[test]
    fn the_squares_of_a_bent_road_are_drawn_once_each() {
        let mut sim = new_city();
        let nation = sim.snapshot().nations()[0];
        let before = count(&shown(&sim.snapshot()), Zone::Unzoned);
        let [a, b, d] = [m(32.0, 85.0), m(32.0, 97.0), m(42.0, 97.0)].map(point);
        let course = Course::new(a, &[[b, d]], [0; 2]).unwrap();
        let kind = RoadKind::Street;
        order(
            &mut sim,
            nation,
            Command::BuildRoad {
                nation,
                course,
                kind,
            },
        );
        let s = sim.snapshot();
        let after = shown(&s);
        assert!(count(&after, Zone::Unzoned) > before + 80);
        let bent = after.iter().filter(|i| i.key != i.key.upright());
        assert!(bent.count() > 20);
        let pieces: Vec<Plot> = after.iter().map(scene::shown).collect();
        let around = land_around();
        let mut drawn = 0;
        for (road, blocks) in s.land_use().squares().iter() {
            for (at, block) in blocks
                .iter()
                .flat_map(|b| b.squares().map(move |at| (at, b)))
            {
                let p = metres(block.square(at.0, at.1).at);
                if !around.contains(&cell_at(p[0], p[1]).unwrap().chunk_address().0) {
                    continue;
                }
                let on = pieces.iter().filter(|piece| piece.covers(p, 0.0));
                assert_eq!(on.count(), 1, "road {road} {at:?} at {p:?}");
                drawn += 1;
            }
        }
        assert!(drawn > 280, "{drawn}");
    }

    #[test]
    fn the_map_follows_when_a_new_zone_cuts_other_lots() {
        let mut sim = new_city();
        let nation = sim.snapshot().nations()[0];
        let mut roads = Roads::default();
        roads.refresh(&sim.snapshot());
        let homes = Zone::Residential(Density::Low);
        let plan = within(&sim.snapshot(), nation, homes, m(19.0, 78.0), m(34.0, 93.0));
        carry_out(&mut sim, nation, plan);
        let s = sim.snapshot();
        roads.refresh(&s);
        let lots = s.land_use().plots();
        assert!(lots.iter().any(|(_, lot)| lot.size != USUAL));
        for (cell, lot) in lots.iter() {
            assert_eq!(roads.plot(cell), Some(Plot::from(lot)), "{cell:?}");
        }
    }

    #[test]
    fn built_ground_keeps_its_colour_and_cannot_be_painted_again() {
        let mut sim = new_city();
        let nation = sim.snapshot().nations()[0];
        let road = straight_road(nation, c(32, 85), c(32, 98), RoadKind::Street);
        order(&mut sim, nation, road);
        let homes = Zone::Residential(Density::Low);
        let paint = |s: &Snapshot, zone| within(s, nation, zone, m(19.0, 78.0), m(34.0, 93.0));
        let first = paint(&sim.snapshot(), homes);
        let all = of(first.clone()).0.len();
        assert!(all > 150, "{all}");
        carry_out(&mut sim, nation, first);
        let again = of(paint(&sim.snapshot(), homes)).0;
        assert!(again.is_empty(), "nothing would change");
        for _ in 0..400 {
            sim.step().unwrap();
        }
        let s = sim.snapshot();
        let nations = s.nation(nation).unwrap();
        assert!(!nations.buildings.is_empty() || !nations.projects.is_empty());
        let free = of(paint(&s, Zone::Commercial)).0.len();
        assert!(free < all, "families move in");
        assert_eq!(count(&shown(&s), homes), all);
        // Clearing leaves the land below buildings zoned.
        let clear = paint(&s, Zone::Unzoned);
        carry_out(&mut sim, nation, clear);
        assert_eq!(count(&shown(&sim.snapshot()), homes), all - free);
    }

    #[test]
    fn a_click_fills_its_own_side_and_a_drag_is_as_large_as_it_may_be() {
        let mut sim = new_city();
        let (nation, other) = (sim.snapshot().nations()[0], sim.snapshot().nations()[1]);
        let at = sim.snapshot().promising_site(other).unwrap();
        order(&mut sim, other, Command::FoundTown { nation: other, at });
        let road = straight_road(nation, c(32, 85), c(56, 85), RoadKind::Street);
        order(&mut sim, nation, road);
        let s = sim.snapshot();
        let shops = Zone::Commercial;
        let (side, frame) = of(along(&s, nation, shops, m(44.5, 84.5)));
        assert!(side.len() > 80 && frame.is_none(), "{}", side.len());
        let first = side[0].front;
        for square in &side {
            assert!(square.at.z < first.z, "all on one side of the road");
            assert!(square.at.square(point(m(44.5, 84.5))) < FILL * FILL);
        }
        let away = of(along(&s, nation, shops, m(39.0, 74.0))).0;
        assert!(away.is_empty(), "no road is near");
        // Another nation's roads are not the player's to zone.
        let ([x, z], reach) = ([at.coordinates().0, at.coordinates().1], 7.0);
        let there = |of_nation| {
            let (from, to) = (
                [x, z].map(|v| v as f32 - reach),
                [x, z].map(|v| v as f32 + reach),
            );
            of(within(
                &s,
                of_nation,
                shops,
                m(from[0], from[1]),
                m(to[0], to[1]),
            ))
            .0
        };
        assert!(there(other).len() > 100);
        assert!(there(nation).is_empty());
        let (squares, frame) = of(within(&s, nation, shops, m(24.0, 87.0), m(251.0, 43.0)));
        assert!(squares.len() > 60, "{}", squares.len());
        assert!(frame.unwrap().size.iter().all(|&s| s <= WIDEST));
    }

    #[test]
    fn a_stroke_paints_the_squares_it_passes_and_no_others() {
        let mut sim = new_city();
        let nation = sim.snapshot().nations()[0];
        let s = sim.snapshot();
        let zone = Zone::Park;
        let (all, _) = of(within(&s, nation, zone, m(19.0, 78.0), m(34.0, 93.0)));
        // A single point paints one, and ten metres farther another.
        let [x, z] = metres(all[0].at);
        let (one, frame) = of(stroke(&s, nation, zone, &[[x, z]], 0.0));
        assert_eq!((one.len(), one[0].at), (1, all[0].at));
        assert!(frame.is_none());
        let next = all[1..].iter().min_by_key(|p| p.at.square(all[0].at));
        let next = next.unwrap().at;
        let (two, _) = of(stroke(&s, nation, zone, &[[x, z], metres(next)], 0.0));
        let mut painted: Vec<Point> = two.iter().map(|p| p.at).collect();
        let mut wanted = vec![all[0].at, next];
        painted.sort_unstable_by_key(|p| (p.x, p.z));
        wanted.sort_unstable_by_key(|p| (p.x, p.z));
        assert_eq!(painted, wanted);
        // The simulation paints the same squares.
        carry_out(
            &mut sim,
            nation,
            stroke(&s, nation, zone, &[[x, z], metres(next)], 0.0),
        );
        assert_eq!(count(&shown(&sim.snapshot()), zone), 2);
        assert!(of(stroke(&s, nation, zone, &[], 12.0)).0.is_empty());
    }

    #[test]
    fn a_wide_brush_takes_every_square_within_its_reach() {
        let sim = new_city();
        let nation = sim.snapshot().nations()[0];
        let s = sim.snapshot();
        let zone = Zone::Park;
        let (all, _) = of(within(&s, nation, zone, m(19.0, 78.0), m(34.0, 93.0)));
        let from = metres(all[all.len() / 2].at);
        let to = [from[0] + 40.0, from[1]];
        let mut last = 0;
        for reach in [0.0, 12.0, 24.0] {
            let (own, _) = of(stroke(&s, nation, zone, &[from, to], reach));
            assert!(own.len() > last, "{reach} m: {} after {last}", own.len());
            last = own.len();
            // As far from the line as it reaches, and half a square's corner more.
            let far = |p: Point| {
                let [x, z] = metres(p);
                (x - x.clamp(from[0], to[0])).hypot(z - from[1])
            };
            assert!(own.iter().all(|p| far(p.at) < reach.max(5.7) + 0.1));
            // None is left out in between, which a stroke in steps could do.
            let missed = |p: &&Lot| far(p.at) < reach - 0.5 && !own.contains(p);
            assert_eq!(all.iter().filter(missed).count(), 0, "{reach} m");
        }
    }
}
