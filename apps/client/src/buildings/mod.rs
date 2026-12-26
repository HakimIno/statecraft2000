//! Large buildings, made from a short description instead of a model file.
//!
//! A [`Blueprint`] names a [form](form), a [skin](skin) and a size. The same
//! blueprint always gives the same mesh, which all buildings like it share.
//! [`site`] finds the ground for them, [`style`] tells what each country builds
//! and [`choice`] keeps neighbours apart. All of it is presentation: nothing
//! here reaches the simulation or a save.
mod ahead;
pub mod choice;
pub mod form;
pub mod mason;
pub mod outline;
pub mod site;
pub mod skin;
pub mod style;

use crate::{
    companies::Paint,
    homes::{
        self, HomeBlueprint,
        ground::{Grounds, Piece},
    },
    land::{self, Around},
    models::{Block, Country, Mark, ModelMesh, Part},
    roads::{Local, Plot, Roads},
    scene,
};
use ahead::Ahead;
use choice::Choice;
use form::{Form, Stuff};
use game_core::{
    NationId,
    commands::Store,
    grid::{CHUNK_COUNT, Cell, CellUse},
};
use simulation::{Snapshot, Structure, StructureId, StructureState};
use site::{Ground, Site};
use skin::Skin;
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, LazyLock, RwLock},
};

/// All that shapes a building. Its colours come with each instance.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Blueprint {
    pub country: Country,
    pub form: Form,
    pub skin: Skin,
    pub stuff: Stuff,
    /// Metres along the street and away from it.
    pub size: [u8; 2],
    pub floors: u8,
    /// Tells buildings of one kind apart.
    pub version: u8,
    /// Stands in the [lively quarter](choice) of its town and may carry video walls.
    pub lively: bool,
}

impl Blueprint {
    /// The same for every size, so a building keeps its character if its site
    /// becomes smaller.
    fn seed(&self) -> u32 {
        let mut h = 0x811c_9dc5_u32;
        for part in [
            self.country as u32,
            self.form as u32,
            self.skin as u32,
            u32::from(self.version),
        ] {
            h = (h ^ part).wrapping_mul(0x0100_0193);
        }
        h ^ h >> 13
    }
}

/// A finished mesh with what the client adds to it.
#[derive(Debug)]
pub struct Shape {
    pub mesh: ModelMesh,
    pub marks: Vec<Mark>,
    /// The yard of a house. Nothing for anything else.
    pub grounds: Grounds,
    /// How much of its fronts is glass, in percent. [`Shape::SCREEN`] stands for
    /// fronts that are one large screen.
    pub glass: u8,
}

impl Shape {
    pub const SCREEN: u8 = 101;
    /// Of a house, or anything else with windows in plain walls.
    pub const WINDOWS: u8 = 24;

    pub fn new(b: &Blueprint) -> Self {
        let (mesh, marks) = form::build(b);
        let front = |b: &Block| (b.half[0] + b.half[2]) * b.half[1];
        let screens = mesh.far.iter().filter(|b| b.part == Part::Screen);
        let screens: f32 = screens.map(front).sum();
        let all: f32 = mesh.far.iter().map(front).sum();
        Self {
            glass: if screens > all * 0.5 {
                Self::SCREEN
            } else {
                b.skin.glass()
            },
            mesh,
            marks,
            grounds: Grounds::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
enum Key {
    Large(Blueprint),
    Home(HomeBlueprint),
    Piece(Piece),
}

/// Every mesh made so far. It only grows, so a number stays valid. Numbers
/// depend on the order in which places were seen and are never saved.
#[derive(Default)]
struct Library {
    shapes: Vec<Arc<Shape>>,
    numbers: HashMap<Key, u16>,
}

static LIBRARY: LazyLock<RwLock<Library>> = LazyLock::new(Default::default);

/// The number of the shape of a house.
pub fn home_shape(b: HomeBlueprint) -> u16 {
    held_or(Key::Home(b), || homes::compose(b))
}

/// The number of the shape of something that stands in a yard.
pub fn piece_shape(p: Piece) -> u16 {
    held_or(Key::Piece(p), || homes::ground::compose(p))
}

fn held_or(key: Key, make: impl FnOnce() -> Shape) -> u16 {
    if let Some(&n) = LIBRARY.read().expect("library").numbers.get(&key) {
        return n;
    }
    let shape = make();
    let mut held = LIBRARY.write().expect("library");
    if let Some(&n) = held.numbers.get(&key) {
        return n;
    }
    let number = u16::try_from(held.shapes.len()).expect("few kinds of building");
    held.shapes.push(Arc::new(shape));
    held.numbers.insert(key, number);
    number
}

/// Threads that make shapes for a frame that waits for them.
pub fn hands() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get().min(8))
}

/// The numbers of the shapes of some blueprints. Missing ones are made by this
/// many threads at once.
pub fn shapes_of(wanted: &[Blueprint], hands: usize) -> Vec<u16> {
    let mut missing = missing(wanted.iter().map(|&b| Key::Large(b)));
    missing.sort();
    make(&missing, hands);
    let held = LIBRARY.read().expect("library");
    wanted
        .iter()
        .map(|b| held.numbers[&Key::Large(*b)])
        .collect()
}

/// Make the shapes of these houses that are missing, by this many threads at once. They
/// are numbered in this order, as if [`home_shape`] had been asked for one after another.
pub fn make_homes(wanted: impl Iterator<Item = HomeBlueprint>, hands: usize) {
    make(&missing(wanted.map(Key::Home)), hands);
}

/// Those without a shape, each once.
fn missing(wanted: impl Iterator<Item = Key>) -> Vec<Key> {
    let held = LIBRARY.read().expect("library");
    let mut seen = HashSet::new();
    wanted
        .filter(|key| !held.numbers.contains_key(key) && seen.insert(*key))
        .collect()
}

fn make(missing: &[Key], hands: usize) {
    if missing.is_empty() {
        return;
    }
    let shape = |key: &Key| match *key {
        Key::Large(b) => Shape::new(&b),
        Key::Home(b) => homes::compose(b),
        Key::Piece(p) => homes::ground::compose(p),
    };
    let share = missing.len().div_ceil(hands);
    let made: Vec<Shape> = std::thread::scope(|scope| {
        let work: Vec<_> = missing
            .chunks(share)
            .map(|own| scope.spawn(move || own.iter().map(shape).collect::<Vec<_>>()))
            .collect();
        let done = work.into_iter();
        done.flat_map(|w| w.join().expect("shapes are made"))
            .collect()
    });
    let mut held = LIBRARY.write().expect("library");
    for (&key, shape) in missing.iter().zip(made) {
        if held.numbers.contains_key(&key) {
            continue;
        }
        let number = u16::try_from(held.shapes.len()).expect("few kinds of building");
        held.shapes.push(Arc::new(shape));
        held.numbers.insert(key, number);
    }
}

/// How many shapes there are. Their numbers count from zero.
pub fn shapes_made() -> usize {
    LIBRARY.read().expect("library").shapes.len()
}

pub fn shape(number: u16) -> Arc<Shape> {
    LIBRARY.read().expect("library").shapes[usize::from(number)].clone()
}

/// A building on its ground, ready to be drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    /// Its lots and where they lie. The first one stands for the building.
    pub lots: Vec<(Cell, [f32; 2])>,
    pub ground: Ground,
    pub shape: u16,
    pub blueprint: Blueprint,
    pub paint: Paint,
    /// The lowest and highest ground under it.
    pub relief: (f32, f32),
    /// Metres of paving around it. Busy places have no room for lawns.
    pub plaza: f32,
    /// The lot that it has to itself, if it was built during the game.
    pub lot: Option<Plot>,
}

/// A store where a governor is about to place it, on a lot that is still free.
pub fn planned(owner: NationId, store: Store, cell: Cell, lot: Plot) -> Placed {
    let site = site::planned(owner, store, cell, lot);
    let choice = choice::alone(&site);
    let shape = shapes_of(&[choice.blueprint], 1)[0];
    stand(&site, site.ground, choice, shape, Some(lot), |_| lot.at)
}

/// The picture of a store on its tile: the number of its shape, and its colours.
pub fn showpiece(country: Country, store: Store) -> (u16, Paint) {
    let choice = choice::showpiece(country, store);
    (shapes_of(&[choice.blueprint], 1)[0], choice.paint)
}

/// What the sites of a chunk follow from, besides the opening town.
type Roadside = Around<Local>;

struct Held {
    roads: Roadside,
    planned: Vec<(Site, Choice)>,
    /// What was zoned or built since the game began.
    others: Claims,
    placed: Arc<[Placed]>,
}

impl Held {
    fn new(snapshot: &Snapshot, roads: &Roads, near: Roadside, chunk: usize, hands: usize) -> Self {
        let others = Claims::of(snapshot, chunk);
        let sites = site::of(snapshot, roads, chunk, roads.beside(chunk));
        let choices = choice::all(&sites);
        let planned: Vec<_> = sites.into_iter().zip(choices).collect();
        Self {
            roads: near,
            placed: place(&planned, &others, roads, hands),
            planned,
            others,
        }
    }
}

/// The large buildings of every chunk seen so far, and of those worked out
/// ahead. A chunk is worked out again only if its roads change or someone
/// builds or zones there.
pub struct Sites {
    held: Vec<Option<Held>>,
    ahead: Option<Ahead>,
}

impl Default for Sites {
    fn default() -> Self {
        Self {
            held: (0..CHUNK_COUNT).map(|_| None).collect(),
            ahead: None,
        }
    }
}

impl Sites {
    /// Work out the chunks that are not, in the background and nearest first.
    /// Call it again when roads have changed. Then the last work stops, and
    /// what it did for the old roads never replaces what a frame just made.
    pub fn look_ahead(&mut self, snapshot: &Snapshot, roads: &Roads, from: usize) {
        let side = game_core::grid::CHUNKS_PER_SIDE as usize;
        let away = |c: usize| {
            let (x, z) = (
                (c % side).abs_diff(from % side),
                (c / side).abs_diff(from / side),
            );
            (x * x + z * z, c)
        };
        let done = |c: usize| {
            let held = self.held[c].as_ref();
            held.is_some_and(|h| land::same(&h.roads, &roads.around(c)))
        };
        let mut chunks: Vec<usize> = (0..CHUNK_COUNT).filter(|&c| !done(c)).collect();
        chunks.sort_unstable_by_key(|&c| away(c));
        self.ahead = Ahead::start(snapshot, roads, chunks);
    }

    /// Take what was worked out ahead.
    pub fn receive(&mut self) {
        let Some(ahead) = &self.ahead else { return };
        for (chunk, new) in ahead.ready() {
            let held = &mut self.held[chunk];
            // A frame that came first may know of newer buildings.
            if held
                .as_ref()
                .is_none_or(|h| !land::same(&h.roads, &new.roads))
            {
                *held = Some(new);
            }
        }
    }

    /// The large building on a lot, among the chunks worked out so far.
    pub fn at(&self, cell: Cell) -> Option<&Placed> {
        let held = self.held[cell.chunk_address().0].as_ref()?;
        held.placed
            .iter()
            .find(|p| p.lots.iter().any(|l| l.0 == cell))
    }

    pub fn of(
        &mut self,
        snapshot: &Snapshot,
        roads: &Roads,
        near: &Roadside,
        chunk: usize,
    ) -> Arc<[Placed]> {
        let entry = &mut self.held[chunk];
        if let Some(held) = entry
            && land::same(&held.roads, near)
        {
            let others = Claims::of(snapshot, chunk);
            if held.others != others {
                held.placed = place(&held.planned, &others, roads, hands());
                held.others = others;
            }
            return held.placed.clone();
        }
        let held = Held::new(snapshot, roads, near.clone(), chunk, hands());
        entry.insert(held).placed.clone()
    }
}

/// Lots of a chunk that people zoned or built on during the game.
#[derive(PartialEq)]
struct Claims {
    lots: Vec<Cell>,
    /// Finished blocks of flats and offices among them.
    flats: Vec<Structure>,
}

impl Claims {
    fn of(snapshot: &Snapshot, chunk: usize) -> Self {
        let world = snapshot.world_view();
        let new = world.structures_in_chunk(chunk);
        let new: Vec<_> = new
            .filter(|s| !matches!(s.id, StructureId::Opening(_)))
            .collect();
        let done = |s: &&Structure| {
            matches!(
                s.state,
                StructureState::Completed { .. } | StructureState::Firm { .. }
            )
        };
        Self {
            lots: claimed(snapshot, chunk, new.iter().map(|s| s.cell).collect()),
            flats: new.iter().filter(done).copied().collect(),
        }
    }
}

/// Built lots of a chunk and those that wait for a builder.
fn claimed(snapshot: &Snapshot, chunk: usize, mut out: Vec<Cell>) -> Vec<Cell> {
    let (world, land) = (snapshot.world_view(), snapshot.land_use());
    if let Some(lots) = land.plots().chunk(chunk) {
        let cells = lots.keys().map(|&i| Cell::from_address(chunk, i));
        let zoned = cells.filter(|&c| land.at(c) != CellUse::Unzoned);
        out.extend(zoned.filter(|&c| world.parcel(c).occupant.is_none()));
    }
    out
}

/// Put every building on its site, or on its lots alone where others have
/// built on the open land around them.
fn place(
    planned: &[(Site, Choice)],
    claims: &Claims,
    roads: &Roads,
    hands: usize,
) -> Arc<[Placed]> {
    let others: Vec<Ground> = claims
        .lots
        .iter()
        .map(|&c| Ground::around(scene::plot(roads, c)))
        .collect();
    let new = claims.flats.iter().filter_map(|s| site::single(s, roads));
    let new: Vec<_> = new.map(|site| (choice::alone(&site), site)).collect();
    let kept = planned.len();
    let fitted = planned.iter().map(|(site, choice)| {
        if others.iter().any(|o| o.meets(&site.ground, 0.0)) {
            (site.lots, choice::smaller(*choice, site.lots.size))
        } else {
            (site.ground, *choice)
        }
    });
    let fitted: Vec<(Ground, Choice)> = fitted
        .chain(new.iter().map(|(choice, site)| (site.ground, *choice)))
        .collect();
    let blueprints: Vec<_> = fitted.iter().map(|(_, c)| c.blueprint).collect();
    let shapes = shapes_of(&blueprints, hands);
    let sites = planned.iter().map(|(site, _)| site);
    sites
        .chain(new.iter().map(|(_, site)| site))
        .zip(fitted)
        .zip(shapes)
        .enumerate()
        .map(|(i, ((site, (ground, choice)), shape))| {
            let lot = (i >= kept).then(|| scene::plot(roads, site.cells[0]));
            let middle = |c| scene::plot(roads, c).at;
            stand(site, ground, choice, shape, lot, middle)
        })
        .collect()
}

/// A building on the ground of its site. `middle` tells where a lot lies.
fn stand(
    site: &Site,
    ground: Ground,
    choice: Choice,
    shape: u16,
    lot: Option<Plot>,
    middle: impl Fn(Cell) -> [f32; 2],
) -> Placed {
    Placed {
        lot,
        lots: site.cells.iter().map(|&c| (c, middle(c))).collect(),
        relief: ground.relief(),
        plaza: if site.around[0] > 450 { 9.0 } else { 1.0 },
        ground,
        shape,
        blueprint: choice.blueprint,
        paint: choice.paint,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use simulation::Simulation;

    #[test]
    fn a_building_gives_back_the_open_land_that_others_claim() {
        let sim = Simulation::from_toml(simulation::TERM_SCENARIO, None).unwrap();
        let snapshot = sim.snapshot();
        let mut roads = Roads::default();
        roads.refresh(&snapshot);
        let mut given = 0;
        for chunk in 0..CHUNK_COUNT {
            let sites = site::of(&snapshot, &roads, chunk, roads.beside(chunk));
            let choices = choice::all(&sites);
            let planned: Vec<_> = sites.into_iter().zip(choices).collect();
            let none = Claims {
                lots: Vec::new(),
                flats: Vec::new(),
            };
            let whole = place(&planned, &none, &roads, hands());
            for ((site, choice), placed) in planned.iter().zip(whole.iter()) {
                assert_eq!(
                    (placed.ground, placed.blueprint),
                    (site.ground, choice.blueprint)
                );
            }
            // Someone builds behind the first building that grew over a free lot.
            let (ox, oz) = land::chunk_origin(chunk);
            let side = game_core::grid::CHUNK_SIDE;
            let cells = (0..side * side).filter_map(|i| Cell::new(ox + i % side, oz + i / side));
            let taken = |c: &Cell| planned.iter().any(|(s, _)| s.cells.contains(c));
            let covered = |c: &Cell| {
                let own = Ground::of(scene::plot(&roads, *c));
                planned
                    .iter()
                    .any(|(s, _)| own.meets(&s.ground, 0.0) && !own.meets(&s.lots, 0.0))
            };
            let Some(claim) = cells.filter(|c| !taken(c)).find(covered) else {
                continue;
            };
            given += 1;
            let claims = Claims {
                lots: vec![claim],
                ..none
            };
            let own = Ground::of(scene::plot(&roads, claim));
            let after = place(&planned, &claims, &roads, hands());
            for ((before, after), (site, _)) in whole.iter().zip(after.iter()).zip(&planned) {
                if own.meets(&site.ground, 0.0) {
                    assert_eq!(after.ground, site.lots);
                    assert_eq!(after.lots, before.lots, "it keeps its own lots");
                    let size = after.blueprint.size.map(f32::from);
                    assert!(size[0] <= site.lots.size[0] && size[1] <= site.lots.size[1]);
                } else {
                    assert_eq!(before, after, "the others stay as they are");
                }
            }
        }
        assert!(given > 5, "only {given} chunks tried it");
    }

    fn town(text: &str) -> (Snapshot, Roads) {
        let snapshot = Simulation::from_toml(text, None).unwrap().snapshot();
        let mut roads = Roads::default();
        roads.refresh(&snapshot);
        (snapshot, roads)
    }

    #[test]
    fn a_place_looks_the_same_whoever_came_first() {
        let (snapshot, roads) = town(simulation::TERM_SCENARIO);
        let (mut seen, mut ahead) = (Sites::default(), Sites::default());
        ahead.look_ahead(&snapshot, &roads, 0);
        let all: Vec<_> = ahead.ahead.as_ref().unwrap().all().collect();
        let order: Vec<usize> = all.iter().map(|(chunk, _)| *chunk).collect();
        assert_eq!((order.len(), order[0]), (CHUNK_COUNT, 0), "nearest first");
        let mut buildings = 0;
        for (chunk, held) in all {
            let now = seen.of(&snapshot, &roads, &roads.around(chunk), chunk);
            assert_eq!(held.placed, now, "chunk {chunk}");
            assert!(held.others == Claims::of(&snapshot, chunk));
            buildings += now.len();
            ahead.held[chunk] = Some(held);
        }
        assert!(buildings > 100, "{buildings} buildings");
        // Nothing is left to do, and the frame takes what is there.
        ahead.look_ahead(&snapshot, &roads, 0);
        assert_eq!(ahead.ahead.as_ref().unwrap().all().count(), 0);
        for chunk in 0..CHUNK_COUNT {
            let was = ahead.held[chunk].as_ref().unwrap().placed.clone();
            let now = ahead.of(&snapshot, &roads, &roads.around(chunk), chunk);
            assert!(Arc::ptr_eq(&was, &now));
        }
    }

    #[test]
    fn work_done_for_other_roads_is_not_used() {
        let (old, old_roads) = town(simulation::GRID_SCENARIO);
        let (new, new_roads) = town(simulation::TERM_SCENARIO);
        let (mut sites, mut fresh) = (Sites::default(), Sites::default());
        let ready = |s: &Sites| s.ahead.as_ref().unwrap().all().collect::<Vec<_>>();
        sites.look_ahead(&old, &old_roads, 0);
        for (chunk, held) in ready(&sites) {
            sites.held[chunk] = Some(held);
        }
        for chunk in 0..CHUNK_COUNT {
            let near = new_roads.around(chunk);
            assert_eq!(
                sites.of(&new, &new_roads, &near, chunk),
                fresh.of(&new, &new_roads, &near, chunk)
            );
        }
        // Without its thread the game works places out by itself.
        sites.look_ahead(&old, &old_roads, 0);
        sites.ahead = None;
        sites.receive();
        assert_eq!(sites.held.iter().flatten().count(), CHUNK_COUNT);
    }

    #[test]
    fn houses_made_side_by_side_are_those_made_one_by_one() {
        let house = |i: u32| {
            let cell = Cell::new(40 + i % 6, 60 + i / 6).unwrap();
            let (level, slots) = (1 + (i % 5) as u8, 1 + i % 7);
            HomeBlueprint::pick(Country::Japan, level, slots, [16.0, 24.0], cell)
        };
        let wanted: Vec<_> = (0..24).chain(0..24).map(house).collect();
        make_homes(wanted.iter().copied(), 5);
        for &b in &wanted {
            assert!(missing([Key::Home(b)].into_iter()).is_empty());
            let (made, alone) = (shape(home_shape(b)), homes::compose(b));
            assert!(made.mesh.vertices == alone.mesh.vertices, "{b:?}");
            assert_eq!(made.mesh.indices, alone.mesh.indices);
            assert_eq!(made.marks, alone.marks);
        }
        // No lot has this size, so no other test makes them. Each is asked for once, in
        // the order in which the frame would come upon them.
        let new = |i| HomeBlueprint {
            size: [i, 99],
            ..wanted[0]
        };
        let keys = [3, 1, 3, 2, 1].map(|i| Key::Home(new(i)));
        assert_eq!(
            missing(keys.into_iter()),
            [3, 1, 2].map(|i| Key::Home(new(i)))
        );
    }

    #[test]
    fn one_blueprint_has_one_number() {
        let sim = Simulation::from_toml(simulation::TERM_SCENARIO, None).unwrap();
        let snapshot = sim.snapshot();
        let mut roads = Roads::default();
        roads.refresh(&snapshot);
        let chunk = (0..CHUNK_COUNT)
            .find(|&c| site::of(&snapshot, &roads, c, roads.beside(c)).len() > 5)
            .unwrap();
        let sites = site::of(&snapshot, &roads, chunk, roads.beside(chunk));
        let choices = choice::all(&sites);
        let mut wanted: Vec<_> = choices.iter().map(|c| c.blueprint).collect();
        wanted.extend(wanted.clone());
        let numbers = shapes_of(&wanted, hands());
        let (one, two) = numbers.split_at(choices.len());
        assert_eq!(one, two);
        assert_eq!(numbers, shapes_of(&wanted, 1));
        for (a, i) in wanted.iter().zip(&numbers) {
            for (b, k) in wanted.iter().zip(&numbers) {
                assert_eq!(a == b, i == k);
            }
        }
    }
}
