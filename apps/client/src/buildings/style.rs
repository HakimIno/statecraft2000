//! What each country builds: which forms, in which walls and colours. A scheme
//! keeps skin, material and colours together, so none of them mix at random.
use super::choice::LIVELY;
use super::{
    form::{Form, Stuff},
    site::Purpose,
    skin::Skin,
};
use crate::models::Country;

/// Walls, second colours and glass that belong together.
#[derive(Debug)]
pub struct Scheme {
    pub skin: Skin,
    pub stuff: Stuff,
    pub walls: &'static [u32],
    pub trims: &'static [u32],
    pub glass: &'static [u32],
}

/// How often a form is built, and how built-up a place must be for it: the
/// least number of jobs around for work, of homes and jobs for homes.
#[derive(Debug)]
pub struct Offer {
    pub form: Form,
    pub weight: u32,
    pub from: u32,
    pub schemes: &'static [&'static Scheme],
}

#[derive(Debug)]
pub struct Style {
    pub work: &'static [Offer],
    pub homes: &'static [Offer],
    pub shops: &'static [Offer],
}

const BLUE: u32 = 0x678194;
const GREEN: u32 = 0x67857B;
const SILVER: u32 = 0x89959B;
const SMOKE: u32 = 0x57636C;
const BRONZE: u32 = 0x837563;
const TEAL: u32 = 0x4F7B82;
const AZURE: u32 = 0x5F88AC;
const GILT: u32 = 0xA88A52;
const ROSE: u32 = 0x97736B;

static CURTAIN: Scheme = Scheme {
    skin: Skin::Curtain,
    stuff: Stuff::Metal,
    walls: &[0xACB3B7, 0x849097, 0x3D444A],
    trims: &[0xB2B8BA, 0x30363B],
    glass: &[BLUE, SILVER, GREEN, SMOKE, AZURE, TEAL],
};
static BLADES: Scheme = Scheme {
    skin: Skin::Fins,
    stuff: Stuff::Metal,
    walls: &[0xC4C3BC, 0x7A8287],
    trims: &[0xD2D0C9, 0x9F8662, 0x6B4F3B],
    glass: &[SMOKE, BLUE],
};
static RIBBONS: Scheme = Scheme {
    skin: Skin::Ribbon,
    stuff: Stuff::Metal,
    walls: &[0xD2D0C9, 0xBEB3A1, 0x959C9F],
    trims: &[0x586065, 0xAD9875],
    glass: &[SMOKE, BLUE, BRONZE],
};
static STONE: Scheme = Scheme {
    skin: Skin::Stone,
    stuff: Stuff::Stone,
    walls: &[0xC8BEAB, 0xB3A58E, 0xABA79F, 0x8A8174],
    trims: &[0x564D42, 0x3B3B3A],
    glass: &[SMOKE, BRONZE],
};
static FRAMES: Scheme = Scheme {
    skin: Skin::Frame,
    stuff: Stuff::Concrete,
    walls: &[0xCBC8BF, 0xB0ACA3, 0x7D7B76],
    trims: &[0x44484B, 0x8F7554],
    glass: &[SMOKE, BLUE],
};
static SLOTS: Scheme = Scheme {
    skin: Skin::Slots,
    stuff: Stuff::Tile,
    walls: &[0xBDB4A4, 0x968574, 0x6E675F],
    trims: &[0x32302E, 0x5A4B3D],
    glass: &[SMOKE],
};
static TERRACOTTA: Scheme = Scheme {
    skin: Skin::Louvre,
    stuff: Stuff::Tile,
    walls: &[0xA3684E, 0xB07E5E, 0xC4B39B],
    trims: &[0x3C3937, 0xC2BEB4],
    glass: &[SMOKE],
};
static LOFT: Scheme = Scheme {
    skin: Skin::Loft,
    stuff: Stuff::Brick,
    walls: &[0x945843, 0x7E5040, 0xA88062, 0x615955],
    trims: &[0x2B3033, 0x423E39],
    glass: &[SMOKE, SILVER],
};
/// Matte light metal and deep glass, for sculptural towers.
static BRIGHT: Scheme = Scheme {
    skin: Skin::Curtain,
    stuff: Stuff::Metal,
    walls: &[0xCECFD0, 0xBCC1C2],
    trims: &[0x363C41, 0xB3B8B9],
    glass: &[AZURE, TEAL, BLUE],
};
/// Mirror glass in the colour of old gold.
static GOLDEN: Scheme = Scheme {
    skin: Skin::Curtain,
    stuff: Stuff::Ribbed,
    walls: &[0x997748, 0x795C3B],
    trims: &[0xB08E57, 0x4A3A29],
    glass: &[GILT, ROSE, BRONZE],
};
static JADE: Scheme = Scheme {
    skin: Skin::Fins,
    stuff: Stuff::Glazed,
    walls: &[0x436E63, 0x5A8577],
    trims: &[0x789E8E, 0xAE9967],
    glass: &[GREEN, TEAL],
};
static GRANITE: Scheme = Scheme {
    skin: Skin::Stone,
    stuff: Stuff::Granite,
    walls: &[0xA47E70, 0x606365, 0xB5B2AB, 0x7C5347],
    trims: &[0x3D3A38, 0xA18966],
    glass: &[SMOKE, BLUE, BRONZE],
};
static ARCADE: Scheme = Scheme {
    skin: Skin::Arch,
    stuff: Stuff::Travertine,
    walls: &[0xCEBEA4, 0xC2AC8E, 0xD8CFC0],
    trims: &[0x59483B, 0x353E40],
    glass: &[SMOKE, TEAL],
};
static BRICK_ARCADE: Scheme = Scheme {
    skin: Skin::Arch,
    stuff: Stuff::Brick,
    walls: &[0x964C37, 0x7D3E30, 0xAC7856],
    trims: &[0xCCC4B5, 0x2D3133],
    glass: &[SMOKE, BLUE],
};
static LANTERN: Scheme = Scheme {
    skin: Skin::Stagger,
    stuff: Stuff::Travertine,
    walls: &[0xD8D1C4, 0xC4B8A4],
    trims: &[0x3E3933, 0x917756],
    glass: &[SMOKE, BLUE],
};
static KILN: Scheme = Scheme {
    skin: Skin::Stagger,
    stuff: Stuff::Glazed,
    walls: &[0x2B4E66, 0x6E352B, 0x385E51, 0xAE7C40, 0xCFCBC0],
    trims: &[0xC2BBAE, 0x2C3134],
    glass: &[SMOKE, SILVER],
};
static PIXELS: Scheme = Scheme {
    skin: Skin::Mosaic,
    stuff: Stuff::Ribbed,
    walls: &[0x6E929E, 0xAB8E6C, 0xB3B9BB, 0x945948, 0x517062],
    trims: &[0xD3D3CE, 0x32383B],
    glass: &[SMOKE, BLUE, AZURE],
};
/// What stands around a wall of lamps.
static NIGHT: Scheme = Scheme {
    skin: Skin::Curtain,
    stuff: Stuff::Metal,
    walls: &[0x31373C, 0xBFC4C6],
    trims: &[0xD1D4D2, 0x252A2E],
    glass: &[SMOKE, BLUE],
};
/// Steel tubes, oxidized crimson or matte architectural light grey.
static TUBES: Scheme = Scheme {
    skin: Skin::Curtain,
    stuff: Stuff::Metal,
    walls: &[0x8E3B30, 0xD4D4CE, 0xC5C9CB],
    trims: &[0xD4D1C9, 0x9F8663],
    glass: &[BLUE, TEAL, SMOKE],
};
static CAPSULES: Scheme = Scheme {
    skin: Skin::Slots,
    stuff: Stuff::Metal,
    walls: &[0xD3CFC6, 0xC0C5C3, 0xCDBFA9],
    trims: &[0x9E503B, 0x456B77, 0xB38C45],
    glass: &[SMOKE],
};
static CORAL_FLATS: Scheme = Scheme {
    skin: Skin::Homes,
    stuff: Stuff::Render,
    walls: &[0xC6957B, 0xCEAF80, 0x92ACA5, 0xD5C7AF, 0xB27C6B],
    trims: &[0xD8D3C8, 0x684B3E, 0x415B60],
    glass: &[SMOKE, BLUE],
};
static BRICK_FLATS: Scheme = Scheme {
    skin: Skin::Homes,
    stuff: Stuff::Brick,
    walls: &[0x955542, 0x7A4638, 0xAE7F60],
    trims: &[0xD5CEC2, 0x33373A],
    glass: &[SMOKE, BLUE],
};
static STONE_FLATS: Scheme = Scheme {
    skin: Skin::Homes,
    stuff: Stuff::Travertine,
    walls: &[0xCEC1A9, 0xBEAD93, 0xD8D1C4],
    trims: &[0x674C3A, 0x46515A, 0x9B8463],
    glass: &[SMOKE, BRONZE],
};
static DARK_FLATS: Scheme = Scheme {
    skin: Skin::Doors,
    stuff: Stuff::Granite,
    walls: &[0x4E5356, 0x6A5C53],
    trims: &[0xC4B8A5, 0x9B6644],
    glass: &[BLUE, SMOKE],
};
static CHINA_FLATS: Scheme = Scheme {
    skin: Skin::Homes,
    stuff: Stuff::Tile,
    walls: &[0xCCC7BE, 0xC0B7A8, 0xB4A998, 0xD0CDC6],
    trims: &[0x725B4B, 0x676766, 0x887562, 0x4A4745],
    glass: &[SMOKE, BLUE],
};
static CHINA_STONE: Scheme = Scheme {
    skin: Skin::Homes,
    stuff: Stuff::Stone,
    walls: &[0xC6BBA8, 0xB8AD9B, 0xAAA091],
    trims: &[0x59483E, 0x776654, 0x42403E],
    glass: &[SMOKE, BRONZE],
};
/// Wide windows from wall to wall.
static CHINA_OPEN: Scheme = Scheme {
    skin: Skin::Doors,
    stuff: Stuff::Render,
    walls: &[0xCEC8BD, 0xB3A38E, 0xA6ADB0],
    trims: &[0x4F595F, 0x685040, 0x847766],
    glass: &[BLUE, SMOKE],
};
static JAPAN_TILE: Scheme = Scheme {
    skin: Skin::Homes,
    stuff: Stuff::Brick,
    walls: &[0x88614D, 0x6E5447, 0x9F826B],
    trims: &[0xC4BFB4, 0x3D3936],
    glass: &[SMOKE, BRONZE],
};
static JAPAN_FLATS: Scheme = Scheme {
    skin: Skin::Homes,
    stuff: Stuff::Tile,
    walls: &[0xA6947E, 0x806E5E, 0xCECAC0, 0x645C55],
    trims: &[0x35322F, 0xC2BFB8],
    glass: &[SMOKE],
};
static KOREA_FLATS: Scheme = Scheme {
    skin: Skin::Homes,
    stuff: Stuff::Render,
    walls: &[0xCDCCC6, 0xC6C4BD, 0xB8BFC2],
    trims: &[0x566B7B, 0x806750, 0x577164],
    glass: &[BLUE, SMOKE],
};
static KOREA_BANDS: Scheme = Scheme {
    skin: Skin::Doors,
    stuff: Stuff::Render,
    walls: &[0xCAC8C1, 0xABB1B4, 0xBDB2A1],
    trims: &[0x3E4E5B, 0x725742, 0x4A5A51],
    glass: &[BLUE, SILVER],
};
static TERRACES: Scheme = Scheme {
    skin: Skin::Doors,
    stuff: Stuff::Render,
    walls: &[0xCDCBC4, 0xBFB5A7, 0xA09B93],
    trims: &[0x474039, 0x907656, 0x3B5355],
    glass: &[SMOKE, BLUE, BRONZE],
};
static TROPICAL: Scheme = Scheme {
    skin: Skin::Doors,
    stuff: Stuff::Render,
    walls: &[0xD0CDC5, 0xC4B8A6, 0xB6C2BD],
    trims: &[0x3E665F, 0x98684A, 0x56483C],
    glass: &[GREEN, BLUE],
};

// Shops. Their walls are pale or dark and quiet, since the boards bring the colours.
/// Closed walls behind ribs or blades.
static BOX: Scheme = Scheme {
    skin: Skin::Fins,
    stuff: Stuff::Metal,
    walls: &[0xC9CBCA, 0xDAD8D2, 0xB4B9BC, 0xE4E1DA, 0x8F979C, 0xCFC6B8],
    trims: &[0x2B3034, 0x3A4248, 0x5A5147],
    glass: &[SMOKE, BLUE, SILVER],
};
static BOX_DARK: Scheme = Scheme {
    skin: Skin::Fins,
    stuff: Stuff::Metal,
    walls: &[0x3B4146, 0x4A4642, 0x2F3A44, 0x5C5148],
    trims: &[0xC9C6BE, 0x9F8662, 0x1F2326],
    glass: &[SMOKE, BLUE],
};
static SHELL: Scheme = Scheme {
    skin: Skin::Ribbon,
    stuff: Stuff::Metal,
    walls: &[0xE2E0DA, 0xD3CDC1, 0xC3CACD, 0xEAE6DC],
    trims: &[0x33393E, 0x6B5B49],
    glass: &[SMOKE, BLUE, TEAL],
};
static VITRINE: Scheme = Scheme {
    skin: Skin::Display,
    stuff: Stuff::Metal,
    walls: &[0xE6E4DE, 0xD0D3D3, 0x32383D, 0xBFA98B],
    trims: &[0x2B3034, 0xC6C9C9, 0x7D6243],
    glass: &[SILVER, SMOKE, BLUE],
};
static GALLERY: Scheme = Scheme {
    skin: Skin::Arch,
    stuff: Stuff::Travertine,
    walls: &[0xDCD3C3, 0xCFC0A8, 0xE6E0D4],
    trims: &[0x3B342D, 0x6B5638, 0x2F3A3C],
    glass: &[SMOKE, BRONZE],
};
static ASHLAR: Scheme = Scheme {
    skin: Skin::Stone,
    stuff: Stuff::Stone,
    walls: &[0xD5CEC0, 0xBDB5A7, 0xE0DBD0, 0x9C958A],
    trims: &[0x2F2C29, 0x6A5842],
    glass: &[SMOKE, BLUE],
};
static CLAY: Scheme = Scheme {
    skin: Skin::Loft,
    stuff: Stuff::Brick,
    walls: &[0xA65E45, 0x8A4B3A, 0xB88A68, 0x5B5450, 0xC9B79D],
    trims: &[0x26292C, 0x3E3A35],
    glass: &[SMOKE, SILVER],
};
static PLASTER: Scheme = Scheme {
    skin: Skin::Slots,
    stuff: Stuff::Render,
    walls: &[
        0xE3DFD5, 0xD6CCBB, 0xC49A7C, 0xE0D3BD, 0x6B7074, 0x93A59C, 0x4B5A66,
    ],
    trims: &[0x2B2E31, 0x8A5F3E, 0x4A5B5A],
    glass: &[SMOKE, BLUE],
};
static LATTICES: Scheme = Scheme {
    skin: Skin::Stagger,
    stuff: Stuff::Render,
    walls: &[0xE8E5DD, 0xCFC8BB, 0x4D5357],
    trims: &[0x2D3033, 0x94714B],
    glass: &[SMOKE, BLUE],
};
static ENAMEL: Scheme = Scheme {
    skin: Skin::Mosaic,
    stuff: Stuff::Ribbed,
    walls: &[0xC8D0D2, 0xB9A184, 0x7FA3AD, 0xD9D3C6, 0x556068],
    trims: &[0x2B3034, 0xE0DDD6],
    glass: &[SMOKE, AZURE, SILVER],
};
static TEMPLE: Scheme = Scheme {
    skin: Skin::Slots,
    stuff: Stuff::Granite,
    walls: &[0x8C2F27, 0xB9B1A2, 0x6A5C50],
    trims: &[0x2A2523, 0xA8823F],
    glass: &[SMOKE, BRONZE],
};
static SHADE: Scheme = Scheme {
    skin: Skin::Louvre,
    stuff: Stuff::Metal,
    walls: &[0xE2E0D8, 0xBFB49E, 0xA98B66],
    trims: &[0x2E4644, 0x3A3F42, 0xD9D7D0],
    glass: &[GREEN, SMOKE],
};

const fn offer(form: Form, weight: u32, from: u32, schemes: &'static [&'static Scheme]) -> Offer {
    Offer {
        form,
        weight,
        from,
        schemes,
    }
}

static STYLES: [Style; 4] = [
    Style {
        work: &[
            offer(Form::Beacon, 8, LIVELY, &[&NIGHT]),
            offer(Form::Orb, 5, LIVELY, &[&NIGHT, &BRIGHT]),
            offer(Form::Pagoda, 4, 600, &[&JADE, &GOLDEN, &CURTAIN]),
            offer(Form::Portal, 4, 500, &[&BRIGHT, &CURTAIN]),
            offer(Form::Sail, 3, 600, &[&BRIGHT, &RIBBONS]),
            offer(Form::Waist, 3, 600, &[&TUBES]),
            offer(Form::Podium, 4, 0, &[&CURTAIN, &BLADES, &GRANITE, &PIXELS]),
            offer(Form::Crystal, 3, 900, &[&CURTAIN, &GOLDEN]),
            offer(Form::Twins, 3, 700, &[&CURTAIN, &GOLDEN, &FRAMES]),
            offer(Form::Taper, 2, 700, &[&CURTAIN, &RIBBONS]),
            offer(Form::Twist, 3, 900, &[&BRIGHT, &CURTAIN]),
            offer(Form::Lattice, 2, 900, &[&CURTAIN]),
            offer(Form::Garden, 2, 400, &[&CURTAIN, &RIBBONS]),
            offer(Form::Mall, 3, 0, &[&RIBBONS, &GRANITE]),
            offer(Form::Slab, 3, 0, &[&BLADES, &GRANITE, &KILN, &PIXELS]),
            offer(Form::Steps, 2, 0, &[&ARCADE, &STONE, &FRAMES]),
            offer(Form::Stack, 2, 400, &[&PIXELS, &FRAMES]),
            offer(Form::Court, 1, 0, &[&ARCADE, &RIBBONS]),
            offer(Form::Ell, 2, 0, &[&BRICK_ARCADE, &BLADES]),
        ],
        homes: &[
            offer(
                Form::Plate,
                3,
                0,
                &[&CHINA_FLATS, &CORAL_FLATS, &BRICK_FLATS, &CHINA_OPEN],
            ),
            offer(
                Form::Point,
                3,
                0,
                &[&CORAL_FLATS, &CHINA_OPEN, &STONE_FLATS, &BRICK_FLATS],
            ),
            offer(Form::Terrace, 2, 0, &[&TERRACES]),
            offer(Form::Wave, 3, 0, &[&TERRACES, &DARK_FLATS]),
            offer(
                Form::Shift,
                3,
                0,
                &[&CORAL_FLATS, &CHINA_FLATS, &STONE_FLATS],
            ),
            offer(Form::Duo, 4, 0, &[&STONE_FLATS, &CHINA_STONE, &DARK_FLATS]),
            offer(Form::Cascade, 3, 0, &[&STONE_FLATS, &CORAL_FLATS]),
        ],
        shops: &[
            offer(Form::Store, 4, 0, &[&BOX, &ASHLAR, &BOX_DARK, &TEMPLE]),
            offer(Form::Drum, 4, 0, &[&BOX, &SHELL]),
            offer(Form::Atrium, 3, 0, &[&ASHLAR, &BOX, &ENAMEL]),
            offer(Form::Boxes, 2, 0, &[&ENAMEL, &VITRINE]),
            offer(Form::Mall, 2, 0, &[&SHELL, &BOX]),
            offer(Form::Showroom, 3, 0, &[&VITRINE, &BOX_DARK]),
            offer(Form::Parade, 4, 0, &[&PLASTER, &CLAY, &TEMPLE]),
            offer(Form::Walkup, 3, 0, &[&PLASTER, &ENAMEL, &ASHLAR]),
        ],
    },
    Style {
        work: &[
            offer(Form::Pencil, 5, 0, &[&SLOTS, &LOFT, &KILN, &PIXELS]),
            offer(Form::Slab, 4, 0, &[&FRAMES, &KILN, &CURTAIN, &LANTERN]),
            offer(Form::Capsule, 4, 0, &[&CAPSULES]),
            offer(Form::Beacon, 8, LIVELY, &[&NIGHT]),
            offer(Form::Orb, 4, LIVELY, &[&NIGHT]),
            offer(Form::Waist, 2, 500, &[&TUBES]),
            offer(Form::Stack, 2, 300, &[&LANTERN, &PIXELS]),
            offer(Form::Podium, 2, 500, &[&BLADES, &LANTERN]),
            offer(Form::Steps, 3, 0, &[&FRAMES, &SLOTS]),
            offer(Form::Mall, 2, 0, &[&STONE, &TERRACOTTA]),
            offer(Form::Ell, 2, 0, &[&TERRACOTTA, &BRICK_ARCADE]),
            offer(Form::Crystal, 1, 900, &[&CURTAIN]),
        ],
        homes: &[
            offer(Form::Plate, 4, 0, &[&JAPAN_FLATS, &JAPAN_TILE]),
            offer(Form::Terrace, 2, 0, &[&TERRACES]),
            offer(Form::Point, 2, 0, &[&JAPAN_TILE, &JAPAN_FLATS]),
            offer(Form::Shift, 3, 0, &[&JAPAN_FLATS, &JAPAN_TILE]),
            offer(Form::Duo, 2, 0, &[&JAPAN_TILE, &DARK_FLATS]),
        ],
        shops: &[
            offer(Form::Store, 5, 0, &[&BOX, &BOX_DARK, &ENAMEL]),
            offer(Form::Drum, 3, 0, &[&BOX, &SHELL]),
            offer(Form::Atrium, 2, 0, &[&BOX, &GALLERY]),
            offer(Form::Boxes, 2, 0, &[&VITRINE, &LATTICES]),
            offer(Form::Mall, 2, 0, &[&SHELL, &GALLERY]),
            offer(Form::Showroom, 3, 0, &[&VITRINE, &PLASTER]),
            offer(Form::Parade, 3, 0, &[&CLAY, &PLASTER, &LATTICES]),
            offer(Form::Walkup, 6, 0, &[&PLASTER, &VITRINE, &CLAY, &LATTICES]),
            offer(Form::Pencil, 2, 0, &[&SLOTS, &KILN, &PIXELS]),
        ],
    },
    Style {
        work: &[
            offer(Form::Beacon, 8, LIVELY, &[&NIGHT]),
            offer(Form::Sail, 3, 500, &[&BRIGHT, &CURTAIN]),
            offer(Form::Portal, 3, 500, &[&BRIGHT, &RIBBONS]),
            offer(Form::Swirl, 2, 300, &[&BRIGHT]),
            offer(Form::Orb, 4, LIVELY, &[&NIGHT]),
            offer(Form::Podium, 4, 0, &[&CURTAIN, &GRANITE, &PIXELS]),
            offer(Form::Slab, 4, 0, &[&CURTAIN, &GRANITE, &LANTERN]),
            offer(Form::Mall, 3, 0, &[&RIBBONS, &STONE]),
            offer(Form::Pencil, 4, 0, &[&PIXELS, &STONE, &LOFT, &KILN]),
            offer(Form::Taper, 2, 700, &[&CURTAIN]),
            offer(Form::Twins, 2, 700, &[&CURTAIN, &STONE]),
            offer(Form::Twist, 1, 900, &[&CURTAIN]),
            offer(Form::Lattice, 1, 700, &[&CURTAIN]),
            offer(Form::Ell, 1, 0, &[&BRICK_ARCADE, &STONE]),
        ],
        homes: &[
            offer(Form::Plate, 3, 0, &[&KOREA_FLATS, &KOREA_BANDS]),
            offer(Form::Point, 3, 0, &[&KOREA_FLATS, &KOREA_BANDS]),
            offer(Form::Terrace, 1, 500, &[&TERRACES]),
            offer(Form::Duo, 3, 0, &[&KOREA_FLATS, &STONE_FLATS]),
            offer(Form::Wave, 2, 0, &[&KOREA_BANDS]),
            offer(Form::Cascade, 2, 0, &[&BRICK_FLATS, &KOREA_FLATS]),
        ],
        shops: &[
            offer(Form::Store, 4, 0, &[&BOX, &ENAMEL, &ASHLAR]),
            offer(Form::Drum, 3, 0, &[&SHELL, &BOX]),
            offer(Form::Atrium, 3, 0, &[&GALLERY, &ASHLAR, &BOX]),
            offer(Form::Boxes, 3, 0, &[&VITRINE, &ENAMEL]),
            offer(Form::Mall, 2, 0, &[&SHELL, &ASHLAR]),
            offer(Form::Showroom, 4, 0, &[&VITRINE, &BOX_DARK]),
            offer(Form::Parade, 3, 0, &[&CLAY, &PLASTER, &ASHLAR]),
            offer(Form::Walkup, 5, 0, &[&VITRINE, &ENAMEL, &PLASTER, &CLAY]),
        ],
    },
    Style {
        work: &[
            offer(Form::Garden, 5, 0, &[&CURTAIN, &RIBBONS, &BLADES]),
            offer(Form::Skydeck, 8, 400, &[&BRIGHT, &RIBBONS]),
            offer(Form::Swirl, 5, 200, &[&BRIGHT, &RIBBONS]),
            offer(Form::Beacon, 9, LIVELY, &[&NIGHT]),
            offer(Form::Orb, 6, LIVELY, &[&NIGHT, &BRIGHT]),
            offer(Form::Sail, 2, 500, &[&BRIGHT]),
            offer(Form::Taper, 2, 500, &[&CURTAIN]),
            offer(Form::Crystal, 2, 700, &[&CURTAIN]),
            offer(Form::Twist, 1, 900, &[&CURTAIN]),
            offer(Form::Podium, 3, 0, &[&BLADES, &RIBBONS]),
            offer(Form::Steps, 3, 0, &[&FRAMES, &RIBBONS]),
            offer(Form::Slab, 2, 0, &[&BLADES, &PIXELS, &KILN]),
            offer(Form::Mall, 2, 0, &[&RIBBONS]),
            offer(Form::Stack, 1, 300, &[&CURTAIN, &FRAMES]),
        ],
        homes: &[
            offer(Form::Terrace, 4, 0, &[&TROPICAL]),
            offer(Form::Plate, 2, 0, &[&CORAL_FLATS]),
            offer(Form::Point, 1, 0, &[&TROPICAL]),
            offer(Form::Wave, 4, 0, &[&TROPICAL]),
            offer(Form::Shift, 4, 0, &[&TROPICAL, &CORAL_FLATS]),
            offer(Form::Cascade, 4, 0, &[&TROPICAL]),
        ],
        shops: &[
            offer(Form::Store, 2, 0, &[&SHADE, &BOX, &GALLERY]),
            offer(Form::Drum, 3, 0, &[&SHELL, &BOX]),
            offer(Form::Atrium, 4, 0, &[&SHADE, &GALLERY, &ASHLAR]),
            offer(Form::Boxes, 5, 0, &[&VITRINE, &SHADE, &LATTICES]),
            offer(Form::Showroom, 4, 0, &[&VITRINE, &LATTICES]),
            offer(Form::Parade, 5, 0, &[&PLASTER, &LATTICES, &CLAY]),
            offer(Form::Mall, 1, 0, &[&SHELL, &GALLERY]),
            offer(Form::Walkup, 2, 0, &[&LATTICES, &SHADE]),
        ],
    },
];

pub fn of(country: Country) -> &'static Style {
    &STYLES[country as usize]
}

impl Style {
    pub fn offers(&self, purpose: Purpose) -> &'static [Offer] {
        match purpose {
            Purpose::Work => self.work,
            Purpose::Homes => self.homes,
            Purpose::Shops => self.shops,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Country; 4] = [
        Country::China,
        Country::Japan,
        Country::Korea,
        Country::Singapore,
    ];

    #[test]
    fn every_country_has_its_own_mix_of_forms_for_every_site() {
        for country in ALL {
            let style = of(country);
            assert!(style.homes.iter().all(|o| o.form.homes()));
            assert!(style.work.iter().all(|o| !o.form.homes()));
            for purpose in [Purpose::Work, Purpose::Homes] {
                // Even the smallest site in the quietest place has a choice.
                let small = style.offers(purpose).iter();
                let small = small.filter(|o| o.from == 0 && o.form.least() == [14, 14]);
                assert!(small.count() > 0, "{country:?} {purpose:?}");
            }
        }
        // The favourite workplace of no two countries is the same mix.
        let mixes: Vec<Vec<(Form, u32)>> = ALL
            .map(|c| of(c).work.iter().map(|o| (o.form, o.weight)).collect())
            .to_vec();
        for (i, a) in mixes.iter().enumerate() {
            assert!(mixes[i + 1..].iter().all(|b| a != b));
        }
    }
}
