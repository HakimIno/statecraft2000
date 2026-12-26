//! What people drive: which vehicles each country has, their colours, and how one stands
//! on its road. Where each of them goes is for the [journeys](crate::journeys) to say.
use crate::{
    calls::Errand,
    camera::{Vec3, add, cross, normalize, scale, sub},
    models::Country,
    terrain,
    trips::Reason,
    vehicles::Vehicle,
};
use game_core::NationId;

/// Metres per second in a town, and on a road without houses.
pub const SPEED: f64 = 8.5;
pub const FAST: f64 = 19.0;
/// The road lies this far above the ground.
pub const ROAD_TOP: f32 = 0.06;

/// The paint of a vehicle: its body, and its stripes, load or rider's jacket.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Livery {
    pub paint: u32,
    pub band: u32,
}

const fn livery(paint: u32, band: u32) -> Livery {
    Livery { paint, band }
}

macro_rules! liveries {
    ($($paint:literal $band:literal),* $(,)?) => { const { &[$(livery($paint, $band)),*] } };
    (one: $($paint:literal),* $(,)?) => { const { &[$(livery($paint, $paint)),*] } };
}

/// What people buy: mostly pearl white, silver, charcoal, black and muted metallic paint.
const CARS: &[Livery] = liveries!(one:
    0xd6d5cf, 0xd6d5cf, 0xcfcfca, 0xdad9d4, 0xa5a9ac, 0xb2b6b8, 0x969b9f, 0x181a1d, 0x1e2024,
    0x23262a, 0x52585e, 0x686d72, 0x3e4348, 0x243450, 0x2f486e, 0x4b6e8a, 0x7d292b, 0x5c2228,
    0xa2967e, 0x7c6f59, 0x31473b, 0x6b4630);
/// What they bought before: paler, and less black.
const OLD_CARS: &[Livery] = liveries!(one:
    0xcfcdc4, 0xcfcdc4, 0xd2d0c8, 0xa3a7a8, 0x9b9fa0, 0xb3a98f, 0x9a8f78, 0x5e6a5a, 0x2f4538,
    0x5f2c2c, 0x6d3230, 0x2c3c58, 0x54708a, 0x6f7678, 0x3b3e42);
const ELECTRIC_CARS: &[Livery] = liveries!(one:
    0xdad9d4, 0xdad9d4, 0xc9ccce, 0x8a9196, 0x5b6268, 0x1c1f22, 0x4e7186, 0x8fa9ad, 0x35506a);
const DARK_CARS: &[Livery] = liveries!(one:
    0x141518, 0x141518, 0x191b1e, 0x1f2532, 0x2c3035, 0x3a2426, 0xcfcfca, 0x989ca0);
const BRIGHT_CARS: &[Livery] = liveries!(one:
    0x8e2c2a, 0xb28c32, 0x294c7c, 0xd4d3ce, 0x1b1d20, 0x9c4e2c, 0x989ca0);
const KEI_CARS: &[Livery] = liveries!(one:
    0xd8d6cf, 0xd8d6cf, 0xd0c6b0, 0x8ea9a2, 0x86a0b4, 0xb8969c, 0x9ca66c, 0xadb1b4, 0x8e3c42,
    0x6e5546, 0x313b4a, 0xb47642);
const BIKES: &[Livery] = liveries!(
    0x8b2f2b 0x2e3746, 0x1e2024 0x60694c, 0x325888 0xc4bfb4, 0xcfcfc8 0x763430, 0x3f6b62 0x3a3a3c,
    0xb08b32 0x364d6d, 0x7e8388 0x96673e, 0x31353a 0xb6b0a2);
const VANS: &[Livery] = liveries!(
    0xd6d5cf 0xd6d5cf, 0xd6d5cf 0x2c5688, 0xd6d5cf 0x923834, 0xd6d5cf 0x366e48, 0xa5a9ac 0xa5a9ac,
    0xbf9c3c 0x923834, 0x2a4c78 0xd6d5cf, 0xd6d5cf 0xb27030, 0x484e54 0x484e54);
const BOX_TRUCKS: &[Livery] = liveries!(
    0xd6d5cf 0xd6d5cf, 0xd6d5cf 0xc2c6c9, 0x2a4c78 0xd6d5cf, 0x88302a 0xd6d5cf, 0xd6d5cf 0x34618e,
    0xb69338 0xcfcfc8, 0x346648 0xcfcfc8, 0xd6d5cf 0xaa6434);
/// The cab with the wave on its load, and the load.
const FRIDGE_TRUCKS: &[Livery] = liveries!(
    0x2a4c78 0xd8d7d2, 0x4b7d92 0xd8d7d2, 0x346648 0xd8d7d2, 0x88302a 0xd8d7d2, 0x3c5a68 0xc3ced3,
    0xaa6434 0xd8d7d2);
/// The cab with the stripe on its tank, and the tank.
const TANKERS: &[Livery] = liveries!(
    0x88302a 0xd6d5cf, 0x2a4c78 0xd6d5cf, 0x346648 0xcfcfc8, 0xb68d36 0xd6d5cf, 0x2f5378 0xa9aeb2,
    0x6b403a 0xa9aeb2);
/// The truck, and its crane.
const CRANE_TRUCKS: &[Livery] = liveries!(
    0x2a4c78 0xb68d36, 0xd6d5cf 0xb68d36, 0x346648 0x88302a, 0xd6d5cf 0x88302a, 0x4b6e8a 0xb68d36);
/// The truck, and the car on it.
const TOW_TRUCKS: &[Livery] = liveries!(
    0xb68d36 0x2f486e, 0xb68d36 0xa5a9ac, 0xd6d5cf 0x7d292b, 0x88302a 0xcfcfca, 0x2a4c78 0x52585e,
    0xb68d36 0x31473b, 0xd6d5cf 0x1e2024);
const TIPPERS: &[Livery] = liveries!(
    0x2a4c78 0x707980, 0xb68d36 0xb68d36, 0x88302a 0x565d63, 0xd6d5cf 0xa65c2e, 0x346648 0x787f82);
const MIXERS: &[Livery] = liveries!(
    0xd6d5cf 0xc2c6c9, 0x2a4c78 0xd6d5cf, 0xb68d36 0xd6d5cf, 0x346648 0xcfcfc8, 0x88302a 0xb4b8bb);
/// The cab, and the container behind it.
const CONTAINER_LORRIES: &[Livery] = liveries!(
    0xd6d5cf 0x8c3c34, 0xd6d5cf 0x2f5378, 0x2a4c78 0x9e6036, 0x88302a 0xbbbeba, 0xd6d5cf 0x3c6852,
    0xb68d36 0x46505a, 0x346648 0x5a8096, 0x2a4c78 0x9e8442, 0xa5a9ac 0x6b403a, 0x88302a 0x2f5378);
const REFUSE: &[Livery] = liveries!(
    0xd6d5cf 0x3e725a, 0xd6d5cf 0x487296, 0xaa6230 0xaa6230, 0x346648 0x346648);

impl Country {
    /// What drives here, and how often among those with the same [`Reason`].
    fn vehicles(self) -> &'static [(Vehicle, u8)] {
        use Vehicle::*;
        match self {
            Self::China => &[
                (Sedan, 14),
                (SaloonOld, 9),
                (Fastback, 4),
                (Executive, 5),
                (Hatch, 4),
                (HatchOld, 2),
                (CityCar, 3),
                (Wagon, 1),
                (Crossover, 5),
                (FamilySuv, 5),
                (Suv, 3),
                (Mpv, 3),
                (Coupe, 1),
                (Pickup, 2),
                (Electric, 4),
                (Microvan, 9),
                (Scooter, 8),
                (Bicycle, 5),
                (ChinaTaxi, 10),
                (ChinaBus, 7),
                (Minibus, 2),
                (Coach, 2),
                (Van, 2),
                (PostVan, 1),
                (Courier, 4),
                (BoxTruck, 4),
                (FridgeTruck, 2),
                (Tanker, 2),
                (Trike, 6),
                (Dump, 3),
                (Mixer, 2),
                (CraneTruck, 1),
                (Garbage, 1),
                (Ambulance, 1),
                (Police, 3),
                (FireEngine, 1),
                (TowTruck, 1),
            ],
            Self::Japan => &[
                (Sedan, 5),
                (SaloonOld, 3),
                (Executive, 2),
                (Hatch, 7),
                (HatchOld, 3),
                (Hybrid, 8),
                (Wagon, 5),
                (Crossover, 4),
                (FamilySuv, 1),
                (Suv, 2),
                (Mpv, 8),
                (Coupe, 3),
                (Electric, 1),
                (Kei, 15),
                (Scooter, 4),
                (Motorbike, 2),
                (Bicycle, 5),
                (JapanTaxi, 9),
                (JapanBus, 6),
                (Minibus, 1),
                (Coach, 2),
                (Van, 5),
                (PostVan, 3),
                (KeiVan, 7),
                (KeiTruck, 6),
                (BoxTruck, 5),
                (FridgeTruck, 3),
                (Tanker, 1),
                (Dump, 1),
                (Mixer, 1),
                (CraneTruck, 1),
                (Garbage, 1),
                (Ambulance, 1),
                (Police, 3),
                (FireEngine, 1),
                (TowTruck, 1),
            ],
            Self::Korea => &[
                (Sedan, 11),
                (SaloonOld, 4),
                (Fastback, 8),
                (Executive, 7),
                (Hatch, 3),
                (CityCar, 8),
                (Wagon, 1),
                (Crossover, 5),
                (FamilySuv, 8),
                (Suv, 4),
                (Mpv, 6),
                (Coupe, 1),
                (Pickup, 1),
                (Electric, 3),
                (Motorbike, 2),
                (KoreaTaxi, 11),
                (KoreaBus, 7),
                (Minibus, 3),
                (Coach, 3),
                (Van, 3),
                (PostVan, 1),
                (Courier, 6),
                (Flatbed, 11),
                (BoxTruck, 4),
                (FridgeTruck, 3),
                (Tanker, 1),
                (Dump, 2),
                (Mixer, 2),
                (CraneTruck, 1),
                (Garbage, 1),
                (Ambulance, 1),
                (Police, 3),
                (FireEngine, 1),
                (TowTruck, 1),
            ],
            Self::Singapore => &[
                (Sedan, 10),
                (SaloonOld, 1),
                (Fastback, 5),
                (Executive, 5),
                (Hatch, 5),
                (HatchOld, 1),
                (CityCar, 3),
                (Hybrid, 5),
                (Wagon, 1),
                (Crossover, 6),
                (FamilySuv, 4),
                (Suv, 3),
                (Mpv, 6),
                (Coupe, 2),
                (Electric, 2),
                (Motorbike, 6),
                (Bicycle, 1),
                (SingaporeTaxi, 13),
                (DoubleDecker, 8),
                (Minibus, 2),
                (Coach, 2),
                (Van, 8),
                (PostVan, 1),
                (Courier, 4),
                (Lorry, 9),
                (BoxTruck, 4),
                (FridgeTruck, 2),
                (Tanker, 2),
                (Dump, 1),
                (Mixer, 2),
                (CraneTruck, 1),
                (Garbage, 1),
                (Ambulance, 1),
                (Police, 3),
                (FireEngine, 1),
                (TowTruck, 1),
            ],
        }
    }

    /// The colours of a vehicle here. Public vehicles look the same all over a
    /// country, so they tell where you are.
    fn liveries(self, vehicle: Vehicle) -> &'static [Livery] {
        use Vehicle::*;
        match (vehicle, self) {
            (Executive, _) => DARK_CARS,
            (Coupe, _) => BRIGHT_CARS,
            (Kei | CityCar, _) => KEI_CARS,
            (SaloonOld | HatchOld, _) => OLD_CARS,
            (Electric, _) => ELECTRIC_CARS,
            (KeiVan, _) => {
                liveries!(one: 0xd8d6cf, 0xd8d6cf, 0xd8d6cf, 0xadb1b4, 0xadb1b4, 0x6e7478, 0x31404f)
            }
            (KeiTruck, _) => {
                liveries!(one: 0xd8d6cf, 0xd8d6cf, 0xd8d6cf, 0xadb1b4, 0x6f8ca0, 0x48624e)
            }
            (Microvan, _) => {
                liveries!(one: 0xadb1b4, 0xadb1b4, 0xd6d5cf, 0xd6d5cf, 0x646b70, 0x395274, 0x863430)
            }
            (Trike, _) => {
                liveries!(0x315482 0x46505c, 0x8c302b 0x56644e, 0x3e6a48 0x78543a, 0x315482 0x6c7175)
            }
            (Flatbed, _) => {
                liveries!(one: 0x2a4d7c, 0x2a4d7c, 0x2a4d7c, 0xd6d5cf, 0xd6d5cf, 0x356448)
            }
            (Lorry, _) => liveries!(
                0xd6d5cf 0xc2c6c9, 0x2a4c78 0x2a4c78, 0xb69038 0xb69038, 0x356448 0x356448,
                0xd6d5cf 0x34608c, 0x88302a 0xd6d5cf),
            (Van, _) => VANS,
            (BoxTruck, _) => BOX_TRUCKS,
            (FridgeTruck, _) => FRIDGE_TRUCKS,
            (Tanker, _) => TANKERS,
            (CraneTruck, _) => CRANE_TRUCKS,
            (TowTruck, _) => TOW_TRUCKS,
            // The post has one colour in a country.
            (PostVan, Country::China) => liveries!(0x24583e 0xb89a36),
            (PostVan, Country::Japan) => liveries!(0x9c2a2a 0xd6d5cf),
            (PostVan, Country::Korea) => liveries!(0x9a3a2c 0xd6d5cf),
            (PostVan, Country::Singapore) => liveries!(0xd6d5cf 0x9c2a2a),
            (Dump, _) => TIPPERS,
            (Mixer, _) => MIXERS,
            (ContainerLorry, _) => CONTAINER_LORRIES,
            (Garbage, _) => REFUSE,
            (FireEngine, _) => liveries!(0x8e2426 0xd8d6ce, 0x8e2426 0xc09c3a),
            (Scooter | Motorbike | Bicycle, _) => BIKES,
            // The rider and the box wear the company's colour.
            (Courier, Country::China) => liveries!(0x2b2e32 0xbf9832, 0xcfcfc8 0x3470a0),
            (Courier, Country::Korea) => liveries!(0x2b2e32 0x3a8880, 0x8b2f2b 0x8b2f2b),
            (Courier, _) => liveries!(0x2b2e32 0x34754a, 0xcfcfc8 0xaa6234),
            (JapanTaxi, _) => liveries!(
                0x17191c 0x17191c, 0x17191c 0x17191c, 0xb88f32 0xb88f32, 0xc4c0b6 0x356448,
                0xd4cec0 0xa65c2e, 0x263f6a 0xd4cec0),
            (KoreaTaxi, _) => {
                liveries!(one: 0xb2b6b8, 0xb2b6b8, 0xa86032, 0xa86032, 0xd6d5cf, 0x17191c)
            }
            (ChinaTaxi, _) => liveries!(
                0xb89336 0x346b4c, 0xb89336 0x346b4c, 0xb89336 0x325684, 0x88302a 0x88302a,
                0x325684 0xc2c6c9),
            (SingaporeTaxi, _) => liveries!(
                0x28548c 0x28548c, 0x28548c 0x28548c, 0xbf9c34 0xbf9c34, 0x902e36 0xd6d5cf,
                0xd6d5cf 0x902e36, 0xb2b6b8 0x356448),
            (JapanBus, _) => liveries!(
                0xd4ceb9 0x8c3430, 0xd4ceb9 0x8c3430, 0xd6d5cf 0x34608c, 0xc8d0c4 0x356448),
            // Trunk, branch, express and circular lines.
            (KoreaBus, _) => liveries!(
                0x284e82 0xd2d1cb, 0x284e82 0xd2d1cb, 0x386e44 0xd2d1cb, 0x386e44 0xd2d1cb,
                0x8e322e 0xd2d1cb, 0xb89134 0x3a3a3c),
            (ChinaBus, _) => liveries!(
                0xd6d5cf 0x3a704e, 0xd6d5cf 0x34608c, 0x3a7256 0xd6d5cf, 0x88302a 0xd4ceb9),
            (DoubleDecker, _) => liveries!(
                0x4a6b36 0xd6d5cf, 0x4a6b36 0xd6d5cf, 0x823638 0xd6d5cf, 0x425950 0xd2d1cb),
            (Minibus, Country::Korea) => liveries!(0xba9334 0xba9334, 0xba9334 0x356448),
            (Minibus, Country::China) => liveries!(0xba9334 0x2b2e32, 0xd6d5cf 0x34608c),
            (Minibus, _) => liveries!(0xd6d5cf 0x356448, 0xd4ceb9 0x8c3430, 0xd6d5cf 0x2c5688),
            (Coach, Country::Korea) => liveries!(
                0xd6d5cf 0x8e322e, 0xd6d5cf 0x2a4c78, 0xb8bcbd 0x4a3c62, 0x8e322e 0xb89134),
            (Coach, Country::Japan) => liveries!(
                0xd6d5cf 0x34608c, 0xd4ceb9 0x8c3430, 0xd6d5cf 0x356448, 0x2c4a72 0xd6d5cf),
            (Coach, _) => liveries!(
                0xd6d5cf 0x2c5688, 0xd6d5cf 0x9a5a2c, 0x3e6e60 0xd6d5cf, 0xd6d5cf 0x5b4170),
            (Police, Country::Japan) => liveries!(0xd6d5cf 0x191b1e),
            (Police, Country::Korea) => liveries!(0xd6d5cf 0x30588c),
            (Police, _) => liveries!(0xd6d5cf 0x284070),
            (Ambulance, Country::Japan | Country::Singapore) => liveries!(0xd8d6d0 0x943430),
            (Ambulance, Country::Korea) => liveries!(0xd8d6d0 0xaa6230),
            (Ambulance, Country::China) => liveries!(0xd8d6d0 0x305684),
            _ => CARS,
        }
    }
}

/// A vehicle at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Driven {
    pub vehicle: Vehicle,
    pub livery: Livery,
    pub position: Vec3,
    pub forward: Vec3,
    pub up: Vec3,
    /// It grows and shrinks where it comes into sight and goes out of it.
    pub size: f32,
}

/// One of some vehicles by their weights, and its colours.
fn pick<'a>(
    country: Country,
    kinds: impl Iterator<Item = &'a (Vehicle, u8)> + Clone,
    own: u64,
) -> (Vehicle, Livery) {
    let total: u64 = kinds.clone().map(|&(_, w)| u64::from(w)).sum();
    let mut pick = own % total;
    let mut kinds = kinds.map(|&(vehicle, w)| {
        let here = pick < u64::from(w);
        pick = pick.saturating_sub(u64::from(w));
        (vehicle, here)
    });
    let own_kind = kinds.find(|&(_, here)| here);
    let (vehicle, _) = own_kind.expect("weights add up to their total");
    let liveries = country.liveries(vehicle);
    (vehicle, liveries[(own >> 16) as usize % liveries.len()])
}

/// What people keep for themselves.
fn private(country: Country) -> impl Iterator<Item = &'static (Vehicle, u8)> + Clone {
    use Vehicle::*;
    country.vehicles().iter().filter(|(v, _)| {
        matches!(
            v,
            Sedan
                | Executive
                | Hatch
                | Wagon
                | Crossover
                | Suv
                | Mpv
                | Coupe
                | SaloonOld
                | HatchOld
                | Fastback
                | CityCar
                | Hybrid
                | FamilySuv
                | Electric
                | Microvan
                | Kei
                | KeiVan
                | Van
        )
    })
}

/// Smaller private cars that fit comfortably in tight urban carports.
fn private_compact(country: Country) -> impl Iterator<Item = &'static (Vehicle, u8)> + Clone {
    use Vehicle::*;
    country.vehicles().iter().filter(|(v, _)| {
        matches!(
            v,
            Kei | KeiVan
                | CityCar
                | Hatch
                | HatchOld
                | Hybrid
                | Coupe
                | Sedan
                | SaloonOld
                | Microvan
        )
    })
}

/// Who comes to a harbour with an errand. `own` picks which.
pub fn caller(country: Country, errand: Errand, own: u64) -> (Vehicle, Livery) {
    use Vehicle::*;
    let drops = match country {
        Country::China => &[(ChinaTaxi, 5), (Minibus, 1), (ChinaBus, 4)],
        Country::Japan => &[(JapanTaxi, 5), (Minibus, 1), (JapanBus, 4)],
        Country::Korea => &[(KoreaTaxi, 5), (Minibus, 1), (KoreaBus, 4)],
        Country::Singapore => &[(SingaporeTaxi, 5), (Minibus, 1), (DoubleDecker, 4)],
    };
    match errand {
        Errand::Park => pick(country, private(country), own),
        Errand::Drop => pick(country, drops.iter(), own),
    }
}

/// A lorry of a harbour. No two of them there look the same.
pub fn lorry(nation: NationId, number: usize) -> (Vehicle, Livery) {
    let first = scramble(u64::from(nation.get())) as usize;
    let all = CONTAINER_LORRIES;
    let own = all[(first % all.len() + number) % all.len()];
    (Vehicle::ContainerLorry, own)
}

/// A private car left at a place. `own` picks which.
pub fn parked(country: Country, own: u32, position: Vec3, turn: f32) -> Driven {
    let own = scramble(u64::from(own) + 1);
    let (vehicle, livery) = pick(country, private(country), own);
    Driven {
        vehicle,
        livery,
        position,
        forward: [turn.sin(), 0.0, turn.cos()],
        up: [0.0, 1.0, 0.0],
        size: 1.0,
    }
}

/// A compact private car left in a narrow residential carport. `own` picks which.
pub fn parked_compact(country: Country, own: u32, position: Vec3, turn: f32) -> Driven {
    let own = scramble(u64::from(own) + 1);
    let (vehicle, livery) = pick(country, private_compact(country), own);
    Driven {
        vehicle,
        livery,
        position,
        forward: [turn.sin(), 0.0, turn.cos()],
        up: [0.0, 1.0, 0.0],
        size: 1.0,
    }
}

/// Scramble a number. The same vehicle comes out the same everywhere.
pub fn scramble(mut x: u64) -> u64 {
    x = (x ^ x >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ x >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ x >> 31
}

/// An even step from 0 to 1.
pub fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Who drives for a reason. `number` picks which.
pub fn own(country: Country, reason: Reason, number: u64) -> (Vehicle, Livery) {
    let kinds = country.vehicles().iter();
    let fit = kinds.filter(|(v, _)| Reason::of(*v) == Some(reason));
    pick(country, fit, number >> 8)
}

/// The car of someone who has a house.
pub fn family(country: Country, number: u64) -> (Vehicle, Livery) {
    pick(country, private_compact(country), number)
}

/// Someone whose axles stand on two points of the ground, or of a road that hangs.
pub fn stand(
    (vehicle, livery): (Vehicle, Livery),
    [front, back]: [Vec3; 2],
    hangs: bool,
    size: f32,
) -> Driven {
    let forward = normalize(sub(front, back));
    let middle = scale(add(front, back), 0.5);
    let out = normalize([forward[2], 0.0, -forward[0]]);
    let beside = |s: f32| terrain::point(middle[0] + out[0] * s, middle[2] + out[2] * s);
    // The road of a bridge is level across.
    let across = if hangs {
        out
    } else {
        normalize(sub(beside(0.8), beside(-0.8)))
    };
    Driven {
        vehicle,
        livery,
        position: add(middle, [0.0, ROAD_TOP, 0.0]),
        forward,
        up: normalize(cross(forward, across)),
        size,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn whoever_drives_for_a_reason_has_the_vehicle_for_it() {
        use Vehicle::*;
        let own_kinds = [
            (Country::China, vec![Microvan, Trike, ChinaTaxi, ChinaBus]),
            (
                Country::Japan,
                vec![Kei, KeiVan, KeiTruck, JapanTaxi, JapanBus],
            ),
            (Country::Korea, vec![Flatbed, KoreaTaxi, KoreaBus]),
            (Country::Singapore, vec![Lorry, SingaporeTaxi, DoubleDecker]),
        ];
        let mut anywhere = HashSet::new();
        for (country, special) in &own_kinds {
            let mut seen = HashSet::new();
            let mut paints = HashSet::new();
            for reason in Reason::ALL {
                for k in 0..900 {
                    let (vehicle, livery) = own(*country, reason, scramble(k));
                    assert_eq!(Reason::of(vehicle), Some(reason), "{country:?}");
                    seen.insert(vehicle);
                    paints.insert(livery.paint);
                }
            }
            for (other, vehicles) in &own_kinds {
                for v in vehicles {
                    assert_eq!(seen.contains(v), other == country, "{country:?} {v:?}");
                }
            }
            assert_eq!(seen.len(), country.vehicles().len(), "each is of some use");
            assert!(paints.len() > 25 && special.iter().all(|v| seen.contains(v)));
            anywhere.extend(seen);
        }
        // These only come to a harbour, or stand there.
        let port = [lorry(NationId::new(1).unwrap(), 0).0].into_iter();
        let parts = [BarrierArm, Container, Trolley, Spreader, Ropes];
        // What turns over a building site, and what hangs from it.
        let site = Vehicle::ALL.into_iter().filter(|v| *v >= Saddle);
        anywhere.extend(port.chain(parts).chain(site));
        assert_eq!(anywhere.len(), Vehicle::ALL.len(), "none is unused");
    }
}
