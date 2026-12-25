//! Who puts up a finished building, and what it then looks like. A company
//! keeps to its own kinds of building and decides how tall they stand and how
//! they are painted. Presentation only: it reads a structure and never changes
//! a capacity, a tick or a save.
use crate::models::{Coat, Country, Model};
use game_core::{
    commands::{Sector, Service},
    grid::Cell,
};
use simulation::{Structure, StructureState};

/// The colours of one building, as sRGB numbers, and what its screens show.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct Paint {
    pub wall: u32,
    pub roof: u32,
    pub accent: u32,
    /// Picks the clip of its video walls and the colour of its lights.
    pub show: u8,
}

impl Paint {
    pub fn of(self, coat: Coat) -> u32 {
        match coat {
            Coat::Wall => self.wall,
            Coat::Roof => self.roof,
            Coat::Accent => self.accent,
            Coat::Own(colour) => colour,
        }
    }
}

/// How a finished building appears.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Look {
    pub model: Model,
    /// Floors between the ground floor and the roof. Zero for a building made
    /// in one piece.
    pub floors: u8,
    /// Which version of the floor comes first.
    pub first: u8,
    pub paint: Paint,
    /// The builder, a made-up name.
    pub company: &'static str,
}

impl Look {
    /// A design that keeps its own colours and that no company built.
    pub fn plain(model: Model) -> Self {
        Self {
            model,
            floors: 0,
            first: 0,
            paint: Paint {
                accent: 0x2F7D6B,
                ..Paint::default()
            },
            company: "",
        }
    }
}

/// Sizes and uses of building that companies compete for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Job {
    /// One or two households.
    House,
    /// 3 to 7 households.
    Row,
    /// 8 to 14 households.
    Block,
    /// 15 to 29 households.
    Tower,
    /// 30 households and more, on the dearest land.
    Highrise,
    Shop,
    Hall,
    Office,
    /// The few tallest offices of a town.
    Landmark,
    Works,
    Clinic,
    Hospital,
}

/// One kind of building that a company puts up.
struct Offer {
    job: Job,
    model: Model,
    /// The fewest and the most floors above the ground floor.
    floors: (u8, u8),
    /// Every building of the neighbourhood has the same height and colours, so
    /// slabs side by side join into one.
    estate: bool,
    walls: &'static [u32],
}

struct Company {
    name: &'static str,
    /// None builds in every country.
    country: Option<Country>,
    roofs: &'static [u32],
    offers: &'static [Offer],
}

/// A building made in one piece, which has one height.
const fn whole(job: Job, model: Model, walls: &'static [u32]) -> Offer {
    stack(job, model, (0, 0), walls)
}

const fn stack(job: Job, model: Model, floors: (u8, u8), walls: &'static [u32]) -> Offer {
    Offer {
        job,
        model,
        floors,
        estate: false,
        walls,
    }
}

const fn estate(job: Job, model: Model, floors: (u8, u8), walls: &'static [u32]) -> Offer {
    Offer {
        estate: true,
        ..stack(job, model, floors, walls)
    }
}

// Wall colours, by the material they are found on.
const STUCCO: &[u32] = &[
    0xD4CEC2, 0xCFCBC1, 0xC6B59E, 0xB6BDC0, 0xC4BAA9, 0xB3B7A8, 0xCEC3B8,
];
const JAPAN_HOUSE_WALLS: &[u32] = &[
    0xD4CFC4, 0xCCC4B4, 0xC0B4A2, 0xB8B9BB, 0xC9BCA9, 0xB2B8AA, 0xC6C0B5,
];
const JAPAN_MODERN_WALLS: &[u32] = &[
    0xD2D0CA, 0xC5C2BA, 0xB0B5BA, 0x4E5359, 0xCAC3B7, 0x5E6265, 0xBCB9B2,
];
const JAPAN_TILE: &[u32] = &[0xB29070, 0xC0B49F, 0x8D624C, 0xCBC6BC, 0x99938B, 0xA68165];
const JAPAN_DARK: &[u32] = &[0x6F4D3F, 0x80604D, 0x625B58, 0x927660];
const CHINA_CLASSIC_WALLS: &[u32] = &[0xD4CEC2, 0xCEC8BC, 0xC8C0B0, 0xC2BCB0, 0xD1CCC2];
const CHINA_WALLS: &[u32] = &[
    0xD3CBB9, 0xCBBAA0, 0xC0A27E, 0xB3866B, 0xC4BEB2, 0xC8B8A7, 0xBAB2A2,
];
const CHINA_TILE: &[u32] = &[0xCFC8B9, 0xC0A98E, 0xB08875, 0xBDBBB4, 0xA47B61];
const KOREA_ESTATE: &[u32] = &[0xD2CEC5, 0xC8BFAE, 0xBDC0BE, 0xCCBFA9];
const KOREA_BRICK: &[u32] = &[0x965640, 0xA36A54, 0x824737, 0xB0896C, 0xC2B6A3, 0x724337];
const KOREA_MODERN_WALLS: &[u32] = &[0xD3D0C8, 0xCAC4B8, 0xBEBCAE, 0xB6BDC0, 0xCCC0AE, 0xC4C8C1];
const KOREA_STONE_WALLS: &[u32] = &[0xC4C0B7, 0xB9B5AC, 0xCCC8BF, 0xB0ADA5, 0xBDB4A8];
const SINGAPORE_WALLS: &[u32] = &[
    0xD6D1C5, 0xCEC1A4, 0xADC2BC, 0xD0B19F, 0xB2BFC9, 0xD2CAB9, 0xBFC7B6,
];
const SINGAPORE_MODERN_WALLS: &[u32] =
    &[0xD5D1C8, 0xCCC6BA, 0xC3BCB0, 0xBCC3BF, 0xCEC8BC, 0xB7BFC5];
const OFFICE_WALLS: &[u32] = &[0xC4C2BA, 0xACA79D, 0x9CA2A6, 0xB8AC97];

const GREY_TILES: &[u32] = &[0x555B5F, 0x454D52, 0x626361, 0x4E4A46, 0x3F464D];
const CHINA_MODERN_ROOFS: &[u32] = &[0x4E5459, 0x61463B, 0x41484F, 0x6D4838, 0x565855];
const JAPAN_ROOFS: &[u32] = &[0x424B52, 0x52595F, 0x624437, 0x37434E, 0x495449, 0x514741];
const KOREA_ROOFS: &[u32] = &[0x444A50, 0x505E54, 0x625046, 0x3A424A, 0x614339];
const RED_TILES: &[u32] = &[0x99533D, 0x8F4B38, 0x7D4534, 0xA26445, 0x4E5559];
const SINGAPORE_MODERN_ROOFS: &[u32] = &[0x484F54, 0x8D4C38, 0x564B42, 0x3B444B, 0x7D4534];

const ACCENTS: &[u32] = &[
    0x345C5C, 0x6E332C, 0x314A6B, 0x3C5A3E, 0x9A783C, 0x3E464B, 0x804E35,
];

use Job::*;
use Model as M;

static COMPANIES: &[Company] = &[
    // China
    Company {
        name: "Qinghe Homes",
        country: Some(Country::China),
        roofs: GREY_TILES,
        offers: &[
            whole(House, M::ChinaHouse, CHINA_CLASSIC_WALLS),
            whole(House, M::ChinaHui, CHINA_CLASSIC_WALLS),
            whole(House, M::ChinaSouth, CHINA_CLASSIC_WALLS),
            whole(House, M::ChinaVilla, CHINA_WALLS),
            whole(Row, M::ChinaRow, CHINA_WALLS),
            whole(Row, M::ChinaTerrace, CHINA_CLASSIC_WALLS),
        ],
    },
    Company {
        name: "Jiangnan Living",
        country: Some(Country::China),
        roofs: CHINA_MODERN_ROOFS,
        offers: &[
            whole(House, M::ChinaNew, CHINA_WALLS),
            whole(House, M::ChinaSouth, CHINA_CLASSIC_WALLS),
            whole(House, M::ChinaTownhouse, CHINA_WALLS),
            whole(House, M::ChinaVilla, CHINA_WALLS),
            whole(House, M::ChinaHui, CHINA_CLASSIC_WALLS),
            whole(Row, M::ChinaTerrace, CHINA_WALLS),
            whole(Row, M::ChinaRow, CHINA_WALLS),
        ],
    },
    Company {
        name: "Red Star Housing Office",
        country: Some(Country::China),
        roofs: RED_TILES,
        offers: &[estate(Block, M::ChinaDanwei, (3, 5), KOREA_BRICK)],
    },
    Company {
        name: "Jinshan Garden Estates",
        country: Some(Country::China),
        roofs: GREY_TILES,
        offers: &[
            stack(Block, M::ChinaSlab, (4, 6), CHINA_TILE),
            estate(Tower, M::ChinaTower, (10, 16), CHINA_TILE),
            stack(Highrise, M::ChinaHighrise, (17, 25), CHINA_TILE),
        ],
    },
    Company {
        name: "Yunlong Land",
        country: Some(Country::China),
        roofs: GREY_TILES,
        offers: &[
            stack(Block, M::ChinaSlab, (4, 7), CHINA_TILE),
            stack(Tower, M::ChinaHighrise, (11, 16), CHINA_TILE),
            stack(Highrise, M::ChinaHighrise, (18, 25), CHINA_TILE),
        ],
    },
    Company {
        name: "Red Lantern Construction",
        country: Some(Country::China),
        roofs: GREY_TILES,
        offers: &[
            whole(Shop, M::ChinaShop, CHINA_WALLS),
            whole(Hall, M::ChinaHall, CHINA_WALLS),
            whole(Landmark, M::ChinaSpire, CHINA_WALLS),
        ],
    },
    Company {
        name: "Jiangwan Plazas",
        country: Some(Country::China),
        roofs: GREY_TILES,
        offers: &[
            whole(Hall, M::ChinaMall, OFFICE_WALLS),
            whole(Office, M::Office, OFFICE_WALLS),
            whole(Office, M::ChinaGate, OFFICE_WALLS),
            whole(Landmark, M::ChinaGate, OFFICE_WALLS),
            whole(Landmark, M::ChinaBeacon, OFFICE_WALLS),
        ],
    },
    // Japan
    Company {
        name: "Hinoki House",
        country: Some(Country::Japan),
        roofs: JAPAN_ROOFS,
        offers: &[
            whole(House, M::JapanHouse, JAPAN_HOUSE_WALLS),
            whole(House, M::JapanGable, JAPAN_HOUSE_WALLS),
            whole(House, M::JapanCottage, JAPAN_HOUSE_WALLS),
            whole(House, M::JapanPrefab, JAPAN_MODERN_WALLS),
            whole(Row, M::JapanRow, JAPAN_HOUSE_WALLS),
            whole(Row, M::JapanTerrace, JAPAN_HOUSE_WALLS),
        ],
    },
    Company {
        name: "Aozora Home",
        country: Some(Country::Japan),
        roofs: JAPAN_ROOFS,
        offers: &[
            whole(House, M::JapanPrefab, JAPAN_MODERN_WALLS),
            whole(House, M::JapanMinimal, JAPAN_MODERN_WALLS),
            whole(House, M::JapanUrban, JAPAN_MODERN_WALLS),
            whole(House, M::JapanGable, JAPAN_HOUSE_WALLS),
            whole(House, M::JapanCottage, JAPAN_HOUSE_WALLS),
            whole(Row, M::JapanTerrace, JAPAN_HOUSE_WALLS),
            whole(Row, M::JapanRow, JAPAN_HOUSE_WALLS),
        ],
    },
    Company {
        name: "Midorigaoka Housing Corporation",
        country: Some(Country::Japan),
        roofs: JAPAN_ROOFS,
        offers: &[estate(Block, M::JapanDanchi, (4, 6), STUCCO)],
    },
    Company {
        name: "Kawabe Mansions",
        country: Some(Country::Japan),
        roofs: JAPAN_ROOFS,
        offers: &[
            stack(Block, M::JapanMansion, (4, 8), JAPAN_TILE),
            stack(Block, M::JapanConcrete, (3, 6), STUCCO),
            stack(Tower, M::JapanTower, (9, 14), JAPAN_DARK),
            stack(Tower, M::JapanMansion, (8, 11), JAPAN_TILE),
            stack(Highrise, M::JapanTower, (16, 23), JAPAN_DARK),
            stack(Highrise, M::JapanMansion, (14, 19), JAPAN_TILE),
        ],
    },
    Company {
        name: "Atelier Nagi",
        country: Some(Country::Japan),
        roofs: JAPAN_ROOFS,
        offers: &[
            stack(Block, M::JapanConcrete, (3, 6), STUCCO),
            stack(Tower, M::JapanConcrete, (8, 13), STUCCO),
            stack(Tower, M::JapanMansion, (10, 14), JAPAN_DARK),
            stack(Tower, M::JapanHighrise, (13, 19), JAPAN_TILE),
            stack(Highrise, M::JapanHighrise, (18, 25), JAPAN_TILE),
        ],
    },
    Company {
        name: "Minato Works",
        country: Some(Country::Japan),
        roofs: JAPAN_ROOFS,
        offers: &[
            whole(Shop, M::JapanShop, STUCCO),
            whole(Hall, M::JapanHall, STUCCO),
            whole(Landmark, M::JapanSpire, STUCCO),
        ],
    },
    // South Korea
    Company {
        name: "Hanbit Homes",
        country: Some(Country::Korea),
        roofs: KOREA_ROOFS,
        offers: &[
            whole(House, M::KoreaHouse, KOREA_MODERN_WALLS),
            whole(House, M::KoreaBrick, KOREA_BRICK),
            whole(House, M::KoreaGabled, KOREA_MODERN_WALLS),
            whole(House, M::KoreaHill, KOREA_MODERN_WALLS),
            whole(Row, M::KoreaRow, KOREA_BRICK),
            whole(Row, M::KoreaTerrace, KOREA_BRICK),
        ],
    },
    Company {
        name: "Pangyo Residence",
        country: Some(Country::Korea),
        roofs: KOREA_ROOFS,
        offers: &[
            whole(House, M::KoreaModern, KOREA_MODERN_WALLS),
            whole(House, M::KoreaHill, KOREA_MODERN_WALLS),
            whole(House, M::KoreaStone, KOREA_STONE_WALLS),
            whole(House, M::KoreaGabled, KOREA_MODERN_WALLS),
            whole(House, M::KoreaBrick, KOREA_BRICK),
            whole(Row, M::KoreaTerrace, KOREA_BRICK),
            whole(Row, M::KoreaRow, KOREA_BRICK),
        ],
    },
    Company {
        name: "Maru Villas",
        country: Some(Country::Korea),
        roofs: KOREA_ROOFS,
        offers: &[
            stack(Block, M::KoreaPilotis, (3, 5), KOREA_BRICK),
            stack(Block, M::KoreaOfficetel, (5, 8), JAPAN_TILE),
            stack(Tower, M::KoreaOfficetel, (9, 14), JAPAN_TILE),
        ],
    },
    Company {
        name: "Pureun Apartments",
        country: Some(Country::Korea),
        roofs: KOREA_ROOFS,
        offers: &[
            estate(Tower, M::KoreaEstate, (11, 16), KOREA_ESTATE),
            stack(Highrise, M::KoreaHighrise, (17, 26), KOREA_ESTATE),
        ],
    },
    Company {
        name: "Saebyeok Engineering",
        country: Some(Country::Korea),
        roofs: KOREA_ROOFS,
        offers: &[
            whole(Shop, M::KoreaShop, KOREA_BRICK),
            whole(Hall, M::KoreaHall, KOREA_BRICK),
            whole(Landmark, M::KoreaSpire, STUCCO),
        ],
    },
    // Singapore
    Company {
        name: "Tembusu Homes",
        country: Some(Country::Singapore),
        roofs: RED_TILES,
        offers: &[
            whole(House, M::SingaporeHouse, SINGAPORE_WALLS),
            whole(House, M::SingaporeSemi, SINGAPORE_WALLS),
            whole(House, M::SingaporeCourtyard, SINGAPORE_WALLS),
            whole(House, M::SingaporeTerraceHome, SINGAPORE_WALLS),
            whole(Row, M::SingaporeRow, SINGAPORE_WALLS),
            whole(Row, M::SingaporeTerrace, SINGAPORE_MODERN_WALLS),
        ],
    },
    Company {
        name: "Bukit Timah Living",
        country: Some(Country::Singapore),
        roofs: SINGAPORE_MODERN_ROOFS,
        offers: &[
            whole(House, M::SingaporeModern, SINGAPORE_MODERN_WALLS),
            whole(House, M::SingaporeCourtyard, SINGAPORE_MODERN_WALLS),
            whole(House, M::SingaporeTerraceHome, SINGAPORE_WALLS),
            whole(House, M::SingaporeTimber, SINGAPORE_MODERN_WALLS),
            whole(House, M::SingaporeSemi, SINGAPORE_WALLS),
            whole(Row, M::SingaporeTerrace, SINGAPORE_MODERN_WALLS),
            whole(Row, M::SingaporeRow, SINGAPORE_WALLS),
        ],
    },
    Company {
        name: "Merah Housing Board",
        country: Some(Country::Singapore),
        roofs: RED_TILES,
        offers: &[
            estate(Block, M::SingaporeHdb, (5, 8), SINGAPORE_WALLS),
            estate(Tower, M::SingaporeHdb, (10, 15), SINGAPORE_WALLS),
        ],
    },
    Company {
        name: "Katong Court",
        country: Some(Country::Singapore),
        roofs: RED_TILES,
        offers: &[
            stack(Block, M::SingaporeWalkup, (2, 4), SINGAPORE_WALLS),
            stack(Block, M::SingaporeCondo, (4, 7), SINGAPORE_WALLS),
            stack(Tower, M::SingaporeCondo, (9, 14), SINGAPORE_WALLS),
        ],
    },
    Company {
        name: "Orchid Sky Residences",
        country: Some(Country::Singapore),
        roofs: RED_TILES,
        offers: &[
            stack(Tower, M::SingaporeHighrise, (12, 17), SINGAPORE_WALLS),
            stack(Highrise, M::SingaporeHighrise, (17, 24), SINGAPORE_WALLS),
        ],
    },
    Company {
        name: "Telok Trading Houses",
        country: Some(Country::Singapore),
        roofs: RED_TILES,
        offers: &[
            whole(Shop, M::SingaporeShop, SINGAPORE_WALLS),
            whole(Hall, M::SingaporeHall, SINGAPORE_WALLS),
            whole(Landmark, M::SingaporeSpire, SINGAPORE_WALLS),
        ],
    },
    // Everywhere
    Company {
        name: "Horizon Residences",
        country: None,
        roofs: GREY_TILES,
        offers: &[
            whole(Tower, M::Crescent, OFFICE_WALLS),
            whole(Tower, M::TwinTower, OFFICE_WALLS),
            whole(Highrise, M::Tower, OFFICE_WALLS),
            stack(Tower, M::Pixel, (9, 15), OFFICE_WALLS),
            stack(Highrise, M::Pixel, (17, 26), OFFICE_WALLS),
        ],
    },
    Company {
        name: "Meridian Offices",
        country: None,
        roofs: GREY_TILES,
        offers: &[
            whole(Office, M::Office, OFFICE_WALLS),
            whole(Office, M::Bureau, OFFICE_WALLS),
            whole(Office, M::Prism, OFFICE_WALLS),
        ],
    },
    Company {
        name: "Aurora Towers",
        country: None,
        roofs: GREY_TILES,
        offers: &[
            whole(Office, M::Vision, OFFICE_WALLS),
            whole(Office, M::Prism, OFFICE_WALLS),
            whole(Landmark, M::Helix, OFFICE_WALLS),
        ],
    },
    Company {
        name: "Foundry & Sons",
        country: None,
        roofs: RED_TILES,
        offers: &[
            whole(Works, M::Factory, KOREA_BRICK),
            whole(Works, M::Plant, OFFICE_WALLS),
        ],
    },
    Company {
        name: "Civic Works",
        country: None,
        roofs: GREY_TILES,
        offers: &[
            whole(Clinic, M::Clinic, STUCCO),
            whole(Hospital, M::Hospital, STUCCO),
        ],
    },
];

/// Cells along each side of a neighbourhood, which one company builds up.
const NEIGHBOURHOOD: u32 = 4;

/// A stable number for a place. `salt` tells choices at the same place apart.
fn hash(x: u32, z: u32, salt: u32) -> u32 {
    let h =
        x.wrapping_mul(0x9e37_79b9) ^ z.wrapping_mul(0x85eb_ca6b) ^ salt.wrapping_mul(0xc2b2_ae35);
    let h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    let h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    h ^ (h >> 15)
}

fn choose<T>(from: &[T], hash: u32) -> &T {
    &from[hash as usize % from.len()]
}

/// What the company of this neighbourhood builds here.
pub fn build(country: Country, job: Job, cell: Cell) -> Look {
    let (x, z) = cell.coordinates();
    let (ax, az) = (x / NEIGHBOURHOOD, z / NEIGHBOURHOOD);
    let does = |c: &&Company| {
        c.country.is_none_or(|own| own == country) && c.offers.iter().any(|o| o.job == job)
    };
    let companies: Vec<_> = COMPANIES.iter().filter(does).collect();
    let company = choose(&companies, hash(ax, az, job as u32));
    let offers: Vec<_> = company.offers.iter().filter(|o| o.job == job).collect();
    let offer = choose(&offers, hash(x, z, 1));
    let pick = |salt: u32| {
        if offer.estate {
            hash(ax, az, 16 + salt)
        } else {
            hash(x, z, 16 + salt)
        }
    };
    let (low, high) = offer.floors;
    Look {
        model: offer.model,
        floors: low + (pick(1) % u32::from(high - low + 1)) as u8,
        first: hash(x, z, 2) as u8,
        paint: Paint {
            wall: *choose(offer.walls, pick(2)),
            roof: *choose(company.roofs, pick(3)),
            accent: *choose(ACCENTS, pick(4)),
            show: pick(5) as u8,
        },
        company: company.name,
    }
}

/// The building a finished structure shows. None while it is being built.
pub fn look(s: &Structure) -> Option<Look> {
    let country = Country::of(s.owner);
    let (x, z) = s.cell.coordinates();
    let job = match s.state {
        StructureState::UnderConstruction { .. } => return None,
        StructureState::Completed { slots, .. } => match slots {
            0..=2 => House,
            3..=7 => Row,
            8..=14 => Block,
            15..=29 => Tower,
            _ => Highrise,
        },
        StructureState::Firm { sector, .. } => match sector {
            Sector::Industry => Works,
            Sector::Commerce => *choose(&[Shop, Hall], hash(x, z, 3)),
        },
        StructureState::Clinic { service, .. } => match service {
            Service::Clinic => Clinic,
            Service::Hospital => Hospital,
        },
        // Places with few jobs are shops. The largest differ in kind, and those
        // of the centre, with the most jobs, make the skyline.
        StructureState::Workplace { jobs } => match (jobs, hash(x, z, 3) % 12) {
            (0..=20, _) => Shop,
            (100.., 0..=3) => Landmark,
            (_, 0..=2) | (100.., 4..=6) => Hall,
            _ => Office,
        },
    };
    Some(build(country, job, s.cell))
}

/// A typical building of a design, for its picture.
pub fn typical(model: Model) -> Look {
    if (Model::ChinaTerminal..=Model::SingaporeTerminal).contains(&model) {
        return Look::plain(model);
    }
    let offers = COMPANIES
        .iter()
        .flat_map(|c| c.offers.iter().map(move |o| (c, o)));
    let (company, offer) = offers
        .into_iter()
        .find(|(_, o)| o.model == model)
        .expect("a company builds every design");
    Look {
        model,
        floors: (offer.floors.0 + offer.floors.1) / 2,
        first: 0,
        paint: Paint {
            wall: offer.walls[0],
            roof: company.roofs[0],
            accent: ACCENTS[0],
            show: 0,
        },
        company: company.name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Catalog, Part};
    use std::collections::BTreeSet;

    fn town() -> impl Iterator<Item = Cell> {
        (60..100).flat_map(|x| (80..120).map(move |z| Cell::new(x, z).unwrap()))
    }

    const JOBS: [Job; 12] = [
        House, Row, Block, Tower, Highrise, Shop, Hall, Office, Landmark, Works, Clinic, Hospital,
    ];

    #[test]
    fn every_design_has_a_company_and_every_country_can_build_everything() {
        for &model in Model::BUILT {
            assert_eq!(typical(model).model, model);
        }
        for country in Country::ALL {
            for job in JOBS {
                let looks: Vec<_> = town().map(|c| build(country, job, c)).collect();
                let offers = COMPANIES
                    .iter()
                    .filter(|c| c.country.is_none_or(|own| own == country))
                    .flat_map(|c| c.offers)
                    .filter(|o| o.job == job);
                let wanted: BTreeSet<_> = offers.map(|o| o.model).collect();
                let seen: BTreeSet<_> = looks.iter().map(|l| l.model).collect();
                assert_eq!(seen, wanted, "{country:?} {job:?}");
            }
        }
    }

    #[test]
    fn a_company_keeps_to_its_heights_colours_and_country() {
        for company in COMPANIES {
            for offer in company.offers {
                let (low, high) = offer.floors;
                assert!(low <= high && !offer.walls.is_empty(), "{}", company.name);
                let own = format!("{:?}", offer.model);
                let foreign = Country::ALL
                    .iter()
                    .filter(|c| Some(**c) != company.country)
                    .any(|c| own.starts_with(&format!("{c:?}")));
                assert!(!foreign, "{} builds {own}", company.name);
            }
        }
        let names: BTreeSet<_> = COMPANIES.iter().map(|c| c.name).collect();
        assert_eq!(names.len(), COMPANIES.len());
    }

    #[test]
    fn floors_are_chosen_only_where_a_design_has_them() {
        let catalog = Catalog::load().unwrap();
        for company in COMPANIES {
            for offer in company.offers {
                let design = catalog.design(offer.model);
                assert_eq!(
                    design.stack.is_some(),
                    offer.floors.0 > 0,
                    "{:?}",
                    offer.model
                );
                let height = design.height(offer.floors.1);
                assert!(height <= 125.0, "{:?} is {height} m", offer.model);
            }
        }
    }

    #[test]
    fn a_centre_mixes_many_shapes_and_shows_every_clip() {
        let catalog = Catalog::load().unwrap();
        let sim = simulation::Simulation::from_toml(simulation::TERM_SCENARIO, None).unwrap();
        let snapshot = sim.snapshot();
        let world = snapshot.world_view();
        let large = |s: &Structure| match s.state {
            StructureState::Workplace { jobs } => {
                jobs > 20 && Country::of(s.owner) == Country::China
            }
            _ => false,
        };
        let places: Vec<_> = (0..game_core::grid::CHUNK_COUNT)
            .flat_map(|chunk| world.structures_in_chunk(chunk))
            .filter(large)
            .collect();
        let looks: Vec<_> = places.iter().filter_map(look).collect();
        let shapes: BTreeSet<_> = looks.iter().map(|l| l.model).collect();
        assert!(shapes.len() >= 9, "{shapes:?}");
        // No one design makes the skyline.
        for shape in &shapes {
            let share = looks.iter().filter(|l| l.model == *shape).count() * 100 / looks.len();
            assert!(share <= 40, "{shape:?} {share}%");
        }
        let walls = |l: &&Look| {
            let mut far = catalog.design(l.model).far(l.floors);
            far.any(|b| b.part == Part::Screen)
        };
        let lit: Vec<_> = looks.iter().filter(walls).collect();
        assert!(
            lit.len() * 10 > looks.len(),
            "{} of {}",
            lit.len(),
            looks.len()
        );
        for clips in 2..=8 {
            let shown: BTreeSet<_> = lit.iter().map(|l| l.paint.show % clips).collect();
            assert_eq!(shown.len(), clips as usize);
        }
    }

    #[test]
    fn an_estate_shares_one_height_and_colour_and_others_vary() {
        let looks: Vec<_> = town()
            .map(|c| (c.coordinates(), build(Country::Japan, Block, c)))
            .collect();
        let area = |(x, z): (u32, u32)| (x / NEIGHBOURHOOD, z / NEIGHBOURHOOD);
        for (at, look) in &looks {
            for (other, second) in looks.iter().filter(|(o, _)| area(*o) == area(*at)) {
                assert_eq!(look.company, second.company, "{at:?} {other:?}");
                if look.model == Model::JapanDanchi {
                    assert_eq!((look.floors, look.paint), (second.floors, second.paint));
                }
            }
        }
        let heights: BTreeSet<_> = looks
            .iter()
            .filter(|(_, l)| l.model == Model::JapanMansion)
            .map(|(_, l)| l.floors)
            .collect();
        assert_eq!(heights, (4..=8).collect());
    }
}
