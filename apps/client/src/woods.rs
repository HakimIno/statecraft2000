//! Cosmetic groves. No gameplay RNG, tree entities or occupancy changes.
use crate::{
    buildings::Placed,
    land::chunk_origin,
    roads::{Plot, Roads},
    scene::{Instance, Layer, VisualKey},
    terrain,
};
use game_core::grid::{CELL_METRES, CELLS_PER_CHUNK, CHUNK_SIDE, Cell, CellUse};
use simulation::Snapshot;

fn hash(x: u32, z: u32) -> u32 {
    let a = x.wrapping_mul(0x85ebca6b) ^ z.wrapping_mul(0x9e3779b9);
    let b = (a ^ (a >> 16)).wrapping_mul(0x7feb352d);
    b ^ (b >> 15)
}

/// Smooth noise from 0 to 1 that changes over `step` cells.
fn waves(x: u32, z: u32, step: u32) -> f32 {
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
    let plan = snapshot.land_use().chunk(chunk);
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
        if lot == Lot::Taken || plan.is_some_and(|p| p.at(i) != CellUse::Unzoned) {
            continue;
        }
        let x = ox + i as u32 % CHUNK_SIDE;
        let z = oz + i as u32 / CHUNK_SIDE;
        let seed = hash(x, z);
        let cell = Cell::new(x, z).expect("visible chunk");
        if Some(cell) == selected {
            continue;
        }
        // Forests follow broad waves and grow denser on the high ground, up to
        // the line where it is too cold for them.
        let unit = CELL_METRES as f32;
        let middle = [x, z].map(|v| (v as f32 + 0.5) * unit);
        let level = terrain::height(middle[0], middle[1]);
        let dry = terrain::freeboard(middle[0], middle[1]);
        let cold = 250.0 + 70.0 * waves(x, z, 9);
        let wood = 0.50 * waves(x, z, 26)
            + 0.32 * waves(x, z, 11)
            + 0.18 * waves(x, z, 4)
            + (level * 0.0011).clamp(0.0, 0.2);
        let cover = if dry < 0.8 || level > cold {
            continue;
        } else if dry < SHORE {
            Cover::Bank
        } else if lot == Lot::Town {
            Cover::Green
        } else if wood > 0.575 {
            Cover::Forest
        } else if wood > 0.525 {
            Cover::Edge
        } else {
            Cover::Meadow
        };
        if cover != Cover::Bank {
            grow(out, [x, z], cover, seed, all);
            continue;
        }
        // Beaches stay open but for a few palms in the warm south, and
        // thicket elsewhere.
        if seed % 100 >= 34 {
            continue;
        }
        let offset = |n: u32| 4.0 + ((seed >> n) & 255) as f32 / 32.0;
        let (cx, cz) = (x as f32 * unit + offset(8), z as f32 * unit + offset(16));
        if terrain::freeboard(cx, cz) < 0.8 {
            continue;
        }
        let warm = z > WARM;
        let h =
            if warm { 8.5 } else { 1.0 } + (seed >> 24) as f32 / if warm { 40.0 } else { 160.0 };
        let r = if warm { (h * 0.38).min(4.0) } else { h * 0.95 };
        out.push(Instance {
            center: terrain::point(cx, cz),
            half: [r, h, r],
            turn: 0.0,
            key: if warm {
                VisualKey::Palm
            } else {
                VisualKey::Tree
            },
            layer: Layer::Opaque,
        });
    }
    thin(out, first, roads, &built, sites);
}

/// Take out what would grow on a road or on a built lot.
fn thin(out: &mut Vec<Instance>, first: usize, roads: &Roads, built: &[Plot], sites: &[Placed]) {
    // Few lots lie near a tree, so they are looked up from west to east.
    let mut built = built.to_vec();
    built.sort_unstable_by(|a, b| a.at[0].total_cmp(&b.at[0]));
    let mut at = first;
    while at < out.len() {
        let ([x, _, z], [r, ..]) = (out[at].center, out[at].half);
        let half = 7.6 + 0.3 * r;
        // The corner of a turned lot reaches farthest.
        let reach = half * 1.5;
        let start = built.partition_point(|p| p.at[0] < x - reach);
        let mut near = built[start..].iter().take_while(|p| p.at[0] <= x + reach);
        let on_lot = |p: &Plot| p.covers([x, z], half);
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
fn grow(out: &mut Vec<Instance>, [x, z]: [u32; 2], cover: Cover, seed: u32, all: bool) {
    let chance = seed % 100;
    let (trees, bushes) = match cover {
        Cover::Forest => (3, u32::from(chance < 30)),
        Cover::Edge => (u32::from(chance < 62), 1 + chance % 3),
        Cover::Green => (u32::from(chance < 46) + u32::from(chance < 14), chance % 4),
        _ => (u32::from(chance < 3), u32::from(chance % 25 == 7)),
    };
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
        let (h, r) = if bush {
            let r = 0.8 + 0.9 * part(16);
            (r * 1.15, r)
        } else {
            let tall = match cover {
                Cover::Forest => 7.0 + 5.5 * part(16),
                Cover::Green => 4.6 + 3.0 * part(16),
                _ => 6.0 + 5.0 * part(16),
            };
            (tall, (tall * (0.33 + 0.08 * part(4))).min(4.4))
        };
        // One for all covers the ground of three.
        let wide = if all || bush || trees < 2 { 1.0 } else { 1.7 };
        out.push(Instance {
            center: terrain::point(cx, cz),
            half: [r * wide, h, r * wide],
            turn: 0.0,
            key: VisualKey::Tree,
            layer: Layer::Opaque,
        });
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
