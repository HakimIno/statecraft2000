//! Street-scale buildings assembled once in local metres. Each design is a
//! single indexed mesh, including its balconies, glazing and roof furniture.
use super::{GLASS, ModelMesh, ModelVertex, PLAIN, centred, srgb};
use crate::camera::{Vec3, cross, normalize, sub};
use std::f32::consts::FRAC_PI_2;

pub(super) type Finish = (u32, f32);
/// Tinted like the kit walls but with modelled windows on all sides.
pub(super) const PLASTER: f32 = 3.;
pub(super) const ACCENT: f32 = 4.;
pub(super) const ROOF: f32 = 5.;
pub(super) const STUCCO: f32 = 6.;
/// Concrete detail in the finish's own colour, the same on every lot.
pub(super) const PAINTED: f32 = 8.;
const OFFICE_WALL: Finish = (0xffffff, STUCCO);
const WALL: Finish = (0xffffff, PLASTER);
pub(super) const IVORY: Finish = (0xeee8d9, PLAIN);
pub(super) const METAL: Finish = (0x414e54, PLAIN);
pub(super) const DECK: Finish = (0x858887, PLAIN);
const WOOD: Finish = (0xad6946, ACCENT);
const TILE: Finish = (0xba6040, ROOF);
const LEAVES: Finish = (0x72904c, PLAIN);
pub(super) const PANE: Finish = (0x49748a, GLASS);
const SEA: Finish = (0x39757c, PLAIN);

#[derive(Default)]
pub(super) struct Building {
    vertices: Vec<ModelVertex>,
    indices: Vec<u16>,
}

impl Building {
    pub(super) fn finish(self) -> Result<ModelMesh, String> {
        if self.vertices.len() > u16::MAX as usize + 1 {
            return Err("building exceeds index limit".into());
        }
        centred(self.vertices, self.indices)
    }

    fn face(&mut self, points: &[Vec3], (hex, class): Finish) {
        let normal = normalize(cross(sub(points[1], points[0]), sub(points[2], points[0])));
        let [r, g, b] = srgb(hex);
        let start = self.vertices.len();
        let end = start + points.len();
        // Project concrete in local metres, keeping the same texel density
        // on vertical facades, roof decks and recessed side walls.
        let textured = matches!(class, PLASTER | STUCCO | PAINTED)
            || (hex, class) == DECK
            || (hex, class) == IVORY;
        let layer = if textured { 0. } else { -1. };
        let axis = if normal[0].abs() > 0.8 {
            [0., 0., 1.]
        } else {
            [1., 0., 0.]
        };
        let t = normalize(cross(cross(normal, axis), normal));
        let bitangent = cross(normal, t);
        for &position in points {
            self.vertices.push(ModelVertex {
                position,
                normal,
                color: [r, g, b, class],
                uv_layer: [
                    crate::camera::dot(t, position) / 4.,
                    crate::camera::dot(bitangent, position) / 4.,
                    layer,
                ],
                tangent: [t[0], t[1], t[2], 1.],
            });
        }
        if end <= u16::MAX as usize + 1 {
            for i in start + 2..end {
                self.indices
                    .extend([start as u16, (i - 1) as u16, i as u16]);
            }
        }
    }

    /// Join two convex outlines in matching order. Caps face away from the slab.
    pub(super) fn loft(&mut self, bottom: &[Vec3], top: &[Vec3], finish: Finish) {
        for i in 0..bottom.len() {
            let j = (i + 1) % bottom.len();
            self.face(&[bottom[i], top[i], top[j], bottom[j]], finish);
        }
        self.face(bottom, finish);
        self.face(&top.iter().copied().rev().collect::<Vec<_>>(), finish);
    }

    pub(super) fn block(&mut self, [x, y, z]: Vec3, [w, h, d]: Vec3, finish: Finish) {
        let outline = |y| {
            [[1., 1.], [-1., 1.], [-1., -1.], [1., -1.]]
                .map(|[a, b]| [x + a * w * 0.5, y, z + b * d * 0.5])
        };
        self.loft(&outline(y - h * 0.5), &outline(y + h * 0.5), finish);
    }

    fn rounded(&mut self, y: f32, height: f32, radius: f32, finish: Finish) {
        let mut outline = Vec::new();
        for [i, x, z] in [
            [0., 4., 3.4],
            [1., -4., 3.4],
            [2., -4., -3.4],
            [3., 4., -3.4],
        ] {
            for step in 0..=5 {
                let (sin, cos) = ((i + step as f32 / 5.) * FRAC_PI_2).sin_cos();
                outline.push([x + radius * cos, y, z + radius * sin]);
            }
        }
        let top: Vec<_> = outline
            .iter()
            .map(|&[x, y, z]| [x, y + height, z])
            .collect();
        self.loft(&outline, &top, finish);
    }

    /// Front, rear and both returns. Offset each successive layer from the wall.
    fn windows(&mut self, [x, y, z]: Vec3, w: f32, d: f32, bays: u32) {
        for side in [false, true] {
            let (width, depth) = if side { (d, w) } else { (w, d) };
            let step = width / bays as f32;
            for sign in [-1., 1.] {
                for i in 0..bays {
                    let u = (i as f32 + 0.5) * step - width * 0.5;
                    let mut part = |dy, offset, a, b, c, finish| {
                        let v = sign * (depth * 0.5 + offset);
                        if side {
                            self.block([x + v, y + dy, z + u], [c, b, a], finish);
                        } else {
                            self.block([x + u, y + dy, z + v], [a, b, c], finish);
                        }
                    };
                    part(0., 0., step * 0.7, 2., 0.14, METAL);
                    part(0., 0.08, step * 0.65, 1.85, 0.04, PANE);
                    part(0., 0.11, 0.065, 1.87, 0.05, IVORY);
                    part(-1., 0.09, step * 0.77, 0.14, 0.32, IVORY);
                }
            }
        }
    }

    fn entry(&mut self, x: f32, z: f32, finish: Finish) {
        self.block([x, 1.36, z], [2.5, 2.72, 0.24], METAL);
        for s in [-1., 1.] {
            self.block([x + s * 0.56, 1.38, z + 0.12], [1.02, 2.45, 0.06], PANE);
            self.block([x + s * 1.65, 1.4, z + 1.18], [0.14, 2.8, 0.14], METAL);
        }
        self.block([x, 2.83, z + 0.68], [3.8, 0.18, 1.65], finish);
        self.block([x, 0.09, z + 0.72], [3.65, 0.18, 1.54], DECK);
    }

    pub(super) fn planter(&mut self, x: f32, y: f32, z: f32) {
        self.block([x, y + 0.24, z], [2.6, 0.48, 0.68], IVORY);
        for (dx, h) in [(-0.8, 0.46), (0., 0.66), (0.8, 0.5)] {
            let corners = [[1., 1.], [-1., 1.], [-1., -1.], [1., -1.]];
            let rim = corners.map(|[a, b]| [x + dx + a * 0.45, y + 0.49, z + b * 0.33]);
            let crown = corners.map(|[a, b]| [x + dx + a * 0.3, y + 0.49 + h, z + b * 0.23]);
            self.loft(&rim, &crown, LEAVES);
        }
    }

    pub(super) fn vents(&mut self, x: f32, y: f32, z: f32) {
        for i in [-1., 1.] {
            let x = x + i * 0.85;
            self.block([x, y + 0.42, z], [1.45, 0.84, 1.55], IVORY);
            self.block([x, y + 0.85, z], [1.12, 0.04, 1.2], METAL);
            for j in -2..=2 {
                self.block([x, y + 0.89, z + j as f32 * 0.21], [1.1, 0.05, 0.07], DECK);
            }
        }
    }
}

/// Paired three-storey houses with tiled hip roofs and shaded porches.
pub(super) fn villas() -> Result<ModelMesh, String> {
    let mut b = Building::default();
    for x in [-3.45, 3.45] {
        let z = if x < 0. { -0.7 } else { 0.7 };
        b.block([x, 4.5, z], [6.35, 9., 10.2], WALL);
        for y in [1.65, 4.65, 7.65] {
            b.windows([x, y, z], 6.35, 10.2, 2);
            b.block([x, y + 1.24, z], [6.52, 0.17, 10.47], IVORY);
        }
        b.entry(x, z + 5.1, WOOD);
        b.block([x, 9., z], [6.8, 0.25, 11.], METAL);
        let corners = [[1., 1.], [-1., 1.], [-1., -1.], [1., -1.]];
        // Overlapping courses taper to the ridge.
        for i in 0..10 {
            let ring = |t: f32| {
                corners.map(|[a, c]| {
                    [
                        x + a * (3.42 - 0.33 * t),
                        9.12 + t * 0.21,
                        z + c * (5.52 - 0.33 * t),
                    ]
                })
            };
            let t = i as f32;
            let lower = ring(t).map(|[x, y, z]| [x, y - 0.085, z]);
            b.loft(&lower, &ring(t + 1.), TILE);
        }
        b.block([x, 11.24, z], [0.36, 0.21, 4.65], WOOD);
        b.block([x - 1.4, 10.25, z - 2.], [0.68, 2.5, 0.8], IVORY);
        b.block([x - 1.4, 11.56, z - 2.], [0.81, 0.15, 0.93], METAL);
    }
    b.finish()
}

/// Five floors stepping back around south-facing planted terraces.
pub(super) fn garden() -> Result<ModelMesh, String> {
    let mut b = Building::default();
    for floor in 0..5 {
        let y = floor as f32 * 3.;
        let front = 5.3 - (floor / 2) as f32 * 2.45;
        let depth = front + 5.7;
        let z = front - depth * 0.5;
        b.block([0., y + 1.5, z], [11.6, 3., depth], WALL);
        b.windows([0., y + 1.55, z], 11.6, depth, 4);
        b.block([0., y + 2.98, z], [12.3, 0.23, depth + 0.75], IVORY);
        if floor > 0 {
            let edge = front + if floor % 2 == 0 { 2.5 } else { 1.25 };
            b.block(
                [0., y, (edge + front) * 0.5],
                [12., 0.2, edge - front + 0.32],
                IVORY,
            );
            b.block([0., y + 0.53, edge], [11.95, 0.86, 0.1], SEA);
            b.block([0., y + 1., edge], [12., 0.08, 0.15], METAL);
            for x in [-5.9, 5.9] {
                let mid = (edge + front) * 0.5;
                b.block([x, y + 0.53, mid], [0.1, 0.86, edge - front], SEA);
                b.block([x, y + 1., mid], [0.15, 0.08, edge - front], METAL);
            }
            for x in [-4.4, 4.4] {
                b.planter(x, y + 0.1, edge - 0.49);
            }
        }
    }
    b.entry(0., 5.3, WOOD);
    b.block([0., 15.11, -2.65], [11.67, 0.04, 6.06], DECK);
    b.block([-2.5, 15.83, -3.], [4.3, 1.65, 3.1], WOOD);
    b.block([-2.5, 16.7, -3.], [4.8, 0.2, 3.6], IVORY);
    b.vents(2.5, 15.13, -3.);
    b.finish()
}

/// Rounded corner apartments with wraparound balconies and a rooftop pergola.
pub(super) fn crescent() -> Result<ModelMesh, String> {
    let mut b = Building::default();
    for i in 0..7 {
        let y = i as f32 * 3.;
        b.rounded(y, 3., 1.32, PANE);
        for sign in [-1., 1.] {
            for j in -2..=2 {
                b.block(
                    [j as f32 * 1.9, y + 1.5, sign * 4.74],
                    [0.14, 3., 0.16],
                    IVORY,
                );
                b.block(
                    [sign * 5.34, y + 1.5, j as f32 * 1.6],
                    [0.16, 3., 0.14],
                    IVORY,
                );
            }
        }
        b.rounded(y + 2.82, 0.26, 2.68, IVORY);
        b.rounded(y + 3.08, 0.75, 2.47, SEA);
        b.rounded(y + 3.83, 0.09, 2.53, METAL);
    }
    b.block([-2.65, 10.57, 4.9], [2.2, 21.14, 0.86], WALL);
    b.block([2.65, 10.57, -4.9], [2.2, 21.14, 0.86], WOOD);
    b.entry(0., 4.72, IVORY);
    b.rounded(21.92, 0.06, 2.39, DECK);
    b.block([0., 22.93, -2.], [6., 1.9, 3.], WALL);
    for x in [-3., 3.] {
        for z in [0.5, 3.8] {
            b.block([x, 23.18, z], [0.18, 2.4, 0.18], METAL);
        }
        b.block([x, 24.38, 2.15], [0.2, 0.2, 3.9], METAL);
        b.planter(x, 21.98, 4.6);
    }
    for j in -6..=6 {
        b.block([j as f32 * 0.55, 24.48, 2.15], [0.3, 0.24, 4.2], WOOD);
    }
    b.finish()
}

/// Staggered residential wings joined by a narrow glazed stair tower.
pub(super) fn twin_tower() -> Result<ModelMesh, String> {
    let mut b = Building::default();
    for (x, z, floors) in [(-3.2, 1.1, 9), (3.2, -1.1, 6)] {
        let h = floors as f32 * 3.;
        b.block([x, h * 0.5, z], [6.4, h, 9.8], WALL);
        for i in 0..floors {
            let y = i as f32 * 3.;
            b.windows([x, y + 1.5, z], 6.4, 9.8, 3);
            b.block([x, y + 2.91, z + 5.46], [5.3, 0.22, 1.43], IVORY);
            b.block([x, y + 3.44, z + 6.01], [5.23, 0.84, 0.11], METAL);
            b.block([x, y + 3.91, z + 6.01], [5.3, 0.12, 0.14], WOOD);
        }
        for dx in [-2.57, 2.57] {
            b.block(
                [x + dx, h * 0.5 + 0.45, z + 5.48],
                [0.16, h + 0.9, 1.22],
                IVORY,
            );
        }
        b.block([x, h + 0.16, z], [6.75, 0.32, 10.16], IVORY);
        b.block([x, h + 0.35, z], [6.25, 0.08, 9.64], DECK);
        b.vents(x, h + 0.39, z);
        if floors == 6 {
            b.planter(x, h + 0.39, z + 3.95);
        }
    }
    b.block([-0.4, 14., 5.54], [1.7, 28., 1.8], WOOD);
    b.block([-0.4, 14., 6.46], [0.95, 27.25, 0.08], PANE);
    b.entry(3.2, 3.8, WOOD);
    b.finish()
}

/// Low commercial arcade with a shaded shopfront and masonry piers.
pub(super) fn arcade() -> Result<ModelMesh, String> {
    let mut b = Building::default();
    b.block([0., 3.35, 0.], [12., 6.7, 10.], OFFICE_WALL);
    b.windows([0., 5.2, 0.], 12., 10., 4);
    b.block([0., 1.68, 0.], [12.32, 3.36, 10.32], PANE);
    b.block([0., 3.43, 0.], [13.45, 0.22, 12.], METAL);
    for i in -2..=2 {
        b.block([i as f32 * 3., 3.4, 5.22], [0.35, 6.8, 0.6], WOOD);
        b.block([6.16, 3.4, i as f32 * 2.5], [0.45, 6.8, 0.32], WOOD);
        b.block([-6.16, 3.4, i as f32 * 2.5], [0.45, 6.8, 0.32], WOOD);
    }
    for x in [-4.5, -1.5, 1.5, 4.5] {
        b.block([x, 2.94, 5.84], [2.69, 0.25, 1.63], SEA);
        b.block([x, 2.75, 6.61], [2.69, 0.32, 0.12], SEA);
        b.block([x, 1.5, 5.18], [0.08, 3., 0.09], METAL);
    }
    b.block([0., 6.88, 0.], [12.92, 0.36, 11.25], IVORY);
    b.block([0., 7.09, 0.], [12.26, 0.1, 10.51], DECK);
    b.vents(2.5, 7.14, -2.);
    for x in [-3., 0., 3.] {
        b.planter(x, 7.14, 4.65);
    }
    b.finish()
}

/// Curtain-wall offices with projecting fins, a service core and a floating crown.
pub(super) fn office() -> Result<ModelMesh, String> {
    let mut b = Building::default();
    b.block([0., 10.5, 0.], [11.8, 21., 10.8], PANE);
    for s in [-1., 1.] {
        for i in -4..=4 {
            b.block([i as f32 * 1.45, 10.65, s * 5.6], [0.13, 21.3, 0.51], IVORY);
            b.block([s * 6.1, 10.65, i as f32 * 1.32], [0.52, 21.3, 0.13], IVORY);
        }
    }
    for i in 1..=7 {
        let y = i as f32 * 3.;
        b.block([0., y, 0.], [12.06, 0.51, 11.07], SEA);
        b.block([0., y + 0.21, 0.], [12.18, 0.13, 11.23], METAL);
    }
    b.block([-3.9, 11.6, -3.6], [4.9, 23.2, 4.7], OFFICE_WALL);
    b.block([0., 21.52, 0.], [13.52, 0.44, 12.65], IVORY);
    b.block([0., 21.79, 0.], [12.52, 0.12, 11.65], DECK);
    b.vents(2.7, 21.85, -2.);
    b.vents(2.7, 21.85, 0.);
    b.entry(0., 5.72, METAL);
    b.finish()
}
