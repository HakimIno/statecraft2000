//! Houses of one or a few homes, made from a short description as large buildings are.
//!
//! A [`HomeBlueprint`] names a country, a level, a size of lot and a [`Style`], and always
//! gives the same shape. The house itself is one mesh. Its [yard](ground) is a list of
//! pieces, since the house is level and its yard is not: [`place`] puts both on the
//! land. All of it is presentation.
pub mod ground;
pub mod kit;
pub mod place;
pub mod style;

use crate::{
    buildings::Shape,
    models::{Coat, Country, Part},
};
use game_core::grid::Cell;
use ground::{AHEAD, BEHIND, Look};
use kit::{HomeKit, Mat, Opening, Side, WallFrame};
pub use style::paint_of;
use style::{Style, StyleMats, Top, grade};

/// Key identifying a cached modular residential mesh.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct HomeBlueprint {
    pub country: Country,
    /// How good a house its people can pay for, from 1 to 5.
    pub level: u8,
    /// False for a house that stands by itself, true for houses in a row.
    pub row: bool,
    /// Quantized parcel `[width, depth]` in metres (even steps, clamped `[8..=28, 12..=32]`).
    pub size: [u8; 2],
    pub style: Style,
}

/// The most households of a house that stands by itself. More live in a row.
const DETACHED: u32 = 4;

impl HomeBlueprint {
    /// Deterministic blueprint for a residential structure on a lot of `lot_size` metres.
    pub fn pick(country: Country, level: u8, slots: u32, lot_size: [f32; 2], cell: Cell) -> Self {
        let level = level.clamp(1, 5);
        let row = slots > DETACHED;
        let snap = |m: f32, lo: u8, hi: u8| -> u8 {
            let even = ((m / 2.0).floor() as i32 * 2).clamp(i32::from(lo), i32::from(hi));
            even as u8
        };
        let size = [snap(lot_size[0], 8, 28), snap(lot_size[1], 12, 32)];
        Self {
            country,
            level,
            row,
            size,
            style: Style::of(cell),
        }
    }

    pub fn seed(&self) -> u32 {
        let Style {
            roof,
            walls,
            plan,
            yard,
        } = self.style;
        let mut h = 0x811c_9dc5_u32;
        for v in [
            self.country as u32,
            u32::from(self.level),
            u32::from(self.row),
            u32::from(self.size[0]),
            u32::from(self.size[1]),
            u32::from_be_bytes([roof, walls, plan, yard]),
        ] {
            h = (h ^ v).wrapping_mul(0x0100_0193);
        }
        h ^ (h >> 13)
    }
}

fn hash_cell(x: u32, z: u32, salt: u32) -> u32 {
    let h =
        x.wrapping_mul(0x9e37_79b9) ^ z.wrapping_mul(0x85eb_ca6b) ^ salt.wrapping_mul(0xc2b2_ae35);
    let h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    let h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    h ^ (h >> 15)
}

/// Build the complete modular [`Shape`] for a [`HomeBlueprint`].
pub fn compose(b: HomeBlueprint) -> Shape {
    let look = Look {
        country: b.country,
        level: grade(b.level),
        variant: b.style.yard,
    };
    let mut k = HomeKit::new(b.seed(), look);
    let (top, mats) = b.made();
    let lot_w = f32::from(b.size[0]);
    let lot_d = f32::from(b.size[1]);
    if b.row {
        compose_row(&mut k, b, (top, &mats), lot_w, lot_d);
    } else if lot_w <= 10.5 {
        compose_narrow(&mut k, b, (top, &mats), lot_w, lot_d);
    } else {
        compose_detached(&mut k, b, (top, &mats), lot_w, lot_d);
    }
    k.garden([lot_w, lot_d], b.seed(), b.level);
    let grounds = std::mem::take(&mut k.grounds);
    let (mesh, marks) = k.finish();
    Shape {
        mesh,
        marks,
        grounds,
        glass: Shape::WINDOWS,
    }
}

/// A volume with walls all around: its middle, its size and where its walls end.
#[derive(Clone, Copy)]
struct Volume {
    at: [f32; 2],
    size: [f32; 2],
    top: f32,
}

/// Puts a roof on a volume. All kinds hang over the walls, by `over` at most.
fn crown(k: &mut HomeKit, top: Top, m: &StyleMats, v: Volume, rise: f32, over: f32) {
    let ([x, z], [w, d], y) = (v.at, v.size, v.top);
    let wall = m.wall_main;
    match top {
        Top::Curved => k.curved_roof(x, z, w, d, y, rise, m.roof, m.wood, wall, over + 0.12),
        Top::Flat => k.flat_roof(
            x,
            z,
            w,
            d,
            y,
            over * 0.8,
            wall,
            Mat::SLAB.rgb(0x8A867E),
            Mat::METAL.rgb(0x3A3F44),
            None,
        ),
        Top::Shed => {
            let high = y + (rise * 0.62).min(1.5);
            k.shed_roof(x, z, w, d, high, y, m.roof, wall, m.eave, over);
        }
        Top::Hip => k.hip_roof(x, z, w, d, y, rise, m.roof, m.eave, over),
        Top::Gable | Top::Front => {
            let along = top == Top::Gable;
            let verge = over.min(0.42);
            k.gable_roof(
                x, z, w, d, y, rise, m.roof, wall, m.eave, along, over, verge,
            );
        }
    }
}

/// An oriel: a window that stands out from an upper floor under a roof of its own.
fn oriel(k: &mut HomeKit, f: &WallFrame, u: f32, [y0, y1]: [f32; 2], w: f32, m: &StyleMats) {
    const OUT: f32 = 0.55;
    let [x, _, z] = f.at(u, 0.0, OUT * 0.5);
    let (y0, y1) = (y0 + 0.18, y1 - 0.42);
    k.under_roof([y1; 4]);
    k.box_part(x, z, w + 0.10, OUT, y0 - 0.10, y0, m.trim, Some(m.trim));
    let glass = [Opening::window(
        0.0,
        y0 + 0.42,
        w - 0.5,
        y1 - y0 - 0.62,
        m.frame,
    )];
    for side in [Side::Front, Side::Right, Side::Left] {
        let own = WallFrame::of(x, z, w, OUT, side);
        let glass: &[Opening] = if side == Side::Front { &glass } else { &[] };
        k.facade(&own, y0, y1, m.wall_main, glass);
    }
    k.shed_roof(
        x,
        z,
        w,
        OUT,
        y1,
        y1 + 0.26,
        m.roof,
        m.wall_main,
        m.eave,
        0.10,
    );
}

/// A house that stands by itself, on any lot from 12 by 16 m.
///
/// | Level | House |
/// | --- | --- |
/// | 1 | A cottage of one storey behind a low wall |
/// | 2 | One storey with a front room and an attic, or two small ones |
/// | 3 | Two storeys, a balcony, a front room and a carport |
/// | 4 | A broader one of fine materials, with a wing as high as the house or a terrace |
/// | 5 | A villa with a double drive, a pool or a pond, and three storeys on a small lot |
fn compose_detached(
    k: &mut HomeKit,
    b: HomeBlueprint,
    (roof, m): (Top, &StyleMats),
    lot_w: f32,
    lot_d: f32,
) {
    let Style {
        walls, plan, yard, ..
    } = b.style;
    let (deep, fine) = (b.style.deep(), b.level >= 4);
    let hw = lot_w * 0.5;
    let hd = lot_d * 0.5;
    let fence_back = BEHIND - hd;
    let fence_front = hd - AHEAD;
    let drive_right = b.style.drive_right();
    let drive_sign = if drive_right { 1.0_f32 } else { -1.0 };

    let double = b.level == 5 && lot_w >= 20.0;
    let drive_w = match b.level {
        1 => 2.75,
        2 | 3 => 3.25,
        _ if double => 4.8,
        _ => 3.55,
    };
    let drive_x = drive_sign * (hw - drive_w * 0.5 - 0.55);

    // The room beside the drive. A villa builds over part of it.
    let avail_w = (lot_w - drive_w - 2.2).max(5.6);
    let (main_w, main_d, storeys, floor_h, plinth_h): (f32, f32, u8, f32, f32) = match b.level {
        1 => (
            avail_w.min(if deep { 6.4 } else { 8.2 }).max(5.8),
            (lot_d * 0.40).clamp(5.4, 7.2),
            1,
            2.80,
            0.36,
        ),
        2 if deep => (
            avail_w.clamp(5.8, 6.8),
            (lot_d * 0.42).clamp(6.0, 7.8),
            2,
            2.70,
            0.40,
        ),
        2 => (
            avail_w.clamp(6.6, 9.8),
            (lot_d * 0.44).clamp(6.0, 8.4),
            1,
            2.90,
            0.42,
        ),
        3 => (
            avail_w.min(if deep { 7.8 } else { 9.6 }).max(7.0),
            (lot_d * 0.47).clamp(6.8, 9.2),
            2,
            2.90,
            0.46,
        ),
        4 => (
            (avail_w + 0.6).clamp(8.2, if deep { 10.4 } else { 12.6 }),
            (lot_d * 0.49).clamp(7.4, 10.4),
            2,
            3.05,
            0.52,
        ),
        _ => (
            (lot_w * 0.68).clamp(9.4, 16.4),
            (lot_d * 0.50).clamp(7.8, 11.4),
            // Where the lot is small, it builds up.
            if lot_w < 20.0 && (deep || lot_d < 20.0) {
                3
            } else {
                2
            },
            3.15,
            0.55,
        ),
    };

    // Shift main volume slightly opposite the driveway so carport & front garden breathe cleanly.
    let main_x = if b.level == 5 && lot_w < 18.0 && roof == Top::Flat {
        -drive_sign * 1.4
    } else {
        -drive_sign * ((hw - main_w * 0.5 - 1.05).max(0.0)).min(drive_w * 0.42)
    };
    let main_z = -((hd - main_d * 0.5 - 2.6).clamp(0.4, 4.2));
    let one_top = plinth_h + floor_h;
    let total_top = plinth_h + f32::from(storeys) * floor_h;

    // 1. Stepped chamfered foundation plinth + corner pilasters/quoins.
    k.plinth(main_x, main_z, main_w, main_d, plinth_h, m.plinth, m.trim);
    if m.quoins {
        k.corner_pilasters(
            main_x, main_z, main_w, main_d, plinth_h, total_top, m.trim, 0.30,
        );
    }

    // 2. Main volume facades — carved 3D recessed windows, doors, shutters & rain visors on ALL 4 sides!
    let door_u = if drive_right {
        (main_w * 0.22).min(2.1)
    } else {
        -(main_w * 0.22).min(2.1)
    };
    let living_u = -door_u * 0.95;
    let front = WallFrame::of(main_x, main_z, main_w, main_d, Side::Front);
    let back = WallFrame::of(main_x, main_z, main_w, main_d, Side::Back);
    let right = WallFrame::of(main_x, main_z, main_w, main_d, Side::Right);
    let left = WallFrame::of(main_x, main_z, main_w, main_d, Side::Left);

    // Ground floor weathers under upper-storey slab/balcony line, or roof eaves on 1-storey homes.
    k.under_roof(if storeys >= 2 {
        [one_top; 4]
    } else {
        [total_top; 4]
    });

    // Ground floor openings
    let door_mat = if yard >= 2 {
        Mat::WOOD.accent()
    } else {
        m.wood
    };
    let mut front_g = vec![Opening::door(
        door_u,
        plinth_h,
        if fine { 1.45 } else { 1.15 },
        if fine { 2.40 } else { 2.20 },
        door_mat,
        m.frame,
    )];
    let liv_w = (main_w * 0.36).clamp(1.7, 3.6);
    // Where people like the garden in the room, or can pay for that much glass.
    let open = b.level >= 3 && (b.country == Country::Singapore || walls >= 2);
    let mut living_op = if open {
        Opening::sliding(living_u, plinth_h + 0.04, liv_w, floor_h - 0.62, m.frame)
    } else {
        Opening::window(living_u, plinth_h + 0.72, liv_w, 1.48, m.frame)
    };
    if let Some(sh) = m.shutter {
        living_op = living_op.with_shutter(sh);
    }
    if b.level >= 2 && walls != 1 {
        living_op = living_op.with_visor(m.trim);
    }
    front_g.push(living_op);
    if main_w >= 11.0 {
        let extra_u = if drive_right {
            -main_w * 0.36
        } else {
            main_w * 0.36
        };
        front_g.push(Opening::window(
            extra_u,
            plinth_h + 0.78,
            1.65,
            1.42,
            m.frame,
        ));
    }
    k.facade(&front, plinth_h, one_top, m.wall_lower, &front_g);

    // Back ground floor: sliding patio doors + kitchen window
    let back_g = vec![
        Opening::sliding(
            -main_w * 0.16,
            plinth_h + 0.04,
            (main_w * 0.34).clamp(2.0, 3.4),
            floor_h - 0.68,
            m.frame,
        )
        .with_visor(m.trim),
        Opening::window(main_w * 0.28, plinth_h + 0.85, 1.5, 1.28, m.frame),
    ];
    k.facade(&back, plinth_h, one_top, m.wall_lower, &back_g);

    // Side walls ground floor
    for f in [&right, &left] {
        let mut side_ops = Vec::new();
        if main_d >= 7.0 {
            side_ops.push(Opening::window(
                -main_d * 0.24,
                plinth_h + 0.85,
                1.35,
                1.25,
                m.frame,
            ));
            side_ops.push(Opening::window(
                main_d * 0.24,
                plinth_h + 0.85,
                1.35,
                1.25,
                m.frame,
            ));
        } else {
            side_ops.push(Opening::window(0.0, plinth_h + 0.85, 1.45, 1.25, m.frame));
        }
        k.facade(f, plinth_h, one_top, m.wall_lower, &side_ops);
    }

    // Upper storeys (Lv.2 & Lv.3)
    k.under_roof([total_top; 4]);
    for s in 1..storeys {
        let y0 = plinth_h + f32::from(s) * floor_h;
        let y1 = y0 + floor_h;
        if s == 1 && m.wall_main != m.wall_lower {
            k.belt(main_x, main_z, main_w, main_d, y0, 0.10, 0.045, m.trim);
        }

        let mut fg = Vec::new();
        if s == 1 {
            // Balcony glass sliding door + bedroom window(s)
            fg.push(Opening::sliding(
                living_u,
                y0 + 0.06,
                liv_w.min(3.0),
                floor_h - 0.65,
                m.frame,
            ));
            let mut bw = Opening::window(door_u, y0 + 0.78, 1.55, 1.38, m.frame);
            if let Some(sh) = m.shutter {
                bw = bw.with_shutter(sh);
            }
            fg.push(bw);
            if main_w >= 11.0 {
                let extra_u = if drive_right {
                    -main_w * 0.36
                } else {
                    main_w * 0.36
                };
                fg.push(Opening::window(extra_u, y0 + 0.78, 1.55, 1.38, m.frame));
            }
        } else {
            // 3rd storey terrace doors
            fg.push(Opening::sliding(
                0.0,
                y0 + 0.06,
                (main_w * 0.42).clamp(2.4, 4.0),
                floor_h - 0.68,
                m.frame,
            ));
        }
        k.facade(&front, y0, y1, m.wall_main, &fg);

        let bg = vec![
            Opening::window(-main_w * 0.26, y0 + 0.78, 1.6, 1.32, m.frame),
            Opening::window(main_w * 0.26, y0 + 0.78, 1.6, 1.32, m.frame),
        ];
        k.facade(&back, y0, y1, m.wall_main, &bg);

        for f in [&right, &left] {
            let side_ops = if main_d >= 7.2 {
                vec![
                    Opening::window(-main_d * 0.24, y0 + 0.80, 1.30, 1.25, m.frame),
                    Opening::window(main_d * 0.24, y0 + 0.80, 1.30, 1.25, m.frame),
                ]
            } else {
                vec![Opening::window(0.0, y0 + 0.80, 1.40, 1.25, m.frame)]
            };
            k.facade(f, y0, y1, m.wall_main, &side_ops);
        }
    }

    // Distant LOD wall proxy
    k.far_block(
        main_x,
        main_z,
        main_w * 0.94,
        main_d * 0.94,
        0.0,
        total_top,
        Part::Wall,
        Coat::Wall,
    );

    // 3. Secondary Articulated Wing (breaks the single-box silhouette on Lv.2 & Lv.3!)
    let over = [0.40, 0.46, 0.56, 0.66, 0.78][usize::from(b.level - 1)];
    let has_wing = b.level >= 2 && !(b.level == 2 && deep);
    if has_wing {
        let wing_w = (main_w * if plan == 1 { 0.54 } else { 0.44 }).clamp(3.4, 6.4);
        let wing_d = (lot_d * 0.20).clamp(2.2, 4.2);
        let wing_x = main_x - drive_sign * (main_w * 0.5 - wing_w * 0.5);
        let wing_z = main_z + main_d * 0.5 + wing_d * 0.5 - 0.12;
        if wing_z + wing_d * 0.5 < fence_front - 2.0 {
            // As high as the house, a terrace for the floor above, or a room with a
            // small roof.
            let whole = fine && !walls.is_multiple_of(2);
            let level = roof == Top::Flat && storeys == 1;
            let gabled = !whole && !fine && !level && (storeys == 1 || yard % 2 == 0);
            let wing_top = if whole { total_top } else { one_top };
            k.plinth(wing_x, wing_z, wing_w, wing_d, plinth_h, m.plinth, m.trim);
            let wf = WallFrame::of(wing_x, wing_z, wing_w, wing_d, Side::Front);
            let wr = WallFrame::of(wing_x, wing_z, wing_w, wing_d, Side::Right);
            let wl = WallFrame::of(wing_x, wing_z, wing_w, wing_d, Side::Left);
            let win_w = (wing_w * 0.58).clamp(1.6, 3.2);
            k.under_roof(match (whole, gabled) {
                (true, _) if roof != Top::Flat => [0.0, wing_top, 0.0, wing_top],
                (false, true) => [0.0, wing_top, 0.0, wing_top],
                (false, false) if !fine && !level => [one_top, 0.0, 0.0, 0.0],
                _ => [wing_top; 4],
            });
            let (wing_lower, wing_main) = match m.wing {
                Some(own) => (own, own),
                None => (m.wall_lower, m.wall_main),
            };
            k.facade(
                &wf,
                plinth_h,
                one_top,
                wing_lower,
                &[Opening::window(0.0, plinth_h + 0.62, win_w, 1.62, m.frame).with_visor(m.trim)],
            );
            k.facade(
                &wr,
                plinth_h,
                one_top,
                wing_lower,
                &[Opening::window(0.0, plinth_h + 0.80, 1.2, 1.30, m.frame)],
            );
            k.facade(
                &wl,
                plinth_h,
                one_top,
                wing_lower,
                &[Opening::window(0.0, plinth_h + 0.80, 1.2, 1.30, m.frame)],
            );
            if whole {
                if wing_main != wing_lower {
                    k.belt(wing_x, wing_z, wing_w, wing_d, one_top, 0.10, 0.045, m.trim);
                }
                k.facade(
                    &wf,
                    one_top,
                    wing_top,
                    wing_main,
                    &[Opening::sliding(
                        0.0,
                        one_top + 0.08,
                        win_w,
                        floor_h - 0.68,
                        m.frame,
                    )],
                );
                k.facade(
                    &wr,
                    one_top,
                    wing_top,
                    wing_main,
                    &[Opening::window(0.0, one_top + 0.8, 1.15, 1.25, m.frame)],
                );
                k.facade(
                    &wl,
                    one_top,
                    wing_top,
                    wing_main,
                    &[Opening::window(0.0, one_top + 0.8, 1.15, 1.25, m.frame)],
                );
                // Cross-gable or flat roof on 2-storey forward wing
                if roof == Top::Flat {
                    k.flat_roof(
                        wing_x,
                        wing_z,
                        wing_w,
                        wing_d,
                        wing_top,
                        0.45,
                        wing_main,
                        Mat::SLAB.rgb(0x88847C),
                        Mat::METAL.rgb(0x3A3F44),
                        None,
                    );
                } else {
                    k.gable_roof(
                        wing_x,
                        wing_z,
                        wing_w,
                        wing_d + 0.6,
                        wing_top,
                        1.65,
                        m.roof,
                        wing_main,
                        m.eave,
                        false,
                        0.42,
                        0.42,
                    );
                }
            } else {
                if level {
                    let own = Volume {
                        at: [wing_x, wing_z],
                        size: [wing_w, wing_d],
                        top: one_top,
                    };
                    crown(k, roof, m, own, 0.0, over);
                } else if gabled {
                    // It runs back into the roof of a low house.
                    let back = if storeys == 1 { 2.4 } else { 0.3 };
                    k.gable_roof(
                        wing_x,
                        wing_z - back * 0.5,
                        wing_w,
                        wing_d + back,
                        one_top,
                        (wing_w * 0.30).clamp(1.0, 1.5),
                        m.roof,
                        wing_lower,
                        m.eave,
                        false,
                        0.34,
                        0.36,
                    );
                } else if fine {
                    k.box_part(
                        wing_x,
                        wing_z,
                        wing_w + 0.24,
                        wing_d + 0.24,
                        one_top - 0.04,
                        one_top + 0.18,
                        m.trim,
                        Some(m.wood),
                    );
                    k.balcony(
                        &wf,
                        0.0,
                        one_top + 0.18,
                        wing_w - 0.2,
                        0.16,
                        m.trim,
                        m.frame,
                        true,
                    );
                } else {
                    k.shed_roof(
                        wing_x,
                        wing_z,
                        wing_w,
                        wing_d + 0.2,
                        one_top - 0.04,
                        one_top + 0.85,
                        m.roof,
                        wing_lower,
                        m.eave,
                        0.34,
                    );
                }
            }
            k.far_block(
                wing_x,
                wing_z,
                wing_w * 0.92,
                wing_d * 0.92,
                0.0,
                wing_top,
                Part::Wall,
                Coat::Wall,
            );
        }
    }

    // 4. Sculpted Entry Porch + Upper Balcony + Rear Wooden Deck + Utilities.
    let porch_d = if b.level <= 2 { 1.15 } else { 1.55 };
    k.entry_porch(
        &front,
        door_u,
        plinth_h,
        one_top - 0.12,
        if fine { 2.6 } else { 2.0 },
        porch_d,
        m.plinth,
        if b.level >= 2 { m.wood } else { m.trim },
        m.roof,
    );
    if storeys >= 2 {
        k.balcony(
            &front,
            living_u,
            one_top + 0.06,
            (liv_w + 0.8).min(main_w * 0.56),
            1.15,
            m.trim,
            m.frame,
            fine || walls >= 2,
        );
        if b.level >= 3 && deep && walls % 2 == 1 {
            oriel(k, &front, door_u, [one_top, one_top + floor_h], 2.1, m);
        }
    }

    // Rear wooden patio deck cleanly clear of rear fence
    let rear_space = (main_z - main_d * 0.5) - fence_back;
    if rear_space > 1.35 {
        let deck_d = (rear_space - 0.45).clamp(0.95, 2.2);
        let deck_z = main_z - main_d * 0.5 - deck_d * 0.5;
        k.deck(
            main_x - main_w * 0.12,
            deck_z,
            (main_w * 0.52).clamp(2.8, 5.8),
            deck_d,
            plinth_h * 0.85,
            m.wood,
            m.plinth,
        );
    }

    // Rainwater downpipes & AC condenser unit on non-driveway side wall
    let util_side = if drive_right { &left } else { &right };
    k.downpipe(util_side, -main_d * 0.44, total_top - 0.05, m.frame);
    k.ac_unit(util_side, main_d * 0.22, 0.10);
    if storeys >= 2 {
        k.ac_unit(util_side, main_d * 0.22, 0.72);
    }

    // 5. The roof. A low house has a high one, with a room in it.
    let rise = match (storeys, b.level) {
        (1, 1) => 1.60,
        (1, _) => 2.35,
        (_, 2) => 1.70,
        (_, 3) => 2.15,
        _ => 2.60,
    };
    let whole = Volume {
        at: [main_x, main_z],
        size: [main_w, main_d],
        top: total_top,
    };
    if roof == Top::Flat && fine {
        // Some have a pergola on the roof.
        k.flat_roof(
            main_x,
            main_z,
            main_w,
            main_d,
            total_top,
            0.75,
            m.wall_main,
            Mat::SLAB.rgb(0x8A867E),
            Mat::METAL.rgb(0x3A3F44),
            (yard >= 2).then_some(m.wood),
        );
    } else {
        crown(k, roof, m, whole, rise, over);
    }
    if roof == Top::Gable && b.level >= 2 && main_w >= 6.6 {
        let dormers: &[f32] = match (yard, main_w >= 9.0) {
            (0, true) => &[-0.27, 0.27],
            (0 | 1, _) => &[-0.18],
            _ => &[],
        };
        for &aside in dormers {
            k.dormer(
                main_x + drive_sign * aside * main_w,
                main_z + main_d * 0.22,
                total_top + 0.45,
                1.75,
                1.25,
                1.8,
                m.wall_main,
                m.roof,
                m.frame,
            );
        }
        if b.country != Country::Singapore && walls >= 1 {
            k.chimney(
                main_x + drive_sign * (main_w * 0.30),
                main_z - main_d * 0.16,
                total_top + 0.8,
                total_top + rise + 0.85,
                m.wall_lower,
                m.trim,
            );
        }
    }

    // 6. Driveway / Carport + Real Parked Vehicles + Seamless Street Approach!
    let drive_d = (hd - main_z).clamp(4.8, 7.6);
    let drive_z = fence_front - drive_d * 0.5 + 0.25;
    let start = drive_z - drive_d * 0.5;
    let car = ([drive_x, drive_z + 0.2], b.level <= 2);
    if double {
        k.driveway(
            drive_x,
            start,
            drive_w,
            ([drive_x - 1.15, drive_z + 0.2], false),
        );
        k.car_mark(drive_x + 1.15, drive_z - 0.1, 0.0, true, 0.0);
    } else {
        k.driveway(drive_x, start, drive_w, car);
    }
    if matches!(b.level, 3 | 4) {
        k.carport([drive_x, drive_z], [drive_w, drive_d.min(5.6)], drive_right);
    }

    // 7. Front Walkway + Concrete Courtyard Apron + Fence-to-Fence Enclosure + Gate Piers!
    let walk_x = main_x + door_u;
    let walk_w = if fine { 1.55 } else { 1.25 };
    k.walkway(
        walk_x,
        main_z + main_d * 0.5 + porch_d,
        fence_front,
        walk_w,
        b.level >= 3 && yard % 2 == 1,
    );
    // Everyday urban/suburban homes frequently pour a concrete front apron joining
    // the porch and driveway, leaving side/rear soil for gardens and trees.
    if b.level == 1 || (b.level <= 3 && yard % 2 == 0) {
        let apron_lo = (walk_x - walk_w * 0.5).min(drive_x - drive_w * 0.5);
        let apron_hi = (walk_x + walk_w * 0.5).max(drive_x + drive_w * 0.5);
        let apron_from = main_z + main_d * 0.5 + 0.1;
        k.apron(
            (apron_lo + apron_hi) * 0.5,
            apron_from,
            Some(fence_front - 0.15),
            (apron_hi - apron_lo).min(lot_w - 1.2),
        );
    }

    let fence_h = [0.85, 1.05, 1.40, 1.55, 1.70][usize::from(b.level - 1)];
    // Clean openings for both the pedestrian gate and the driveway!
    let gate_lo = walk_x - walk_w * 0.5 - 0.28;
    let gate_hi = walk_x + walk_w * 0.5 + 0.28;
    let drv_lo = drive_x - drive_w * 0.5 - 0.24;
    let drv_hi = drive_x + drive_w * 0.5 + 0.24;
    let mut gates = vec![[gate_lo, gate_hi], [drv_lo, drv_hi]];
    gates.sort_by(|a, b| a[0].total_cmp(&b[0]));
    k.fence(fence_h, Some(gates));

    // Glowing dusk gate piers flanking the front walkway
    let pier_h = fence_h + 0.22;
    k.gate_pier([gate_lo, fence_front], pier_h, true);
    k.gate_pier([gate_hi, fence_front], pier_h, false);

    // 8. Lv.3 Water Feature (Pool in Singapore / Koi Pond in East Asia) & Authentic Garden Flora!
    let front_yard_z = (main_z + main_d * 0.5 + fence_front) * 0.5;
    if b.level == 5 && (lot_d >= 20.0 || lot_w >= 18.0) {
        let is_pool = b.country == Country::Singapore || roof == Top::Flat;
        let wx = if drive_right { -hw + 3.2 } else { hw - 3.2 };
        let wz = if lot_d >= 22.0 {
            fence_back + 2.4
        } else {
            front_yard_z.min(fence_front - 1.8)
        };
        k.water_feature([wx, wz], is_pool);
    }
}

/// A slim house for a lot of 8 or 10 m: one storey at level 1, two up to level 3, then three.
fn compose_narrow(
    k: &mut HomeKit,
    b: HomeBlueprint,
    (roof, m): (Top, &StyleMats),
    lot_w: f32,
    lot_d: f32,
) {
    let hd = lot_d * 0.5;
    let w = (lot_w - 1.1).clamp(5.6, 8.8);
    let d = (lot_d * 0.50).clamp(6.4, 8.8);
    let z = -1.2;
    let storeys = [1_u8, 2, 2, 3, 3][usize::from(b.level - 1)];
    // Cars drive in, so the floor of a house with a garage lies low.
    let garage = b.level >= 3 && w >= 6.4;
    let plinth_h = if garage { 0.16 } else { 0.38 };
    let floor_h = 2.90;
    let one_top = plinth_h + floor_h;
    let total_top = plinth_h + f32::from(storeys) * floor_h;

    k.plinth(0.0, z, w, d, plinth_h, m.plinth, m.trim);
    let front = WallFrame::of(0.0, z, w, d, Side::Front);
    let back = WallFrame::of(0.0, z, w, d, Side::Back);
    let right = WallFrame::of(0.0, z, w, d, Side::Right);
    let left = WallFrame::of(0.0, z, w, d, Side::Left);

    // Lv.3 narrow urban house gets a built-in garage door on the ground floor!
    let front_g = if garage {
        vec![
            Opening::door(-w * 0.28, plinth_h, 1.10, 2.20, m.wood, m.frame),
            Opening::garage(w * 0.18, plinth_h, 2.70, 2.35, m.wood, m.frame),
        ]
    } else {
        vec![
            Opening::door(-w * 0.24, plinth_h, 1.05, 2.15, m.wood, m.frame),
            Opening::window(w * 0.20, plinth_h + 0.80, 1.55, 1.35, m.frame),
        ]
    };
    // Ground floor weathers under upper-storey ledge when multi-storey.
    k.under_roof(if storeys >= 2 {
        [one_top; 4]
    } else {
        [total_top; 4]
    });
    k.facade(&front, plinth_h, one_top, m.wall_lower, &front_g);
    k.facade(
        &back,
        plinth_h,
        one_top,
        m.wall_lower,
        &[Opening::sliding(
            0.0,
            plinth_h + 0.06,
            (w * 0.48).min(2.6),
            2.15,
            m.frame,
        )],
    );
    for f in [&right, &left] {
        k.facade(
            f,
            plinth_h,
            one_top,
            m.wall_lower,
            &[Opening::window(0.0, plinth_h + 0.90, 1.15, 1.20, m.frame)],
        );
    }

    k.under_roof([total_top; 4]);
    for s in 1..storeys {
        let y0 = plinth_h + f32::from(s) * floor_h;
        let y1 = y0 + floor_h;
        if s == 1 && m.wall_main != m.wall_lower {
            k.belt(0.0, z, w, d, y0, 0.10, 0.045, m.trim);
        }
        k.facade(
            &front,
            y0,
            y1,
            m.wall_main,
            &[Opening::sliding(
                0.0,
                y0 + 0.08,
                (w * 0.56).min(3.0),
                2.15,
                m.frame,
            )],
        );
        k.facade(
            &back,
            y0,
            y1,
            m.wall_main,
            &[Opening::window(0.0, y0 + 0.80, 1.8, 1.30, m.frame)],
        );
        for f in [&right, &left] {
            k.facade(
                f,
                y0,
                y1,
                m.wall_main,
                &[Opening::window(0.0, y0 + 0.85, 1.10, 1.15, m.frame)],
            );
        }
        if s == 1 {
            k.balcony(
                &front,
                0.0,
                y0 + 0.08,
                (w * 0.68).min(3.8),
                1.0,
                m.trim,
                m.frame,
                b.level >= 4,
            );
        }
    }
    k.far_block(
        0.0,
        z,
        w * 0.94,
        d * 0.94,
        0.0,
        total_top,
        Part::Wall,
        Coat::Wall,
    );

    // Little hangs over so close to the neighbours.
    let whole = Volume {
        at: [0.0, z],
        size: [w, d],
        top: total_top,
    };
    let near = if roof == Top::Curved { 0.22 } else { 0.34 };
    crown(k, roof, m, whole, 1.65, near);
    k.porch_lamp(&front, -w * 0.14, plinth_h + 2.0, m.frame);

    // The drive ends at the garage and the path at the steps of the door.
    let front_z = z + d * 0.5;
    let yard_d = (hd - front_z).max(2.6);
    let door_u = if garage { -w * 0.28 } else { -w * 0.24 };
    k.stoop(&front, door_u, plinth_h, 1.35, m.plinth);
    if garage {
        k.garage([w * 0.18, front_z], 2.7, plinth_h);
        let car = [w * 0.18, front_z + yard_d * 0.5 + 0.25];
        k.driveway(w * 0.18, front_z, 2.75, (car, true));
    }
    k.walkway(door_u, front_z + 0.8, hd - 0.3, 1.10, false);
    // Narrow urban lots pour a concrete front apron out to the street.
    k.apron(0.0, front_z + 0.05, None, (lot_w - 0.8).max(3.6));
    k.fence(1.15, None);
}

/// Houses in a row, two to five of them as the lot is wide.
///
/// | Level | Row |
/// | --- | --- |
/// | 1 | Low rooms and plain fronts |
/// | 2 | Balconies on every other house |
/// | 3 | Rooms in the roof, or oriels |
/// | 4 | Three storeys of fine materials |
/// | 5 | Higher floors, and a terrace or a dormer on top |
fn compose_row(
    k: &mut HomeKit,
    b: HomeBlueprint,
    (roof, m): (Top, &StyleMats),
    lot_w: f32,
    lot_d: f32,
) {
    let Style { plan, yard, .. } = b.style;
    let hd = lot_d * 0.5;
    let units = ((lot_w / 5.0).round() as usize).clamp(2, 5);
    let usable_w = lot_w - 0.40;
    let unit_w = usable_w / units as f32;
    let unit_d = (lot_d * 0.48).clamp(6.8, 9.2);
    let base_z = -((hd - unit_d * 0.5 - 2.4).clamp(0.4, 3.6));
    let storeys = if b.level >= 4 { 3_u8 } else { 2 };
    let plinth_h = 0.38;
    let floor_h = [2.45, 2.80, 2.95, 3.00, 3.15][usize::from(b.level - 1)];
    let fence_back = BEHIND - hd;
    let fence_front = hd - 0.42;

    // A terrace is built at once, of one wall and under roofs that go together.
    let gables = roof == Top::Front;
    let oriels = b.level >= 3 && plan >= 2;
    let u_wall = m.wall_main;

    for i in 0..units {
        let ux = -usable_w * 0.5 + (i as f32 + 0.5) * unit_w;
        let stagger = if i % 2 == 1 && plan % 2 == 0 {
            0.42
        } else {
            0.0
        };
        let rise_step = if gables && i % 2 == 1 { 0.38 } else { 0.0 };
        let uz = base_z + stagger;
        let top = plinth_h + f32::from(storeys) * floor_h + rise_step;
        let one = plinth_h + floor_h;
        let uw = unit_w - 0.06;

        k.plinth(ux, uz, uw, unit_d, plinth_h, m.plinth, m.trim);
        let front = WallFrame::of(ux, uz, uw, unit_d, Side::Front);
        let back = WallFrame::of(ux, uz, uw, unit_d, Side::Back);
        let right = WallFrame::of(ux, uz, uw, unit_d, Side::Right);
        let left = WallFrame::of(ux, uz, uw, unit_d, Side::Left);

        let door_u = -uw * 0.24;
        let win_u = uw * 0.22;
        k.under_roof([one; 4]);
        k.facade(
            &front,
            plinth_h,
            one,
            m.wall_lower,
            &[
                Opening::door(door_u, plinth_h, 1.05, 2.20, m.wood, m.frame).with_visor(m.frame),
                Opening::window(
                    win_u,
                    plinth_h + 0.72,
                    (uw * 0.36).clamp(1.2, 1.9),
                    1.42,
                    m.frame,
                ),
            ],
        );
        k.facade(
            &back,
            plinth_h,
            one,
            m.wall_lower,
            &[Opening::sliding(
                0.0,
                plinth_h + 0.06,
                (uw * 0.52).clamp(1.8, 2.6),
                2.15,
                m.frame,
            )
            .with_visor(m.frame)],
        );
        if i == 0 {
            k.facade(
                &left,
                plinth_h,
                one,
                m.wall_lower,
                &[
                    Opening::window(-unit_d * 0.24, plinth_h + 0.85, 1.25, 1.25, m.frame),
                    Opening::window(unit_d * 0.24, plinth_h + 0.85, 1.25, 1.25, m.frame),
                ],
            );
            k.downpipe(&left, -unit_d * 0.44, top - 0.05, m.frame);
        }
        if i + 1 == units {
            k.facade(
                &right,
                plinth_h,
                one,
                m.wall_lower,
                &[
                    Opening::window(-unit_d * 0.24, plinth_h + 0.85, 1.25, 1.25, m.frame),
                    Opening::window(unit_d * 0.24, plinth_h + 0.85, 1.25, 1.25, m.frame),
                ],
            );
            k.downpipe(&right, unit_d * 0.44, top - 0.05, m.frame);
        }

        k.under_roof([top; 4]);
        for s in 1..storeys {
            let y0 = plinth_h + f32::from(s) * floor_h;
            let y1 = if s + 1 == storeys { top } else { y0 + floor_h };
            if s == 1 && m.wall_main != m.wall_lower {
                k.belt(ux, uz, uw, unit_d, y0, 0.10, 0.045, m.trim);
            }
            let mut fg = vec![Opening::sliding(
                win_u * 0.5,
                y0 + 0.06,
                (uw * 0.50).clamp(1.8, 2.8),
                2.10,
                m.frame,
            )];
            if uw >= 4.4 {
                fg.push(Opening::window(-uw * 0.32, y0 + 0.80, 0.95, 1.25, m.frame));
            }
            k.facade(&front, y0, y1, u_wall, &fg);
            k.facade(
                &back,
                y0,
                y1,
                u_wall,
                &[Opening::window(
                    0.0,
                    y0 + 0.80,
                    (uw * 0.45).min(2.1),
                    1.30,
                    m.frame,
                )],
            );
            if i == 0 {
                k.facade(
                    &left,
                    y0,
                    y1,
                    u_wall,
                    &[
                        Opening::window(-unit_d * 0.24, y0 + 0.85, 1.20, 1.25, m.frame),
                        Opening::window(unit_d * 0.24, y0 + 0.85, 1.20, 1.25, m.frame),
                    ],
                );
            }
            if i + 1 == units {
                k.facade(
                    &right,
                    y0,
                    y1,
                    u_wall,
                    &[
                        Opening::window(-unit_d * 0.24, y0 + 0.85, 1.20, 1.25, m.frame),
                        Opening::window(unit_d * 0.24, y0 + 0.85, 1.20, 1.25, m.frame),
                    ],
                );
            }
            if s == 1 && oriels && i % 2 == plan as usize % 2 {
                oriel(k, &front, win_u * 0.5, [y0, y1], (uw * 0.60).min(2.7), m);
                k.under_roof([top; 4]);
            } else if s == 1 && (b.level >= 3 || b.level == 2 && i % 2 == 1) {
                k.balcony(
                    &front,
                    win_u * 0.5,
                    y0 + 0.06,
                    (uw * 0.62).min(3.2),
                    1.05,
                    m.trim,
                    m.frame,
                    b.level >= 4 && yard % 2 == 0,
                );
            }
        }
        k.porch_lamp(&front, door_u + 0.72, plinth_h + 2.0, m.frame);
        k.far_block(
            ux,
            uz,
            uw * 0.92,
            unit_d * 0.92,
            0.0,
            top,
            Part::Wall,
            Coat::Wall,
        );

        // One roof for each house, close to the next. A hipped one would leave gaps, so
        // it turns its gable to the street at the ends.
        match roof {
            Top::Flat => {
                k.flat_roof(
                    ux,
                    uz,
                    uw,
                    unit_d,
                    top,
                    0.03,
                    u_wall,
                    Mat::SLAB.rgb(0x8A867E),
                    Mat::METAL.rgb(0x3A3F44),
                    (b.level == 5 && i % 2 == 0).then_some(m.wood),
                );
            }
            Top::Shed => {
                k.shed_roof(
                    ux,
                    uz,
                    uw,
                    unit_d,
                    top + 1.25,
                    top,
                    m.roof,
                    u_wall,
                    m.eave,
                    0.22,
                );
            }
            _ => {
                let end = i == 0 || i + 1 == units;
                let front_gable = gables || (roof == Top::Hip && end && units > 2);
                let (rise, over, verge) = if front_gable {
                    (1.75, 0.14, 0.36)
                } else {
                    (1.65, 0.38, 0.08)
                };
                k.gable_roof(
                    ux,
                    uz,
                    uw,
                    unit_d,
                    top,
                    rise,
                    m.roof,
                    u_wall,
                    m.eave,
                    !front_gable,
                    over,
                    verge,
                );
                if !front_gable && matches!(b.level, 3 | 5) && uw >= 3.6 {
                    k.dormer(
                        ux,
                        uz + unit_d * 0.22,
                        top + 0.35,
                        1.6,
                        1.1,
                        1.7,
                        u_wall,
                        m.roof,
                        m.frame,
                    );
                }
            }
        }

        // Rear wooden deck cleanly clear of rear fence
        let rear_space = (uz - unit_d * 0.5) - fence_back;
        if rear_space > 1.15 {
            let dd = (rear_space - 0.38).clamp(0.85, 1.6);
            k.deck(
                ux,
                uz - unit_d * 0.5 - dd * 0.5,
                uw * 0.66,
                dd,
                0.28,
                m.wood,
                m.plinth,
            );
        }

        // Steps and a path to every door. Beside it is a garden, and before the
        // outer houses a car, clear of the way in.
        let front_face = uz + unit_d * 0.5;
        let yard_d = (fence_front - front_face).max(2.8);
        let door_x = ux + door_u;
        k.stoop(&front, door_u, plinth_h, 1.30, m.plinth);
        k.walkway(door_x, front_face + 0.8, fence_front, 1.05, false);
        let aside = door_x + 0.62;
        let room = ux + uw * 0.5 - aside;
        if (i == 0 || i + 1 == units) && room >= 2.3 {
            let width = room.min(2.6);
            let x = aside + room * 0.5;
            let car = [x, front_face + yard_d * 0.5 + 0.1];
            k.driveway(x, front_face + 0.25, width, (car, true));
        } else {
            k.gate_pier([door_x - 0.78, fence_front], 1.32, true);
        }
        // Dense row/terrace fronts typically have a continuous poured-concrete forecourt apron.
        if b.level <= 2 || (b.level == 3 && yard % 2 == 0) {
            k.apron(
                ux,
                front_face + 0.05,
                Some(fence_front - 0.12),
                unit_w + 0.04,
            );
        }
    }

    // Continuous rear fence & rear trees
    k.fence(if b.level == 1 { 1.0 } else { 1.22 }, None);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Item;

    #[test]
    fn every_country_level_and_lot_size_composes_valid_grounded_homes() {
        let sizes = [[8, 16], [16, 16], [16, 24], [24, 24]];
        for country in Country::ALL {
            for level in 1..=5 {
                for row in [false, true] {
                    for size in sizes {
                        if row && size[0] < 12 {
                            continue;
                        }
                        for style in styles() {
                            let bp = HomeBlueprint {
                                country,
                                level,
                                row,
                                size,
                                style,
                            };
                            let shape = compose(bp);
                            assert!(
                                !shape.mesh.vertices.is_empty() && !shape.mesh.indices.is_empty(),
                                "{bp:?} empty mesh"
                            );
                            assert!(!shape.mesh.far.is_empty(), "{bp:?} missing far blocks");
                            let hw = f32::from(size[0]) * 0.5 + 0.35;
                            let hd = f32::from(size[1]) * 0.5 + 0.35;
                            assert!(
                                shape.mesh.half[0] <= hw && shape.mesh.half[2] <= hd,
                                "{bp:?} exceeds lot bounds: half={:?} vs [{hw}, {hd}]",
                                shape.mesh.half
                            );
                            // Every home has real recessed glass panes and at least one street approach.
                            assert!(
                                shape
                                    .mesh
                                    .vertices
                                    .iter()
                                    .any(|v| v.finish[1] == crate::models::GLASS),
                                "{bp:?} missing glass"
                            );
                            let grounds = &shape.grounds;
                            let doors = grounds.entries.iter().filter(|e| !e.cars);
                            assert!(doors.clone().count() > 0, "{bp:?} no door");
                            // A path leads from every door to the street, and no car
                            // stands on it.
                            for door in doors {
                                let paths = grounds
                                    .strips
                                    .iter()
                                    .filter(|s| (s.x - door.at[0]).abs() < 0.3 && s.width < 2.0);
                                assert!(paths.clone().any(|s| s.to.is_none()), "{bp:?}");
                                let first = paths.map(|s| s.from).fold(f32::MAX, f32::min);
                                assert!(first < door.at[1] + 0.3, "{bp:?} {first} {door:?}");
                                for m in &shape.marks {
                                    let aside = (m.at[0] - door.at[0]).abs();
                                    let car = matches!(m.item, Item::Car { .. });
                                    assert!(!car || aside > 1.2, "{bp:?} car at the door");
                                }
                            }
                            for v in &shape.mesh.vertices {
                                assert!(v.normal != [0; 4], "{bp:?} zero normal");
                            }
                        }
                    }
                }
            }
        }
    }

    /// Every roof on every wall, with every plan and yard among them.
    fn styles() -> impl Iterator<Item = Style> {
        (0..16).map(|i| Style {
            roof: i % 4,
            walls: i / 4,
            plan: (i + i / 4) % 4,
            yard: (i + i / 4 * 3 + 1) % 4,
        })
    }

    /// How far the walls of a house reach, and how high it is.
    fn bulk(b: HomeBlueprint) -> (f32, f32) {
        let shape = compose(b);
        let [x0, z0, x1, z1] = shape.grounds.foot.expect("a home has walls");
        ((x1 - x0) * (z1 - z0), shape.mesh.half[1] * 2.0)
    }

    #[test]
    fn every_level_shows_in_the_size_of_the_house() {
        for country in Country::ALL {
            for (style, size) in styles().flat_map(|s| [(s, [16, 16]), (s, [24, 24])]) {
                for row in [false, true] {
                    let of = |level| {
                        let b = HomeBlueprint {
                            country,
                            level,
                            row,
                            size,
                            style,
                        };
                        let (floor, high) = bulk(b);
                        (b.made().0, floor, high)
                    };
                    let houses: Vec<(Top, f32, f32)> = (1..=5).map(of).collect();
                    for pair in houses.windows(2) {
                        let [(was, floor, high), (top, more, higher)] = [pair[0], pair[1]];
                        // It gets more room, or builds up where there is none beside it.
                        // A new kind of roof can be lower by itself.
                        assert!(
                            more * higher > floor * high * 1.01
                                || higher > high + 1.0
                                || (row && top != was && more >= floor),
                            "{country:?} {style:?} {size:?} row {row}: {houses:?}"
                        );
                    }
                    let [(_, floor, high), .., (_, more, higher)] = houses[..] else {
                        unreachable!()
                    };
                    assert!(more * higher > floor * high * 1.2, "{houses:?}");
                }
            }
        }
    }

    /// A pair of homes that got better is no row.
    #[test]
    fn a_few_households_keep_a_house_of_their_own() {
        let cell = Cell::new(100, 100).unwrap();
        for (slots, row) in [(1, false), (2, false), (4, false), (6, true), (7, true)] {
            let b = HomeBlueprint::pick(Country::Korea, 5, slots, [16.0, 24.0], cell);
            assert_eq!((b.row, b.level), (row, 5));
        }
    }
}
