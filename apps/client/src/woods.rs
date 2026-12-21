//! Cosmetic groves. No gameplay RNG, tree entities or occupancy changes.
use crate::{
    land::chunk_origin,
    scene::{Instance, Layer, Pickable, VisualKey},
    terrain,
};
use game_core::grid::{CELL_METRES, CELLS_PER_CHUNK, CHUNK_SIDE, Cell, CellUse};
use simulation::Snapshot;

fn hash(x: u32, z: u32) -> u32 {
    let a = x.wrapping_mul(0x85ebca6b) ^ z.wrapping_mul(0x9e3779b9);
    let b = (a ^ (a >> 16)).wrapping_mul(0x7feb352d);
    b ^ (b >> 15)
}

pub fn populate(
    snapshot: &Snapshot,
    chunk: usize,
    structures: &[Pickable],
    selected: Option<Cell>,
    out: &mut Vec<Instance>,
) {
    let mut occupied = [false; CELLS_PER_CHUNK];
    for p in structures {
        occupied[p.cell.chunk_address().1] = true;
    }
    let (ox, oz) = chunk_origin(chunk);
    let plan = snapshot.land_use().chunk(chunk);
    for (i, taken) in occupied.into_iter().enumerate() {
        if taken || plan.is_some_and(|p| p.at(i) != CellUse::Unzoned) {
            continue;
        }
        let x = ox + i as u32 % CHUNK_SIDE;
        let z = oz + i as u32 / CHUNK_SIDE;
        let seed = hash(x, z);
        let cell = Cell::new(x, z).expect("visible chunk");
        if Some(cell) == selected {
            continue;
        }
        // Coarse patches break up the canopy, with more cover on the high ground.
        let unit = CELL_METRES as f32;
        let level = terrain::height(x as f32 * unit, z as f32 * unit);
        let patch = (hash(x / 6, z / 6) & 63) + (hash(x / 3, z / 3) & 63);
        let bank = !snapshot.map().land(cell).buildable && z % 500 >= 490;
        let density = if bank {
            100
        } else {
            (patch + (level * 0.06) as u32).saturating_sub(53)
        };
        if seed % 100 >= density {
            continue;
        }
        let offset = |n: u32| 4.0 + ((seed >> n) & 255) as f32 / 32.0;
        let (cx, cz) = (x as f32 * unit + offset(8), z as f32 * unit + offset(16));
        // Leave room for the rippled edge of the channel in boxes.wgsl.
        if bank {
            let bend =
                20.0 * (cx * 0.008).sin() + 8.0 * (cx * 0.021).sin() + 4.0 * (cx * 0.031).sin();
            if (cz % 8000.0 - 7920.0 - bend).abs() < 49.0 {
                continue;
            }
        }
        let palm = bank && seed % 5 < 3;
        let h = if palm { 10.5 } else { 6. } + (seed >> 24) as f32 / 32.0;
        let r = (h * 0.38).min(4.0);
        out.push(Instance {
            center: terrain::point(cx, cz),
            half: [r, h, r],
            key: if palm {
                VisualKey::Palm
            } else {
                VisualKey::Tree
            },
            layer: Layer::Opaque,
        });
        if bank {
            // Keep the smaller understorey in the same unoccupied parcel.
            for j in 0..3 {
                let theta = (seed % 100) as f32 + j as f32 * 2.4;
                let (s, c) = theta.sin_cos();
                let radius = 1.0 + 0.6 * c.abs();
                out.push(Instance {
                    center: terrain::point(cx + s * 2.2, cz + c * 2.2),
                    half: [radius, radius * (1.45 + 0.55 * s), radius],
                    key: VisualKey::Tree,
                    layer: Layer::Opaque,
                });
            }
        }
        out.push(Instance {
            center: [cx + h * 0.25, 0.045, cz - h * 0.15],
            half: [r * 1.6, 0.0, r * 1.3],
            key: VisualKey::TreeShadow,
            layer: Layer::Overlay,
        });
    }
}
