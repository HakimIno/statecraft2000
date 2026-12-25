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

/// What people buy: mostly white, silver, black and grey.
const CARS: &[Livery] = liveries!(one:
    0xf0efea, 0xf0efea, 0xe9e8e2, 0xf4f3ee, 0xb9bdc0, 0xc6c9cb, 0xa8adb0, 0x17191b, 0x1c1e21,
    0x202327, 0x5a6066, 0x74797d, 0x44494e, 0x1f3358, 0x2b4a7d, 0x4d7fa8, 0x9e1f22, 0x6e1a22,
    0xb9a98a, 0x8b7a5e, 0x2f4a3c, 0x7d4a2c);
const DARK_CARS: &[Livery] = liveries!(one:
    0x121315, 0x121315, 0x17191c, 0x1c2230, 0x2c3035, 0x3a2022, 0xe9e8e4, 0xa9adb0);
const BRIGHT_CARS: &[Livery] = liveries!(one:
    0xc21d1d, 0xe0a812, 0x1d56b0, 0xf2f1ec, 0x18191b, 0xd9541c, 0xa9adb0);
const KEI_CARS: &[Livery] = liveries!(one:
    0xf3f1ea, 0xf3f1ea, 0xeadfc6, 0xa9cfc6, 0x9cc0dc, 0xe3b4bb, 0xc3cf7a, 0xc3c7ca, 0xb5323a,
    0x7a5a48, 0x2f3a4c, 0xe08a3a);
const BIKES: &[Livery] = liveries!(
    0xb7241f 0x2b3546, 0x1b1d20 0x6f7a55, 0x2a5fa8 0xd8d3c6, 0xe5e3da 0x8d2f2c, 0x3f7f72 0x3a3a3c,
    0xd9a51e 0x35507a, 0x8c9195 0xb7763a, 0x31353a 0xc9c3b2);
const VANS: &[Livery] = liveries!(
    0xf1f0eb 0xf1f0eb, 0xf1f0eb 0x1f5fae, 0xf1f0eb 0xc4302b, 0xf1f0eb 0x2f8f4e, 0xb9bdc0 0xb9bdc0,
    0xf1c22b 0xc4302b, 0x24508f 0xf1f0eb, 0xf1f0eb 0xe88a1a, 0x4b5157 0x4b5157);
const BOX_TRUCKS: &[Livery] = liveries!(
    0xf1f0eb 0xf1f0eb, 0xf1f0eb 0xd9dde0, 0x24508f 0xf1f0eb, 0xb3261e 0xf1f0eb, 0xf1f0eb 0x2f73b5,
    0xe3b31f 0xe9e7df, 0x2f7d4f 0xe6eadf, 0xf1f0eb 0xe0752a);
const TIPPERS: &[Livery] = liveries!(
    0x24508f 0x7f8a92, 0xe3a81f 0xe3a81f, 0xb3261e 0x5e666c, 0xf1f0eb 0xd8671f, 0x2f7d4f 0x868d90);
const MIXERS: &[Livery] = liveries!(
    0xf1f0eb 0xd9dde0, 0x24508f 0xf1f0eb, 0xe3a81f 0xf1f0eb, 0x2f7d4f 0xe9e7df, 0xb3261e 0xc9cdd0);
/// The cab, and the container behind it.
const CONTAINER_LORRIES: &[Livery] = liveries!(
    0xf1f0eb 0xa83b30, 0xf1f0eb 0x2b5c8e, 0x24508f 0xc9702f, 0xb3261e 0xd3d6d3, 0xf1f0eb 0x3c7a5b,
    0xe3a81f 0x4a5560, 0x2f7d4f 0x6a9fb8, 0x24508f 0xbf9c40, 0xb9bdc0 0x77403a, 0xb3261e 0x2b5c8e);
const REFUSE: &[Livery] = liveries!(
    0xf1f0eb 0x3f8f6b, 0xf1f0eb 0x4e8fc0, 0xe0751f 0xe0751f, 0x2f7d4f 0x2f7d4f);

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
                liveries!(one: 0xf3f1ea, 0xf3f1ea, 0xf3f1ea, 0xc3c7ca, 0x7fa3bd, 0x4a6b52)
            }
            (Microvan, _) => {
                liveries!(one: 0xc3c7ca, 0xc3c7ca, 0xefeee8, 0xefeee8, 0x6d757b, 0x3a5a86, 0xa8322c)
            }
            (Trike, _) => {
                liveries!(0x2a5fa8 0x46505c, 0xb7241f 0x5a6b50, 0x3f7f4c 0x8a5a3a, 0x2a5fa8 0x74797d)
            }
            (Flatbed, _) => {
                liveries!(one: 0x1f4f9e, 0x1f4f9e, 0x1f4f9e, 0xf1f0eb, 0xf1f0eb, 0x2f7d4f)
            }
            (Lorry, _) => liveries!(
                0xf1f0eb 0xd9dde0, 0x24508f 0x24508f, 0xe3b31f 0xe3b31f, 0x2f7d4f 0x2f7d4f,
                0xf1f0eb 0x2f73b5, 0xb3261e 0xf1f0eb),
            (Van, _) => VANS,
            (BoxTruck, _) => BOX_TRUCKS,
            (Dump, _) => TIPPERS,
            (Mixer, _) => MIXERS,
            (ContainerLorry, _) => CONTAINER_LORRIES,
            (Garbage, _) => REFUSE,
            (FireEngine, _) => liveries!(0xb0161a 0xf4f2ea, 0xb0161a 0xf1c22b),
            (Scooter | Motorbike | Bicycle, _) => BIKES,
            // The rider and the box wear the company's colour.
            (Courier, Country::China) => liveries!(0x2b2e32 0xf1bd1a, 0xe5e3da 0x2d8fd5),
            (Courier, Country::Korea) => liveries!(0x2b2e32 0x35b5a8, 0xb7241f 0xb7241f),
            (Courier, _) => liveries!(0x2b2e32 0x2f9e57, 0xe5e3da 0xe0752a),
            (JapanTaxi, _) => liveries!(
                0x15171a 0x15171a, 0x15171a 0x15171a, 0xe5ab17 0xe5ab17, 0xd9d6cb 0x2f7d4f,
                0xefe9da 0xd8671f, 0x1f3f7a 0xefe9da),
            (KoreaTaxi, _) => {
                liveries!(one: 0xc6c9cb, 0xc6c9cb, 0xd9702a, 0xd9702a, 0xf1f0eb, 0x15171a)
            }
            (ChinaTaxi, _) => liveries!(
                0xe5b41f 0x2c8a57, 0xe5b41f 0x2c8a57, 0xe5b41f 0x2f62a8, 0xb3261e 0xb3261e,
                0x2f62a8 0xd9dde0),
            (SingaporeTaxi, _) => liveries!(
                0x1b62b8 0x1b62b8, 0x1b62b8 0x1b62b8, 0xf1c40f 0xf1c40f, 0xc22430 0xf1f0eb,
                0xf1f0eb 0xc22430, 0xc6c9cb 0x2f7d4f),
            (JapanBus, _) => liveries!(
                0xeee7d2 0xb5302b, 0xeee7d2 0xb5302b, 0xf1f0eb 0x2f73b5, 0xdfe8dc 0x2f7d4f),
            // Trunk, branch, express and circular lines.
            (KoreaBus, _) => liveries!(
                0x1e5fb3 0xe9e8e2, 0x1e5fb3 0xe9e8e2, 0x3c9a4b 0xe9e8e2, 0x3c9a4b 0xe9e8e2,
                0xbf2f2a 0xe9e8e2, 0xe6b422 0x3a3a3c),
            (ChinaBus, _) => liveries!(
                0xf1f0eb 0x3c9a5b, 0xf1f0eb 0x2f73b5, 0x3f9e6e 0xf1f0eb, 0xb3261e 0xeee7d2),
            (DoubleDecker, _) => liveries!(
                0x79ad2c 0xf1f0eb, 0x79ad2c 0xf1f0eb, 0xc22a2c 0xf1f0eb, 0x5e3f8c 0xe9e8e2),
            (Minibus, Country::Korea) => liveries!(0xf0b91a 0xf0b91a, 0xf0b91a 0x2f7d4f),
            (Minibus, Country::China) => liveries!(0xf0b91a 0x2b2e32, 0xf1f0eb 0x2f73b5),
            (Minibus, _) => liveries!(0xf1f0eb 0x2f7d4f, 0xeee7d2 0xb5302b, 0xf1f0eb 0x1f5fae),
            (Police, Country::Japan) => liveries!(0xf1f0eb 0x17191b),
            (Police, Country::Korea) => liveries!(0xf1f0eb 0x2a62ae),
            (Police, _) => liveries!(0xf1f0eb 0x203f86),
            (Ambulance, Country::Japan | Country::Singapore) => liveries!(0xf4f2ec 0xc4302b),
            (Ambulance, Country::Korea) => liveries!(0xf4f2ec 0xe0751f),
            (Ambulance, Country::China) => liveries!(0xf4f2ec 0x2b5fa8),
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
