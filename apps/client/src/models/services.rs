//! The factory, the clinic and the hospital. Each keeps its own colours on
//! every lot, so a player can find it among homes and shops.
use super::buildings::{Building, DECK, Finish, IVORY, METAL, PAINTED, PANE};
use super::{ModelMesh, PLAIN};
use crate::camera::Vec3;
use std::f32::consts::TAU;

const SIDING: Finish = (0xb3a78f, PAINTED);
const SHEET: Finish = (0x7f898c, PAINTED);
const RUST: Finish = (0xa2694a, PAINTED);
const STEEL: Finish = (0xc3c9c8, PAINTED);
const RED: Finish = (0xc4473a, PLAIN);
const YELLOW: Finish = (0xe2ad3c, PLAIN);
const WHITE: Finish = (0xf3f3ee, PAINTED);
const TEAL: Finish = (0x1f8a86, PLAIN);
const CROSS: Finish = (0xffffff, PLAIN);
const TYRE: Finish = (0x24282b, PLAIN);

const HALL_EAVES: f32 = 6.;
const HALL_RIDGE: f32 = 8.2;
const CHIMNEY_TOP: f32 = 17.5;
const CHIMNEY: [f32; 2] = [5.7, -5.4];

/// What a distant factory shows: the hall and the chimney, as low and high
/// corners from the ground up. One block as tall as the chimney would read as
/// an apartment tower.
pub(super) const FACTORY_MASSING: [(Vec3, Vec3); 2] = [
    ([-7.6, 0., -7.4], [6.6, HALL_EAVES + 1.2, 7.4]),
    (
        [CHIMNEY[0] - 0.9, 0., CHIMNEY[1] - 0.9],
        [CHIMNEY[0] + 0.9, CHIMNEY_TOP, CHIMNEY[1] + 0.9],
    ),
];

/// What a distant clinic shows: its two floors and the sign tower.
pub(super) const CLINIC_MASSING: [(Vec3, Vec3); 2] = [
    ([-6.8, 0., -6.7], [6.8, 7.2, 4.9]),
    ([3.35, 0., -0.25], [6.65, 10.58, 3.05]),
];

impl Building {
    /// A prism along Z. The outline lists `[y, x]` corners of a convex shape,
    /// starting high on the east side and going down first.
    fn prism(&mut self, outline: &[[f32; 2]], z: [f32; 2], finish: Finish) {
        let at = |z: f32| outline.iter().map(|&[y, x]| [x, y, z]).collect::<Vec<_>>();
        self.loft(&at(z[0]), &at(z[1]), finish);
    }

    /// Two sheets falling from a ridge at `x`, thick enough to see edge on.
    fn gable(&mut self, x: f32, half: f32, [eaves, ridge]: [f32; 2], z: [f32; 2], finish: Finish) {
        let t = 0.18;
        self.prism(
            &[
                [eaves + t, x + half],
                [eaves, x + half],
                [ridge, x],
                [ridge + t, x],
            ],
            z,
            finish,
        );
        self.prism(
            &[
                [ridge + t, x],
                [ridge, x],
                [eaves, x - half],
                [eaves + t, x - half],
            ],
            z,
            finish,
        );
    }

    /// An upright cylinder, or a cone when the radii differ.
    fn drum(&mut self, [x, y, z]: Vec3, height: f32, [low, high]: [f32; 2], finish: Finish) {
        const SIDES: usize = 14;
        let ring = |y: f32, r: f32| {
            (0..SIDES)
                .map(|i| {
                    let (sin, cos) = (i as f32 / SIDES as f32 * TAU).sin_cos();
                    [x + r * cos, y, z + r * sin]
                })
                .collect::<Vec<_>>()
        };
        self.loft(&ring(y, low), &ring(y + height, high), finish);
    }

    /// A glazed band around a box, with mullions about `bay` metres apart.
    fn ribbon(&mut self, [x, y, z]: Vec3, [w, h, d]: Vec3, bay: f32) {
        self.block([x, y, z], [w + 0.1, h, d + 0.1], PANE);
        for s in [-1., 1.] {
            self.block(
                [x, y + s * (h * 0.5 + 0.05), z],
                [w + 0.24, 0.1, d + 0.24],
                METAL,
            );
        }
        for (length, depth, side) in [(w, d, false), (d, w, true)] {
            let count = (length / bay).round() as i32;
            for i in 0..=count {
                let u = (i as f32 / count as f32 - 0.5) * (length - 0.1);
                for s in [-1., 1.] {
                    let v = s * (depth * 0.5 + 0.07);
                    let (at, size) = if side {
                        ([x + v, y, z + u], [0.1, h, 0.1])
                    } else {
                        ([x + u, y, z + v], [0.1, h, 0.1])
                    };
                    self.block(at, size, METAL);
                }
            }
        }
    }

    /// A white cross on a teal board. `east` turns it from the front to the side.
    fn cross(&mut self, [x, y, z]: Vec3, size: f32, east: bool) {
        let mut part = |w: f32, h: f32, out: f32, thick: f32, finish| {
            if east {
                self.block([x + out, y, z], [thick, h, w], finish);
            } else {
                self.block([x, y, z + out], [w, h, thick], finish);
            }
        };
        part(size, size, 0., 0.2, TEAL);
        part(size * 0.68, size * 0.22, 0.12, 0.08, CROSS);
        // Two stubs, so no faces share a plane with the bar.
        part(size * 0.22, size * 0.68, 0.13, 0.08, CROSS);
    }

    /// An ambulance beside an entrance, its nose toward +X.
    fn ambulance(&mut self, x: f32, y: f32, z: f32) {
        self.block([x - 0.45, y + 1.25, z], [3., 1.75, 1.7], CROSS);
        self.block([x + 1.45, y + 0.85, z], [1., 0.95, 1.62], CROSS);
        self.block([x + 1.2, y + 1.55, z], [0.62, 0.62, 1.5], PANE);
        self.block([x - 0.45, y + 1.02, z], [3.04, 0.3, 1.74], TEAL);
        self.block([x + 0.7, y + 2.2, z], [0.3, 0.16, 1.1], RED);
        for dx in [-1.35, 1.35] {
            self.block([x + dx, y + 0.34, z], [0.68, 0.68, 1.78], TYRE);
        }
    }

    /// A low parapet around a flat roof.
    fn parapet(&mut self, [x, y, z]: Vec3, w: f32, d: f32, finish: Finish) {
        self.block([x, y + 0.03, z], [w - 0.3, 0.06, d - 0.3], DECK);
        for s in [-1., 1.] {
            self.block([x, y + 0.3, z + s * (d * 0.5 - 0.1)], [w, 0.6, 0.2], finish);
            self.block(
                [x + s * (w * 0.5 - 0.1), y + 0.3, z],
                [0.2, 0.6, d - 0.4],
                finish,
            );
        }
    }
}

/// A gabled hall with a roof monitor, a striped chimney, silos and an office.
pub(super) fn factory() -> Result<ModelMesh, String> {
    let mut b = Building::default();
    b.block([0., 0.05, 0.], [15.6, 0.1, 15.6], DECK);

    // The hall. Its gable end and loading door face the street.
    let (x, half) = (-2.4, 4.9);
    let (south, north) = (5.2, -7.2);
    let depth = south - north;
    b.prism(
        &[
            [HALL_EAVES, x + half],
            [0., x + half],
            [0., x - half],
            [HALL_EAVES, x - half],
            [HALL_RIDGE, x],
        ],
        [north, south],
        SIDING,
    );
    // Corrugation, then a brick-red plinth.
    for i in 0..=17 {
        let z = north + 0.2 + i as f32 * (depth - 0.4) / 17.;
        for s in [-1., 1.] {
            b.block([x + s * (half + 0.03), 3.1, z], [0.1, 5.8, 0.12], SHEET);
        }
    }
    for i in 0..=13 {
        let u = (i as f32 / 13. - 0.5) * 2. * (half - 0.1);
        let top = HALL_RIDGE - (HALL_RIDGE - HALL_EAVES) * u.abs() / half - 0.15;
        for z in [north - 0.03, south + 0.03] {
            b.block([x + u, top * 0.5, z], [0.12, top, 0.1], SHEET);
        }
    }
    b.block(
        [x, 0.45, (south + north) * 0.5],
        [half * 2. + 0.24, 0.9, depth + 0.24],
        RUST,
    );
    // High windows light the floor from both long walls and the street end.
    for s in [-1., 1.] {
        for j in 0..4 {
            let z = north + 1.7 + j as f32 * 3.;
            b.block([x + s * half, 4.5, z], [0.3, 1.3, 2.3], METAL);
            b.block([x + s * half, 4.5, z], [0.36, 1.1, 2.1], PANE);
            for dz in [-0.35, 0.35] {
                b.block([x + s * half, 4.5, z + dz], [0.42, 1.1, 0.07], METAL);
            }
        }
    }

    // Sheet roof with standing seams, some of them rusted, and a glazed monitor.
    let slope = |out: f32| HALL_RIDGE - (HALL_RIDGE - HALL_EAVES) * out / half;
    let (wide, over) = (half + 0.4, [north - 0.35, south + 0.35]);
    b.gable(x, wide, [slope(wide), HALL_RIDGE], over, SHEET);
    for i in 0..=11 {
        let z = over[0] + 0.1 + i as f32 * (over[1] - over[0] - 0.2) / 11.;
        let seam = if i % 4 == 1 { RUST } else { METAL };
        b.gable(
            x,
            wide + 0.03,
            [slope(wide) + 0.07, HALL_RIDGE + 0.07],
            [z - 0.05, z + 0.05],
            seam,
        );
    }
    let monitor = [north + 1.6, south - 1.6];
    let length = monitor[1] - monitor[0];
    let mid = (monitor[0] + monitor[1]) * 0.5;
    b.block([x, HALL_RIDGE + 0.2, mid], [2.2, 1.7, length], METAL);
    b.block([x, HALL_RIDGE + 0.45, mid], [2.3, 0.7, length - 0.4], PANE);
    for i in 0..=8 {
        let z = monitor[0] + 0.2 + i as f32 * (length - 0.4) / 8.;
        b.block([x, HALL_RIDGE + 0.45, z], [2.36, 0.74, 0.09], METAL);
    }
    b.gable(
        x,
        1.4,
        [HALL_RIDGE + 1., HALL_RIDGE + 1.5],
        [monitor[0] - 0.2, monitor[1] + 0.2],
        RUST,
    );

    // Loading door, hazard posts and a canopy.
    b.block([x, 2.3, south + 0.08], [4.2, 4.6, 0.2], YELLOW);
    b.block([x, 2.15, south + 0.16], [3.7, 4.3, 0.16], METAL);
    for i in 0..8 {
        b.block(
            [x, 0.35 + i as f32 * 0.52, south + 0.25],
            [3.6, 0.4, 0.08],
            STEEL,
        );
    }
    b.block([x, 5.05, south + 0.9], [4.9, 0.16, 1.9], RUST);
    for s in [-1., 1.] {
        b.block([x + s * 2.35, 2.5, south + 1.7], [0.14, 5., 0.14], METAL);
        b.block([x + s * 2.35, 0.55, south + 2.1], [0.3, 1.1, 0.3], YELLOW);
    }

    // Office at the gate.
    b.block([5., 1.75, 4.3], [4.6, 3.5, 4.8], WHITE);
    b.ribbon([5., 2.1, 4.3], [4.6, 1.2, 4.8], 1.15);
    b.parapet([5., 3.5, 4.3], 4.9, 5.1, RUST);
    b.block([5.9, 1.2, 6.76], [1.2, 2.4, 0.16], METAL);
    b.block([5.9, 1.2, 6.85], [0.95, 2.15, 0.08], PANE);
    b.block([5.9, 2.62, 7.15], [1.9, 0.14, 1.], YELLOW);
    b.vents(5., 3.56, 3.9);

    // Silos on legs, linked to the hall by a pipe bridge.
    for z in [-2.9, 0.2] {
        b.drum([5.5, 1.2, z], 6.4, [1.3, 1.3], STEEL);
        b.drum([5.5, 0.5, z], 0.7, [0.45, 1.3], METAL);
        b.drum([5.5, 7.6, z], 0.8, [1.3, 0.25], SHEET);
        for y in [2.6, 4.4, 6.2] {
            b.drum([5.5, y, z], 0.12, [1.36, 1.36], METAL);
        }
        for dx in [-0.95, 0.95] {
            for dz in [-0.7, 0.7] {
                b.block([5.5 + dx, 0.7, z + dz], [0.16, 1.4, 0.16], YELLOW);
            }
        }
        b.block([3.7, 7.05, z], [2.6, 0.34, 0.34], STEEL);
        b.block([5.5, 8.55, z], [0.34, 0.7, 0.34], STEEL);
    }
    b.block([5.5, 8.75, -1.35], [0.34, 0.34, 3.44], STEEL);
    b.block([6.95, 4.2, -1.35], [0.1, 8., 0.5], YELLOW);

    // The chimney, banded red and white, and the boiler house at its foot.
    let [cx, cz] = CHIMNEY;
    b.block([cx - 0.1, 1.5, cz], [3., 3., 3.2], SIDING);
    b.block([cx - 0.1, 3.08, cz], [3.2, 0.16, 3.4], RUST);
    let radius = |y: f32| 0.88 - 0.3 * y / CHIMNEY_TOP;
    let bands = 7;
    let band = (CHIMNEY_TOP - 3.) / bands as f32;
    for i in 0..bands {
        let y = 3. + i as f32 * band;
        let finish = if i % 2 == 0 { CROSS } else { RED };
        b.drum([cx, y, cz], band, [radius(y), radius(y + band)], finish);
    }
    b.drum([cx, CHIMNEY_TOP - 0.35, cz], 0.35, [0.72, 0.72], METAL);

    // Pipe stock and crates in the yard.
    for (dx, y) in [(0., 0.3), (0.5, 0.3), (1., 0.3), (0.25, 0.72), (0.75, 0.72)] {
        b.block([-7.05 + dx, y, 6.4], [0.38, 0.38, 2.2], RUST);
    }
    b.block([1.2, 0.5, 6.9], [1.1, 0.8, 1.1], YELLOW);
    b.finish()
}

/// Two bright floors behind a glazed entrance, with an ambulance bay.
pub(super) fn clinic() -> Result<ModelMesh, String> {
    let mut b = Building::default();
    b.block([0., 0.05, 0.], [15., 0.1, 15.], DECK);
    b.block([0., 3.4, -2.4], [13.4, 6.8, 8.4], WHITE);
    for y in [1.85, 5.1] {
        b.ribbon([0., y, -2.4], [13.4, 1.5, 8.4], 1.35);
    }
    b.block([0., 3.45, -2.4], [13.6, 0.34, 8.6], TEAL);
    b.parapet([0., 6.8, -2.4], 13.7, 8.7, IVORY);

    // The waiting room steps forward and carries the sign.
    b.block([-2.6, 2., 3.2], [6.6, 4., 3.4], WHITE);
    b.ribbon([-2.6, 1.65, 3.2], [6.6, 2.7, 3.4], 1.1);
    b.parapet([-2.6, 4., 3.2], 6.9, 3.7, TEAL);
    b.block([-2.6, 3.05, 5.5], [3.6, 0.18, 1.7], TEAL);
    for dx in [-1.6, 1.6] {
        b.block([-2.6 + dx, 1.5, 6.2], [0.14, 3., 0.14], METAL);
    }
    b.block([-2.6, 1.25, 4.98], [2.2, 2.5, 0.14], METAL);
    for s in [-1., 1.] {
        b.block([-2.6 + s * 0.52, 1.25, 5.08], [0.94, 2.3, 0.08], PANE);
    }

    // A stair tower lifts the cross above the parapet on both sides seen.
    b.block([5., 5.2, 1.4], [3., 10.4, 3.], WHITE);
    b.block([5., 10.48, 1.4], [3.3, 0.2, 3.3], TEAL);
    b.cross([5., 8.9, 2.96], 2.3, false);
    b.cross([6.56, 8.9, 1.4], 2.3, true);
    b.block([5., 2.9, 2.95], [0.9, 4.8, 0.12], PANE);

    // Ambulance bay beside the entrance.
    b.block([4.4, 0.12, 5.3], [5.4, 0.06, 2.8], TYRE);
    for z in [3.95, 6.65] {
        b.block([4.4, 0.16, z], [5.4, 0.04, 0.14], CROSS);
    }
    b.ambulance(4.4, 0.15, 5.3);

    b.vents(-3.4, 6.86, -3.6);
    b.vents(1.2, 6.86, -3.6);
    for i in -1..=1 {
        b.block([4.6 + i as f32 * 0.9, 7., -4.4], [0.75, 0.3, 2.6], PANE);
    }
    b.planter(-5., 4.06, 3.6);
    b.planter(-0.6, 4.06, 3.6);
    b.planter(-6., 0.1, 6.5);
    b.finish()
}

/// A ward tower and a lower wing on a glazed base, with a helipad on top.
pub(super) fn hospital() -> Result<ModelMesh, String> {
    let mut b = Building::default();
    b.block([0., 0.05, 0.], [15.8, 0.1, 15.8], DECK);

    // Two floors of clinics and emergency rooms.
    b.block([0., 3.6, -0.6], [15., 7.2, 12.4], WHITE);
    b.ribbon([0., 1.7, -0.6], [15., 2.5, 12.4], 1.25);
    b.ribbon([0., 5.2, -0.6], [15., 1.5, 12.4], 1.25);
    b.block([0., 3.55, -0.6], [15.2, 0.36, 12.6], TEAL);
    b.parapet([0., 7.2, -0.6], 15.3, 12.7, IVORY);

    // Five floors of wards across the lot, three in the wing toward the street.
    let wards = |b: &mut Building, [x, z]: [f32; 2], [w, d]: [f32; 2], floors: u32| {
        let h = floors as f32 * 3.2;
        b.block([x, 7.2 + h * 0.5, z], [w, h, d], WHITE);
        for i in 0..floors {
            let y = 7.2 + i as f32 * 3.2;
            b.ribbon([x, y + 1.75, z], [w, 1.55, d], 1.3);
            b.block([x, y + 3.1, z], [w + 0.26, 0.18, d + 0.26], IVORY);
        }
        b.parapet([x, 7.2 + h, z], w + 0.3, d + 0.3, IVORY);
    };
    wards(&mut b, [0., -3.4], [14., 6.2], 5);
    wards(&mut b, [-4., 2.1], [5.4, 5.6], 3);
    let top = 7.2 + 5. * 3.2;

    // The lift core rises past the roof with the sign on both sides seen.
    b.block([4.9, 13.4, 0.9], [3.4, 26.8, 3.2], WHITE);
    b.block([4.9, 26.9, 0.9], [3.7, 0.24, 3.5], TEAL);
    b.cross([4.9, 24.6, 2.56], 2.9, false);
    b.cross([6.66, 24.6, 0.9], 2.9, true);
    b.block([4.9, 14.2, 2.53], [1., 16., 0.12], PANE);

    // Helipad on a frame above the roof.
    let pad = top + 1.7;
    for dx in [-2.3, 2.3] {
        for dz in [-1.7, 1.7] {
            b.block([-3.2 + dx, top + 0.85, -3.4 + dz], [0.24, 1.7, 0.24], METAL);
        }
    }
    b.drum([-3.2, pad, -3.4], 0.3, [3.6, 3.6], METAL);
    b.drum([-3.2, pad + 0.3, -3.4], 0.03, [3.2, 3.2], CROSS);
    b.drum([-3.2, pad + 0.33, -3.4], 0.03, [2.9, 2.9], TEAL);
    for dx in [-0.75, 0.75] {
        b.block([-3.2 + dx, pad + 0.38, -3.4], [0.4, 0.04, 2.7], CROSS);
    }
    b.block([-3.2, pad + 0.38, -3.4], [1.1, 0.04, 0.4], CROSS);
    b.vents(3.6, top + 0.06, -4.2);

    // Emergency entrance: a wide canopy, its sign and an ambulance.
    b.block([2.2, 3.3, 6.65], [8.4, 0.3, 2.3], TEAL);
    b.block([2.2, 3.5, 7.7], [8.4, 0.7, 0.16], RED);
    for x in [-1.8, 6.2] {
        b.block([x, 1.6, 7.5], [0.22, 3.2, 0.22], METAL);
    }
    b.block([-0.4, 1.35, 5.72], [3., 2.7, 0.16], METAL);
    for s in [-1., 1.] {
        b.block([-0.4 + s * 0.72, 1.3, 5.83], [1.3, 2.4, 0.08], PANE);
    }
    b.ambulance(3.9, 0.1, 6.7);

    // Planted roof terrace over the base.
    for x in [-0.2, 2.2] {
        b.planter(x, 7.26, 4.6);
    }
    b.planter(-5.6, 0.1, 6.6);
    b.finish()
}
