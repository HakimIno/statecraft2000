//! Cosmetic groves. No gameplay RNG, tree entities or occupancy changes.
use crate::{
    buildings::Placed,
    flora::{self, Site},
    harbour::Harbour,
    land::chunk_origin,
    models::Country,
    plants::{PLANTS, Plant},
    render::meadow,
    roads::{Plot, Roads},
    scene::{Instance, Layer, VisualKey},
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

/// Metres from the walls of a quay up to which the ground is another. Matches
/// `at_foot` in `render/land.wgsl`.
const WALL: f32 = 7.0;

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
const FEW: u32 = 3;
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
    /// Their walls stand in the grass.
    pub harbours: &'a [Harbour],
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
        harbours,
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
    let mut meadows = Vec::new();
    // Grass grows up to the walls of a quay, on cells that are partly its own.
    let by_wall = |cell: Cell| {
        const HALF: f32 = CELL_METRES as f32 / 2.0;
        let (x, z) = crate::scene::cell_origin(cell);
        let middle = [x + HALF, z + HALF];
        let near = |h: &Harbour| h.beside(middle).abs() < WALL + HALF * std::f32::consts::SQRT_2;
        harbours.iter().any(near) && terrain::freeboard(middle[0], middle[1]) > 0.0
    };
    for (i, &lot) in lots.iter().enumerate() {
        let cell = Cell::from_address(chunk, i);
        if grass && harbours.iter().any(|h| h.holds(cell)) && by_wall(cell) {
            meadows.push(cell);
        }
        if lot == Lot::Taken || land.at(Cell::from_address(chunk, i)) != CellUse::Unzoned {
            continue;
        }
        let x = ox + i as u32 % CHUNK_SIDE;
        let z = oz + i as u32 / CHUNK_SIDE;
        let seed = hash(x, z);
        let cell = Cell::new(x, z).expect("visible chunk");
        if town.is_paved(cell) {
            continue;
        }
        // Only grass stands on the chosen lot.
        let chosen = Some(cell) == selected;
        if lot == Lot::Open && !chosen {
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
            let close = ((wood - EDGE) / (FOREST - EDGE)).clamp(0.0, 1.0);
            if !chosen {
                grow(out, [x, z], (country, cover, close), seed, all);
            }
            if grass && cover != Cover::Ledge && (town.is_wild(cell) || by_wall(cell)) {
                meadows.push(cell);
            }
            continue;
        }
        if grass && by_wall(cell) {
            meadows.push(cell);
        }
        // Beaches stay open but for a few palms in the warm south. Elsewhere
        // grass grows in the wind, with a willow or a pine here and there.
        if chosen || seed % 100 >= 34 {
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
    // Trees of a wood stray over the edges of their lots, though not to where
    // nothing grows.
    let bare = |x: f32, z: f32| {
        crate::scene::cell_at(x, z).is_some_and(|c| Some(c) == selected || town.is_paved(c))
    };
    thin(out, first, bare, roads, &built, sites);
    if all {
        for (at, number) in harbours.iter().flat_map(Harbour::verge) {
            let here = crate::scene::cell_at(at[0], at[1])
                .is_some_and(|c| c.chunk_address().0 == chunk && Some(c) != selected);
            if here
                && terrain::freeboard(at[0], at[1]) > 1.7
                && roads.free(at[0], at[1], 1.2)
                && !built.iter().any(|b| b.covers(at, 1.0))
            {
                out.extend(weed(at, number));
            }
        }
    }
    let hanging = roads.hanging(chunk);
    if !hanging.is_empty() {
        below(out, first, &hanging);
    }
    for cell in meadows {
        let (x, z) = cell.coordinates();
        // Few cells have anything on or beside them, and those take longer.
        let middle = [x, z].map(|v| (v as f32 + 0.5) * CELL_METRES as f32);
        let reach = CELL_METRES as f32 * 0.75;
        let near = |p: &&Plot| {
            let away = [0, 1].map(|a| (p.at[a] - middle[a]).abs());
            away[0].max(away[1]) < p.reach() + reach
        };
        let built: Vec<&Plot> = built.iter().filter(near).collect();
        let own = |s: &&Placed| s.ground.covers(middle, reach);
        let sites: Vec<&Placed> = sites.iter().filter(own).collect();
        let open = built.is_empty() && sites.is_empty() && roads.free(middle[0], middle[1], reach);
        sow(out, [x, z], |p| {
            open || roads.free(p[0], p[1], 1.3)
                && !built.iter().any(|b| b.covers(p, 0.8))
                && !sites.iter().any(|s| s.ground.covers(p, 0.8))
        });
    }
}

/// What came up or was left at the foot of a wall. Most places stay bare.
fn weed([x, z]: [f32; 2], number: u32) -> Option<Instance> {
    let much = ((number >> 24) & 255) as f32 / 255.0;
    let (plant, least, more) = match (number >> 16) % 100 {
        0..=21 => (Plant::SilverGrass, 0.40, 0.45),
        22..=24 => (Plant::Fern, 0.20, 0.12),
        25..=32 => (Plant::Daisies, 0.20, 0.14),
        33..=52 => (Plant::Stones, 0.10, 0.16),
        53..=56 => (Plant::Bush, 0.40, 0.35),
        _ => return None,
    };
    let height = least + more * much;
    let radius = flora::radius(plant, height);
    Some(flora::stand(plant, terrain::point(x, z), height, radius))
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

/// Take out what would grow on a road, on a built lot or where the ground is `bare`.
fn thin(
    out: &mut Vec<Instance>,
    first: usize,
    bare: impl Fn(f32, f32) -> bool,
    roads: &Roads,
    built: &[Plot],
    sites: &[Placed],
) {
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
        if open && !bare(x, z) && roads.free(x, z, 0.5 * r) {
            at += 1;
        } else {
            out.swap_remove(at);
        }
    }
}

/// Take out what would grow through a road that [hangs](Roads::hanging) there.
fn below(out: &mut Vec<Instance>, first: usize, hanging: &[([f32; 2], f32, f32)]) {
    let widest = hanging.iter().map(|p| p.1).fold(0.0, f32::max);
    let mut at = first;
    while at < out.len() {
        let ([x, y, z], [r, h, _]) = (out[at].center, out[at].half);
        let reach = widest + r;
        let start = hanging.partition_point(|p| p.0[0] < x - reach);
        let mut near = hanging[start..].iter().take_while(|p| p.0[0] <= x + reach);
        let meets = |&([a, b], half, free): &([f32; 2], f32, f32)| {
            y + h > free && (x - a).hypot(z - b) < half + 0.8 * r
        };
        if near.any(meets) {
            out.swap_remove(at);
        } else {
            at += 1;
        }
    }
}

/// The trees and bushes of one lot away from the water. `close` runs from 0 where
/// the first trees of a wood stand to 1 where their crowns join.
fn grow(
    out: &mut Vec<Instance>,
    [x, z]: [u32; 2],
    (country, cover, close): (Country, Cover, f32),
    seed: u32,
    all: bool,
) {
    let chance = seed % 100;
    // What stands together comes in groups, and so does what grows on open land.
    let group = waves(x + 40, z + 210, 3);
    let (trees, bushes) = match cover {
        Cover::Forest => (6, 1 + u32::from(chance < 45)),
        Cover::Ledge => (u32::from(chance < 12), 1),
        // The edge of a forest breaks up, with brush before it.
        Cover::Edge => {
            let few = (close * 6.5 + 7.0 * (group - 0.5) + 0.02 * chance as f32).max(0.0);
            (few.min(5.0) as u32, 1 + u32::from(group > 0.42))
        }
        Cover::Green => (u32::from(chance < 46) + u32::from(chance < 14), chance % 4),
        _ => (
            u32::from(chance < 2 || chance < 16 && group > 0.72),
            u32::from(chance % 25 < 9 && group > 0.68),
        ),
    };
    let site = match cover {
        Cover::Forest | Cover::Ledge => Site::Forest,
        Cover::Edge if close > 0.4 => Site::Forest,
        Cover::Green => Site::Town,
        _ => Site::Open,
    };
    let grove = waves(x + 500, z + 900, 17);
    let unit = CELL_METRES as f32;
    let drawn = if all { trees } else { trees.min(FEW) };
    let mut stand = |k: u32, bush: bool| {
        let own = hash(x.wrapping_mul(31) + k, z.wrapping_mul(17) + 7 * k);
        let part = |n: u32| ((own >> n) & 255) as f32 / 255.0;
        // Trees of one lot keep apart: one in the middle, and the others around it.
        let ring = drawn.max(2) - 1;
        let turn = k as f32 * std::f32::consts::TAU / ring as f32 + (seed & 7) as f32;
        let out_by = match k {
            _ if trees < 2 => 0.0,
            0 if drawn > 3 => 0.0,
            _ if bush => 4.0,
            _ => 6.6,
        };
        let (s, c) = turn.sin_cos();
        // Few stray farther, or a forest would show the grid.
        let loose = if all { 8.5 } else { 11.0 };
        let at = |a: u32, way: f32, n: u32| {
            (a as f32 + 0.5) * unit + way * out_by + (part(n) - 0.5) * loose
        };
        let (cx, cz) = (at(x, c, 0), at(z, s, 8));
        let wild = cover != Cover::Green;
        let plant = match (bush, wild) {
            (true, true) => flora::brush(country, own),
            (true, false) => flora::shrub(country, site, own),
            _ => flora::tree(country, site, grove, own),
        };
        // As a share of its full size. A wood holds many young trees and a few old
        // ones, which look out over the rest.
        let old = part(16) * part(16);
        let grown = match cover {
            _ if bush => 0.70 + 0.55 * part(16),
            Cover::Forest => 0.72 + 0.72 * old,
            Cover::Edge => 0.48 + 0.34 * close + 0.45 * old,
            Cover::Ledge => 0.4 + 0.3 * part(16),
            Cover::Green => 0.55 + 0.25 * part(16),
            _ => 0.7 + 0.4 * part(16),
        };
        let h = PLANTS.shape(plant).height * grown;
        // Slim ones of a forest stand in small groups.
        let wide = match cover {
            Cover::Forest if !bush => (0.36 * h).max(1.16 * flora::radius(plant, h)).min(6.8),
            _ => flora::radius(plant, h).min(5.2),
        };
        // A few for all cover the ground of all.
        let r = wide
            * if all || bush || trees <= FEW {
                1.0
            } else {
                1.34
            };
        out.push(flora::stand(plant, terrain::point(cx, cz), h, r));
    };
    for k in 0..drawn {
        stand(k, false);
    }
    if !all {
        return;
    }
    for k in 0..bushes {
        stand(k + 7, true);
    }
}

/// Long grass on one cell, a square at a time. A square leaves out the parts where
/// `free` finds no room. How high it stands is up to the shader, which knows where
/// somebody mows.
fn sow(out: &mut Vec<Instance>, [x, z]: [u32; 2], free: impl Fn([f32; 2]) -> bool) {
    const SIDE: f32 = meadow::SIDE;
    const PARTS: usize = meadow::PARTS as usize;
    const PART: f32 = SIDE / PARTS as f32;
    let unit = CELL_METRES as f32;
    let count = (unit / SIDE) as u32;
    for (i, k) in (0..count).flat_map(|k| (0..count).map(move |i| (i, k))) {
        let [west, north] = [(x, i), (z, k)].map(|(v, n)| v as f32 * unit + n as f32 * SIDE);
        let middle = |n: usize, from: f32| from + (n as f32 + 0.5) * PART;
        let parts = (0..PARTS * PARTS)
            .filter(|n| free([middle(n % PARTS, west), middle(n / PARTS, north)]))
            .fold(0_u16, |all, n| all | 1 << n);
        if parts == 0 {
            continue;
        }
        let ends = [[0.0, 0.0], [SIDE, 0.0], [0.0, SIDE], [SIDE, SIDE]]
            .map(|[a, b]| terrain::height(west + a, north + b));
        let low = ends.into_iter().fold(f32::INFINITY, f32::min);
        let high = ends.into_iter().fold(f32::NEG_INFINITY, f32::max) + meadow::TALLEST;
        out.push(Instance {
            center: [west + SIDE / 2.0, (low + high) / 2.0, north + SIDE / 2.0],
            half: [SIDE / 2.0, (high - low) / 2.0, SIDE / 2.0],
            turn: 0.0,
            key: VisualKey::Meadow { parts },
            layer: Layer::Opaque,
        });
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
                harbours: &[],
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
