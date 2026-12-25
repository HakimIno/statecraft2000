//! Houses of one or a few homes, made from a short description as large buildings are.
//!
//! A [`HomeBlueprint`] names a country, a tier, a size of lot and a variant, and always
//! gives the same shape. The house itself is one mesh. Its [yard](ground) is a list of
//! pieces, since the house is level and its yard is not: [`place`] puts both on the
//! land. All of it is presentation.
pub mod ground;
pub mod kit;
pub mod place;

use crate::{
    buildings::Shape,
    companies::Paint,
    models::{Coat, Country, Part},
};
use game_core::grid::Cell;
use ground::{AHEAD, BEHIND, Look};
use kit::{HomeKit, Mat, Opening, Side, WallFrame};

/// Key identifying a cached modular residential mesh.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct HomeBlueprint {
    pub country: Country,
    /// Organic development tier: 1 = Starter, 2 = Established, 3 = Prosperous.
    pub level: u8,
    /// False for detached homes (`1..=2` slots), true for multi-unit row/terrace (`3..=7` slots).
    pub row: bool,
    /// Quantized parcel `[width, depth]` in metres (even steps, clamped `[8..=28, 12..=32]`).
    pub size: [u8; 2],
    /// Architectural archetype & layout variation (`0..4`).
    pub variant: u8,
}

impl HomeBlueprint {
    /// Deterministic blueprint for a residential structure on a lot of `lot_size` metres.
    pub fn pick(country: Country, level: u8, slots: u32, lot_size: [f32; 2], cell: Cell) -> Self {
        let level = level.clamp(1, 3);
        let row = slots >= 3;
        let snap = |m: f32, lo: u8, hi: u8| -> u8 {
            let even = ((m / 2.0).floor() as i32 * 2).clamp(i32::from(lo), i32::from(hi));
            even as u8
        };
        let size = [snap(lot_size[0], 8, 28), snap(lot_size[1], 12, 32)];
        let (x, z) = cell.coordinates();
        let h = hash_cell(x, z, 7);
        Self {
            country,
            level,
            row,
            size,
            variant: (h % 4) as u8,
        }
    }

    pub fn seed(&self) -> u32 {
        let mut h = 0x811c_9dc5_u32;
        for v in [
            self.country as u32,
            u32::from(self.level),
            u32::from(self.row),
            u32::from(self.size[0]),
            u32::from(self.size[1]),
            u32::from(self.variant),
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

/// Bricks as they are burnt in each country. Paint never has these colours.
const BRICKS: [&[u32]; 4] = [
    &[0x7F7D78, 0x8B8882, 0x72706C],
    &[0x7A5B4D, 0x8E7F70, 0x66584F],
    &[0x8A5343, 0x75594D, 0x9C8573, 0xA89A88, 0x6A564E],
    &[0x8C5A48, 0xA08873],
];

/// The colours of a house: bricks for a wall of bricks, and render or siding for
/// others.
pub fn paint_of(b: HomeBlueprint, cell: Cell) -> Paint {
    let HomeBlueprint {
        country,
        level,
        row,
        variant,
        ..
    } = b;
    let (x, z) = cell.coordinates();
    let pick = |slice: &[u32], salt: u32| slice[hash_cell(x, z, salt) as usize % slice.len()];
    let (walls, roofs): (&[u32], &[u32]) = match (country, level) {
        (Country::China, 1) => (
            &[0xC2B9A9, 0xB8B0A2, 0xAFA799, 0xC6BEB1, 0xB3ACA2],
            &[0x4C5258, 0x43494E, 0x585652],
        ),
        (Country::China, 2) => (
            &[0xCCC4B5, 0xC3BAA9, 0xB8AFA2, 0xC1BAB0, 0xB4AEA2],
            &[0x454C52, 0x545A5F, 0x62453A, 0x3E464C],
        ),
        (Country::China, _) => (
            &[0xCFC8BA, 0xC6BBA9, 0xBCB1A0, 0xC5C0B7, 0xB7AFA1],
            &[0x3C444A, 0x4C5258, 0x604338, 0x464E54],
        ),
        (Country::Japan, 1) => (
            &[0xC2BAAB, 0xB8AF9F, 0xAEA89C, 0xC5BFB3, 0xA9A699],
            &[0x4E565C, 0x5C4E44, 0x46524C, 0x55595B],
        ),
        (Country::Japan, 2) => (
            &[0xC7C2B8, 0xBEB6A9, 0xB3AB9D, 0xACB1B3, 0xB9B09E, 0xAAB0A5],
            &[0x424B52, 0x535B60, 0x614438, 0x3A4550, 0x475347],
        ),
        (Country::Japan, _) => (
            &[0xCCC8BF, 0xC3BCB0, 0x4E5359, 0xBAB6AC, 0xA9AEB3, 0xC5BEB0],
            &[0x3B434B, 0x485056, 0x5A3F35, 0x424D46],
        ),
        (Country::Korea, 1) => (
            &[0xBEB6A2, 0xB1A898, 0xC4BDB0, 0xA69E91],
            &[0x4A5054, 0x526056, 0x625045],
        ),
        (Country::Korea, 2) => (
            &[0xC1BEB6, 0xB8B4AA, 0xADAAA2, 0xB9B2A0, 0xA19E97],
            &[0x42494F, 0x505E53, 0x625046, 0x3A424A, 0x614339],
        ),
        (Country::Korea, _) => (
            &[0xC4C2BB, 0xBAB7AF, 0xAFACA5, 0xBCB7AD, 0xB1ACA1],
            &[0x3B4248, 0x485054, 0x505D53, 0x5A483D],
        ),
        (Country::Singapore, 1) => (
            &[0xC6C0B4, 0xBCB4A6, 0xB0BCB6, 0xC2B6AC, 0xB6BCB1],
            &[0x865645, 0x7A4B3C, 0x5E6260, 0x704538],
        ),
        (Country::Singapore, 2) => (
            &[0xCBC7BF, 0xC4BDAD, 0xB0BBB5, 0xC3B6AC, 0xB3BAC0, 0xC6C0B5],
            &[0x865645, 0x7D4E3F, 0x4C5358, 0x704538, 0x8F654E],
        ),
        (Country::Singapore, _) => (
            &[0xCFCAC1, 0xC8C1B4, 0xBFB7AA, 0xB8C0BB, 0xCBC6BC],
            &[0x464D52, 0x7E4F40, 0x564B42, 0x3B434A],
        ),
    };
    const ACCENTS: &[u32] = &[
        0x345C5C, 0x6E332C, 0x314A6B, 0x3C5A3E, 0x886239, 0x3E464B, 0x7D4A34,
    ];
    let of = mats_for(country, level, variant).wall_main.layer;
    let walls = if of == Mat::BRICK.layer {
        BRICKS[country as usize]
    } else if of == Mat::FACING.layer {
        &[0xD0CFC8, 0xC7C6BE, 0xCEC9BC, 0xBFC2C0]
    } else {
        walls
    };
    Paint {
        wall: pick(walls, 17),
        roof: pick(roofs, 23),
        accent: pick(ACCENTS, if row { 31 } else { 29 }),
        show: (hash_cell(x, z, 37) & 0xFF) as u8,
    }
}

/// Country-specific material palette for modular components.
struct StyleMats {
    wall_main: Mat,
    wall_lower: Mat,
    roof: Mat,
    plinth: Mat,
    trim: Mat,
    /// The edge of the roof and its gutter.
    eave: Mat,
    frame: Mat,
    wood: Mat,
    /// The walls of the wing, where they differ from the house.
    wing: Option<Mat>,
    fence_base: Mat,
    fence_cap: Mat,
    fence_slat: Option<Mat>,
    /// The posts of the gate.
    pier: Mat,
    shutter: Option<Mat>,
    quoins: bool,
    curved_heritage: bool,
}

fn mats_for(country: Country, level: u8, variant: u8) -> StyleMats {
    let dark = Mat::METAL.rgb(0x2F3438);
    let white_trim = Mat::CAST.rgb(0xBEBAB0);
    let stone_trim = Mat::STONE.rgb(0x989288);
    let poured = Mat::SLAB.rgb(0x8E8B83);
    match country {
        Country::China => {
            let grey_brick = Mat::BRICK.rgb(0x7C7A75);
            let red_wood = Mat::WOOD.rgb(0x6B3A2E);
            let dark_wood = Mat::WOOD.rgb(0x5E3E2A);
            // Mostly cement plaster render, with occasional glazed white tile villas.
            let wall_main = match (level, variant) {
                (2 | 3, 2) => Mat::FACING.wall(),
                _ => Mat::PLASTER.wall(),
            };
            let wall_lower = match (level, variant) {
                (1, 1 | 3) => grey_brick,
                (2, 1) => Mat::ASHLAR.rgb(0x96938B),
                (3, 0) => Mat::GRANITE.rgb(0x88857E),
                (3, 1) => Mat::TRAVERTINE.rgb(0xCBBFA9),
                _ => wall_main,
            };
            StyleMats {
                wall_main,
                wall_lower,
                roof: if variant == 2 && level >= 2 {
                    Mat::SLATE.roof()
                } else {
                    Mat::TILES.roof()
                },
                plinth: if level <= 2 {
                    poured
                } else {
                    Mat::GRANITE.rgb(0x76746E)
                },
                trim: if level == 3 { stone_trim } else { dark_wood },
                eave: dark_wood,
                frame: if level == 1 || variant == 0 {
                    red_wood
                } else {
                    dark
                },
                wood: if variant == 0 { red_wood } else { dark_wood },
                fence_base: if level == 1 && variant % 2 == 1 {
                    grey_brick
                } else {
                    Mat::PLASTER.wall()
                },
                wing: None,
                pier: if level == 1 {
                    grey_brick
                } else if variant == 2 {
                    Mat::FACING.rgb(0x7A3A30)
                } else {
                    Mat::PLASTER.wall()
                },
                fence_cap: if variant == 0 {
                    Mat::TILES.roof()
                } else {
                    Mat::SLAB.rgb(0x9C9990)
                },
                fence_slat: if level == 2 && variant == 2 {
                    Some(Mat::SLAT.rgb(0x634430))
                } else {
                    None
                },
                shutter: if variant == 1 && level >= 2 {
                    Some(dark_wood)
                } else {
                    None
                },
                quoins: false,
                curved_heritage: variant == 0 || (level == 1 && variant == 1),
            }
        }
        Country::Japan => {
            let hinoki = Mat::WOOD.rgb(0x8C6C50);
            let cedar = Mat::WOOD.rgb(0x5E4636);
            // Textured mortar/plaster render alongside ceramic siding boards.
            let wall_main = match (level, variant) {
                (1 | 2, 0) | (_, 2) => Mat::CERAMIC.wall(),
                (3, 1) => Mat::PAINTED.wall(),
                _ => Mat::PLASTER.wall(),
            };
            let wall_lower = match (level, variant) {
                (2, 3) => Mat::CERAMIC.rgb(0x7C776E),
                (3, 1) => Mat::CONCRETE.rgb(0xA9A69E),
                (3, 2) => Mat::CERAMIC.rgb(0x5A5B5C),
                _ => wall_main,
            };
            let blocks = Mat {
                metres: 1.6,
                ..Mat::ASHLAR.rgb(0xA2A098)
            };
            let roof = match (level, variant) {
                (1, 1) => Mat::CORRUGATED.roof(),
                (1, 2) => Mat::SHINGLE.roof(),
                (2, 2) => Mat::SHINGLE.roof(),
                (2, 3) => Mat::SEAM.roof(),
                (3, 1 | 2) => Mat::SEAM.roof(),
                _ => Mat::TILES.roof(),
            };
            StyleMats {
                wall_main,
                wall_lower,
                roof,
                plinth: Mat::SLAB.rgb(0x8D8B84),
                trim: if variant == 1 && level >= 2 {
                    dark
                } else {
                    cedar
                },
                eave: if variant == 0 { cedar } else { dark },
                frame: if variant == 0 { cedar } else { dark },
                wood: hinoki,
                wing: None,
                pier: blocks,
                fence_base: if variant == 1 {
                    Mat::PLASTER.wall()
                } else {
                    blocks
                },
                fence_cap: Mat::SLAB.rgb(0x9A978F),
                fence_slat: (variant >= 2).then_some(Mat::SLAT.rgb(0x524840)),
                shutter: None,
                quoins: false,
                curved_heritage: variant == 0 && level == 3,
            }
        }
        Country::Korea => {
            let pine = Mat::WOOD.rgb(0x7A5C45);
            // Cement plaster render alongside classic red-brick and sawn granite wings.
            let brick = Mat::BRICK.rgb(0x8B604D);
            let wall_main = match (level, variant) {
                (1, 0 | 1) | (2, 1) => Mat::BRICK.wall(),
                (2 | 3, 3) | (3, 1) => Mat::ASHLAR.wall(),
                _ => Mat::PLASTER.wall(),
            };
            let wall_lower = match (level, variant) {
                (2 | 3, 2) => Mat::BRICK.rgb(0x5A4F4A),
                (3, 0) => Mat::ASHLAR.rgb(0xA6A39B),
                _ => wall_main,
            };
            let wing = match (level, variant) {
                (2, 0 | 3) | (3, 1 | 3) => Some(brick),
                (2, 1) => Some(Mat::ASHLAR.rgb(0xC2BFB6)),
                _ => None,
            };
            let ashlar = Mat::ASHLAR.rgb(0xB4B1A8);
            let roof = match (level, variant) {
                (1, 0) => Mat::SHINGLE.roof(),
                (2, 0 | 1) | (3, 0) => Mat::TILES.roof(),
                _ => Mat::SEAM.roof(),
            };
            StyleMats {
                wall_main,
                wall_lower,
                roof,
                plinth: if level <= 2 {
                    poured
                } else {
                    Mat::GRANITE.rgb(0x827F78)
                },
                trim: if variant == 1 && level == 2 {
                    white_trim
                } else {
                    stone_trim
                },
                eave: Mat::METAL.rgb(0x3E4347),
                frame: if variant == 1 && level == 2 {
                    white_trim
                } else {
                    dark
                },
                wood: pine,
                wing,
                pier: if level == 1 { wall_main } else { ashlar },
                fence_base: if level == 1 || variant == 2 {
                    Mat::PLASTER.wall()
                } else {
                    ashlar
                },
                fence_cap: Mat::SLAB.rgb(0x9C9890),
                fence_slat: (level == 2 && variant == 2).then_some(Mat::SLAT.rgb(0x745842)),
                shutter: None,
                quoins: false,
                curved_heritage: variant == 0 && level == 3,
            }
        }
        Country::Singapore => {
            let teak = Mat::WOOD.rgb(0x74533B);
            let green_shut = Mat::WOOD.rgb(0x365546);
            let wall_main = if level == 3 && variant == 2 {
                Mat::PAINTED.wall()
            } else {
                Mat::PLASTER.wall()
            };
            let wall_lower = if level == 3 && variant == 2 {
                Mat::STONE.rgb(0x989082)
            } else {
                wall_main
            };
            let roof = match (level, variant) {
                (1, 1) => Mat::CORRUGATED.roof(),
                (2, 2 | 3) => Mat::SEAM.roof(),
                (3, 1 | 2) => Mat::SEAM.roof(),
                _ => Mat::TILES.roof(),
            };
            StyleMats {
                wall_main,
                wall_lower,
                roof,
                plinth: if level <= 2 {
                    Mat::SLAB.rgb(0x908B80)
                } else {
                    Mat::STONE.rgb(0x948D80)
                },
                trim: white_trim,
                eave: if variant == 0 { white_trim } else { dark },
                frame: if variant == 0 { teak } else { dark },
                wood: teak,
                wing: None,
                pier: Mat::PLASTER.wall(),
                fence_base: Mat::PLASTER.wall(),
                fence_cap: Mat::SLAB.rgb(0xACA89E),
                fence_slat: (level >= 2).then_some(Mat::METAL.rgb(0x464B4E)),
                shutter: if variant == 0 || level == 1 {
                    Some(green_shut)
                } else {
                    None
                },
                quoins: variant == 0 && level >= 2,
                curved_heritage: false,
            }
        }
    }
}

/// Build the complete modular [`Shape`] for a [`HomeBlueprint`].
pub fn compose(b: HomeBlueprint) -> Shape {
    let look = Look {
        country: b.country,
        level: b.level,
        variant: b.variant,
    };
    let mut k = HomeKit::new(b.seed(), look);
    let mats = mats_for(b.country, b.level, b.variant);
    let lot_w = f32::from(b.size[0]);
    let lot_d = f32::from(b.size[1]);
    if b.row {
        compose_row(&mut k, b, &mats, lot_w, lot_d);
    } else if lot_w <= 10.5 {
        compose_narrow(&mut k, b, &mats, lot_w, lot_d);
    } else {
        compose_detached(&mut k, b, &mats, lot_w, lot_d);
    }
    k.garden([lot_w, lot_d], b.seed());
    let grounds = std::mem::take(&mut k.grounds);
    let (mesh, marks) = k.finish();
    Shape {
        mesh,
        marks,
        grounds,
        glass: Shape::WINDOWS,
    }
}

/// The roof of a detached house.
#[derive(Clone, Copy, PartialEq)]
enum Top {
    Curved,
    Flat,
    /// Higher at the street than behind.
    Shed,
    Hip,
    Gable,
}

impl Top {
    fn of(b: HomeBlueprint, m: &StyleMats) -> Self {
        if m.curved_heritage {
            Self::Curved
        } else if b.level == 3 && b.variant == 1 {
            Self::Flat
        } else if b.variant == 3 && b.level >= 2 && b.country != Country::China {
            Self::Shed
        } else if b.variant == 2
            || b.country == Country::Singapore
            || (b.country == Country::China && b.variant == 3)
        {
            Self::Hip
        } else {
            Self::Gable
        }
    }

    /// How high it hangs over the front, right, back and left walls that end at `y`.
    /// All roof types carry overhanging eaves or verges around all four faces.
    fn eaves(self, y: f32) -> [f32; 4] {
        [y; 4]
    }
}

/// Modular detached residence adapting cleanly to small (16×16), deep (16×24),
/// and grand estate (24×24) lots across Lv.1 Starter → Lv.2 Family → Lv.3 Villa.
fn compose_detached(k: &mut HomeKit, b: HomeBlueprint, m: &StyleMats, lot_w: f32, lot_d: f32) {
    let hw = lot_w * 0.5;
    let hd = lot_d * 0.5;
    let fence_back = BEHIND - hd;
    let fence_front = hd - AHEAD;
    let drive_right = b.variant.is_multiple_of(2);
    let drive_sign = if drive_right { 1.0_f32 } else { -1.0 };

    // Driveway width scales with level & lot width (Lv.1 humble compact bay, Lv.3 grand double drive)
    let drive_w = match (b.level, lot_w >= 20.0) {
        (1, _) => 2.75,
        (2, _) => 3.25,
        (_, true) => 4.8,
        (_, false) => 3.55,
    };
    let drive_x = drive_sign * (hw - drive_w * 0.5 - 0.55);

    // Main house footprint scales organically with level & lot size:
    // Lv.1 = compact 1-storey starter cottage
    // Lv.2 = articulated 2-storey L-shape / main+porch family home
    // Lv.3 = grand multi-wing / cantilevered 2-3 storey villa filling deep/wide estate lots!
    let avail_w = (lot_w - drive_w - 2.2).max(5.6);
    let (main_w, main_d, storeys, floor_h, plinth_h) = match b.level {
        1 => (
            avail_w.clamp(5.8, 8.6),
            (lot_d * 0.42).clamp(5.6, 7.6),
            1_u8,
            2.85_f32,
            0.38_f32,
        ),
        2 => (
            (avail_w + 0.6).clamp(7.4, 11.2),
            (lot_d * 0.48).clamp(7.0, 9.4),
            2_u8,
            2.95_f32,
            0.48_f32,
        ),
        _ => (
            (lot_w * 0.68).clamp(9.4, 16.4),
            (lot_d * 0.50).clamp(7.8, 11.4),
            if b.variant == 2 && lot_w < 20.0 { 3 } else { 2 },
            3.15_f32,
            0.55_f32,
        ),
    };

    // Shift main volume slightly opposite the driveway so carport & front garden breathe cleanly.
    let main_x = if b.level == 3 && lot_w < 18.0 && b.variant == 1 {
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

    let roof = Top::of(b, m);
    // Ground floor weathers under upper-storey slab/balcony line, or roof eaves on 1-storey homes.
    k.under_roof(if storeys >= 2 {
        [one_top; 4]
    } else {
        roof.eaves(total_top)
    });

    // Ground floor openings
    let door_mat = if b.variant == 2 {
        Mat::WOOD.accent()
    } else {
        m.wood
    };
    let mut front_g = vec![Opening::door(
        door_u,
        plinth_h,
        if b.level == 3 { 1.45 } else { 1.15 },
        if b.level == 3 { 2.40 } else { 2.20 },
        door_mat,
        m.frame,
    )];
    let liv_w = (main_w * 0.36).clamp(1.7, 3.6);
    let mut living_op = if b.level >= 2 && (b.country == Country::Singapore || b.variant >= 2) {
        Opening::sliding(living_u, plinth_h + 0.04, liv_w, floor_h - 0.62, m.frame)
    } else {
        Opening::window(living_u, plinth_h + 0.72, liv_w, 1.48, m.frame)
    };
    if let Some(sh) = m.shutter {
        living_op = living_op.with_shutter(sh);
    }
    if b.level >= 2 && b.variant != 1 {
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
    k.under_roof(roof.eaves(total_top));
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
    let has_wing = b.level >= 2 && (lot_d >= 16.0 || lot_w >= 18.0);
    if has_wing {
        let wing_w = (main_w * 0.46).clamp(3.6, 6.2);
        let wing_d = (lot_d * 0.20).clamp(2.4, 4.2);
        let wing_x = main_x - drive_sign * (main_w * 0.5 - wing_w * 0.5);
        let wing_z = main_z + main_d * 0.5 + wing_d * 0.5 - 0.12;
        if wing_z + wing_d * 0.5 < fence_front - 2.0 {
            let wing_top = if b.level == 3 && b.variant % 2 == 1 {
                total_top
            } else {
                one_top
            };
            k.plinth(wing_x, wing_z, wing_w, wing_d, plinth_h, m.plinth, m.trim);
            let wf = WallFrame::of(wing_x, wing_z, wing_w, wing_d, Side::Front);
            let wr = WallFrame::of(wing_x, wing_z, wing_w, wing_d, Side::Right);
            let wl = WallFrame::of(wing_x, wing_z, wing_w, wing_d, Side::Left);
            let win_w = (wing_w * 0.58).clamp(1.6, 3.2);
            // A gable to the street, a flat roof, a terrace or a lean-to.
            k.under_roof(match (wing_top > one_top + 0.5, b.level) {
                (true, 3) if b.variant != 1 => [0.0, wing_top, 0.0, wing_top],
                (true, _) => [wing_top; 4],
                (false, 3) => [one_top; 4],
                (false, _) => [one_top, 0.0, 0.0, 0.0],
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
            if wing_top > one_top + 0.5 {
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
                if b.level == 3 && b.variant == 1 {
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
                // Single-storey forward bay gets a sloped roof or walkable 2nd-floor terrace!
                if b.level == 3 {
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
    let porch_d = if b.level == 1 { 1.15 } else { 1.55 };
    k.entry_porch(
        &front,
        door_u,
        plinth_h,
        one_top - 0.12,
        if b.level == 3 { 2.6 } else { 2.0 },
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
            b.level == 3 || b.variant >= 2,
        );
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

    // 5. Roof Module (5 non-boxy silhouettes across country, level & variant!)
    let roof_over = match b.level {
        1 => 0.42,
        2 => 0.58,
        _ => 0.78,
    };
    if roof == Top::Curved {
        k.curved_roof(
            main_x,
            main_z,
            main_w,
            main_d,
            total_top,
            match b.level {
                1 => 1.60,
                2 => 2.30,
                _ => 2.75,
            },
            m.roof,
            m.wood,
            m.wall_main,
            roof_over + 0.15,
        );
    } else if roof == Top::Flat {
        // Architectural cantilevered flat pavilion roof with rooftop cedar pergola!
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
            Some(m.wood),
        );
    } else if roof == Top::Shed {
        // Modern asymmetric mono-pitch shed roof (rising proudly toward the street
        // while keeping the rear facade low and intimate).
        k.shed_roof(
            main_x,
            main_z,
            main_w,
            main_d,
            total_top + 1.45,
            total_top,
            m.roof,
            m.wall_main,
            m.eave,
            roof_over,
        );
    } else if roof == Top::Hip {
        // Broad overhanging hipped roof
        k.hip_roof(
            main_x,
            main_z,
            main_w,
            main_d,
            total_top,
            match b.level {
                1 => 1.55,
                2 => 2.15,
                _ => 2.65,
            },
            m.roof,
            m.eave,
            roof_over,
        );
    } else {
        // Classic pitched gable with optional dormer & chimney on Lv.2–3
        let rise = match b.level {
            1 => 1.60,
            2 => 2.25,
            _ => 2.75,
        };
        k.gable_roof(
            main_x,
            main_z,
            main_w,
            main_d,
            total_top,
            rise,
            m.roof,
            m.wall_main,
            m.eave,
            true,
            roof_over,
            0.42,
        );
        if b.level >= 2 && main_w >= 7.5 {
            k.dormer(
                main_x - drive_sign * 1.3,
                main_z + main_d * 0.22,
                total_top + 0.45,
                1.75,
                1.25,
                1.8,
                m.wall_main,
                m.roof,
                m.frame,
            );
            if b.country != Country::Singapore {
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
    }

    // 6. Driveway / Carport + Real Parked Vehicles + Seamless Street Approach!
    let drive_d = (hd - main_z).clamp(4.8, 7.6);
    let drive_z = fence_front - drive_d * 0.5 + 0.25;
    let start = drive_z - drive_d * 0.5;
    let car = ([drive_x, drive_z + 0.2], b.level == 1);
    if b.level == 3 && lot_w >= 20.0 {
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
    if b.level == 2 {
        k.carport([drive_x, drive_z], [drive_w, drive_d.min(5.6)], drive_right);
    }

    // 7. Front Walkway + Concrete Courtyard Apron + Fence-to-Fence Enclosure + Gate Piers!
    let walk_x = main_x + door_u;
    let walk_w = if b.level == 3 { 1.55 } else { 1.25 };
    k.walkway(
        walk_x,
        main_z + main_d * 0.5 + porch_d,
        fence_front,
        walk_w,
        b.level == 3 && b.variant % 2 == 1,
    );
    // Everyday urban/suburban homes frequently pour a concrete front apron joining
    // the porch and driveway, leaving side/rear soil for gardens and trees.
    if b.level == 1 || (b.level == 2 && b.variant % 2 == 1) {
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

    let fence_h = match b.level {
        1 => 1.05,
        2 => 1.45,
        _ => 1.65,
    };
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
    if b.level == 3 && (lot_d >= 20.0 || lot_w >= 18.0) {
        let is_pool = b.country == Country::Singapore || b.variant == 1;
        let wx = if drive_right { -hw + 3.2 } else { hw - 3.2 };
        let wz = if lot_d >= 22.0 {
            fence_back + 2.4
        } else {
            front_yard_z.min(fence_front - 1.8)
        };
        k.water_feature([wx, wz], is_pool);
    }
}

/// Compact narrow-lot urban home (`8×16 m` / `10×16 m` starter or urban slim townhouse).
fn compose_narrow(k: &mut HomeKit, b: HomeBlueprint, m: &StyleMats, lot_w: f32, lot_d: f32) {
    let hd = lot_d * 0.5;
    let w = (lot_w - 1.1).clamp(5.6, 8.8);
    let d = (lot_d * 0.50).clamp(6.4, 8.8);
    let z = -1.2;
    let storeys = b.level.clamp(1, 3);
    // Cars drive in, so the floor of a house with a garage lies low.
    let garage = b.level >= 2 && w >= 6.4;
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
    let gabled = b.variant.is_multiple_of(2);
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
                b.level == 3,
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

    // Street-facing pitched gable or modern shed roof
    if gabled {
        k.gable_roof(
            0.0,
            z,
            w,
            d,
            total_top,
            1.65,
            m.roof,
            m.wall_main,
            m.eave,
            false,
            0.34,
            0.42,
        );
    } else {
        k.shed_roof(
            0.0,
            z,
            w,
            d,
            total_top,
            total_top + 1.25,
            m.roof,
            m.wall_main,
            m.eave,
            0.34,
        );
    }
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

/// Multi-unit staggered terrace / row houses scaling cleanly across ANY lot width
/// (e.g. 2 units on 10 m, 3 units on 16 m, 4–5 units on 24 m) and across Lv.1–3!
fn compose_row(k: &mut HomeKit, b: HomeBlueprint, m: &StyleMats, lot_w: f32, lot_d: f32) {
    let hd = lot_d * 0.5;
    let units = ((lot_w / 5.0).round() as usize).clamp(2, 5);
    let usable_w = lot_w - 0.40;
    let unit_w = usable_w / units as f32;
    let unit_d = (lot_d * 0.48).clamp(6.8, 9.2);
    let base_z = -((hd - unit_d * 0.5 - 2.4).clamp(0.4, 3.6));
    let storeys = match b.level {
        1 => 2_u8,
        2 => 2_u8,
        _ => 3_u8,
    };
    let plinth_h = 0.38;
    let floor_h = if b.level == 3 { 3.05 } else { 2.90 };
    let fence_back = BEHIND - hd;
    let fence_front = hd - 0.42;

    // A terrace is built at once, of one wall. Some have gables to the street.
    let gables = b.variant.is_multiple_of(2);
    let u_wall = m.wall_main;

    for i in 0..units {
        let ux = -usable_w * 0.5 + (i as f32 + 0.5) * unit_w;
        let stagger = if i % 2 == 1 { 0.42 } else { 0.0 };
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
        let lean_to =
            b.country == Country::Singapore && b.level >= 2 && b.variant.is_multiple_of(2);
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
            if s == 1 {
                k.balcony(
                    &front,
                    win_u * 0.5,
                    y0 + 0.06,
                    (uw * 0.62).min(3.2),
                    1.05,
                    m.trim,
                    m.frame,
                    b.level >= 2 && i % 2 == 1,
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

        // Staggered roof per unit
        if lean_to {
            k.shed_roof(
                ux,
                uz,
                uw,
                unit_d,
                top,
                top + 1.25,
                m.roof,
                u_wall,
                m.eave,
                0.22,
            );
        } else if gables && i % 2 == 1 {
            k.gable_roof(
                ux, uz, uw, unit_d, top, 1.75, m.roof, u_wall, m.eave, false, 0.14, 0.36,
            );
        } else {
            k.gable_roof(
                ux, uz, uw, unit_d, top, 1.65, m.roof, u_wall, m.eave, true, 0.38, 0.08,
            );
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
        if b.level <= 2 || b.variant.is_multiple_of(2) {
            k.apron(
                ux,
                front_face + 0.05,
                Some(fence_front - 0.12),
                unit_w + 0.04,
            );
        }
    }

    // Continuous rear fence & rear trees
    k.fence(1.22, None);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Item;

    #[test]
    fn every_country_level_and_lot_size_composes_valid_grounded_homes() {
        let sizes = [[8, 16], [16, 16], [16, 24], [24, 24]];
        for country in Country::ALL {
            for level in 1..=3 {
                for row in [false, true] {
                    for size in sizes {
                        if row && size[0] < 12 {
                            continue;
                        }
                        for variant in 0..4 {
                            let bp = HomeBlueprint {
                                country,
                                level,
                                row,
                                size,
                                variant,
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

    #[test]
    fn higher_levels_grow_taller_than_starter_homes() {
        for country in Country::ALL {
            let l1 = compose(HomeBlueprint {
                country,
                level: 1,
                row: false,
                size: [16, 16],
                variant: 0,
            });
            let l2 = compose(HomeBlueprint {
                country,
                level: 2,
                row: false,
                size: [16, 16],
                variant: 0,
            });
            let l3 = compose(HomeBlueprint {
                country,
                level: 3,
                row: false,
                size: [24, 24],
                variant: 0,
            });
            assert!(
                l2.mesh.half[1] > l1.mesh.half[1] + 0.5,
                "{country:?} L2 ({}) not taller than L1 ({})",
                l2.mesh.half[1] * 2.0,
                l1.mesh.half[1] * 2.0
            );
            assert!(
                l3.mesh.half[0] > l2.mesh.half[0] + 1.0 && l3.mesh.half[1] >= l2.mesh.half[1],
                "{country:?} L3 ({:?}) did not expand over L2 ({:?})",
                l3.mesh.half,
                l2.mesh.half
            );
        }
    }
}
