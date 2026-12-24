//! A flat picture of a map with its relief and borders.
use game_core::grid::{CELLS_PER_SIDE, Cell};
use simulation::Relief;

type Ink = [f32; 3];

/// Colours by height in metres, for ground.
const GROUND: [(f32, Ink); 6] = [
    (0.0, [206.0, 194.0, 148.0]),
    (4.0, [136.0, 168.0, 96.0]),
    (60.0, [108.0, 148.0, 78.0]),
    (220.0, [146.0, 138.0, 90.0]),
    (450.0, [150.0, 128.0, 104.0]),
    (640.0, [214.0, 210.0, 206.0]),
];
const SHALLOW: Ink = [104.0, 178.0, 190.0];
const DEEP: Ink = [22.0, 62.0, 104.0];

fn mix(a: Ink, b: Ink, t: f32) -> Ink {
    [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t)
}

/// The map from above with so many points along a side, row by row from the
/// north-west. `tint` gives the colour of a country's land, by its number.
pub fn pixels(map: &Relief, side: usize, tint: &dyn Fn(u8) -> Option<Ink>) -> Vec<[u8; 3]> {
    let last = CELLS_PER_SIDE as usize - 1;
    let place = |k: usize| k * last / (side - 1).max(1);
    let index = |x: usize, z: usize| z.min(last) * Relief::SIDE + x.min(last);
    let height = |x: usize, z: usize| f32::from(map.heights()[index(x, z)]) * 0.1;
    let level = |x: usize, z: usize| f32::from(map.water()[index(x, z)]) * 0.1;
    let owner = |x: usize, z: usize| {
        map.owner(Cell::new(x.min(last) as u32, z.min(last) as u32).expect("inside"))
    };
    let near = (last / side).max(1);
    let mut out = Vec::with_capacity(side * side);
    for z in (0..side).map(place) {
        for x in (0..side).map(place) {
            let (own, water) = (height(x, z), level(x, z));
            let ink = if own < water {
                let deep = ((water - own) / 40.0).clamp(0.0, 1.0).sqrt();
                mix(SHALLOW, DEEP, deep)
            } else {
                let dx = height(x + near, z) - height(x.saturating_sub(near), z);
                let dz = height(x, z + near) - height(x, z.saturating_sub(near));
                let light = (0.92 + (dx + dz) * 0.022 / near as f32).clamp(0.46, 1.3);
                let k = GROUND.partition_point(|g| g.0 <= own);
                let k = k.clamp(1, GROUND.len() - 1);
                let (a, b) = (GROUND[k - 1], GROUND[k]);
                let t = ((own - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
                let ground = mix(a.1, b.1, t).map(|v| v * light);
                let whose = owner(x, z);
                let edge = [(near, 0), (0, near)];
                let edge = edge.iter().any(|&(a, b)| {
                    let beside = (x + a, z + b);
                    owner(beside.0, beside.1) != whose
                        && height(beside.0, beside.1) >= level(beside.0, beside.1)
                });
                match tint(whose) {
                    _ if edge => [246.0, 242.0, 226.0],
                    Some(own) => mix(ground, own.map(|v| v * light), 0.42),
                    None => ground,
                }
            };
            out.push(ink.map(|v| v.clamp(0.0, 255.0) as u8));
        }
    }
    out
}

/// The same as a file, at full size.
pub fn ppm(map: &Relief) -> Vec<u8> {
    let side = CELLS_PER_SIDE as usize;
    let mut out = format!("P6 {side} {side} 255\n").into_bytes();
    out.extend(pixels(map, side, &|_| None).into_flattened());
    out
}
