//! Street-scale details. Only the underlying structure has a parcel identity.
use crate::{
    bridgework, flora,
    models::Country,
    roads::{self, Furniture, Hop, Plot, Roads},
    scene::{Drawing, Inputs, Instance, Layer, VisualKey as K, Walker, cell_at},
    terrain, traffic, woods,
};
use game_core::grid::Cell;

fn block(out: &mut Vec<Instance>, center: [f32; 3], half: [f32; 3], key: K) {
    out.push(Instance {
        center,
        half,
        turn: 0.0,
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

/// The ground of a built lot, up to the middle of the road before it. The road
/// is drawn over it, so no strip of meadow shows between them.
pub fn lot(out: &mut Vec<Instance>, plot: Plot, lawn: bool) {
    let (key, y) = if lawn {
        (K::Lawn, 0.012)
    } else {
        (K::Paving, 0.02)
    };
    let [w, d] = plot.size.map(|s| s / 2.0);
    let (low, high) = ([-w, -d], [w, d + 7.0]);
    crate::scene::drape(out, (plot, [0.0, y]), low, high, key);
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

/// A street light at a point, reaching over the road: `turn` is the way there.
pub fn street_light(out: &mut Vec<Instance>, [x, y, z]: [f32; 3], turn: f32) {
    let start = out.len();
    block(out, [x, y + 2.85, z], [0.073, 2.85, 0.073], K::Steel);
    block(out, [x, y + 5.7, z + 0.74], [0.08, 0.07, 0.82], K::Steel);
    block(out, [x, y + 5.62, z + 1.48], [0.17, 0.10, 0.42], K::Lamp);
    crate::scene::turn(&mut out[start..], Plot::pad([x, z], turn));
}

/// Metres from one walker in a stream to the next, on average. Busier chunks are
/// denser.
pub fn spacing(activity: usize) -> u8 {
    120usize.saturating_sub(activity).max(Hop::LONGEST as usize) as u8
}

/// How busy the streets of a chunk look by the number of its structures: metres
/// between people, and the share of places with a vehicle.
pub fn bustle(structures: usize) -> (u8, u16) {
    (spacing(structures), traffic::busy(structures))
}

/// Traffic, lights and street trees along a chunk's roads. `country` tells what
/// drives there.
pub fn streets(
    out: &mut Drawing,
    roads: &Roads,
    place: &Inputs,
    country: impl Fn(Cell) -> Country,
) {
    // Busier blocks draw more traffic. Presentation only.
    let (spacing, busy) = bustle(place.standing().count());
    let local = roads.local(place.view().index);
    let sites = place.sites();
    for &(cell, passage) in &local.passages {
        for row in 0..passage.hop.lanes.min(4) {
            out.traffic.push(traffic::Slot {
                passage,
                country: country(cell),
                busy,
                row,
            });
        }
        if passage.sidewalk {
            out.walkers.push(Walker {
                hop: passage.hop,
                spacing,
            });
        }
    }
    for post in &local.posts {
        match post.what {
            Furniture::Light => {
                let at = terrain::point(post.at[0], post.at[1]);
                street_light(&mut out.instances, at, post.turn);
            }
            Furniture::Barrier => {
                let [x, z] = post.at;
                let half = roads::Posts::BARRIER * 0.5;
                let (s, c) = post.turn.sin_cos();
                let [a, b] = [-half, half].map(|d| terrain::height(x + s * d, z + c * d));
                out.instances.push(Instance {
                    center: [x, (a + b) * 0.5 + 0.42, z],
                    half: [0.16, 0.42, half + 0.02],
                    turn: post.turn,
                    key: bridgework::part(false, (b - a) / (2.0 * half)),
                    layer: Layer::Opaque,
                });
            }
            Furniture::Tree => {
                let h = 5.2 + (post.own % 7) as f32 * 0.25;
                // Large buildings may reach to the edge of the sidewalk.
                if sites.iter().any(|s| s.ground.covers(post.at, h * 0.2)) {
                    continue;
                }
                let [x, z] = post.at;
                let Some(cell) = cell_at(x, z) else { continue };
                // One kind lines the streets of a quarter.
                let (cx, cz) = cell.coordinates();
                let grove = woods::waves(cx + 300, cz + 700, 14);
                // The first streets of a town are green in its first winter.
                let (site, own) = if place.harbours().iter().any(|h| h.is_near(post.at)) {
                    (flora::Site::Shore, 0)
                } else {
                    (flora::Site::Street, post.own)
                };
                let plant = flora::tree(country(cell), site, grove, own);
                // Trimmed, so that it stays off the walls and the road.
                let r = flora::radius(plant, h).min(h * 0.33);
                let at = terrain::point(x, z);
                out.instances.push(flora::stand(plant, at, h, r));
            }
        }
    }
}
