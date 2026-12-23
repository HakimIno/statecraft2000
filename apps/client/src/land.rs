//! Territory tiles merged into rectangles per chunk. Land is immutable for a
//! session, so each chunk is meshed once on first sight and then reused.
//! Roads and zones change with commands. Their meshes are reused while the
//! snapshot shares the same land-use chunk.
use crate::{
    buildings::Sites,
    roads::Roads,
    scene::{Instance, Layer, Piece, VisualKey, boxed},
    terrain,
};
use game_core::{
    NationId,
    grid::{Area, CELL_METRES, CHUNK_COUNT, CHUNK_SIDE, CHUNKS_PER_SIDE, Cell, CellUse},
};
use simulation::{Ground, LandChunk, LandValueRules, Snapshot, WorldMap};
use std::{collections::HashMap, sync::Arc};

const ZONE_TINT: (f32, f32) = (0.004, 0.02);
/// Colour steps of the land value map.
pub const VALUE_BANDS: u8 = 8;

const LAND_DEPTH: f32 = 0.5;
const SIDE: usize = CHUNK_SIDE as usize;

/// Cell rectangle inside one chunk, in local cell coordinates, end exclusive.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Rect {
    pub x0: u32,
    pub z0: u32,
    pub x1: u32,
    pub z1: u32,
    pub key: VisualKey,
}

fn key(map: &WorldMap, nations: &[NationId], cell: Cell) -> VisualKey {
    let land = map.land(cell);
    let palette = nations
        .iter()
        .position(|&n| n == land.owner)
        .map_or(u8::MAX, |i| i as u8);
    VisualKey::Land {
        palette,
        // Water and slopes show for themselves. What a scenario reserves is
        // to be seen by its colour.
        buildable: map.ground(cell) != Ground::Reserved,
    }
}

pub(crate) fn chunk_origin(chunk: usize) -> (u32, u32) {
    let (cx, cz) = (
        chunk as u32 % CHUNKS_PER_SIDE,
        chunk as u32 / CHUNKS_PER_SIDE,
    );
    (cx * CHUNK_SIDE, cz * CHUNK_SIDE)
}

/// Greedy merge: widen each unvisited run along X, then extend it along Z
/// while every cell in the next row matches. What lies deep under water shows
/// nowhere, so it never splits a rectangle that all the rest agrees on.
pub fn rectangles(map: &WorldMap, nations: &[NationId], chunk: usize) -> Vec<Rect> {
    let (ox, oz) = chunk_origin(chunk);
    let cells = (0..SIDE * SIDE).map(|i| {
        let cell = Cell::new(ox + (i % SIDE) as u32, oz + (i / SIDE) as u32);
        cell.expect("chunk inside map")
    });
    let keys: Vec<_> = cells
        .map(|cell| (key(map, nations, cell), terrain::sunk(cell)))
        .collect();
    let mut seen = keys.iter().filter(|k| !k.1).map(|k| k.0);
    let Some(first) = seen.next() else {
        return Vec::new();
    };
    let one = seen.all(|k| k == first);
    let keys: Vec<_> = keys
        .iter()
        .map(|&(key, _)| Some(if one { first } else { key }))
        .collect();
    merge(&keys)
}

/// Greedy merge of a chunk's row-major keys. Cells without a key are skipped.
fn merge(keys: &[Option<VisualKey>]) -> Vec<Rect> {
    let mut used: Vec<bool> = keys.iter().map(Option::is_none).collect();
    let mut out = Vec::new();
    for z in 0..SIDE {
        for x in 0..SIDE {
            if used[z * SIDE + x] {
                continue;
            }
            let k = keys[z * SIDE + x];
            let same = |x: usize, z: usize| !used[z * SIDE + x] && keys[z * SIDE + x] == k;
            let k = k.expect("unused cells have keys");
            let mut w = 1;
            while x + w < SIDE && same(x + w, z) {
                w += 1;
            }
            let mut h = 1;
            while z + h < SIDE && (x..x + w).all(|xx| same(xx, z + h)) {
                h += 1;
            }
            for zz in z..z + h {
                used[zz * SIDE + x..zz * SIDE + x + w].fill(true);
            }
            out.push(Rect {
                x0: x as u32,
                z0: z as u32,
                x1: (x + w) as u32,
                z1: (z + h) as u32,
                key: k,
            });
        }
    }
    out
}

fn instances(map: &WorldMap, nations: &[NationId], chunk: usize) -> Arc<[Instance]> {
    let (ox, oz) = chunk_origin(chunk);
    let m = CELL_METRES as f32;
    // One sheet of water for the whole chunk. The ground hides it where it is dry.
    let water = terrain::wet(chunk).then_some(Rect {
        x0: 0,
        z0: 0,
        x1: CHUNK_SIDE,
        z1: CHUNK_SIDE,
        key: VisualKey::Water,
    });
    rectangles(map, nations, chunk)
        .into_iter()
        .chain(water)
        .map(|r| {
            let x = |c: u32| (ox + c) as f32 * m;
            let z = |c: u32| (oz + c) as f32 * m;
            boxed(
                [x(r.x0), -LAND_DEPTH, z(r.z0)],
                [x(r.x1), 0.0, z(r.z1)],
                r.key,
                Layer::Opaque,
            )
        })
        .collect()
}

/// Zones as a translucent tint, red where no road reaches the lot.
fn plan_instances(snapshot: &Snapshot, data: &LandChunk, chunk: usize) -> Arc<[Instance]> {
    let (land, map) = (snapshot.land_use(), snapshot.map());
    let (ox, oz) = chunk_origin(chunk);
    let m = CELL_METRES as f32;
    let keys: Vec<Option<VisualKey>> = (0..SIDE * SIDE)
        .map(|offset| {
            let cell = Cell::new(ox + (offset % SIDE) as u32, oz + (offset / SIDE) as u32)
                .expect("chunk inside map");
            let zone = match data.at(offset) {
                CellUse::Unzoned
                | CellUse::Road(_)
                | CellUse::RoadWorks(_)
                | CellUse::Widening { .. } => return None,
                CellUse::Residential => VisualKey::Residential,
                CellUse::Commercial => VisualKey::Commercial,
                CellUse::Industrial => VisualKey::Industrial,
            };
            Some(if land.reachable(map, cell) {
                zone
            } else {
                VisualKey::NoRoad
            })
        })
        .collect();
    let x = |c: u32| (ox + c) as f32 * m;
    let z = |c: u32| (oz + c) as f32 * m;
    merge(&keys)
        .into_iter()
        .map(|r| {
            boxed(
                [x(r.x0), ZONE_TINT.0, z(r.z0)],
                [x(r.x1), ZONE_TINT.1, z(r.z1)],
                r.key,
                Layer::Overlay,
            )
        })
        .collect()
}

/// The lowest and highest home value the rules allow.
pub fn value_range(r: &LandValueRules) -> (u64, u64) {
    (
        r.base_ppm - r.industry_ppm,
        r.base_ppm + r.jobs_ppm + r.clinic_ppm,
    )
}

pub fn value_band(r: &LandValueRules, value_ppm: u64) -> u8 {
    let (lo, hi) = value_range(r);
    let step = value_ppm.saturating_sub(lo) * u64::from(VALUE_BANDS) / (hi - lo + 1);
    step.min(u64::from(VALUE_BANDS - 1)) as u8
}

fn chunk_area(chunk: usize) -> Area {
    let (ox, oz) = chunk_origin(chunk);
    let last = CHUNK_SIDE - 1;
    let cell = |x, z| Cell::new(x, z).expect("chunk inside map");
    Area::new(cell(ox, oz), cell(ox + last, oz + last)).expect("ordered corners")
}

/// Buildable land by home value band, merged like territory.
fn value_rectangles(snapshot: &Snapshot, chunk: usize) -> Vec<Rect> {
    let (Some(rules), Some(field)) = (
        snapshot.land_value_rules(),
        snapshot.land_value_field(chunk_area(chunk)),
    ) else {
        return Vec::new();
    };
    let (ox, oz) = chunk_origin(chunk);
    let map = snapshot.map();
    let keys: Vec<Option<VisualKey>> = field
        .iter()
        .enumerate()
        .map(|(offset, v)| {
            let cell = Cell::new(ox + (offset % SIDE) as u32, oz + (offset / SIDE) as u32)
                .expect("chunk inside map");
            map.land(cell)
                .buildable
                .then(|| VisualKey::LandValue(value_band(rules, v.value_ppm)))
        })
        .collect();
    merge(&keys)
}

/// Buildable land tinted by its home value, under roads and buildings.
fn value_instances(snapshot: &Snapshot, chunk: usize) -> Arc<[Instance]> {
    let (ox, oz) = chunk_origin(chunk);
    let m = CELL_METRES as f32;
    value_rectangles(snapshot, chunk)
        .into_iter()
        .map(|r| {
            let x = |c: u32| (ox + c) as f32 * m;
            let z = |c: u32| (oz + c) as f32 * m;
            // Flat and opaque, overlapping a little, so neighbouring
            // rectangles leave no seams at a distance.
            const SEAM: f32 = 0.05;
            boxed(
                [x(r.x0) - SEAM, ZONE_TINT.1, z(r.z0) - SEAM],
                [x(r.x1) + SEAM, ZONE_TINT.1, z(r.z1) + SEAM],
                r.key,
                Layer::Overlay,
            )
        })
        .collect()
}

/// Workplaces and clinics per nation: the only state a value depends on that
/// changes during a term.
type Sources = Vec<(usize, usize)>;

fn sources(snapshot: &Snapshot) -> Sources {
    snapshot
        .nations()
        .iter()
        .map(|&id| {
            let n = snapshot.nation(id).expect("listed nation");
            (n.workplaces.len(), n.clinics.len())
        })
        .collect()
}

/// Whether a workplace or clinic added since `held` changes values in the chunk:
/// one that reaches it, or any workplace of a nation with jobs in reach when the
/// rules count shares of all jobs. Any removal, as when review steps back, counts.
fn reached(snapshot: &Snapshot, held: &Sources, now: &Sources, chunk: usize) -> bool {
    let Some(r) = snapshot.land_value_rules() else {
        return false;
    };
    let reach = r
        .jobs_radius_cells
        .max(r.clinic_radius_cells)
        .max(r.industry_radius_cells);
    let area = chunk_area(chunk);
    let ((x0, z0), (x1, z1)) = (area.min().coordinates(), area.max().coordinates());
    let near = |c: Cell| {
        let (x, z) = c.coordinates();
        x + reach > x0 && x < x1 + reach && z + reach > z0 && z < z1 + reach
    };
    snapshot
        .nations()
        .iter()
        .zip(held.iter().zip(now))
        .any(|(&id, (&(w0, c0), &(w1, c1)))| {
            let n = snapshot.nation(id).expect("listed nation");
            let town = snapshot.town(id).into_iter().flat_map(|t| t.iter());
            w1 < w0
                || c1 < c0
                || r.jobs_full_ppm > 0
                    && w1 > w0
                    && town
                        .filter(|o| matches!(o.use_, simulation::Use::Work { .. }))
                        .map(|o| o.cell)
                        .chain(n.workplaces.iter().map(|w| w.cell))
                        .any(near)
                || n.workplaces[w0..w1].iter().any(|w| near(w.cell))
                || n.clinics[c0..c1].iter().any(|c| near(c.cell))
        })
}

/// Something of a chunk and of those around it, which decide with it what is
/// reached and how it looks at the edge.
pub type Around<T> = [Option<Arc<T>>; 9];
pub type Neighbourhood = Around<LandChunk>;
type PlanEntry = (Neighbourhood, Arc<[Instance]>);

pub fn neighbourhood<T>(chunk: usize, of: impl Fn(usize) -> Option<Arc<T>>) -> Around<T> {
    let side = CHUNKS_PER_SIDE as usize;
    std::array::from_fn(|i| {
        let x = (chunk % side + i % 3).checked_sub(1)?;
        let z = (chunk / side + i / 3).checked_sub(1)?;
        (x < side && z < side).then(|| of(z * side + x))?
    })
}

pub fn same<T>(a: &Around<T>, b: &Around<T>) -> bool {
    a.iter().zip(b).all(|pair| match pair {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    })
}

pub struct LandCache {
    territory: Vec<Option<Arc<[Instance]>>>,
    /// Keyed by the snapshot's shared chunk, so a changed chunk remeshes once.
    plan: Vec<Option<PlanEntry>>,
    /// Land value tint, remeshed only when a new workplace or clinic changes it.
    value: Vec<Option<(Sources, Arc<[Instance]>)>>,
    /// Draw the land value map in place of zone tints.
    pub land_value: bool,
    /// Tint zoned land, while the player plans.
    pub zones: bool,
    pub roads: Roads,
    /// The large buildings of each chunk.
    pub sites: Sites,
    /// Work out those that are not in view yet whenever roads change.
    pub ahead: bool,
    /// What stands and lies in each chunk seen so far.
    pub pieces: HashMap<usize, Piece>,
}

impl Default for LandCache {
    fn default() -> Self {
        Self {
            territory: vec![None; CHUNK_COUNT],
            plan: vec![None; CHUNK_COUNT],
            value: vec![None; CHUNK_COUNT],
            land_value: false,
            zones: false,
            roads: Roads::default(),
            sites: Sites::default(),
            ahead: false,
            pieces: HashMap::new(),
        }
    }
}

impl LandCache {
    pub fn chunk(&mut self, map: &WorldMap, nations: &[NationId], chunk: usize) -> &[Instance] {
        self.territory[chunk].get_or_insert_with(|| instances(map, nations, chunk))
    }

    /// The zones of one chunk. Empty where nothing is planned.
    /// Remeshes when the chunk or a neighbour changes.
    pub fn plan(&mut self, snapshot: &Snapshot, chunk: usize) -> &[Instance] {
        let land = snapshot.land_use();
        let Some(data) = land.chunk(chunk) else {
            return &[];
        };
        let around = neighbourhood(chunk, |i| land.chunk(i).cloned());
        let entry = &mut self.plan[chunk];
        if entry.as_ref().is_none_or(|(held, _)| !same(held, &around)) {
            *entry = Some((around, plan_instances(snapshot, data, chunk)));
        }
        &entry.as_ref().expect("filled above").1
    }

    /// The land value tint of one chunk. Empty without land value rules.
    pub fn value(&mut self, snapshot: &Snapshot, chunk: usize) -> &[Instance] {
        let now = sources(snapshot);
        let entry = &mut self.value[chunk];
        match entry {
            Some((held, _)) if *held == now => {}
            Some((held, _)) if !reached(snapshot, held, &now, chunk) => *held = now,
            _ => *entry = Some((now, value_instances(snapshot, chunk))),
        }
        &entry.as_ref().expect("filled above").1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use simulation::Simulation;
    use std::collections::BTreeSet;

    #[test]
    fn rectangles_tile_every_chunk_exactly_and_match_land() {
        let snapshot = Simulation::new(42).snapshot();
        let (map, nations) = (snapshot.map(), snapshot.nations());
        let mut total = 0;
        for chunk in 0..CHUNK_COUNT {
            let (ox, oz) = chunk_origin(chunk);
            let mut covered = vec![0_u8; SIDE * SIDE];
            let rects = rectangles(map, nations, chunk);
            total += rects.len();
            for r in &rects {
                for z in r.z0..r.z1 {
                    for x in r.x0..r.x1 {
                        covered[z as usize * SIDE + x as usize] += 1;
                        let cell = Cell::new(ox + x, oz + z).unwrap();
                        let own = key(map, nations, cell);
                        assert!(r.key == own || terrain::sunk(cell), "chunk {chunk}");
                    }
                }
            }
            for (i, &c) in covered.iter().enumerate() {
                let i = i as u32;
                let cell = Cell::new(ox + i % CHUNK_SIDE, oz + i / CHUNK_SIDE).unwrap();
                let hidden = c == 0 && terrain::sunk(cell);
                assert!(c == 1 || hidden, "chunk {chunk} gap or overlap at {cell:?}");
            }
        }
        // About one rectangle per chunk, not one tile per cell.
        assert!(total < 2 * CHUNK_COUNT, "{total} rectangles");
    }

    #[test]
    fn water_lies_where_the_map_has_it() {
        let snapshot = Simulation::from_toml(simulation::TERM_SCENARIO, None)
            .unwrap()
            .snapshot();
        let (map, nations) = (snapshot.map(), snapshot.nations());
        let of = |chunk| instances(map, nations, chunk);
        let water = |chunk| {
            of(chunk)
                .iter()
                .filter(|i| i.key == VisualKey::Water)
                .count()
        };
        // Open sea is one sheet, a coast has land beside it, and a plain none.
        assert_eq!((of(624).len(), water(624)), (1, 1));
        let chunk = |x, z| Cell::new(x, z).unwrap().chunk_address().0;
        let coast = chunk(20, 100);
        assert_eq!((of(coast).len(), water(coast)), (2, 1));
        // The real borders and coasts of the whole map stay cheap to draw.
        let all: usize = (0..CHUNK_COUNT).map(|c| of(c).len()).sum();
        assert!(all < 2 * CHUNK_COUNT, "{all} rectangles and sheets");
        assert_eq!(water(chunk(100, 100)), 0);
    }

    #[test]
    fn both_nations_show_where_they_share_a_land_border() {
        let snapshot = Simulation::from_toml(simulation::TERM_SCENARIO, None)
            .unwrap()
            .snapshot();
        let chunk = Cell::new(210, 490).unwrap().chunk_address().0;
        let rects = rectangles(snapshot.map(), snapshot.nations(), chunk);
        let keys: BTreeSet<_> = rects
            .iter()
            .map(|r| match r.key {
                VisualKey::Land { palette, buildable } => (palette, buildable),
                other => panic!("{other:?}"),
            })
            .collect();
        // The mainland and the peninsula, and nothing that is reserved.
        assert_eq!(keys, BTreeSet::from([(0, true), (2, true)]));
    }

    #[test]
    fn roads_and_zones_mesh_per_chunk_and_remesh_only_after_a_change() {
        let mut sim = Simulation::from_toml(simulation::GRID_SCENARIO, None).unwrap();
        let before = sim.snapshot();
        let chunk = Cell::new(70, 100).unwrap().chunk_address().0;
        let mut cache = LandCache::default();
        let first = cache.plan(&before, chunk).to_vec();
        let zones = first.iter().filter(|i| i.key == VisualKey::Residential);
        let cut_off = first.iter().filter(|i| i.key == VisualKey::NoRoad);
        // The zoned block's ring of lots on a road is tinted; its four inner
        // lots, which no road reaches, are one red square.
        assert!((1..=4).contains(&zones.count()));
        assert_eq!(cut_off.count(), 1);
        let ptr = cache.plan(&before, chunk).as_ptr();
        assert_eq!(ptr, cache.plan(&before, chunk).as_ptr());
        assert!(cache.plan(&before, 0).is_empty(), "no plan there");
        let governor = game_core::commands::ActorId(101.try_into().unwrap());
        let request = game_core::commands::Request {
            sequence: 1,
            execute_at: game_core::Tick::ZERO.next().unwrap(),
            command: game_core::commands::Command::BuildRoad {
                nation: NationId::new(1).unwrap(),
                path: game_core::road::RoadPath::straight(
                    Cell::new(70, 120).unwrap(),
                    Cell::new(70, 125).unwrap(),
                )
                .unwrap(),
                kind: game_core::road::RoadKind::Street,
            },
        };
        sim.submit(governor, request).unwrap();
        sim.step().unwrap();
        let after = sim.snapshot();
        let changed = Cell::new(70, 120).unwrap().chunk_address().0;
        let held = cache.plan(&before, changed).as_ptr();
        assert_ne!(cache.plan(&after, changed).as_ptr(), held);
        // The road under construction is there at once, and only there.
        let patches = |cache: &mut LandCache, s: &Snapshot| {
            cache.roads.refresh(s);
            cache.roads.local(changed).clone()
        };
        let (old, new) = (patches(&mut cache, &before), patches(&mut cache, &after));
        let on = |local: &crate::roads::Local, z| {
            let cell = Cell::new(70, z).unwrap();
            local.patches.iter().any(|p| p.cell == cell)
        };
        assert!((120..=125).all(|z| on(&new, z) && !on(&old, z)));
    }

    #[test]
    fn value_bands_span_the_rules() {
        let s = Simulation::from_toml(simulation::TERM_SCENARIO, None)
            .unwrap()
            .snapshot();
        let r = s.land_value_rules().unwrap();
        let (lo, hi) = value_range(r);
        assert_eq!(value_band(r, lo), 0);
        assert_eq!(value_band(r, hi), VALUE_BANDS - 1);
        assert!(value_band(r, r.base_ppm) < value_band(r, r.base_ppm + r.jobs_ppm));
    }

    #[test]
    fn the_value_map_tints_each_buildable_cell_once_by_its_band() {
        let mut sim = Simulation::from_toml(simulation::TERM_SCENARIO, None).unwrap();
        while sim.snapshot().tick().get() < 3653 {
            sim.step().unwrap();
        }
        let s = sim.snapshot();
        let r = s.land_value_rules().unwrap();
        let mut bands = BTreeSet::new();
        // The town's chunk and the one beyond its eastern edge.
        for chunk in [52, 53] {
            let (ox, oz) = chunk_origin(chunk);
            let mut covered = vec![0_u8; SIDE * SIDE];
            for rect in value_rectangles(&s, chunk) {
                for z in rect.z0..rect.z1 {
                    for x in rect.x0..rect.x1 {
                        covered[z as usize * SIDE + x as usize] += 1;
                        let cell = Cell::new(ox + x, oz + z).unwrap();
                        let band = value_band(r, s.land_value(cell).unwrap().value_ppm);
                        assert_eq!(rect.key, VisualKey::LandValue(band));
                        bands.insert(band);
                    }
                }
            }
            for (i, &c) in covered.iter().enumerate() {
                let cell = Cell::new(ox + (i % SIDE) as u32, oz + (i / SIDE) as u32).unwrap();
                assert_eq!(c, u8::from(s.map().land(cell).buildable), "chunk {chunk}");
            }
        }
        assert!(bands.len() > 2, "{bands:?}");

        let plain = Simulation::new(42).snapshot();
        assert!(value_rectangles(&plain, 52).is_empty());
    }

    #[test]
    fn the_value_map_remeshes_only_when_a_new_workplace_changes_it() {
        let mut sim = Simulation::from_toml(simulation::TERM_SCENARIO, None).unwrap();
        let mut cache = LandCache::default();
        let near = Cell::new(80, 100).unwrap().chunk_address().0;
        // Only an eastern village's jobs reach here, but their share changes.
        let edge = Cell::new(125, 97).unwrap().chunk_address().0;
        let far = Cell::new(900, 100).unwrap().chunk_address().0;
        let s = sim.snapshot();
        let (a, b, c) = (
            cache.value(&s, near).as_ptr(),
            cache.value(&s, far).as_ptr(),
            cache.value(&s, edge).as_ptr(),
        );
        let count = |s: &Snapshot| s.nation(s.nations()[0]).unwrap().workplaces.len();
        while count(&sim.snapshot()) == 0 {
            sim.step().unwrap();
        }
        let s = sim.snapshot();
        assert_ne!(cache.value(&s, near).as_ptr(), a, "a new firm in town");
        assert_ne!(cache.value(&s, edge).as_ptr(), c, "a smaller share of jobs");
        assert_eq!(cache.value(&s, far).as_ptr(), b, "too far to matter");
        let again = cache.value(&s, near).as_ptr();
        assert_eq!(cache.value(&s, near).as_ptr(), again);
    }

    #[test]
    fn cache_meshes_once() {
        let snapshot = Simulation::new(42).snapshot();
        let mut cache = LandCache::default();
        let first = cache.chunk(snapshot.map(), snapshot.nations(), 0).as_ptr();
        let again = cache.chunk(snapshot.map(), snapshot.nations(), 0).as_ptr();
        assert_eq!(first, again);
    }
}
