//! Cosmetic groves. No gameplay RNG, tree entities or occupancy changes.
use crate::{
    buildings::Placed,
    flora::{self, Site},
    land::chunk_origin,
    models::Country,
    plants::{PLANTS, Plant},
    roads::{Plot, Roads},
    scene::Instance,
    terrain,
};
use game_core::grid::{CELL_METRES, CELLS_PER_CHUNK, CHUNK_SIDE, Cell, CellUse};
use simulation::{Snapshot, Wealth};

fn hash(x: u32, z: u32) -> u32 {
    let a = x.wrapping_mul(0x85ebca6b) ^ z.wrapping_mul(0x9e3779b9);
    let b = (a ^ (a >> 16)).wrapping_mul(0x7feb352d);
    b ^ (b >> 15)
}

/// Smooth noise from 0 to 1 that changes over `step` cells.
pub fn waves(x: u32, z: u32, step: u32) -> f32 {
    let (i, j) = (x / step, z / step);
    let ease = |n: u32| {
        let t = (n % step) as f32 / step as f32;
        t * t * (3.0 - 2.0 * t)
    };
    let (u, v) = (ease(x), ease(z));
    let at = |i: u32, j: u32| (hash(i + 977 * step, j) >> 8) as f32 / 16_777_216.0;
    let near = at(i, j) * (1.0 - u) + at(i + 1, j) * u;
    let far = at(i, j + 1) * (1.0 - u) + at(i + 1, j + 1) * u;
    near * (1.0 - v) + far * v
}

/// How the town uses a lot.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Lot {
    /// Out in the country.
    Open,
    /// Empty, next to a building.
    Town,
    /// Built on, or filled with open [ground](crate::grounds).
    Taken,
}

/// What grows on an empty lot.
#[derive(Clone, Copy, PartialEq)]
enum Cover {
    Bank,
    /// Closed forest.
    Forest,
    /// Single trees and thicket at the edge of a forest.
    Edge,
    /// Open ground between buildings.
    Green,
    Meadow,
}

/// Metres above the water that sand and reeds reach.
const SHORE: f32 = 2.6;
/// How dense the woods of the rules are where trees close ranks, and where the
/// first stand. The ground in `boxes.wgsl` turns green between the two.
const FOREST: f32 = 0.47;
const EDGE: f32 = 0.30;
/// South of this row it is warm enough for palms.
const WARM: u32 = 530;

/// What takes room from the woods in a chunk.
#[derive(Clone, Copy)]
pub struct Ground<'a> {
    pub lots: &'a [Lot; CELLS_PER_CHUNK],
    /// Built lots of other chunks that may reach into this one.
    pub beside: &'a [Cell],
    pub roads: &'a Roads,
    /// Large buildings, which cover more than their lots.
    pub sites: &'a [Placed],
}

/// `lots` tells for each cell of the chunk what already uses it. `all` draws
/// every tree. Otherwise a larger one stands for those of a lot.
pub fn populate(
    snapshot: &Snapshot,
    chunk: usize,
    all: bool,
    Ground {
        lots,
        beside,
        roads,
        sites,
    }: Ground<'_>,
    selected: Option<Cell>,
    out: &mut Vec<Instance>,
) {
    let (ox, oz) = chunk_origin(chunk);
    let (land, nature) = (snapshot.land_use(), snapshot.nature());
    // Lots turn to their roads, so what is built may lie on a cell beside its
    // own. Nothing grows there, nor on the roads.
    let own = lots.iter().enumerate().filter(|(_, l)| **l == Lot::Taken);
    let own = own.filter_map(|(i, _)| {
        let i = i as u32;
        Cell::new(ox + i % CHUNK_SIDE, oz + i / CHUNK_SIDE)
    });
    let built: Vec<Plot> = own
        .chain(beside.iter().copied())
        .filter_map(|cell| roads.plot(cell))
        .collect();
    let first = out.len();
    for (i, &lot) in lots.iter().enumerate() {
        if lot == Lot::Taken || land.at(Cell::from_address(chunk, i)) != CellUse::Unzoned {
            continue;
        }
        let x = ox + i as u32 % CHUNK_SIDE;
        let z = oz + i as u32 / CHUNK_SIDE;
        let seed = hash(x, z);
        let cell = Cell::new(x, z).expect("visible chunk");
        if Some(cell) == selected {
            continue;
        }
        // Trees stand where the rules know a forest, with a ragged edge, up to the
        // line where it is too cold for them.
        let unit = CELL_METRES as f32;
        let middle = [x, z].map(|v| (v as f32 + 0.5) * unit);
        let level = terrain::height(middle[0], middle[1]);
        let dry = terrain::freeboard(middle[0], middle[1]);
        let cold = 250.0 + 70.0 * waves(x, z, 9);
        let own = nature.smooth(Wealth::Forest, [x, z].map(|v| v as f32 + 0.5));
        let wood = own + 0.26 * (waves(x, z, 4) - 0.5);
        let cover = if dry < 0.8 || level > cold {
            continue;
        } else if dry < SHORE {
            Cover::Bank
        } else if lot == Lot::Town {
            Cover::Green
        } else if wood > FOREST {
            Cover::Forest
        } else if wood > EDGE {
            Cover::Edge
        } else {
            Cover::Meadow
        };
        let country = Country::of(snapshot.map().land(cell).owner);
        if cover != Cover::Bank {
            grow(out, [x, z], (country, cover), seed, all);
            continue;
        }
        // Beaches stay open but for a few palms in the warm south. Elsewhere
        // grass grows in the wind, with a willow or a pine here and there.
        if seed % 100 >= 34 {
            continue;
        }
        let offset = |n: u32| 4.0 + ((seed >> n) & 255) as f32 / 32.0;
        let (cx, cz) = (x as f32 * unit + offset(8), z as f32 * unit + offset(16));
        if terrain::freeboard(cx, cz) < 0.8 {
            continue;
        }
        let warm = z > WARM;
        let grown = (seed >> 24) as f32 / 255.0;
        let (plant, h) = if warm {
            (Plant::Coconut, 7.5 + 4.0 * grown)
        } else if seed % 100 < 7 && dry > 1.4 {
            let own = [Plant::Willow, Plant::Pine][(waves(x + 80, z, 30) > 0.5) as usize];
            (own, 5.5 + 3.0 * grown)
        } else {
            (Plant::SilverGrass, 1.2 + 0.8 * grown)
        };
        let r = flora::radius(plant, h);
        out.push(flora::stand(plant, terrain::point(cx, cz), h, r));
    }
    thin(out, first, roads, &built, sites);
}

/// Take out what would grow on a road or on a built lot.
fn thin(out: &mut Vec<Instance>, first: usize, roads: &Roads, built: &[Plot], sites: &[Placed]) {
    // Few lots lie near a tree, so they are looked up from west to east.
    let mut built = built.to_vec();
    built.sort_unstable_by(|a, b| a.at[0].total_cmp(&b.at[0]));
    let largest = built.iter().map(Plot::reach).fold(0.0, f32::max);
    let mut at = first;
    while at < out.len() {
        let ([x, _, z], [r, ..]) = (out[at].center, out[at].half);
        let room = 0.3 * r - 0.4;
        // The corner of a turned lot reaches farthest.
        let reach = largest + r;
        let start = built.partition_point(|p| p.at[0] < x - reach);
        let mut near = built[start..].iter().take_while(|p| p.at[0] <= x + reach);
        let on_lot = |p: &Plot| p.covers([x, z], room);
        let on_site = |s: &Placed| s.ground.covers([x, z], 0.4 + 0.3 * r);
        let open = !near.any(on_lot) && !sites.iter().any(on_site);
        if open && roads.free(x, z, 0.5 * r) {
            at += 1;
        } else {
            out.swap_remove(at);
        }
    }
}

/// The trees and bushes of one lot away from the water.
fn grow(
    out: &mut Vec<Instance>,
    [x, z]: [u32; 2],
    (country, cover): (Country, Cover),
    seed: u32,
    all: bool,
) {
    let chance = seed % 100;
    let (trees, bushes) = match cover {
        Cover::Forest => (3, u32::from(chance < 30)),
        Cover::Edge => (u32::from(chance < 62), 1 + chance % 3),
        Cover::Green => (u32::from(chance < 46) + u32::from(chance < 14), chance % 4),
        _ => (u32::from(chance < 3), u32::from(chance % 25 == 7)),
    };
    let site = match cover {
        Cover::Forest => Site::Forest,
        Cover::Green => Site::Town,
        _ => Site::Open,
    };
    let grove = waves(x + 500, z + 900, 17);
    let unit = CELL_METRES as f32;
    let mut stand = |k: u32, bush: bool| {
        let own = hash(x.wrapping_mul(31) + k, z.wrapping_mul(17) + 7 * k);
        let part = |n: u32| ((own >> n) & 255) as f32 / 255.0;
        // Trees of one lot keep apart: each has its own third of it.
        let turn = k as f32 * 2.1 + (seed & 7) as f32;
        let out_by = if trees > 1 && all { 5.0 } else { 0.0 };
        let (s, c) = turn.sin_cos();
        // One for all strays farther, or a forest would show the grid.
        let loose = if all { 6.0 } else { 15.0 };
        let at = |a: u32, middle: f32, way: f32, n: u32| {
            (a as f32 + 0.5) * unit + way * middle + (part(n) - 0.5) * loose
        };
        let (cx, cz) = (at(x, out_by, c, 0), at(z, out_by, s, 8));
        let plant = if bush {
            flora::shrub(country, site, own)
        } else {
            flora::tree(country, site, grove, own)
        };
        // As a share of its full size.
        let grown = match cover {
            _ if bush => 0.9 + 0.6 * part(16),
            Cover::Forest => 0.8 + 0.4 * part(16),
            Cover::Green => 0.55 + 0.25 * part(16),
            _ => 0.7 + 0.4 * part(16),
        };
        let h = PLANTS.shape(plant).height * grown;
        // Slim ones of a forest stand in small groups.
        let wide = match cover {
            Cover::Forest if !bush => (0.28 * h).max(flora::radius(plant, h)).min(5.6),
            _ => flora::radius(plant, h).min(5.0),
        };
        // One for all covers the ground of three.
        let r = wide * if all || bush || trees < 2 { 1.0 } else { 1.7 };
        out.push(flora::stand(plant, terrain::point(cx, cz), h, r));
    };
    for k in 0..if all { trees } else { trees.min(1) } {
        stand(k, false);
    }
    if all {
        for k in 0..bushes {
            stand(k + 3, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roads::Roads;
    use simulation::Simulation;

    #[test]
    fn trees_stand_where_the_rules_know_a_forest() {
        let sim = Simulation::from_toml(simulation::NEW_CITY_SCENARIO, None).unwrap();
        let s = sim.snapshot();
        let roads = Roads::of(Vec::new());
        let (mut thick, mut bare) = ([0, 0], [0, 0]);
        for chunk in (0..625).step_by(13) {
            let lots = [Lot::Open; CELLS_PER_CHUNK];
            let ground = Ground {
                lots: &lots,
                beside: &[],
                roads: &roads,
                sites: &[],
            };
            let mut out = Vec::new();
            populate(&s, chunk, false, ground, None, &mut out);
            let mut trees = [0_u32; CELLS_PER_CHUNK];
            let (ox, oz) = chunk_origin(chunk);
            for i in &out {
                let [x, z] = [i.center[0], i.center[2]].map(|v| (v / CELL_METRES as f32) as u32);
                let (x, z) = (x.wrapping_sub(ox), z.wrapping_sub(oz));
                if x < CHUNK_SIDE && z < CHUNK_SIDE {
                    trees[(z * CHUNK_SIDE + x) as usize] += 1;
                }
            }
            for (i, &n) in trees.iter().enumerate() {
                let cell = Cell::from_address(chunk, i);
                let (x, z) = cell.coordinates();
                let middle = [x, z].map(|v| (v as f32 + 0.5) * CELL_METRES as f32);
                // Shores have plants of their own.
                if terrain::freeboard(middle[0], middle[1]) < 4.0
                    || terrain::height(middle[0], middle[1]) > 240.0
                {
                    continue;
                }
                match s.nature().at(Wealth::Forest, cell) {
                    200.. => thick = [thick[0] + 1, thick[1] + n],
                    0..=20 => bare = [bare[0] + 1, bare[1] + n],
                    _ => {}
                }
            }
        }
        let per_lot = |[lots, plants]: [u32; 2]| f64::from(plants) / f64::from(lots);
        assert!(thick[0] > 500 && bare[0] > 500, "{thick:?} {bare:?}");
        assert!(per_lot(thick) > 0.9, "{thick:?}");
        assert!(per_lot(bare) < 0.12, "{bare:?}");
    }
}
