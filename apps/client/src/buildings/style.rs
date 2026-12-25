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
}

const BLUE: u32 = 0x8FAABD;
const GREEN: u32 = 0x93B3A8;
const SILVER: u32 = 0xAEB9BE;
const SMOKE: u32 = 0x76848E;
const BRONZE: u32 = 0xA39480;
const TEAL: u32 = 0x6FA6AC;
const AZURE: u32 = 0x7FB0D8;
const GILT: u32 = 0xC9A766;
const ROSE: u32 = 0xB89088;

static CURTAIN: Scheme = Scheme {
    skin: Skin::Curtain,
    stuff: Stuff::Metal,
    walls: &[0xC4CACD, 0x9AA5AC, 0x4A5157],
    trims: &[0xC9CED0, 0x3C4247],
    glass: &[BLUE, SILVER, GREEN, SMOKE, AZURE, TEAL],
};
static BLADES: Scheme = Scheme {
    skin: Skin::Fins,
    stuff: Stuff::Metal,
    walls: &[0xDAD9D3, 0x8E969B],
    trims: &[0xEAE9E4, 0xB99F78, 0x7E5F48],
    glass: &[SMOKE, BLUE],
};
static RIBBONS: Scheme = Scheme {
    skin: Skin::Ribbon,
    stuff: Stuff::Metal,
    walls: &[0xE6E5E0, 0xD3C8B6, 0xA9B0B4],
    trims: &[0x6D757A, 0xC9B48F],
    glass: &[SMOKE, BLUE, BRONZE],
};
static STONE: Scheme = Scheme {
    skin: Skin::Stone,
    stuff: Stuff::Stone,
    walls: &[0xDCD2BF, 0xC5B79F, 0xBDBAB1, 0x9C9284],
    trims: &[0x6A5F52, 0x4B4A48],
    glass: &[SMOKE, BRONZE],
};
static FRAMES: Scheme = Scheme {
    skin: Skin::Frame,
    stuff: Stuff::Concrete,
    walls: &[0xE0DDD5, 0xC3BFB6, 0x8D8B86],
    trims: &[0x55585A, 0xA88C66],
    glass: &[SMOKE, BLUE],
};
static SLOTS: Scheme = Scheme {
    skin: Skin::Slots,
    stuff: Stuff::Tile,
    walls: &[0xCFC6B6, 0xA79684, 0x7C746B],
    trims: &[0x3D3B38, 0x6B5A4A],
    glass: &[SMOKE],
};
static TERRACOTTA: Scheme = Scheme {
    skin: Skin::Louvre,
    stuff: Stuff::Tile,
    walls: &[0xB9775A, 0xC58F6C, 0xD8C7AE],
    trims: &[0x4A4643, 0xD9D5CB],
    glass: &[SMOKE],
};
static LOFT: Scheme = Scheme {
    skin: Skin::Loft,
    stuff: Stuff::Brick,
    walls: &[0xA8654C, 0x8E5B49, 0xBC9270, 0x6E6560],
    trims: &[0x33383B, 0x4F4A44],
    glass: &[SMOKE, SILVER],
};
/// White metal and bright glass, for shapes that need no more.
static BRIGHT: Scheme = Scheme {
    skin: Skin::Curtain,
    stuff: Stuff::Metal,
    walls: &[0xF0F1EF, 0xDDE1E2],
    trims: &[0xF4F4F0, 0xD9DDDE],
    glass: &[AZURE, TEAL, BLUE],
};
/// Mirror glass in the colour of old gold.
static GOLDEN: Scheme = Scheme {
    skin: Skin::Curtain,
    stuff: Stuff::Ribbed,
    walls: &[0xB08A55, 0x8C6B45],
    trims: &[0xC9A468, 0x5A4632],
    glass: &[GILT, ROSE, BRONZE],
};
static JADE: Scheme = Scheme {
    skin: Skin::Fins,
    stuff: Stuff::Glazed,
    walls: &[0x4F8073, 0x6A9A8B],
    trims: &[0x8FB8A6, 0xC9B27A],
    glass: &[GREEN, TEAL],
};
static GRANITE: Scheme = Scheme {
    skin: Skin::Stone,
    stuff: Stuff::Granite,
    walls: &[0xB98F80, 0x6E7072, 0xC9C6BF, 0x8D5F52],
    trims: &[0x4A4644, 0xB99F78],
    glass: &[SMOKE, BLUE, BRONZE],
};
static ARCADE: Scheme = Scheme {
    skin: Skin::Arch,
    stuff: Stuff::Travertine,
    walls: &[0xE3D3B8, 0xD6BFA0, 0xEDE4D3],
    trims: &[0x6B5747, 0x3F4A4C],
    glass: &[SMOKE, TEAL],
};
static BRICK_ARCADE: Scheme = Scheme {
    skin: Skin::Arch,
    stuff: Stuff::Brick,
    walls: &[0xA9553D, 0x8D4636, 0xC08762],
    trims: &[0xE2DACB, 0x35393B],
    glass: &[SMOKE, BLUE],
};
static LANTERN: Scheme = Scheme {
    skin: Skin::Stagger,
    stuff: Stuff::Travertine,
    walls: &[0xEFE9DD, 0xD9CDB9],
    trims: &[0x4C463F, 0xA88C66],
    glass: &[SMOKE, BLUE],
};
static KILN: Scheme = Scheme {
    skin: Skin::Stagger,
    stuff: Stuff::Glazed,
    walls: &[0x2F5B78, 0x7E3B30, 0x3F6B5C, 0xC98F4A, 0xE6E2D8],
    trims: &[0xD9D2C4, 0x33383B],
    glass: &[SMOKE, SILVER],
};
static PIXELS: Scheme = Scheme {
    skin: Skin::Mosaic,
    stuff: Stuff::Ribbed,
    walls: &[0x7FA7B5, 0xC2A27C, 0xC9CFD1, 0xA86552, 0x5E8272],
    trims: &[0xEDEDE8, 0x3B4145],
    glass: &[SMOKE, BLUE, AZURE],
};
/// What stands around a wall of lamps.
static NIGHT: Scheme = Scheme {
    skin: Skin::Curtain,
    stuff: Stuff::Metal,
    walls: &[0x3A4046, 0xD5D9DA],
    trims: &[0xE9EBEA, 0x2C3136],
    glass: &[SMOKE, BLUE],
};
/// Steel tubes, red as a harbour tower or white.
static TUBES: Scheme = Scheme {
    skin: Skin::Curtain,
    stuff: Stuff::Metal,
    walls: &[0xC23B2C, 0xF0F0EC, 0xE0E4E6],
    trims: &[0xF0EEE8, 0xB99F78],
    glass: &[BLUE, TEAL, SMOKE],
};
static CAPSULES: Scheme = Scheme {
    skin: Skin::Slots,
    stuff: Stuff::Metal,
    walls: &[0xE9E6DD, 0xD5DAD8, 0xE3D6BF],
    trims: &[0xC9573C, 0x4F7F8E, 0xD9A84A],
    glass: &[SMOKE],
};
static CORAL_FLATS: Scheme = Scheme {
    skin: Skin::Homes,
    stuff: Stuff::Render,
    walls: &[0xE2A98C, 0xE9C68F, 0xA9C4BC, 0xF0E2C8, 0xC98B78],
    trims: &[0xF3EEE4, 0x7C5A4B, 0x4E6D72],
    glass: &[SMOKE, BLUE],
};
static BRICK_FLATS: Scheme = Scheme {
    skin: Skin::Homes,
    stuff: Stuff::Brick,
    walls: &[0xA8604A, 0x8A4F40, 0xC4906C],
    trims: &[0xEDE6D9, 0x3D4144],
    glass: &[SMOKE, BLUE],
};
static STONE_FLATS: Scheme = Scheme {
    skin: Skin::Homes,
    stuff: Stuff::Travertine,
    walls: &[0xE4D6BD, 0xD2C0A4, 0xF0E9DB],
    trims: &[0x7A5A45, 0x54606A, 0xB49A74],
    glass: &[SMOKE, BRONZE],
};
static DARK_FLATS: Scheme = Scheme {
    skin: Skin::Doors,
    stuff: Stuff::Granite,
    walls: &[0x5B6063, 0x7A6A60],
    trims: &[0xD9CDB9, 0xB4774F],
    glass: &[BLUE, SMOKE],
};
static CHINA_FLATS: Scheme = Scheme {
    skin: Skin::Homes,
    stuff: Stuff::Tile,
    walls: &[0xECE8DF, 0xDDD3C4, 0xD0C3B1, 0xF1EFEA],
    trims: &[0x8A6F5C, 0x7F7F7E, 0xA38D78, 0x5E5A57],
    glass: &[SMOKE, BLUE],
};
static CHINA_STONE: Scheme = Scheme {
    skin: Skin::Homes,
    stuff: Stuff::Stone,
    walls: &[0xDCD0BC, 0xCDC1AE, 0xBDB2A2],
    trims: &[0x6A564A, 0x8C7863, 0x4F4C4A],
    glass: &[SMOKE, BRONZE],
};
/// Wide windows from wall to wall.
static CHINA_OPEN: Scheme = Scheme {
    skin: Skin::Doors,
    stuff: Stuff::Render,
    walls: &[0xE4DED3, 0xC7B6A0, 0xB9C0C3],
    trims: &[0x5F6A70, 0x7A5F4C, 0x9A8B78],
    glass: &[BLUE, SMOKE],
};
static JAPAN_TILE: Scheme = Scheme {
    skin: Skin::Homes,
    stuff: Stuff::Brick,
    walls: &[0x9A6E57, 0x7D6051, 0xB3937A],
    trims: &[0xDAD5CA, 0x4A4541],
    glass: &[SMOKE, BRONZE],
};
static JAPAN_FLATS: Scheme = Scheme {
    skin: Skin::Homes,
    stuff: Stuff::Tile,
    walls: &[0xBBA78F, 0x907C6A, 0xE4DFD4, 0x716860],
    trims: &[0x3F3B37, 0xD8D5CD],
    glass: &[SMOKE],
};
static KOREA_FLATS: Scheme = Scheme {
    skin: Skin::Homes,
    stuff: Stuff::Render,
    walls: &[0xEEEDE8, 0xE5E3DC, 0xD6DDE0],
    trims: &[0x6D8598, 0x9B7D62, 0x6E8C7C],
    glass: &[BLUE, SMOKE],
};
static KOREA_BANDS: Scheme = Scheme {
    skin: Skin::Doors,
    stuff: Stuff::Render,
    walls: &[0xE9E7E1, 0xC6CCCF, 0xD9CDBB],
    trims: &[0x4E6170, 0x8A6A52, 0x5C6E64],
    glass: &[BLUE, SILVER],
};
static TERRACES: Scheme = Scheme {
    skin: Skin::Doors,
    stuff: Stuff::Render,
    walls: &[0xEFEDE6, 0xDDD3C2, 0xB9B4AC],
    trims: &[0x5A5148, 0xB2946E],
    glass: &[SMOKE, BLUE, BRONZE],
};
static TROPICAL: Scheme = Scheme {
    skin: Skin::Doors,
    stuff: Stuff::Render,
    walls: &[0xF2EFE8, 0xE5D9C6, 0xD4E0DB],
    trims: &[0x4F7F77, 0xB9805C, 0x6B5B4C],
    glass: &[GREEN, BLUE],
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
