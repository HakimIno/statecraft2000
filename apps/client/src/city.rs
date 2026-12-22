//! Street-scale details. Only the underlying structure has a parcel identity.
use crate::{
    scene::{Instance, Lane, Layer, VisualKey as K, boxed},
    terrain,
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

pub fn plaza(out: &mut Vec<Instance>, x: f32, z: f32) {
    out.push(boxed(
        [x, 0.0, z],
        [x + 16., 0.014, z + 16.],
        K::Paving,
        Layer::Opaque,
    ));
}

/// Trussed tower crane. The mast stands at the back corner of the project.
/// The jib is overhead scenery and never enlarges the selectable envelope.
pub fn crane(out: &mut Vec<Instance>, cx: f32, base: f32, cz: f32, top: f32) {
    let (x, z) = (cx - 6.97, cz - 6.97);
    let h = 24.;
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
        for i in 0..15 {
            let k = base + i as f32 * 1.6;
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

/// Gaps between cars and between walkers on each lane, in metres. Busier
/// chunks are denser. A gap never drops below one cell, so a lane cell
/// draws at most one car and one walker.
pub fn spacing(activity: usize) -> (u8, u8) {
    let cars = 220usize.saturating_sub(activity * 6 / 5).max(36);
    let walkers = 120usize.saturating_sub(activity).max(16);
    (cars as u8, walkers as u8)
}

/// Lane offsets from the road's centre line, in metres.
const CAR_LANE: f32 = 2.5;
const SIDEWALK: f32 = 6.6;
const ROAD_TOP: f32 = 0.06;

/// Car and walker slots of one road cell. Heights are above the ground: the
/// shader moves each slot along its lane and drapes it on the terrain.
pub fn movers(
    out: &mut Vec<Instance>,
    cx: f32,
    cz: f32,
    along_x: bool,
    walk: bool,
    gaps: (u8, u8),
) {
    let lanes = if along_x {
        [(Lane::East, 1.0), (Lane::West, -1.0)]
    } else {
        [(Lane::South, 1.0), (Lane::North, -1.0)]
    };
    // Turn a size given along the lane into world axes.
    let orient = |l: f32, h: f32, w: f32| if along_x { [l, h, w] } else { [w, h, l] };
    for (lane, sign) in lanes {
        // Keep to the right: east lanes run on the south side, south lanes on the west.
        let side = if along_x { sign } else { -sign };
        let at = |offset: f32, back: f32, y: f32| {
            if along_x {
                [cx - back * sign, y, cz + offset * side]
            } else {
                [cx + offset * side, y, cz - back * sign]
            }
        };
        let spacing = gaps.0;
        block(
            out,
            at(CAR_LANE, 0.0, ROAD_TOP + 0.72),
            orient(2.2, 0.5, 0.9),
            K::Car { lane, spacing },
        );
        block(
            out,
            at(CAR_LANE, 0.3, ROAD_TOP + 1.58),
            orient(1.2, 0.36, 0.8),
            K::CarCabin { lane, spacing },
        );
        if walk {
            let spacing = gaps.1;
            block(
                out,
                at(SIDEWALK, 0.0, ROAD_TOP + 0.74),
                orient(0.17, 0.74, 0.24),
                K::Walker { lane, spacing },
            );
            block(
                out,
                at(SIDEWALK, 0.0, ROAD_TOP + 1.62),
                [0.11, 0.13, 0.11],
                K::WalkerHead { lane, spacing },
            );
        }
    }
}

/// At street scale infer crossings from actual connected roads, including
/// the adjacent chunk. A sidewalk must not cut across a through lane.
/// `activity` sets how busy the chunk's streets look.
pub fn streets(out: &mut Vec<Instance>, plan: &simulation::LandUse, chunk: usize, activity: usize) {
    use game_core::grid::{CHUNK_SIDE, CellUse};
    let Some(data) = plan.chunk(chunk) else {
        return;
    };
    let gaps = spacing(activity);
    let (ox, oz) = crate::land::chunk_origin(chunk);
    for i in 0..CHUNK_SIDE * CHUNK_SIDE {
        if data.at(i as usize) != CellUse::Road {
            continue;
        }
        let (x, z) = (ox + i % CHUNK_SIDE, oz + i / CHUNK_SIDE);
        let mut mask = 0;
        for next in Cell::new(x, z).expect("inside chunk").neighbours() {
            if plan.at(next) == CellUse::Road {
                let (a, b) = next.coordinates();
                mask |= if a < x {
                    1
                } else if a > x {
                    2
                } else if b < z {
                    4
                } else {
                    8
                };
            }
        }
        let (cx, cz) = (x as f32 * 16. + 8., z as f32 * 16. + 8.);
        let (east_west, north_south) = (mask & 3 != 0, mask & 12 != 0);
        if east_west && north_south {
            block(out, [cx, 0.069, cz], [8., 0., 8.], K::Crossing(mask));
            // Traffic passes straight through. Walkers keep to the blocks.
            movers(out, cx, cz, true, false, gaps);
            movers(out, cx, cz, false, false, gaps);
            continue;
        }
        movers(out, cx, cz, !north_south, true, gaps);
        if (x + z).is_multiple_of(2) {
            if east_west {
                street_light(out, cx, cz - 6.2, true);
            } else {
                street_light(out, cx - 6.2, cz, false);
            }
        }
    }
}
