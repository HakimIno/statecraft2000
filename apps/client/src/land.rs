//! Territory tiles merged into rectangles per chunk. Land is immutable for a
//! session, so each chunk is meshed once on first sight and then reused.
//! Roads and zones change with commands. Their meshes are reused while the
//! snapshot shares the same land-use chunk.
use crate::scene::{Instance, Layer, VisualKey, boxed};
use game_core::{
    NationId,
    grid::{CELL_METRES, CHUNK_COUNT, CHUNK_SIDE, CHUNKS_PER_SIDE, Cell, CellUse},
};
use simulation::{LandChunk, LandUse, WorldMap};
use std::sync::Arc;

const ROAD_TOP: f32 = 0.06;
const ZONE_TINT: (f32, f32) = (0.004, 0.02);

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
        buildable: land.buildable,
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
/// while every cell in the next row matches.
pub fn rectangles(map: &WorldMap, nations: &[NationId], chunk: usize) -> Vec<Rect> {
    let (ox, oz) = chunk_origin(chunk);
    let keys: Vec<Option<VisualKey>> = (0..SIDE * SIDE)
        .map(|i| {
            let cell = Cell::new(ox + (i % SIDE) as u32, oz + (i / SIDE) as u32);
            Some(key(map, nations, cell.expect("chunk inside map")))
        })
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
    rectangles(map, nations, chunk)
        .into_iter()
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

/// Roads as low slabs and zones as a translucent tint, red where no road
/// reaches the lot.
fn plan_instances(
    land: &LandUse,
    map: &WorldMap,
    data: &LandChunk,
    chunk: usize,
) -> Arc<[Instance]> {
    let (ox, oz) = chunk_origin(chunk);
    let m = CELL_METRES as f32;
    let keys: Vec<Option<VisualKey>> = (0..SIDE * SIDE)
        .map(|offset| {
            let zone = match data.at(offset) {
                CellUse::Unzoned => return None,
                CellUse::Road => return Some(VisualKey::Road),
                CellUse::RoadWorks => return Some(VisualKey::RoadWorks),
                CellUse::Residential => VisualKey::Residential,
                CellUse::Commercial => VisualKey::Commercial,
                CellUse::Industrial => VisualKey::Industrial,
            };
            let cell = Cell::new(ox + (offset % SIDE) as u32, oz + (offset / SIDE) as u32)
                .expect("chunk inside map");
            Some(if land.reachable(map, cell) {
                zone
            } else {
                VisualKey::NoRoad
            })
        })
        .collect();
    merge(&keys)
        .into_iter()
        .map(|r| {
            let x = |c: u32| (ox + c) as f32 * m;
            let z = |c: u32| (oz + c) as f32 * m;
            let (y0, y1, layer) = match r.key {
                VisualKey::Road | VisualKey::RoadWorks => (0.0, ROAD_TOP, Layer::Opaque),
                _ => (ZONE_TINT.0, ZONE_TINT.1, Layer::Overlay),
            };
            boxed([x(r.x0), y0, z(r.z0)], [x(r.x1), y1, z(r.z1)], r.key, layer)
        })
        .collect()
}

/// A chunk and its four neighbours, whose roads decide which lots are reached.
type Neighbourhood = [Option<Arc<LandChunk>>; 5];
type PlanEntry = (Neighbourhood, Arc<[Instance]>);

fn neighbourhood(land: &LandUse, chunk: usize) -> Neighbourhood {
    let side = CHUNKS_PER_SIDE as usize;
    let (cx, cz) = (chunk % side, chunk / side);
    let at = |x: Option<usize>, z: Option<usize>| match (x, z) {
        (Some(x), Some(z)) if x < side && z < side => land.chunk(z * side + x).cloned(),
        _ => None,
    };
    [
        land.chunk(chunk).cloned(),
        at(cx.checked_sub(1), Some(cz)),
        at(Some(cx + 1), Some(cz)),
        at(Some(cx), cz.checked_sub(1)),
        at(Some(cx), Some(cz + 1)),
    ]
}

fn same(a: &Neighbourhood, b: &Neighbourhood) -> bool {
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
}

impl Default for LandCache {
    fn default() -> Self {
        Self {
            territory: vec![None; CHUNK_COUNT],
            plan: vec![None; CHUNK_COUNT],
        }
    }
}

impl LandCache {
    pub fn chunk(&mut self, map: &WorldMap, nations: &[NationId], chunk: usize) -> &[Instance] {
        self.territory[chunk].get_or_insert_with(|| instances(map, nations, chunk))
    }

    /// Roads and zones of one chunk. Empty where nothing is planned.
    /// Remeshes when the chunk or a neighbour changes.
    pub fn plan(&mut self, land: &LandUse, map: &WorldMap, chunk: usize) -> &[Instance] {
        let Some(data) = land.chunk(chunk) else {
            return &[];
        };
        let around = neighbourhood(land, chunk);
        let entry = &mut self.plan[chunk];
        if entry.as_ref().is_none_or(|(held, _)| !same(held, &around)) {
            *entry = Some((around, plan_instances(land, map, data, chunk)));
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
                        assert_eq!(r.key, key(map, nations, cell), "chunk {chunk}");
                    }
                }
            }
            assert!(
                covered.iter().all(|&c| c == 1),
                "chunk {chunk} gap or overlap"
            );
        }
        // About one rectangle per chunk, not one tile per cell.
        assert!(total < 2 * CHUNK_COUNT, "{total} rectangles");
    }

    #[test]
    fn chunk_312_shows_the_four_way_border() {
        let snapshot = Simulation::new(42).snapshot();
        let rects = rectangles(snapshot.map(), snapshot.nations(), 312);
        let keys: BTreeSet<_> = rects
            .iter()
            .map(|r| match r.key {
                VisualKey::Land { palette, buildable } => (palette, buildable),
                other => panic!("{other:?}"),
            })
            .collect();
        // Nations 1 and 2 have their protected strip (rows 490..500) here.
        // The strips of nations 3 and 4 lie at rows 990..1000, outside this chunk.
        let expected = BTreeSet::from([
            (0, true),
            (0, false),
            (1, true),
            (1, false),
            (2, true),
            (3, true),
        ]);
        assert_eq!(keys, expected);
        // Local cell (20, 20) is world cell (500, 500): all four owners touch it.
        let corner: BTreeSet<_> = rects
            .iter()
            .filter(|r| (r.x0..=r.x1).contains(&20) && (r.z0..=r.z1).contains(&20))
            .filter_map(|r| match r.key {
                VisualKey::Land { palette, .. } => Some(palette),
                _ => None,
            })
            .collect();
        assert_eq!(corner, BTreeSet::from([0, 1, 2, 3]));
    }

    #[test]
    fn roads_and_zones_mesh_per_chunk_and_remesh_only_after_a_change() {
        let mut sim = Simulation::from_toml(simulation::TERM_SCENARIO, None).unwrap();
        let before = sim.snapshot();
        let chunk = Cell::new(70, 100).unwrap().chunk_address().0;
        let mut cache = LandCache::default();
        let first = cache.plan(before.land_use(), before.map(), chunk).to_vec();
        let roads = first.iter().filter(|i| i.key == VisualKey::Road).count();
        let zones = first.iter().filter(|i| i.key == VisualKey::Residential);
        let cut_off = first.iter().filter(|i| i.key == VisualKey::NoRoad);
        // Gap columns merge into full-height slabs, rows into pieces between
        // them. The zoned block's ring of lots on a road is tinted; its four
        // inner lots, which no road reaches, are one red square.
        assert!((1..40).contains(&roads), "{roads}");
        assert!((1..=4).contains(&zones.count()));
        assert_eq!(cut_off.count(), 1);
        let ptr = cache.plan(before.land_use(), before.map(), chunk).as_ptr();
        assert_eq!(
            ptr,
            cache.plan(before.land_use(), before.map(), chunk).as_ptr()
        );
        assert!(
            cache.plan(before.land_use(), before.map(), 0).is_empty(),
            "no plan there"
        );
        let governor = game_core::commands::ActorId(101.try_into().unwrap());
        let request = game_core::commands::Request {
            sequence: 1,
            execute_at: game_core::Tick::ZERO.next().unwrap(),
            command: game_core::commands::Command::BuildRoad {
                nation: NationId::new(1).unwrap(),
                min: Cell::new(70, 120).unwrap(),
                max: Cell::new(70, 125).unwrap(),
            },
        };
        sim.submit(governor, request).unwrap();
        sim.step().unwrap();
        let after = sim.snapshot();
        let changed = Cell::new(70, 120).unwrap().chunk_address().0;
        let n = cache.plan(after.land_use(), after.map(), changed).len();
        assert!(n > 0);
        assert_eq!(
            cache.plan(before.land_use(), before.map(), changed).len() + 1,
            n
        );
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
