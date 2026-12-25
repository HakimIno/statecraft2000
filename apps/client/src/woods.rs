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
    town::Town,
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
    /// A lone tree on a rocky slope.
    Ledge,
    /// Open ground between buildings.
    Green,
    Meadow,
}

/// Metres above the water that sand and reeds reach.
const SHORE: f32 = 2.6;
/// How dense the woods of the rules are where trees close ranks, and where the
/// first stand. The ground in `land.wgsl` turns green between the two.
const FOREST: f32 = 0.47;
const EDGE: f32 = 0.30;
/// Metres that the ground of a cell may rise for a forest to stand on it, and for
/// a tree here and there to hold on. Above that it is bare rock.
const FIRM: f32 = 10.5;
const SHEER: f32 = 16.0;
/// Trees of a lot that stand for all of them in the distance.
const FEW: u32 = 2;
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
    /// Where the ground is paved nothing grows but what somebody
    /// [planted](crate::margins).
    pub town: &'a Town,
}

/// `lots` tells for each cell of the chunk what already uses it. `all` draws
/// every tree. Otherwise [a few](FEW) larger ones stand for those of a lot.
/// `grass` adds what grows wild between them.
pub fn populate(
    snapshot: &Snapshot,
    chunk: usize,
    (all, grass): (bool, bool),
    Ground {
        lots,
        beside,
        roads,
        sites,
        town,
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
        if Some(cell) == selected || town.is_paved(cell) {
            continue;
        }
        if lot == Lot::Open {
            lay(out, cell, seed, all);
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
        let rise = terrain::relief(cell);
        let cover = if dry < 0.8 || level > cold || rise > SHEER {
            continue;
        } else if rise > FIRM {
            // Not a grove, but one that found a crack to root in.
            if seed % 100 >= 30 {
                continue;
            }
            Cover::Ledge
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
            // Somebody mows around houses.
            let wild = grass && !town.is_kept(cell);
            grow(out, [x, z], (country, cover), seed, (all, wild));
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

/// The stones of one cell: below cliffs, on bare slopes, in the surf at the foot of
/// a headland, along rivers, and a few that ice left in the meadows.
fn lay(out: &mut Vec<Instance>, cell: Cell, seed: u32, all: bool) {
    let (x, z) = cell.coordinates();
    let unit = CELL_METRES as f32;
    let middle = [x, z].map(|v| (v as f32 + 0.5) * unit);
    let dry = terrain::freeboard(middle[0], middle[1]);
    if dry < -7.0 {
        return;
    }
    let level = terrain::height(middle[0], middle[1]);
    // How much wall there is around it, and how far it rises above.
    let mut wall = 0.0_f32;
    for (dx, dz) in [
        (1, 0),
        (-1, 0),
        (0, 1),
        (0, -1),
        (2, 1),
        (-2, -1),
        (1, -2),
        (-1, 2),
    ] {
        let beside = [x.checked_add_signed(dx), z.checked_add_signed(dz)];
        if let [Some(a), Some(b)] = beside
            && let Some(near) = Cell::new(a, b)
        {
            let top = terrain::height((a as f32 + 0.5) * unit, (b as f32 + 0.5) * unit);
            if top > level + 4.0 {
                wall = wall.max(terrain::relief(near));
            }
        }
    }
    let own = terrain::relief(cell);
    let sea = level < 1.2 && dry < 1.6;
    let part = |n: u32| ((seed.rotate_left(n) >> 7) & 255) as f32 / 255.0;
    let chance = part(3);
    let near_wall = wall > FIRM;
    // The kind of stone, how large it is against how it was made, and how many.
    let (kind, size, count) = if sea && dry < 0.2 && near_wall {
        match chance {
            _ if chance < 0.07 && dry < -1.0 => (Plant::Stack, 0.7 + 0.8 * part(9), 1),
            _ if chance < 0.40 => (Plant::Boulder, 1.2 + 2.0 * part(9), 2),
            _ if chance < 0.62 => (Plant::Slab, 1.0 + 1.3 * part(9), 1),
            _ => return,
        }
    } else if near_wall && own < SHEER {
        match chance {
            _ if chance < 0.40 => (Plant::Boulder, 0.7 + 1.7 * part(9) * part(9), 2),
            _ if chance < 0.75 => (Plant::Stones, 0.8 + 0.9 * part(9), 2),
            _ => return,
        }
    } else if own > SHEER || dry < 0.3 {
        return;
    } else if own > 5.0 || level > 250.0 {
        match chance {
            _ if chance < 0.07 => (Plant::Slab, 0.8 + 1.1 * part(9), 1),
            _ if chance < 0.15 => (Plant::Boulder, 0.5 + 1.1 * part(9), 1),
            _ if chance < 0.30 => (Plant::Stones, 0.6 + 0.9 * part(9), 1),
            _ => return,
        }
    } else if dry < 1.8 && level > dry + 0.4 {
        // A river brings them down, but the sea does not.
        match chance {
            _ if chance < 0.16 => (Plant::Stones, 0.5 + 0.7 * part(9), 1),
            _ if chance < 0.20 => (Plant::Boulder, 0.4 + 0.5 * part(9), 1),
            _ => return,
        }
    } else {
        match chance {
            _ if chance < 0.004 => (Plant::Boulder, 0.5 + 0.8 * part(9), 1),
            _ if chance < 0.010 => (Plant::Stones, 0.5 + 0.6 * part(9), 1),
            _ => return,
        }
    };
    let shape = PLANTS.shape(kind);
    for k in 0..if all { count } else { 1 } {
        let turn = part(13) + k as f32 * 0.45;
        let at = |v: u32, n: u32| (v as f32 + (part(n) + k as f32 * 0.55).fract()) * unit;
        let (cx, cz) = (at(x, 17), at(z, 21));
        let size = size * if k == 0 { 1.0 } else { 0.55 };
        let [_, water, _] = terrain::point(cx, cz);
        // Water hides how deep the ground is. A stone stands on the ground.
        let ground = water + terrain::freeboard(cx, cz).min(0.0);
        // Deeper where the ground falls away under it.
        let sunk = 0.12 * shape.height * size + own / unit * 0.55 * shape.radius * size;
        // In deeper water it is as much larger, or nobody would see it.
        let deep = (water - ground).max(0.0);
        let tall = shape.height * size * (0.85 + 0.35 * part(25)) + 0.8 * deep;
        out.push(flora::painted(
            kind,
            [cx, ground - sunk, cz],
            [tall, shape.radius * size],
            turn * std::f32::consts::TAU,
            0x808080,
            0x808080,
        ));
    }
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
    (all, grass): (bool, bool),
) {
    let chance = seed % 100;
    let (trees, bushes) = match cover {
        Cover::Forest => (5, u32::from(chance < 60)),
        Cover::Ledge => (u32::from(chance < 12), 1),
        // The edge of a forest breaks up into groups.
        Cover::Edge => {
            let close = waves(x + 40, z + 210, 3) > 0.52;
            let few = u32::from(chance < 40);
            (if close { 4 } else { few }, 1 + chance % 3)
        }
        Cover::Green => (u32::from(chance < 46) + u32::from(chance < 14), chance % 4),
        _ => (u32::from(chance < 3), u32::from(chance % 25 == 7)),
    };
    let site = match cover {
        Cover::Forest | Cover::Ledge => Site::Forest,
        Cover::Green => Site::Town,
        _ => Site::Open,
    };
    let grove = waves(x + 500, z + 900, 17);
    let unit = CELL_METRES as f32;
    let mut stand = |k: u32, bush: bool| {
        let own = hash(x.wrapping_mul(31) + k, z.wrapping_mul(17) + 7 * k);
        let part = |n: u32| ((own >> n) & 255) as f32 / 255.0;
        // Trees of one lot keep apart: each has its own part of it.
        let turn = k as f32 * if all { 1.257 } else { std::f32::consts::PI } + (seed & 7) as f32;
        let out_by = if trees > 1 { 5.0 } else { 0.0 };
        let (s, c) = turn.sin_cos();
        // Few stray farther, or a forest would show the grid.
        let loose = if all { 9.5 } else { 12.0 };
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
            Cover::Forest => 0.6 + 0.7 * part(16),
            Cover::Ledge => 0.4 + 0.3 * part(16),
            Cover::Green => 0.55 + 0.25 * part(16),
            _ => 0.7 + 0.4 * part(16),
        };
        let h = PLANTS.shape(plant).height * grown;
        // Slim ones of a forest stand in small groups.
        let wide = match cover {
            Cover::Forest if !bush => (0.34 * h).max(1.12 * flora::radius(plant, h)).min(6.2),
            _ => flora::radius(plant, h).min(5.0),
        };
        // Two for all cover the ground of all.
        let r = wide * if all || bush || trees < 3 { 1.0 } else { 1.45 };
        out.push(flora::stand(plant, terrain::point(cx, cz), h, r));
    };
    for k in 0..if all { trees } else { trees.min(FEW) } {
        stand(k, false);
    }
    if !all {
        return;
    }
    for k in 0..bushes {
        stand(k + 7, true);
    }
    // It stands in patches, most of them where nobody mows.
    let tufts = match cover {
        _ if !grass => 0,
        Cover::Meadow => (waves(x + 311, z + 77, 5) * 16.0 - 2.0).max(0.0) as u32,
        Cover::Edge => 4,
        _ => 0,
    };
    for k in 0..tufts {
        let own = hash(x.wrapping_mul(53) + k, z.wrapping_mul(29) + 11 * k);
        let part = |n: u32| ((own >> n) & 255) as f32 / 255.0;
        let [cx, cz] = [(x, 0), (z, 8)].map(|(v, n)| (v as f32 + part(n)) * unit);
        let h = 0.30 + 0.35 * part(16);
        let r = 1.0 + 0.9 * part(24);
        out.push(flora::stand(Plant::Tussock, terrain::point(cx, cz), h, r));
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
                town: &Town::default(),
            };
            let mut out = Vec::new();
            populate(&s, chunk, (false, false), ground, None, &mut out);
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
