//! Why people drive, how many of them do at an hour, and the places between which they
//! do: every home, job, building site and clinic, and the road that its front looks at.
//! Where nobody lives or works nobody drives. Presentation only: it reads what stands
//! there, no trip is simulated, and nothing here reaches the simulation. Who is where at a
//! moment is for the [journeys](crate::journeys) to say.
use crate::{
    models::Country,
    roads::{Flow, Plot, Roads, V2, metres},
    scene::{cell_at, neighbours},
    traffic::scramble,
    vehicles::Vehicle,
};
use game_core::{
    NationId,
    commands::Sector,
    grid::{CHUNK_COUNT, Cell},
};
use simulation::{Snapshot, Structure, StructureState};
use std::{collections::HashMap, sync::Arc};

/// What a vehicle is on the road for.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Reason {
    /// To work and home again, with a car or two wheels of one's own.
    Own,
    Taxi,
    Bus,
    /// Vans and riders, to homes and shops.
    Parcel,
    /// Lorries and tankers, from and to industry.
    Freight,
    /// Tippers, mixers and trucks with a crane, to building sites.
    Site,
    Refuse,
    /// Ambulances, to clinics.
    Patient,
    /// Police, fire engines and those who fetch a car that broke down.
    Watch,
}

impl Reason {
    pub const ALL: [Self; 9] = [
        Self::Own,
        Self::Taxi,
        Self::Bus,
        Self::Parcel,
        Self::Freight,
        Self::Site,
        Self::Refuse,
        Self::Patient,
        Self::Watch,
    ];

    /// What a vehicle is for. None for those that only a harbour has, and for parts.
    pub fn of(vehicle: Vehicle) -> Option<Self> {
        use Vehicle::*;
        Some(match vehicle {
            Sedan | Executive | Hatch | Wagon | Crossover | Suv | Mpv | Coupe | Pickup
            | SaloonOld | HatchOld | Fastback | CityCar | Hybrid | FamilySuv | Electric
            | Microvan | Kei | Scooter | Motorbike | Bicycle => Self::Own,
            ChinaTaxi | JapanTaxi | KoreaTaxi | SingaporeTaxi => Self::Taxi,
            ChinaBus | JapanBus | KoreaBus | DoubleDecker | Minibus | Coach => Self::Bus,
            Van | PostVan | KeiVan | Courier | KeiTruck => Self::Parcel,
            BoxTruck | FridgeTruck | Tanker | Flatbed | Lorry | Trike => Self::Freight,
            Dump | Mixer | CraneTruck => Self::Site,
            Garbage => Self::Refuse,
            Ambulance => Self::Patient,
            Police | FireEngine | TowTruck => Self::Watch,
            _ => return None,
        })
    }

    /// How many are out from each full hour on, as a share of the busiest one in percent.
    #[rustfmt::skip]
    const fn day(self) -> [u8; 24] {
        match self {
            Self::Own => [
                6, 4, 3, 3, 5, 15, 45, 90, 100, 70, 55, 55,
                60, 58, 55, 60, 75, 100, 95, 70, 50, 38, 25, 12],
            Self::Taxi => [
                35, 25, 15, 10, 10, 20, 45, 80, 90, 75, 65, 65,
                70, 65, 65, 65, 75, 95, 100, 90, 85, 80, 70, 50],
            Self::Bus => [
                0, 0, 0, 0, 0, 40, 85, 100, 100, 80, 70, 70,
                70, 70, 70, 75, 90, 100, 100, 80, 65, 50, 35, 10],
            Self::Parcel => [
                2, 2, 2, 2, 5, 15, 35, 60, 85, 100, 100, 100,
                90, 90, 100, 100, 95, 85, 75, 60, 45, 30, 12, 4],
            Self::Freight => [
                20, 20, 22, 28, 40, 60, 75, 80, 85, 100, 100, 100,
                80, 90, 100, 100, 90, 70, 50, 40, 32, 28, 24, 20],
            Self::Site => [
                0, 0, 0, 0, 0, 0, 20, 80, 100, 100, 100, 90,
                50, 90, 100, 100, 80, 30, 0, 0, 0, 0, 0, 0],
            Self::Refuse => [
                0, 0, 0, 0, 40, 100, 100, 80, 30, 10, 5, 5,
                5, 5, 5, 5, 5, 5, 10, 30, 40, 30, 10, 0],
            Self::Patient => [
                40, 35, 35, 35, 40, 50, 65, 80, 95, 100, 100, 100,
                95, 95, 95, 95, 90, 90, 85, 80, 70, 60, 50, 45],
            Self::Watch => [
                80, 80, 70, 60, 50, 50, 60, 80, 90, 80, 80, 80,
                80, 80, 80, 80, 90, 100, 100, 100, 100, 100, 100, 90],
        }
    }

    /// The same at any moment of the day, from 0 to 1. `hour` runs from 0 to 24.
    pub fn at(self, hour: f32) -> f32 {
        let day = self.day();
        let hour = hour.rem_euclid(24.0);
        let from = hour as usize % 24;
        let [a, b] = [from, (from + 1) % 24].map(|h| f32::from(day[h]) / 100.0);
        a + (b - a) * hour.fract()
    }
}

/// How many of a nation's homes have a household, and how many of its jobs somebody who
/// does them, from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Filled {
    pub homes: f32,
    pub jobs: f32,
}

impl Filled {
    pub fn new([households, homes]: [u32; 2], [workers, jobs]: [u32; 2]) -> Self {
        // In steps, so that not everyone who moves or finds a job is news.
        let share = |of: u32, all: u32| {
            let share = of.min(all) as f32 / all.max(1) as f32;
            (share * 16.0).ceil() / 16.0
        };
        Self {
            homes: share(households, homes),
            jobs: share(workers, jobs),
        }
    }
}

/// The people around a road who make others drive, or drive themselves.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Around {
    /// Households.
    pub homes: f32,
    /// Those who work in shops and offices, and in industry.
    pub desks: f32,
    pub works: f32,
    /// Those who build.
    pub builders: f32,
    /// Clinics and hospitals.
    pub clinics: f32,
}

impl Around {
    pub fn of(structure: &Structure, filled: Filled) -> Self {
        let mut out = Self::default();
        match structure.state {
            StructureState::UnderConstruction { workers, .. } => out.builders = workers as f32,
            StructureState::Completed { slots, .. } => out.homes = slots as f32 * filled.homes,
            StructureState::Workplace { jobs }
            | StructureState::Firm {
                sector: Sector::Commerce,
                jobs,
                ..
            } => out.desks = jobs as f32 * filled.jobs,
            StructureState::Firm {
                sector: Sector::Industry,
                jobs,
                ..
            } => out.works = jobs as f32 * filled.jobs,
            StructureState::Clinic { .. } => out.clinics = 1.0,
        }
        out
    }

    /// With the others as well.
    pub fn and(self, other: Self) -> Self {
        Self {
            homes: self.homes + other.homes,
            desks: self.desks + other.desks,
            works: self.works + other.works,
            builders: self.builders + other.builders,
            clinics: self.clinics + other.clinics,
        }
    }

    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// How many are on the road at once for a reason in its busiest hour, in a town with so
    /// many people. Those with a car of their own set out from their homes instead.
    pub fn wants(&self, reason: Reason) -> f32 {
        /// Fewer people than this have no bus.
        const BUS: f32 = 30.0;
        let Self {
            homes,
            desks,
            works,
            builders,
            clinics,
        } = *self;
        let people = homes + desks + works;
        match reason {
            Reason::Own => 0.0,
            Reason::Taxi => 0.0025 * homes + 0.003 * desks,
            Reason::Bus if people < BUS => 0.0,
            Reason::Bus => (0.0016 * people).max(1.0),
            Reason::Parcel => 0.0025 * homes + 0.002 * desks,
            Reason::Freight => 0.01 * works + 0.001 * desks,
            Reason::Site if builders > 0.0 => (0.02 * builders).max(1.0),
            Reason::Site => 0.0,
            Reason::Refuse => 0.0008 * homes,
            Reason::Patient => 0.4 * clinics,
            Reason::Watch => 0.0002 * people,
        }
    }
}

/// Somewhere that people drive to or from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub cell: Cell,
    pub nation: NationId,
    pub people: Around,
    /// Homes in it.
    pub slots: u32,
    pub lot: Plot,
    /// The point in the middle of the road before it.
    pub front: V2,
    /// Metres from the middle line of the lot to where one drives in, if no bay shows.
    pub aside: f32,
}

impl Place {
    pub fn country(&self) -> Country {
        Country::of(self.nation)
    }

    /// The direction that leads from the road into the lot.
    pub fn inward(&self) -> V2 {
        let (s, c) = self.lot.turn.sin_cos();
        [-s, -c]
    }

    /// Whether whoever lives there has a front door of their own, and a place for a car.
    pub fn is_house(&self) -> bool {
        (1..=7).contains(&self.slots)
    }

    /// How many cars its people have.
    pub fn cars(&self) -> u8 {
        let homes = self.people.homes;
        match self.slots {
            _ if homes < 0.5 => 0,
            0..=2 => 1,
            3..=7 => 2,
            _ => (homes * 0.14).round().clamp(1.0, 5.0) as u8,
        }
    }
}

/// All places of a map and the streams between them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Town {
    pub flows: Vec<Arc<Flow>>,
    pub places: Vec<Place>,
}

impl Town {
    pub fn of(snapshot: &Snapshot, roads: &Roads) -> Self {
        let filled: HashMap<_, _> = snapshot
            .nations()
            .iter()
            .filter_map(|&id| {
                let n = snapshot.nation(id)?;
                let homes = [n.households, n.housing_slots];
                Some((id, Filled::new(homes, [n.employment().regular, n.jobs])))
            })
            .collect();
        // What stands on the sidewalks, which nobody should drive over.
        let mut posts: HashMap<Cell, Vec<V2>> = HashMap::new();
        for post in (0..CHUNK_COUNT).flat_map(|chunk| &roads.local(chunk).posts) {
            if let Some(cell) = cell_at(post.at[0], post.at[1]) {
                posts.entry(cell).or_default().push(post.at);
            }
        }
        let clear = |[x, z]: V2| {
            let near = cell_at(x, z).into_iter().flat_map(|c| neighbours(c, 1));
            let near = near.filter_map(|c| posts.get(&c)).flatten();
            let far = near.map(|p| (p[0] - x).hypot(p[1] - z));
            far.fold(4.0, f32::min)
        };
        let (world, plots) = (snapshot.world_view(), snapshot.land_use().plots());
        let all = (0..CHUNK_COUNT).flat_map(|chunk| world.structures_in_chunk(chunk));
        let places = all.filter_map(|structure| {
            let cell = structure.cell;
            let people = Around::of(&structure, *filled.get(&structure.owner)?);
            let (lot, front) = (roads.plot(cell)?, plots.at(cell)?.front);
            let side = (lot.size[0] * 0.5 - 2.3).max(0.0);
            let (x, z) = cell.coordinates();
            let first = scramble(u64::from(x) << 32 | u64::from(z)) & 1 == 0;
            let asides = if first { [side, -side] } else { [-side, side] };
            let gate = |x: f32| clear(lot.place([x, lot.size[1] * 0.5 + 1.2]));
            let [a, b] = asides.map(gate);
            let slots = match structure.state {
                StructureState::Completed { slots, .. } => slots,
                _ => 0,
            };
            (!people.is_empty()).then_some(Place {
                cell,
                nation: structure.owner,
                people,
                slots,
                lot,
                front: metres(front),
                aside: asides[usize::from(b > a + 0.3)],
            })
        });
        Self {
            places: places.collect(),
            flows: roads.flows().cloned().collect(),
        }
    }
}

/// The town, looked at again only when roads, homes, jobs or building sites are others
/// than before.
#[derive(Default)]
pub struct Survey {
    census: Vec<[usize; 11]>,
    town: Arc<Town>,
}

impl Survey {
    /// Numbers of each nation, of which at least one changes whenever a building does.
    fn census(snapshot: &Snapshot) -> Vec<[usize; 11]> {
        let nations = snapshot.nations().iter();
        let nations = nations.filter_map(|&id| snapshot.nation(id));
        let count = |n: &simulation::Nation| {
            [
                n.households as usize,
                n.housing_slots as usize,
                n.jobs as usize,
                n.employment().regular as usize,
                n.employment().construction as usize,
                n.projects.len(),
                n.buildings.len(),
                n.clinics.len(),
                n.public_projects.len(),
                n.business_projects.len(),
                n.workplaces.len(),
            ]
        };
        nations.map(count).collect()
    }

    pub fn town(&self) -> &Arc<Town> {
        &self.town
    }

    /// The town as it is now. The same one as before if nothing is different.
    pub fn refresh(&mut self, snapshot: &Snapshot, roads: &Roads) -> &Arc<Town> {
        let census = Self::census(snapshot);
        let before = self.town.flows.iter();
        let same_roads = roads.flows().count() == before.len()
            && (roads.flows().zip(before)).all(|(a, b)| Arc::ptr_eq(a, b));
        if !same_roads || census != self.census {
            let town = Town::of(snapshot, roads);
            if town != *self.town {
                self.town = Arc::new(town);
            }
            self.census = census;
        }
        &self.town
    }
}

/// How many people a town has, and the numbers of its places.
#[derive(Clone, Debug, Default)]
pub struct Folk {
    pub people: Around,
    pub homes: Vec<u32>,
    pub works: Vec<u32>,
    pub sites: Vec<u32>,
    pub clinics: Vec<u32>,
}

impl Folk {
    pub fn of(places: &[Place]) -> Self {
        let mut own = Self::default();
        for (k, place) in (0..).zip(places) {
            own.people = own.people.and(place.people);
            let Around {
                homes,
                desks,
                works,
                builders,
                clinics,
            } = place.people;
            for (list, count) in [
                (&mut own.homes, homes),
                (&mut own.works, desks + works),
                (&mut own.sites, builders),
                (&mut own.clinics, clinics),
            ] {
                if count > 0.0 {
                    list.push(k);
                }
            }
        }
        own
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::journeys::tests::TOWN;

    fn out(people: Around) -> Vec<Reason> {
        let all = Reason::ALL.into_iter();
        all.filter(|r| people.wants(*r) > 0.0).collect()
    }

    #[test]
    fn nobody_drives_without_a_reason() {
        let none = Around::default();
        assert!(none.is_empty() && out(none).is_empty());
        let builders = Around {
            builders: 8.0,
            ..none
        };
        assert_eq!(out(builders), [Reason::Site]);
        let clinics = Around {
            clinics: 1.0,
            ..none
        };
        assert_eq!(out(clinics), [Reason::Patient]);
        let village = Around {
            homes: 25.0,
            ..none
        };
        assert!(!out(village).contains(&Reason::Bus), "too few for a bus");
        let both = village.and(village);
        assert!(out(both).contains(&Reason::Bus) && both.homes == 50.0);
        let factory = Around {
            works: 400.0,
            ..none
        };
        assert!(factory.wants(Reason::Freight) >= 4.0);
    }

    #[test]
    fn a_day_goes_by_without_a_jump() {
        for reason in Reason::ALL {
            let at = |minute: i32| reason.at(minute as f32 / 60.0);
            let mut most: f32 = 0.0;
            for minute in 0..1_440 {
                assert!((at(minute) - at(minute + 1)).abs() < 0.02, "{reason:?}");
                most = most.max(at(minute));
            }
            assert!((0.99..=1.0).contains(&most), "{reason:?}");
        }
        for (reason, rest) in [(Reason::Bus, 2.0), (Reason::Site, 22.0)] {
            assert_eq!(reason.at(rest), 0.0, "{reason:?}");
        }
    }

    #[test]
    fn a_place_has_people_a_road_and_a_side_to_drive_in_at() {
        assert!(TOWN.places.len() > 2_000 && TOWN.flows.len() > 300);
        let mut kinds = [0; 2];
        for place in &TOWN.places {
            assert!(!place.people.is_empty(), "{:?}", place.cell);
            let [u, v] = place.lot.within(place.front);
            assert!(v > place.lot.size[1] * 0.4, "{:?} {u} {v}", place.cell);
            assert!(place.aside.abs() <= place.lot.size[0] * 0.5);
            let cars = place.cars();
            match place.slots {
                0 => assert_eq!(cars, 0, "nobody lives there"),
                1..=7 => assert!(cars <= 2),
                _ => assert!(cars <= 5),
            }
            kinds[usize::from(place.is_house())] += usize::from(cars);
        }
        assert!(kinds[0] > 200 && kinds[1] > 1_000, "{kinds:?}");
        let folk = Folk::of(&TOWN.places);
        assert_eq!(folk.homes.len(), {
            let homes = TOWN.places.iter().filter(|p| p.people.homes > 0.0);
            homes.count()
        });
        assert!(folk.people.wants(Reason::Bus) > 10.0);
    }

    #[test]
    fn a_town_is_looked_at_again_only_when_something_was_built() {
        let game = simulation::Simulation::from_toml(simulation::TERM_SCENARIO, None).unwrap();
        let snapshot = game.snapshot();
        let mut roads = Roads::default();
        roads.refresh(&snapshot);
        let mut survey = Survey::default();
        let first = survey.refresh(&snapshot, &roads).clone();
        assert!(Arc::ptr_eq(&first, survey.refresh(&snapshot, &roads)));
        assert!(*first == **TOWN && Arc::ptr_eq(&first, survey.town()));
        // Nothing new, although it looked again.
        survey.census.clear();
        assert!(Arc::ptr_eq(&first, survey.refresh(&snapshot, &roads)));
    }
}
