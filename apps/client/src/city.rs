//! Street-scale details. Only the underlying structure has a parcel identity.
use crate::{
    models::Country,
    roads::{Hop, Streams},
    scene::{Instance, Layer, VisualKey as K, boxed},
    terrain, traffic,
};
use game_core::grid::Cell;

fn block(out: &mut Vec<Instance>, center: [f32; 3], half: [f32; 3], key: K) {
    out.push(Instance {
        center,
        half,
        key,
        layer: Layer::Opaque,
    });
}

/// Each parcel keeps one shell at all scales. Setbacks, balconies and the
/// utility room vary with its address and stay within the 16 m lot.
pub fn building(out: &mut Vec<Instance>, cell: Cell, shell: Instance, detailed: bool) {
    let (x, z) = cell.coordinates();
    let id = x.wrapping_mul(73_856_093) ^ z.wrapping_mul(19_349_663);
    let [cx, h, cz] = shell.center;
    let w = 5.15 + (id % 5) as f32 * 0.31;
    let d = 5.35 + ((id >> 5) % 4) as f32 * 0.31;
    out.push(Instance {
        half: [w, h, d],
        ..shell
    });
    if !detailed {
        return;
    }
    let top = h * 2.;
    // Concrete roof parapets, a stair penthouse and mechanical equipment.
    for sign in [-1., 1.] {
        block(
            out,
            [cx, top + 0.19, cz + sign * (d - 0.11)],
            [w, 0.19, 0.11],
            K::Limestone,
        );
        block(
            out,
            [cx + sign * (w - 0.11), top + 0.19, cz],
            [0.11, 0.19, d - 0.22],
            K::Limestone,
        );
    }
    let sx = cx + (id % 7) as f32 - 3.;
    let sz = cz + (id % 3) as f32 - 2.;
    block(out, [sx, top + 0.82, sz], [1.55, 0.82, 1.2], K::Frame);
    block(out, [sx, top + 1.72, sz], [1.69, 0.09, 1.34], K::Limestone);
    for j in 0..=id % 3 {
        let x = cx - 3.4 + j as f32 * 1.6;
        block(out, [x, top + 0.4, cz + 2.9], [0.59, 0.4, 0.64], K::Frame);
        block(
            out,
            [x, top + 0.815, cz + 2.9],
            [0.42, 0.02, 0.48],
            K::Steel,
        );
    }
    // Two projecting bays. The glass line is recessed behind the balcony.
    let residential = shell.key == K::Apartment;
    for east in [true, false] {
        let (along, depth) = if east { (d, w) } else { (w, d) };
        let mut face = |u, y, v, a, b, c, key| {
            let (point, half) = if east {
                ([cx + depth + v, y, cz + u], [c, b, a])
            } else {
                ([cx + u, y, cz + depth + v], [a, b, c])
            };
            block(out, point, half, key);
        };
        let bay = if id & 1 == 0 {
            -along * 0.48
        } else {
            along * 0.48
        };
        if residential || id % 3 == 0 {
            for floor in 1..(top / 3.) as u32 {
                let y = floor as f32 * 3.;
                face(bay, y, 0.54, 2.35, 0.12, 0.56, K::Limestone);
                face(bay, y + 0.56, 1.02, 2.27, 0.45, 0.065, K::Balcony);
                face(bay, y + 1.05, 1.02, 2.31, 0.045, 0.08, K::Steel);
            }
        } else {
            for j in [-1., 0., 1.] {
                face(j * along * 0.66, h, 0.12, 0.16, h, 0.13, K::Limestone);
            }
        }
        face(0., 2.86, 0.52, along * 0.75, 0.13, 0.54, K::Steel);
    }
}

fn patch(out: &mut Vec<Instance>, [x0, z0]: [f32; 2], [x1, z1]: [f32; 2], y: f32, key: K) {
    out.push(boxed([x0, 0.0, z0], [x1, y, z1], key, Layer::Overlay));
}

/// The ground of a built lot, up to the middle of the roads beside it. The
/// road is drawn over it, so no strip of meadow shows between them. `roads`
/// lists the sides by facing: south, east, north, west.
pub fn lot(out: &mut Vec<Instance>, cx: f32, cz: f32, roads: [bool; 4], lawn: bool) {
    let [s, e, n, w] = roads.map(|r| if r { 16. } else { 8. });
    let (key, y) = if lawn {
        (K::Lawn, 0.012)
    } else {
        (K::Paving, 0.02)
    };
    patch(out, [cx - w, cz - n], [cx + e, cz + s], y, key);
}

/// Trussed tower crane. The mast stands at the back corner of the project.
/// The jib is overhead scenery and never enlarges the selectable envelope.
/// `top` is what stands so far, and `planned` the height of the finished frame:
/// the mast clears it from the first day.
pub fn crane(out: &mut Vec<Instance>, [cx, base, cz]: [f32; 3], top: f32, planned: f32) {
    let (x, z) = (cx - 6.97, cz - 6.97);
    const SECTION: f32 = 1.6;
    let sections = ((planned.max(top) + 6.8) / SECTION).ceil().max(15.) as u32;
    let h = sections as f32 * SECTION;
    let y = base + h;
    block(out, [x, base + 0.4, z], [0.96, 0.4, 0.96], K::Foundation);
    for a in [-0.72, 0.72] {
        for b in [-0.72, 0.72] {
            block(
                out,
                [x + a, base + h / 2., z + b],
                [0.086, h / 2., 0.086],
                K::Crane,
            );
        }
        for i in 0..sections {
            let k = base + i as f32 * SECTION;
            let up = i % 2 == 0;
            block(
                out,
                [x, k + 0.8, z + a],
                [0.72, 0.06, 0.06],
                K::Brace { up, east: true },
            );
            block(
                out,
                [x + a, k + 0.8, z],
                [0.06, 0.06, 0.72],
                K::Brace { up, east: false },
            );
            block(out, [x, k, z + a], [0.78, 0.05, 0.05], K::Crane);
            block(out, [x + a, k, z], [0.05, 0.05, 0.78], K::Crane);
        }
    }
    block(out, [x, y, z], [1.15, 0.34, 1.15], K::Steel);
    block(
        out,
        [x + 1.24, y - 0.51, z],
        [0.7, 0.92, 0.78],
        K::Limestone,
    );
    block(out, [x + 1.29, y - 0.28, z], [0.72, 0.53, 0.8], K::Balcony);
    // Jib and short counterweight arm.
    for a in [-0.53, 0.53] {
        for b in [0.48, 2.08] {
            block(out, [x + 5.6, y + b, z + a], [12.8, 0.08, 0.08], K::Crane);
        }
        for i in 0..16 {
            block(
                out,
                [x - 6.4 + i as f32 * 1.6, y + 1.28, z + a],
                [0.8, 0.055, 0.055],
                K::Brace {
                    up: i % 2 == 0,
                    east: true,
                },
            );
        }
    }
    block(
        out,
        [x - 5.84, y + 0.36, z],
        [1.17, 0.95, 0.89],
        K::Foundation,
    );
    let drop = h - top - 2.;
    for dz in [-0.16, 0.16] {
        block(
            out,
            [x + 12., y - drop / 2. + 0.46, z + dz],
            [0.027, drop / 2., 0.027],
            K::Steel,
        );
    }
    block(
        out,
        [x + 12., y - drop + 0.25, z],
        [0.29, 0.34, 0.24],
        K::Scaffold,
    );
}

pub fn street_light(out: &mut Vec<Instance>, x: f32, z: f32, along_x: bool) {
    let y = terrain::height(x, z);
    block(out, [x, y + 2.85, z], [0.073, 2.85, 0.073], K::Steel);
    let (dx, dz) = if along_x { (0., 0.74) } else { (0.74, 0.) };
    block(
        out,
        [x + dx, y + 5.7, z + dz],
        [dx + 0.08, 0.07, dz + 0.08],
        K::Steel,
    );
    block(
        out,
        [x + dx * 2., y + 5.62, z + dz * 2.],
        [0.17 + dx * 0.34, 0.10, 0.17 + dz * 0.34],
        K::Limestone,
    );
}

/// The gap between walkers in a stream, in metres. Busier chunks are denser.
/// A gap never drops below one cell, so a road cell draws at most one walker
/// per stream.
pub fn spacing(activity: usize) -> u8 {
    120usize.saturating_sub(activity).max(16) as u8
}

/// Where the sidewalk's outer half lies, for lights and street trees.
const KERB: f32 = 4.9;
/// The far edge of the sidewalk, where trees leave room to walk.
const VERGE: f32 = 5.4;
const ROAD_TOP: f32 = 0.06;

/// One walker slot of a stream through a road cell. The shader moves whoever is
/// in it along the road and drapes them on the terrain.
fn walker(out: &mut Vec<Instance>, [cx, cz]: [f32; 2], hop: Hop, spacing: u8) {
    block(
        out,
        [cx, ROAD_TOP + 0.9, cz],
        [0.3, 0.9, 0.3],
        K::Walker { hop, spacing },
    );
}

/// Traffic, lights and street trees along a chunk's road cells. `activity`
/// sets how busy the streets look, and `country` tells what drives there.
pub fn streets(
    out: &mut Vec<Instance>,
    vehicles: &mut Vec<traffic::Slot>,
    plan: &[Instance],
    streams: &Streams,
    activity: usize,
    country: impl Fn(Cell) -> Country,
) {
    let gap = spacing(activity);
    let busy = traffic::busy(activity);
    for road in plan {
        let K::Road(shape) = road.key else { continue };
        let [cx, _, cz] = road.center;
        let cell = crate::scene::cell_at(cx, cz).expect("roads lie on the map");
        for &hop in streams.at(cell) {
            let [before, after] = streams.around(cell, hop);
            vehicles.push(traffic::Slot {
                center: [cx, cz],
                hop,
                before,
                after,
                country: country(cell),
                busy,
            });
            if !shape.country {
                walker(out, [cx, cz], hop, gap);
            }
        }
        let Some(along_x) = shape.straight().filter(|_| !shape.country) else {
            continue;
        };
        let (x, z) = cell.coordinates();
        if (x + z).is_multiple_of(2) {
            let (dx, dz) = if along_x { (0., -KERB) } else { (-KERB, 0.) };
            street_light(out, cx + dx, cz + dz, along_x);
        }
        // An avenue on both sides, with a gap here and there.
        for k in 0..4_u32 {
            let own = x.wrapping_mul(0x9e37_79b9) ^ z.wrapping_mul(0x85eb_ca6b) ^ (k * 0x2c1b);
            let own = (own ^ (own >> 13)).wrapping_mul(0x2c1b_3c6d) >> 12;
            if own % 6 == 0 {
                continue;
            }
            let along = if k & 1 == 0 { -4.0 } else { 4.0 };
            let across = if k & 2 == 0 { -VERGE } else { VERGE };
            let (dx, dz) = if along_x {
                (along, across)
            } else {
                (across, along)
            };
            let h = 4.6 + (own % 7) as f32 * 0.25;
            out.push(Instance {
                center: terrain::point(cx + dx, cz + dz),
                half: [h * 0.29, h, h * 0.29],
                key: K::Tree,
                layer: Layer::Opaque,
            });
        }
    }
}
