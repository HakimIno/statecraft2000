//! What sets one house apart from the next: the shape of its roof, its walls, its plan,
//! its fence and its colours. Each is chosen by itself from what its country builds, and
//! houses beside each other never choose alike. Presentation only.
use super::{HomeBlueprint, hash_cell, kit::Mat};
use crate::{companies::Paint, models::Country};
use game_core::grid::Cell;

/// Four choices of four each. They follow from the place, so a house keeps its own as
/// its people make it better.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Style {
    pub roof: u8,
    pub walls: u8,
    pub plan: u8,
    pub yard: u8,
}

impl Style {
    /// Counts on from one lot to the next. Houses that touch, or face each other, have
    /// other numbers, so they get other roofs, and where a roof comes round again it
    /// stands on other walls.
    fn along(cell: Cell) -> u32 {
        let (x, z) = cell.coordinates();
        x + 3 * z
    }

    /// Changes the order from one block to the next, so that no street counts up.
    fn block(cell: Cell, salt: u32) -> u32 {
        let (x, z) = cell.coordinates();
        hash_cell(x / 8, z / 8, salt)
    }

    pub fn of(cell: Cell) -> Self {
        let (x, z) = cell.coordinates();
        let along = Self::along(cell);
        let roof = (along ^ Self::block(cell, 3)) % 4;
        let walls = ((along + along / 4) ^ Self::block(cell, 5)) % 4;
        Self {
            roof: roof as u8,
            walls: walls as u8,
            plan: (hash_cell(x, z, 7) % 4) as u8,
            yard: (hash_cell(x, z, 11) % 4) as u8,
        }
    }

    /// The drive lies to the right of the house.
    pub fn drive_right(self) -> bool {
        self.plan.is_multiple_of(2)
    }

    /// Deep and close to its neighbour, instead of broad along the street.
    pub fn deep(self) -> bool {
        self.plan >= 2
    }
}

/// How far the materials of a house go: plain, good or fine.
pub fn grade(level: u8) -> u8 {
    match level {
        0 | 1 => 1,
        2 | 3 => 2,
        _ => 3,
    }
}

/// The shape of a roof.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Top {
    /// Hipped with gables, and eaves that rise at the corners.
    Curved,
    Flat,
    /// Higher at the street than behind.
    Shed,
    Hip,
    /// The ridge runs along the street.
    Gable,
    /// The ridge runs away from the street.
    Front,
}

/// The four roofs that a country puts on houses this good, and what covers them.
fn roofs(country: Country, grade: u8) -> [(Top, Mat); 4] {
    use Top::*;
    let tiles = Mat::TILES.roof();
    let slate = Mat::SLATE.roof();
    let seam = Mat::SEAM.roof();
    let shingle = Mat::SHINGLE.roof();
    let sheet = Mat::CORRUGATED.roof();
    match (country, grade) {
        (Country::China, 1) => [
            (Gable, tiles),
            (Front, tiles),
            (Hip, tiles),
            (Curved, tiles),
        ],
        (Country::China, 2) => [(Curved, tiles), (Gable, tiles), (Hip, slate), (Flat, slate)],
        (Country::China, _) => [(Curved, tiles), (Hip, slate), (Flat, slate), (Front, tiles)],
        (Country::Japan, 1) => [(Gable, tiles), (Shed, sheet), (Hip, shingle), (Front, seam)],
        (Country::Japan, 2) => [
            (Gable, tiles),
            (Shed, seam),
            (Hip, shingle),
            (Front, shingle),
        ],
        (Country::Japan, _) => [(Curved, tiles), (Shed, seam), (Flat, seam), (Hip, tiles)],
        (Country::Korea, 1) => [(Gable, shingle), (Flat, seam), (Hip, tiles), (Front, sheet)],
        (Country::Korea, 2) => [(Gable, seam), (Flat, seam), (Hip, tiles), (Shed, seam)],
        (Country::Korea, _) => [(Curved, tiles), (Flat, seam), (Shed, seam), (Front, seam)],
        (Country::Singapore, 1) => [(Hip, tiles), (Shed, sheet), (Gable, tiles), (Front, tiles)],
        (Country::Singapore, 2) => [(Hip, tiles), (Shed, seam), (Front, tiles), (Flat, seam)],
        (Country::Singapore, _) => [(Hip, tiles), (Flat, seam), (Shed, seam), (Front, seam)],
    }
}

impl HomeBlueprint {
    /// The shape of its roof and what it is made of.
    pub fn made(&self) -> (Top, StyleMats) {
        let grade = grade(self.level);
        let (top, roof) = roofs(self.country, grade)[usize::from(self.style.roof % 4)];
        (top, mats_for(self.country, grade, self.style.walls, roof))
    }
}

/// Bricks as they are burnt in each country. Paint never has these colours.
const BRICKS: [&[u32]; 4] = [
    &[0x7F7D78, 0x8B8882, 0x72706C, 0x8C7468],
    &[0x7A5B4D, 0x8E7F70, 0x66584F, 0x99806A],
    &[0x8A5343, 0x75594D, 0x9C8573, 0xA89A88, 0x6A564E],
    &[0x8C5A48, 0xA08873, 0x9A6A55],
];
/// Glazed tiles and sawn stone.
const FACINGS: &[u32] = &[0xD0CFC8, 0xBFC2C0, 0xCEC4B0, 0xB4B8B6, 0xC9B9A2];

/// What people paint their walls with, plain houses first and then fine ones. The next
/// house takes the next colour, so warm, cool, light and dark ones take turns.
fn walls(country: Country, fine: bool) -> &'static [u32] {
    match (country, fine) {
        // Lime and cement, yellow earth, grey brick dust and a little red.
        (Country::China, false) => &[
            0xD0C8B8, 0xBDA787, 0xA9ADAB, 0xC6B69A, 0xAC8D7D, 0xC9C6BE, 0xA4A78F, 0xCBB494,
        ],
        (Country::China, true) => &[
            0xD8D3C7, 0xC0AA8B, 0x9FA6A8, 0xD0BFA1, 0xB79684, 0xC6C9C6, 0xB3AE97, 0x8C8A86,
        ],
        // Mortar, brown and charcoal siding, moss and dull blue.
        (Country::Japan, false) => &[
            0xCFC9BC, 0x8C7968, 0xAFB4B4, 0xC2B093, 0x737A7D, 0xBDB7A8, 0x98A08E, 0xA38E7A,
        ],
        (Country::Japan, true) => &[
            0xDAD6CC, 0x565B5F, 0xBFB49F, 0x7E6C5D, 0xB4BABC, 0x5F6C74, 0xC9BA9B, 0x9CA393,
        ],
        // Ivory, bare cement, sand and slate.
        (Country::Korea, false) => &[
            0xCCC5B4, 0xA3A4A1, 0xC0A990, 0xD0CEC7, 0x9AA294, 0xB69886, 0xB4B0A5, 0x84898B,
        ],
        (Country::Korea, true) => &[
            0xDAD8D1, 0x8A8E90, 0xC9B398, 0xBDBBB4, 0x646A6E, 0xC4A792, 0xA6AD9F, 0xD0C6B2,
        ],
        // Shophouse pastels that the sun has bleached.
        (Country::Singapore, false) => &[
            0xD9CFB6, 0xA3BDAF, 0xD0B398, 0xA9BAC4, 0xD6C49B, 0xC7A191, 0xD2D0C6, 0xB3AFBC,
        ],
        (Country::Singapore, true) => &[
            0xE0DCD1, 0x9DB6AB, 0xD4BD9E, 0xA5B5C0, 0xDECDA5, 0xC5A392, 0xC2C5C0, 0x8E9C94,
        ],
    }
}

fn roof_colours(country: Country) -> &'static [u32] {
    match country {
        Country::China => &[0x454C52, 0x545A5F, 0x62453A, 0x3C444A, 0x6A6D6C, 0x4A5650],
        Country::Japan => &[0x424B52, 0x535B60, 0x614438, 0x3A4550, 0x475347, 0x6B5A4C],
        Country::Korea => &[0x42494F, 0x505E53, 0x625046, 0x3A424A, 0x714A3C, 0x5A6470],
        Country::Singapore => &[0x865645, 0x7D4E3F, 0x4C5358, 0x704538, 0x8F654E, 0x5E6260],
    }
}

/// The colours of a house: bricks for a wall of bricks, and render or siding for
/// others.
pub fn paint_of(b: HomeBlueprint, cell: Cell) -> Paint {
    let (x, z) = cell.coordinates();
    let pick = |slice: &[u32], salt: u32| slice[hash_cell(x, z, salt) as usize % slice.len()];
    const ACCENTS: &[u32] = &[
        0x345C5C, 0x6E332C, 0x314A6B, 0x3C5A3E, 0x886239, 0x3E464B, 0x7D4A34,
    ];
    let of = b.made().1.wall_main.layer;
    let colours = if of == Mat::BRICK.layer {
        BRICKS[b.country as usize]
    } else if of == Mat::FACING.layer {
        FACINGS
    } else {
        walls(b.country, grade(b.level) == 3)
    };
    let next = Style::along(cell);
    Paint {
        wall: colours[next as usize % colours.len()],
        roof: pick(roof_colours(b.country), 23),
        accent: pick(ACCENTS, if b.row { 31 } else { 29 }),
        show: (hash_cell(x, z, 37) & 0xFF) as u8,
    }
}

/// The materials of a house, or those of a yard.
pub struct StyleMats {
    pub wall_main: Mat,
    pub wall_lower: Mat,
    pub roof: Mat,
    pub plinth: Mat,
    pub trim: Mat,
    /// The edge of the roof and its gutter.
    pub eave: Mat,
    pub frame: Mat,
    pub wood: Mat,
    /// The walls of the wing, where they differ from the house.
    pub wing: Option<Mat>,
    pub fence_base: Mat,
    pub fence_cap: Mat,
    pub fence_slat: Option<Mat>,
    /// The posts of the gate.
    pub pier: Mat,
    pub shutter: Option<Mat>,
    pub quoins: bool,
}

/// Materials by country, by how good the house is and by one of four ways to build a
/// wall. For a yard the last is one of four ways to fence it.
pub fn mats_for(country: Country, grade: u8, variant: u8, roof: Mat) -> StyleMats {
    let level = grade;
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
                roof,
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
                pier: if level == 1 { brick } else { ashlar },
                fence_base: if level == 1 || variant == 2 {
                    Mat::PLASTER.wall()
                } else {
                    ashlar
                },
                fence_cap: Mat::SLAB.rgb(0x9C9890),
                fence_slat: (level == 2 && variant == 2).then_some(Mat::SLAT.rgb(0x745842)),
                shutter: None,
                quoins: false,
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
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All that shows of a house from the street.
    fn face(country: Country, cell: Cell) -> (Style, u32, u32) {
        let b = HomeBlueprint::pick(country, 3, 2, [16.0, 24.0], cell);
        let paint = paint_of(b, cell);
        (b.style, paint.wall, paint.roof)
    }

    #[test]
    fn neighbours_never_look_alike() {
        for country in Country::ALL {
            let (mut pairs, mut same_roof, mut same_wall) = (0, 0, 0);
            for (x, z) in (100..160).flat_map(|x| (300..360).map(move |z| (x, z))) {
                let own = face(country, Cell::new(x, z).unwrap());
                for (dx, dz) in [(1, 0), (2, 0), (0, 1), (0, 2)] {
                    let next = face(country, Cell::new(x + dx, z + dz).unwrap());
                    let alike = |s: (Style, u32, u32)| (s.0.roof, s.0.walls, s.1);
                    assert_ne!(alike(own), alike(next), "{country:?} ({x}, {z})");
                    pairs += 1;
                    same_roof += u32::from(own.0.roof == next.0.roof);
                    same_wall += u32::from(own.1 == next.1);
                }
            }
            assert!(same_roof * 10 < pairs, "{country:?} {same_roof} of {pairs}");
            assert!(same_wall * 10 < pairs, "{country:?} {same_wall} of {pairs}");
        }
    }

    /// People see that a house got better, and still know it.
    #[test]
    fn a_house_keeps_its_plan_through_all_levels() {
        let cell = Cell::new(321, 123).unwrap();
        for slots in [2, 6] {
            let of = |level| HomeBlueprint::pick(Country::Japan, level, slots, [16.0; 2], cell);
            for level in 1..=5 {
                assert_eq!(of(level).style, of(1).style);
                assert_eq!(of(level).row, slots == 6);
            }
        }
    }
}
