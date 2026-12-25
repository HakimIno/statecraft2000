//! Who drives along the streams of the [roads](crate::roads): which vehicles
//! each country has, their colours, and where each one is at a moment. Ambient
//! only: no vehicle is a simulated trip, and none is ever stored.
use crate::{
    calls::{Errand, Port, Side},
    camera::{Vec3, add, cross, normalize, scale, sub},
    models::Country,
    roads::{Hop, Passage},
    terrain,
    vehicles::Vehicle,
};
use game_core::NationId;

/// Metres per second, for everyone in a stream: nobody overtakes.
pub const SPEED: f64 = 8.5;
const FAST: f64 = 19.0;
/// Metres from one place in a stream to the next. With the shift below, two
/// vehicles never meet in one cell, which holds up to `Hop::LONGEST`.
const GAP: f64 = 40.0;
const SHIFT: f64 = 12.0;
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
    /// What drives here, and how often.
    fn vehicles(self) -> &'static [(Vehicle, u8)] {
        use Vehicle::*;
        match self {
            Self::China => &[
                (Sedan, 16),
                (Executive, 5),
                (Hatch, 4),
                (Wagon, 1),
                (Crossover, 6),
                (Suv, 5),
                (Mpv, 3),
                (Coupe, 1),
                (Pickup, 2),
                (Microvan, 10),
                (Trike, 6),
                (ChinaTaxi, 10),
                (ChinaBus, 7),
                (Minibus, 2),
                (Van, 2),
                (BoxTruck, 4),
                (Dump, 3),
                (Mixer, 2),
                (Garbage, 1),
                (FireEngine, 1),
                (Ambulance, 1),
                (Police, 2),
                (Scooter, 8),
                (Courier, 4),
                (Bicycle, 5),
            ],
            Self::Japan => &[
                (Sedan, 7),
                (Executive, 2),
                (Hatch, 9),
                (Wagon, 5),
                (Crossover, 4),
                (Suv, 2),
                (Mpv, 9),
                (Coupe, 3),
                (Kei, 15),
                (KeiTruck, 6),
                (JapanTaxi, 9),
                (JapanBus, 6),
                (Minibus, 1),
                (Van, 6),
                (BoxTruck, 5),
                (Dump, 1),
                (Mixer, 1),
                (Garbage, 1),
                (FireEngine, 1),
                (Ambulance, 1),
                (Police, 2),
                (Scooter, 4),
                (Motorbike, 2),
                (Bicycle, 5),
            ],
            Self::Korea => &[
                (Sedan, 15),
                (Executive, 7),
                (Hatch, 4),
                (Wagon, 1),
                (Crossover, 6),
                (Suv, 8),
                (Mpv, 6),
                (Coupe, 1),
                (Pickup, 1),
                (Flatbed, 11),
                (KoreaTaxi, 11),
                (KoreaBus, 7),
                (Minibus, 4),
                (Van, 3),
                (BoxTruck, 4),
                (Dump, 2),
                (Mixer, 2),
                (Garbage, 1),
                (FireEngine, 1),
                (Ambulance, 1),
                (Police, 2),
                (Courier, 6),
                (Motorbike, 2),
            ],
            Self::Singapore => &[
                (Sedan, 14),
                (Executive, 5),
                (Hatch, 6),
                (Wagon, 1),
                (Crossover, 7),
                (Suv, 4),
                (Mpv, 6),
                (Coupe, 2),
                (Lorry, 9),
                (SingaporeTaxi, 13),
                (DoubleDecker, 8),
                (Minibus, 3),
                (Van, 8),
                (BoxTruck, 4),
                (Dump, 1),
                (Mixer, 2),
                (Garbage, 1),
                (FireEngine, 1),
                (Ambulance, 1),
                (Police, 2),
                (Motorbike, 6),
                (Courier, 4),
                (Bicycle, 1),
            ],
        }
    }

    /// What runs on the lanes of buses.
    fn buses(self) -> &'static [(Vehicle, u8)] {
        use Vehicle::*;
        match self {
            Self::China => &[(ChinaBus, 6), (ChinaTaxi, 1)],
            Self::Japan => &[(JapanBus, 6), (JapanTaxi, 1)],
            Self::Korea => &[(KoreaBus, 8), (Minibus, 1)],
            Self::Singapore => &[(DoubleDecker, 6), (Minibus, 1)],
        }
    }

    /// The colours of a vehicle here. Public vehicles look the same all over a
    /// country, so they tell where you are.
    fn liveries(self, vehicle: Vehicle) -> &'static [Livery] {
        use Vehicle::*;
        match (vehicle, self) {
            (Executive, _) => DARK_CARS,
            (Coupe, _) => BRIGHT_CARS,
            (Kei, _) => KEI_CARS,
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

/// The place of at most one vehicle on one piece of road.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    /// The stream here, and in the cells before and after, which long vehicles
    /// reach into.
    pub passage: Passage,
    pub country: Country,
    /// How many of 256 places in the stream are taken here.
    pub busy: u16,
    /// The lane, counted from the middle of the road.
    pub row: u8,
}

/// How many of 256 places are taken near this many structures.
pub fn busy(structures: usize) -> u16 {
    (70 + structures.min(200) as u16 * 5 / 4).min(230)
}

/// A vehicle at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Driven {
    pub vehicle: Vehicle,
    pub livery: Livery,
    pub position: Vec3,
    pub forward: Vec3,
    pub up: Vec3,
    /// It grows and shrinks where its stream begins and ends.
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
                | Microvan
                | Kei
                | Van
        )
    })
}

/// Smaller private cars that fit comfortably in tight urban carports.
fn private_compact(country: Country) -> impl Iterator<Item = &'static (Vehicle, u8)> + Clone {
    use Vehicle::*;
    country
        .vehicles()
        .iter()
        .filter(|(v, _)| matches!(v, Kei | Hatch | Coupe | Sedan | Microvan))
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

/// Which places of a lane lie where: a number that stays with whoever has a place,
/// and the metres that it is ahead of an even row.
fn place(stream: u64, k: i64) -> (u64, f64) {
    let own = scramble(stream << 40 ^ k as u64);
    (own, (own >> 48) as f64 / 65536.0 * SHIFT)
}

/// The number of a lane, and how far its first place is into the stream at zero.
fn numbered(stream: u16, row: u8) -> (u64, f64) {
    let stream = u64::from(stream) + 1 + (u64::from(row) << 20);
    (stream, (scramble(stream) % 1024) as f64 / 1024.0 * GAP)
}

/// Everyone who comes to the beginning of a lane between two moments if nothing holds
/// them up: the second, and the number of the one that has the place.
pub fn places(stream: u16, row: u8, [from, to]: [f64; 2]) -> impl Iterator<Item = (f64, u64)> {
    let (stream, start) = numbered(stream, row);
    let first = ((-from * SPEED - start) / GAP).ceil() as i64;
    let last = ((-to * SPEED - start - SHIFT) / GAP).floor() as i64;
    (last..=first).rev().filter_map(move |k| {
        let (own, shift) = place(stream, k);
        let moment = -(k as f64 * GAP + shift + start) / SPEED;
        (from..to).contains(&moment).then_some((moment, own))
    })
}

/// Who has a place in a lane, which may be one for buses.
pub fn own(country: Country, bus: bool, number: u64) -> (Vehicle, Livery) {
    let kinds = if bus {
        country.buses()
    } else {
        country.vehicles()
    };
    pick(country, kinds.iter(), number >> 8)
}

impl Slot {
    /// The place in the stream that is in this cell now: a number that stays
    /// with the vehicle, and how many metres it is into the cell.
    fn passing(&self, clock: f32) -> Option<(u64, f32)> {
        let hop = self.passage.hop;
        if let Some(port) = hop.port.filter(|_| self.row == 0) {
            let (number, into) = port.passing(clock, hop.length)?;
            return Some((number as u64, into));
        }
        let (stream, start) = numbered(hop.stream, self.row);
        let speed = if hop.fast { FAST } else { SPEED };
        let travelled = f64::from(clock) * speed + start;
        let behind = f64::from(hop.start) - travelled;
        let first = (behind / GAP).floor() as i64;
        (first..=first + 1).find_map(|k| {
            let (own, shift) = place(stream, k);
            let into = k as f64 * GAP + shift - behind;
            (0.0..f64::from(hop.length))
                .contains(&into)
                .then_some((own, into as f32))
        })
    }

    /// A point of the lane, `into` metres from where the stream enters this
    /// cell. It reaches on into the cells before and after.
    /// Where it is a bridge, its height comes along.
    fn lane(&self, into: f32, narrow: bool) -> ([f32; 2], Option<f32>) {
        let Passage {
            hop, before, after, ..
        } = self.passage;
        let (hop, into) = match (before, after) {
            (Some(before), _) if into < 0.0 => (before, into + before.length),
            (_, Some(after)) if into > hop.length => (after, into - hop.length),
            _ => (hop, into),
        };
        // Past the end of a stream the road runs straight on.
        let inside = into.clamp(0.0, hop.length);
        let (at, way) = hop.course(inside / hop.length);
        let over = into - inside;
        let rows = hop.row(inside / hop.length);
        // Bicycles keep to the edge of the last lane.
        let lane = if narrow && self.row + 1 >= hop.lanes.max(1) {
            rows.cycle
        } else {
            rows.at[usize::from(self.row)]
        };
        let lane = if self.country.keeps_left() {
            -lane
        } else {
            lane
        };
        let at = [
            at[0] + way[0] * over - way[1] * lane,
            at[1] + way[1] * over + way[0] * lane,
        ];
        (at, hop.height(inside / hop.length))
    }

    /// Where the lorries of a harbour drive through this cell, if they do.
    pub fn yard(&self) -> Option<Port> {
        let port = self.passage.hop.port.filter(|_| self.row == 0)?;
        (port.gate.side == Side::Yard).then_some(port)
    }

    /// Who drives through this cell now, if anyone. `nose` tells how long a
    /// vehicle is, from its middle. The [lorries of a harbour](Self::yard) go by its
    /// work.
    pub fn at(&self, clock: f32, nose: impl Fn(Vehicle) -> f32) -> Option<Driven> {
        let (own, into) = self.passing(clock)?;
        let hop = self.passage.hop;
        let port = hop.port.filter(|_| self.row == 0);
        if port.is_none() && own % 256 >= u64::from(self.busy) {
            return None;
        }
        let who = match port {
            Some(port) => port.gate.caller(own as i64)?,
            None => self::own(self.country, hop.bus == Some(self.row), own),
        };
        self.drives(who, into, nose)
    }

    /// Someone who is so many metres into this cell.
    pub fn drives(
        &self,
        (vehicle, livery): (Vehicle, Livery),
        into: f32,
        nose: impl Fn(Vehicle) -> f32,
    ) -> Option<Driven> {
        let hop = self.passage.hop;
        let port = hop.port.filter(|_| self.row == 0);
        // Behind the gate of a harbour everyone goes on.
        let gate = |leaves: bool| port.is_some_and(|p| p.leaves == leaves);
        // A lane that does not go on ends there.
        let alone = |other: Option<Hop>| other.is_some_and(|h| h.lanes <= self.row);
        let Passage { before, after, .. } = self.passage;
        let ends = [
            ((hop.starts && !gate(true)) || alone(before), into),
            (
                (hop.ends && !gate(false)) || alone(after),
                hop.length - into,
            ),
        ];
        let size: f32 = ends
            .into_iter()
            .map(|(end, gap)| if end { smooth(gap / 6.4) } else { 1.0 })
            .product();
        if size < 0.05 {
            return None;
        }
        // It stands on its axles, so it turns and tilts with the road.
        let narrow = vehicle.is_narrow();
        let reach = nose(vehicle) * 0.6;
        let ground = |[x, z]: [f32; 2]| terrain::point(x, z);
        let road = |into: f32| match self.lane(into, narrow) {
            ([x, z], Some(y)) => [x, y, z],
            (at, None) => ground(at),
        };
        let (front, back) = (road(into + reach), road(into - reach));
        let forward = normalize(sub(front, back));
        let middle = scale(add(front, back), 0.5);
        let out = normalize([forward[2], 0.0, -forward[0]]);
        let beside = |s: f32| ground([middle[0] + out[0] * s, middle[2] + out[2] * s]);
        // The road of a bridge is level across.
        let across = match hop.deck {
            Some(_) => out,
            None => normalize(sub(beside(0.8), beside(-0.8))),
        };
        Some(Driven {
            vehicle,
            livery,
            position: add(middle, [0.0, ROAD_TOP, 0.0]),
            forward,
            up: normalize(cross(forward, across)),
            size,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::dot;
    use std::collections::HashSet;

    /// Slots of a straight eastward road, away from both of its ends.
    fn street(cells: usize, country: Country) -> Vec<Slot> {
        let mut street: Vec<Slot> = Passage::street(cells + 2)
            .into_iter()
            .map(|passage| Slot {
                passage,
                country,
                busy: 256,
                row: 0,
            })
            .collect();
        street.remove(0);
        street.pop();
        street
    }

    #[test]
    fn a_vehicle_leaves_one_cell_as_it_enters_the_next() {
        let street = street(40, Country::Korea);
        let mut last: Option<Vec<Driven>> = None;
        for frame in 0..600 {
            let clock = frame as f32 / 60.0;
            let now: Vec<Driven> = street.iter().filter_map(|s| s.at(clock, |_| 2.2)).collect();
            // About one place in 2.4 cells, and nobody too close to the next.
            assert!((15..=18).contains(&now.len()), "{}", now.len());
            for pair in now.windows(2) {
                assert!(pair[1].position[0] - pair[0].position[0] > 20.0);
            }
            if let Some(last) = last {
                let moved = now.iter().filter(|n| {
                    last.iter().any(|l| {
                        let step = n.position[0] - l.position[0];
                        l.vehicle == n.vehicle
                            && l.livery == n.livery
                            && (step - 0.1417).abs() < 0.02
                    })
                });
                // Only one may have come in at the start.
                assert!(moved.count() + 1 >= now.len(), "{clock}");
            }
            last = Some(now);
        }
    }

    #[test]
    fn each_country_drives_its_own_vehicles_on_its_own_side() {
        use Vehicle::*;
        let own = [
            (Country::China, vec![Microvan, Trike, ChinaTaxi, ChinaBus]),
            (Country::Japan, vec![Kei, KeiTruck, JapanTaxi, JapanBus]),
            (Country::Korea, vec![Flatbed, KoreaTaxi, KoreaBus]),
            (Country::Singapore, vec![Lorry, SingaporeTaxi, DoubleDecker]),
        ];
        let mut seen_anywhere = HashSet::new();
        for (country, special) in &own {
            let street = street(60, *country);
            let mut seen = HashSet::new();
            let mut paints = HashSet::new();
            for minute in 0..60 {
                for s in &street {
                    if let Some(d) = s.at(minute as f32 * 60.0, |_| 2.2) {
                        seen.insert(d.vehicle);
                        paints.insert(d.livery.paint);
                        let right = d.position[2] > 1400.0;
                        let left_hand = matches!(country, Country::Japan | Country::Singapore);
                        assert_eq!(right, !left_hand, "{country:?}");
                    }
                }
            }
            for (other, vehicles) in &own {
                for v in vehicles {
                    assert_eq!(seen.contains(v), other == country, "{country:?} {v:?}");
                }
            }
            assert!(seen.len() > 20 && paints.len() > 25, "{country:?} varies");
            assert_eq!(seen.len(), country.vehicles().len());
            assert!(special.iter().all(|v| seen.contains(v)));
            seen_anywhere.extend(seen);
        }
        // These only come to a harbour, or stand there.
        let port = [lorry(NationId::new(1).unwrap(), 0).0].into_iter();
        let parts = [BarrierArm, Container, Trolley, Spreader, Ropes];
        // What turns over a building site, and what hangs from it.
        let site = Vehicle::ALL.into_iter().filter(|v| *v >= Saddle);
        seen_anywhere.extend(port.chain(parts).chain(site));
        assert_eq!(seen_anywhere.len(), Vehicle::ALL.len(), "none is unused");
    }

    /// The played map, where roads bend, slant, climb and end.
    #[test]
    fn nobody_jumps_or_spins_on_the_real_roads() {
        use game_core::grid::CHUNK_COUNT;
        let snapshot = simulation::Simulation::from_toml(simulation::TERM_SCENARIO, None)
            .unwrap()
            .snapshot();
        let mut roads = crate::roads::Roads::default();
        roads.refresh(&snapshot);
        let all = || (0..CHUNK_COUNT).flat_map(|chunk| roads.local(chunk).passages.clone());
        // A few streams share a number and so the same vehicles, on different
        // roads. Nobody can tell, but here each must be known by its number.
        let mut begun = std::collections::HashMap::<u16, u32>::new();
        for (_, p) in all().filter(|(_, p)| p.hop.starts) {
            *begun.entry(p.hop.stream).or_default() += 1;
        }
        let slots: Vec<Slot> = all()
            .filter(|(_, p)| begun[&p.hop.stream] == 1)
            .map(|(cell, passage)| Slot {
                passage,
                country: Country::of(snapshot.map().land(cell).owner),
                busy: 256,
                row: 0,
            })
            .collect();
        assert!(slots.len() > 2500, "{}", slots.len());
        let drive = |clock: f32| {
            let mut out = std::collections::HashMap::new();
            for s in &slots {
                if let Some((own, _)) = s.passing(clock)
                    && let Some(d) = s.at(clock, |_| 5.8)
                {
                    let twice = out.insert((s.passage.hop.stream, own), (s.country, d));
                    assert!(twice.is_none(), "one vehicle in two places");
                }
            }
            out
        };
        // A sixtieth of a second apart. A lane outside a bend is longer.
        for start in [0.0, 1234.5] {
            let (one, two) = (drive(start), drive(start + 1.0 / 60.0));
            assert!(one.len() > 2000, "{}", one.len());
            let mut compared = 0;
            for (key, (country, a)) in &one {
                let Some((there, b)) = two.get(key) else {
                    continue;
                };
                assert_eq!(country, there, "roads do not cross a border");
                compared += 1;
                assert_eq!((a.vehicle, a.livery), (b.vehicle, b.livery));
                let step = sub(b.position, a.position);
                let step = dot(step, step).sqrt();
                assert!(step < 0.45, "{key:?} {step}");
                let turn = dot(a.forward, b.forward)
                    .clamp(-1.0, 1.0)
                    .acos()
                    .to_degrees();
                assert!(turn < 4.0, "{key:?} {:?} turns {turn}", a.vehicle);
                assert!(a.up[1] > 0.85, "{key:?} {:?}", a.up);
            }
            assert!(
                compared * 100 > one.len() * 97,
                "{compared} of {}",
                one.len()
            );
        }
    }

    #[test]
    fn vehicles_stand_upright_and_shrink_where_a_stream_ends() {
        for s in street(30, Country::China) {
            for k in 0..50 {
                let Some(d) = s.at(k as f32 * 0.37, |_| 5.0) else {
                    continue;
                };
                assert!(dot(d.forward, d.up).abs() < 1e-4);
                assert!(d.up[1] > 0.8 && d.forward[0] > 0.9);
                assert_eq!(d.size, 1.0);
            }
        }
        let quiet = Slot {
            busy: 0,
            ..street(1, Country::China)[0]
        };
        assert!((0..100).all(|k| quiet.at(k as f32, |_| 2.0).is_none()));
        assert!(busy(0) > 0 && busy(10) < busy(100) && busy(5000) < 256);
    }
}
