//! Houses, terraces, small shops and the tallest homes, assembled like the
//! other street-scale buildings. Fronts face +Z. A terrace is as wide as its
//! lot, so rows of them join up along a street.
use super::{
    ModelMesh, PLAIN,
    buildings::{
        ACCENT, Building, DECK, Finish, IVORY, METAL, PAINTED, PANE, PLASTER, ROOF, STUCCO,
    },
};
use crate::camera::Vec3;

const WALL: Finish = (0xffffff, PLASTER);
const RENDER: Finish = (0xffffff, STUCCO);
const TILE: Finish = (0xa9553a, ROOF);
const DOOR: Finish = (0x7d4a30, ACCENT);
const TIMBER: Finish = (0xd9d2c0, PAINTED);
const STONE: Finish = (0xa39a8a, PAINTED);
const HEDGE: Finish = (0x54733a, PLAIN);
const AWNING: Finish = (0xb1453a, PLAIN);
const SIGN: Finish = (0x2f5d62, PLAIN);

impl Building {
    /// Extrude an outline from `a` to `b` along the X axis, or along Z. The
    /// outline lists `[height, side]` clockwise as seen from the far end, with
    /// the larger side on the left.
    fn extrude(&mut self, along_x: bool, a: f32, b: f32, outline: &[[f32; 2]], finish: Finish) {
        let ring = |at: f32| -> Vec<Vec3> {
            outline
                .iter()
                .map(|&[y, s]| if along_x { [at, y, s] } else { [-s, y, at] })
                .collect()
        };
        self.loft(&ring(a), &ring(b), finish);
    }

    /// Walls up to the ridge and two tiled slopes over them. The ridge runs
    /// along X, or along Z. `size` is `[length along the ridge, depth, rise]`.
    fn pitched_roof(
        &mut self,
        along_x: bool,
        [x, y, z]: Vec3,
        [length, depth, rise]: Vec3,
        wall: Finish,
    ) {
        let (along, side) = if along_x { (x, z) } else { (z, -x) };
        let h = depth * 0.5;
        let (a, b) = (along - length * 0.5, along + length * 0.5);
        let attic = [[y, side + h], [y + rise, side], [y, side - h]];
        self.extrude(along_x, a, b, &attic, wall);
        let (over, thick) = (0.45, 0.2);
        let drop = over * rise / h;
        for s in [1., -1.] {
            let mut slope = [
                [y - drop, side + s * (h + over)],
                [y - drop + thick, side + s * (h + over)],
                [y + rise + thick, side],
                [y + rise, side],
            ];
            if s < 0. {
                slope.reverse();
            }
            self.extrude(along_x, a - 0.35, b + 0.35, &slope, TILE);
        }
        self.extrude(
            along_x,
            a - 0.36,
            b + 0.36,
            &[
                [y + rise + 0.1, side + 0.16],
                [y + rise + 0.32, side + 0.1],
                [y + rise + 0.32, side - 0.1],
                [y + rise + 0.1, side - 0.16],
            ],
            METAL,
        );
    }

    /// A roof that slopes to all four sides.
    fn hip(&mut self, [x, y, z]: Vec3, [w, d, rise]: Vec3) {
        let corners = |a: f32, b: f32, y: f32| {
            [[1., 1.], [-1., 1.], [-1., -1.], [1., -1.]].map(|[i, j]| [x + i * a, y, z + j * b])
        };
        let (a, b) = (w * 0.5 + 0.5, d * 0.5 + 0.5);
        let run = a.min(b) - 0.15;
        self.loft(&corners(a, b, y - 0.12), &corners(a, b, y + 0.1), IVORY);
        self.loft(
            &corners(a, b, y + 0.1),
            &corners(a - run, b - run, y + rise),
            TILE,
        );
    }

    /// One window in the wall whose outside is at `at`, facing a side: 0 south,
    /// 1 east, 2 north, 3 west. `[u, y]` is its middle along the wall.
    fn window(&mut self, side: u8, at: f32, [u, y]: [f32; 2], [w, h]: [f32; 2]) {
        for (a, b, out, deep, finish) in [
            (w + 0.24, h + 0.24, 0.02, 0.1, IVORY),
            (w, h, 0.07, 0.04, PANE),
            (0.06, h, 0.1, 0.04, IVORY),
            (w, 0.06, 0.1, 0.04, IVORY),
        ] {
            self.on(side, at + out, [u, y], [a, b, deep], finish);
        }
        self.on(
            side,
            at + 0.1,
            [u, y - h * 0.5 - 0.12],
            [w + 0.4, 0.1, 0.24],
            IVORY,
        );
    }

    /// A block on a wall: width along it, height, and depth out of it.
    fn on(&mut self, side: u8, at: f32, [u, y]: [f32; 2], [w, h, d]: Vec3, finish: Finish) {
        match side {
            0 => self.block([u, y, at], [w, h, d], finish),
            1 => self.block([at, y, u], [d, h, w], finish),
            2 => self.block([u, y, -at], [w, h, d], finish),
            _ => self.block([-at, y, u], [d, h, w], finish),
        }
    }

    /// A door with a step and a small porch roof.
    fn door(&mut self, x: f32, z: f32) {
        self.block([x, 1.15, z + 0.03], [1.3, 2.3, 0.1], IVORY);
        self.block([x, 1.1, z + 0.08], [1.02, 2.15, 0.08], DOOR);
        self.block([x, 1.75, z + 0.13], [0.5, 0.55, 0.03], PANE);
        self.block([x, 0.1, z + 0.55], [1.9, 0.2, 1.1], DECK);
        self.block([x, 2.62, z + 0.5], [2.1, 0.12, 1.1], TIMBER);
        for s in [-0.92, 0.92] {
            self.block([x + s, 1.35, z + 0.95], [0.11, 2.5, 0.11], TIMBER);
        }
    }

    fn chimney(&mut self, x: f32, base: f32, top: f32, z: f32) {
        self.block([x, (base + top) * 0.5, z], [0.7, top - base, 0.7], STONE);
        self.block([x, top + 0.06, z], [0.88, 0.16, 0.88], IVORY);
        self.block([x, top + 0.3, z], [0.3, 0.36, 0.3], TILE);
    }

    fn hedge(&mut self, [x, z]: [f32; 2], [w, d]: [f32; 2]) {
        self.block([x, 0.42, z], [w, 0.84, d], HEDGE);
    }

    /// A garage with a flat roof and a panelled door.
    fn garage(&mut self, x: f32, z: f32, [w, d]: [f32; 2]) {
        self.block([x, 1.35, z], [w, 2.7, d], RENDER);
        self.block([x, 2.78, z], [w + 0.3, 0.18, d + 0.3], METAL);
        let front = z + d * 0.5;
        self.block([x, 1.15, front + 0.03], [w - 0.7, 2.2, 0.08], TIMBER);
        for i in 1..4 {
            self.block(
                [x, i as f32 * 0.55, front + 0.08],
                [w - 0.7, 0.05, 0.04],
                METAL,
            );
        }
    }
}

/// A family house: two floors under a gable, with a cross wing.
pub(super) fn cottage() -> Result<ModelMesh, String> {
    let mut b = Building::default();
    b.block([-0.6, 0.15, -0.6], [9.3, 0.3, 7.3], STONE);
    b.block([-0.6, 2.7, -0.6], [9., 5.4, 7.], WALL);
    b.pitched_roof(true, [-0.6, 5.4, -0.6], [9., 7., 2.9], WALL);
    b.block([1.7, 2.7, 3.3], [3.8, 5.4, 1.6], WALL);
    b.pitched_roof(false, [1.7, 5.4, 1.75], [4.7, 3.8, 2.1], WALL);
    let (south, east, north, west) = (2.9, 3.9, 4.1, 5.1);
    for x in [-3.9, -1.6] {
        b.window(0, south, [x, 4.1], [1.25, 1.3]);
    }
    b.window(0, south, [-3.9, 1.5], [1.6, 1.4]);
    b.window(0, 4.1, [1.7, 1.5], [2., 1.5]);
    b.window(0, 4.1, [1.7, 4.1], [1.5, 1.3]);
    for y in [1.5, 4.1] {
        for z in [-2.6, 0.6] {
            b.window(1, east, [z, y], [1.2, 1.3]);
            b.window(3, west, [z, y], [1.2, 1.3]);
        }
        for x in [-3.5, -0.6, 2.3] {
            b.window(2, north, [x, y], [1.3, 1.3]);
        }
    }
    b.door(-1.5, south);
    b.chimney(-3.6, 6.4, 9.3, -1.6);
    b.hedge([-4.6, 6.2], [4.6, 0.7]);
    b.hedge([4.6, 6.2], [4., 0.7]);
    b.finish()
}

/// One floor under a wide hipped roof, with a garage beside it.
pub(super) fn bungalow() -> Result<ModelMesh, String> {
    let mut b = Building::default();
    b.block([-1.7, 0.12, -0.4], [10.3, 0.24, 8.3], STONE);
    b.block([-1.7, 1.6, -0.4], [10., 3.2, 8.], WALL);
    b.hip([-1.7, 3.2, -0.4], [10., 8., 2.6]);
    b.garage(5.2, -1., [3.6, 6.2]);
    for (x, w) in [(-5., 2.), (1.4, 2.2)] {
        b.window(0, 3.6, [x, 1.6], [w, 1.5]);
    }
    for x in [-5.2, -2.6, 0.2] {
        b.window(2, 4.4, [x, 1.7], [1.4, 1.3]);
    }
    for z in [-2.6, 0.2, 2.1] {
        b.window(3, 6.7, [z, 1.7], [1.2, 1.3]);
    }
    b.window(1, 3.3, [2.8, 1.7], [0.9, 1.3]);
    b.door(-1.9, 3.6);
    // A veranda along the front.
    b.block([-5., 0.1, 4.4], [3.6, 0.2, 1.7], DECK);
    for x in [-6.6, -3.5] {
        b.block([x, 1.55, 5.1], [0.13, 2.9, 0.13], TIMBER);
    }
    b.block([-5., 3.04, 4.45], [3.7, 0.14, 1.8], TIMBER);
    b.chimney(0.4, 3.8, 6.4, -1.8);
    b.hedge([-6.9, 0.], [0.7, 9.]);
    b.hedge([3.9, 6.4], [6., 0.7]);
    b.planter(-1.7, 0.2, -5.4);
    b.finish()
}

/// Two homes side by side under one roof, each with its own front gable.
pub(super) fn pair() -> Result<ModelMesh, String> {
    let mut b = Building::default();
    b.block([0., 0.15, -0.8], [12.6, 0.3, 8.1], STONE);
    b.block([0., 2.8, -0.8], [12.3, 5.6, 7.8], WALL);
    b.pitched_roof(true, [0., 5.6, -0.8], [12.3, 7.8, 3.1], WALL);
    for s in [-1., 1.] {
        b.block([s * 4.2, 2.8, 3.6], [3.5, 5.6, 1.4], RENDER);
        b.pitched_roof(false, [s * 4.2, 5.6, 2.3], [4.2, 3.5, 2.], RENDER);
        b.window(0, 4.3, [s * 4.2, 1.6], [2., 1.6]);
        b.window(0, 4.3, [s * 4.2, 4.3], [1.6, 1.3]);
        b.window(0, 3.1, [s * 1.5, 4.3], [1.1, 1.3]);
        b.door(s * 1.5, 3.1);
        for y in [1.6, 4.3] {
            for z in [-3., 0.4] {
                b.window(if s > 0. { 1 } else { 3 }, 6.15, [z, y], [1.1, 1.3]);
            }
            for x in [1.8, 4.5] {
                b.window(2, 4.7, [s * x, y], [1.3, 1.3]);
            }
        }
        b.chimney(s * 5.2, 7., 9.7, -1.6);
        b.hedge([s * 4.8, 6.3], [4.4, 0.7]);
    }
    // The party wall shows above the roof.
    b.block([0., 7.2, -0.8], [0.35, 3.6, 0.9], STONE);
    b.hedge([0., 5.4], [0.5, 2.4]);
    b.finish()
}

/// Five narrow homes in a row, two floors and an attic each.
pub(super) fn terrace() -> Result<ModelMesh, String> {
    let mut b = Building::default();
    b.block([0., 0.15, -0.9], [15.9, 0.3, 9.4], STONE);
    b.block([0., 2.9, -0.9], [15.9, 5.8, 9.2], WALL);
    b.pitched_roof(true, [0., 5.8, -0.9], [15.2, 9.2, 3.2], WALL);
    let front = 3.7;
    for i in 0..5 {
        let x = (i as f32 - 2.) * 3.18;
        b.door(x - 0.5, front);
        b.window(0, front, [x + 0.95, 1.55], [0.9, 1.5]);
        b.window(0, front, [x - 0.7, 4.3], [0.95, 1.4]);
        b.window(0, front, [x + 0.75, 4.3], [0.95, 1.4]);
        b.window(2, 5.5, [x - 0.7, 1.6], [1., 1.4]);
        b.window(2, 5.5, [x + 0.7, 4.3], [1., 1.4]);
        // A dormer over each home.
        b.block([x, 7.05, 1.7], [1.5, 1.5, 2.6], RENDER);
        b.block([x, 7.88, 1.65], [1.9, 0.16, 3.], METAL);
        b.window(0, 3., [x, 7.05], [0.9, 0.9]);
        if i > 0 {
            b.block([x - 1.59, 7.5, -0.9], [0.3, 3.9, 1.], STONE);
            b.chimney(x - 1.59, 9.2, 10.2, -0.9);
            b.hedge([x - 1.59, 5.6], [0.35, 1.8]);
        }
    }
    b.finish()
}

/// Four taller town houses with bay windows and a parapet.
pub(super) fn town_houses() -> Result<ModelMesh, String> {
    let mut b = Building::default();
    b.block([0., 0.2, -0.9], [15.9, 0.4, 10.2], STONE);
    for i in 0..4 {
        let x = (i as f32 - 1.5) * 3.96;
        let (top, wall) = if i % 2 == 0 {
            (9.6, WALL)
        } else {
            (9., RENDER)
        };
        b.block([x, top * 0.5, -0.9], [3.94, top, 10.], wall);
        b.block([x, top + 0.1, -0.9], [3.96, 0.24, 10.4], IVORY);
        b.block([x, top + 0.35, 3.95], [3.9, 0.5, 0.3], IVORY);
        b.block([x, top + 0.24, -1.2], [3.5, 0.06, 8.8], DECK);
        // The bay rises through the lower floors.
        b.block([x + 0.7, 2.95, 4.5], [1.9, 5.9, 0.9], wall);
        b.block([x + 0.7, 5.98, 4.55], [2.1, 0.18, 1.1], METAL);
        for y in [1.7, 4.6] {
            b.window(0, 4.95, [x + 0.7, y], [1.4, 1.6]);
        }
        b.window(0, 4.1, [x - 0.9, 4.6], [0.8, 1.5]);
        for u in [-0.9, 0.9] {
            b.window(0, 4.1, [x + u, 7.5], [0.9, 1.4]);
            for y in [1.7, 4.6, 7.5] {
                b.window(2, 5.9, [x + u, y], [0.9, 1.4]);
            }
        }
        b.door(x - 0.9, 4.1);
        b.chimney(x + 1.5, top, top + 1.2, -3.);
    }
    b.finish()
}

/// A corner shop with a home above it.
pub(super) fn shop() -> Result<ModelMesh, String> {
    let mut b = Building::default();
    b.block([0., 0.12, 0.], [10.3, 0.24, 9.3], STONE);
    b.block([0., 3., 0.], [10., 6., 9.], RENDER);
    b.block([0., 6.12, 0.], [10.5, 0.26, 9.5], IVORY);
    b.block([0., 6.4, 4.4], [10.2, 0.5, 0.3], IVORY);
    b.block([0., 6.3, -0.3], [9.4, 0.06, 8.2], DECK);
    b.block([0., 1.5, 4.52], [8.8, 2.4, 0.08], PANE);
    for x in [-4.4, -1.5, 1.5, 4.4] {
        b.block([x, 1.5, 4.58], [0.22, 2.7, 0.14], IVORY);
    }
    b.block([0., 3.2, 4.6], [9.4, 0.62, 0.16], SIGN);
    // A striped awning over the pavement.
    for i in 0..8 {
        let x = (i as f32 - 3.5) * 1.12;
        let finish = if i % 2 == 0 { AWNING } else { IVORY };
        b.block([x, 2.82, 5.35], [1.12, 0.1, 1.6], finish);
        b.block([x, 2.62, 6.13], [1.12, 0.34, 0.06], finish);
    }
    for x in [-3.4, -1.15, 1.15, 3.4] {
        b.window(0, 4.5, [x, 4.75], [1.2, 1.5]);
        b.window(2, 4.5, [x, 4.75], [1.1, 1.4]);
    }
    for side in [1, 3] {
        for z in [-2.6, 0., 2.6] {
            b.window(side, 5., [z, 4.75], [1.1, 1.4]);
        }
        b.window(side, 5., [2.6, 1.7], [2., 1.7]);
    }
    b.block([-2.5, 1.2, -4.53], [1.1, 2.3, 0.1], DOOR);
    b.vents(2., 6.31, -1.8);
    b.finish()
}

/// Fourteen floors of homes with a tall glazed corner.
pub(super) fn tower() -> Result<ModelMesh, String> {
    const FLOORS: u32 = 14;
    let mut b = Building::default();
    let top = FLOORS as f32 * 3. + 1.2;
    b.block([0., 2.1, 0.], [13.4, 4.2, 12.4], RENDER);
    b.block([0., 1.9, 6.22], [11.6, 3., 0.1], PANE);
    b.block([0., 4.3, 0.], [14., 0.24, 13.], IVORY);
    b.block(
        [-0.8, (top + 4.2) * 0.5, -0.4],
        [10.4, top - 4.2, 10.4],
        WALL,
    );
    b.block([4.4, (top + 6.) * 0.5, 4.], [3., top - 3., 3.], PANE);
    for i in 1..FLOORS {
        let y = i as f32 * 3. + 1.2;
        b.block([4.4, y, 4.], [3.2, 0.3, 3.2], METAL);
        b.block([-0.8, y, -0.4], [10.6, 0.18, 10.6], IVORY);
        for (side, at, places) in [
            (0, 4.8, [-4.4, -1.4]),
            (1, 4.4, [-3.9, -0.9]),
            (2, 5.6, [-3.6, 2.]),
            (3, 6., [-3.4, 2.6]),
        ] {
            for u in places {
                b.on(side, at + 0.03, [u, y + 1.5], [2.1, 1.75, 0.1], METAL);
                b.on(side, at + 0.09, [u, y + 1.5], [1.9, 1.55, 0.04], PANE);
            }
        }
        // Balconies on the street front.
        b.block([-2.9, y + 0.05, 5.4], [5.6, 0.16, 1.3], IVORY);
        b.block([-2.9, y + 0.6, 6.], [5.6, 0.9, 0.08], METAL);
    }
    b.block([-0.8, top + 0.2, -0.4], [10.9, 0.5, 10.9], IVORY);
    b.block([-0.8, top + 0.47, -0.4], [10.3, 0.06, 10.3], DECK);
    b.block([-1.6, top + 1.6, -1.6], [5., 2.3, 4.6], RENDER);
    b.block([-1.6, top + 2.8, -1.6], [5.4, 0.2, 5.], IVORY);
    b.vents(-1., top + 0.5, 2.8);
    b.planter(2.6, top + 0.5, -4.4);
    b.finish()
}
