//! Who is on their way in each town. The cars that people own stand at their homes. In
//! the morning many of them go to work and in the evening they come back, others fetch
//! something in between, and all day taxis, buses, vans and lorries have something to do.
//! Each comes out of a lot, takes the shortest way there along the [streets](map), turns
//! where it has to and [drives](drive) in at the other end.
//!
//! Presentation only: nobody in the simulation waits for them, and none is ever saved.
//! But unlike a [stream](crate::roads::Flow) this has a state, which goes on in steps of
//! the clock of the town. After a jump of that clock everyone is placed anew, by the hour
//! of the day.
mod drive;
mod map;

use crate::{
    calls::{self, DAY, ERRANDS, Errand, Port, Side},
    harbour::Haul,
    models::Country,
    queues::Stream,
    roads::V2,
    scene::{cell_at, neighbours},
    sky::Moment,
    terrain,
    traffic::{self, Driven, Livery, ROAD_TOP, SPEED, scramble},
    trips::{Around, Folk, Place, Reason, Town},
    vehicles::{FLEET, Vehicle},
};
use drive::{Car, Goal, News, Run, STEP, Streets};
use game_core::grid::Cell;
use map::{Access, Bay, Door, Map};
use std::{collections::HashMap, sync::Arc};

/// Seconds after which the clock of the town starts again, in steps.
const TICKS: i64 = 18_000;
/// The most steps that are made up for at once. After more of them all begins anew.
const MOST: i64 = 15;
/// Steps before a picture without a past, so that all have found their places by then.
const WARM: i64 = 150;
/// Metres of lane for each car that may be on the road, at least.
const ROOM: f32 = 165.0;
/// How many people take their car on a day, for each one that may be on the road. An hour
/// is over in less time than it takes to cross the town, so if everyone drove, the roads
/// would be full from morning to night. The others leave their cars at home.
const DRIVERS: f32 = 1.1;
/// The share of the road that they leave to those who work there.
const WORKERS: f32 = 0.25;
/// How many may look for their way in one step.
const LOOKS: u32 = 6;
/// Seconds that people rather drive on than cross the road to get into a lot or out of it.
const ACROSS: f32 = 30.0;
/// Seconds of play in an hour of the day, and metres per second on the way, about.
const HOUR: f32 = 45.0;
const PACE: f32 = 4.2;

/// A number from 0 to 1 that belongs to another one.
fn share(own: u64) -> f32 {
    (scramble(own) >> 40) as f32 / (1u64 << 24) as f32
}

/// Half of the length of a vehicle.
fn half(vehicle: Vehicle) -> f32 {
    FLEET.design(vehicle).reach[2]
}

/// Where someone goes on a usual day, and from which hour to which.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Outing {
    hours: [f32; 2],
    works: bool,
}

/// What someone who drives does with their car all day. `own` is a number of their own.
fn day(own: u64) -> Vec<Outing> {
    let by = |k: u64| share(own ^ k << 50);
    let out = |from: f32, long: f32, works| Outing {
        hours: [from, from + long],
        works,
    };
    if by(1) < 0.6 {
        // Most of them in the middle of the rush.
        let from = 5.4 + 2.0 * (by(2) + by(3));
        let to = 15.4 + 2.0 * (by(4) + by(5));
        let mut day = vec![out(from, to - from, true)];
        if by(6) < 0.2 {
            day.push(out(to + 1.2 + 0.8 * by(7), 1.1 + 0.3 * by(8), false));
        }
        return day;
    }
    let first = out(9.4 + 3.6 * by(2), 1.3 + 1.6 * by(3), false);
    let mut day = vec![first];
    if by(4) < 0.4 {
        day.push(out(first.hours[1] + 1.5 + 3.0 * by(5), 1.5, false));
    }
    day
}

/// Where the car of someone is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Spot {
    Home,
    /// At a place that it has gone to.
    Away(Cell),
    /// On the road.
    Out(u32),
}

/// A car that belongs to a home.
#[derive(Clone, Debug)]
struct Owner {
    home: u32,
    nth: u8,
    own: u64,
    who: (Vehicle, Livery),
    day: Vec<Outing>,
    spot: Spot,
    /// Where it stands, as far as one sees it.
    bay: Option<Bay>,
    /// One sees the house, and no place for this car.
    bare: bool,
    /// Seconds for which it has waited to get out, and the outing for which there is no
    /// way.
    waits: f32,
    skips: Option<usize>,
}

impl Owner {
    fn outing(&self, hour: f32) -> Option<usize> {
        let on = |o: &Outing| (o.hours[0]..o.hours[1]).contains(&hour);
        self.day.iter().position(on)
    }
}

/// What someone on the road is there for.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Job {
    /// The car of an owner, to a place or home again.
    Own(usize, Option<Cell>),
    /// One who works on the road, and whether that is over.
    Fleet(Reason, bool),
    /// To a harbour or from there.
    Harbour,
}

/// Where a journey begins.
enum From {
    Lot(u32, Option<Bay>),
    /// Metres along a way, in a lane.
    Road(u32, f32, u8),
}

/// Where it ends.
#[derive(Clone, Copy)]
enum To {
    Lot(u32, Option<Bay>),
    /// At the kerb before a place, for some seconds.
    Kerb(u32, f32),
}

/// Someone who has to be at a gate at a moment: the way there, who it is, and the box.
type Due = (u32, (Vehicle, Livery), f64, Option<u32>);

/// The town of one country.
#[derive(Default)]
struct City {
    country: Option<Country>,
    places: Vec<Place>,
    index: HashMap<Cell, u32>,
    accesses: Vec<Vec<Access>>,
    folk: Folk,
    streets: Streets,
    owners: Vec<Owner>,
    jobs: Vec<Option<Job>>,
    out: [u32; Reason::ALL.len()],
    /// How many may be on the road.
    cap: usize,
    /// The ways through the gates of a harbour.
    gates: Vec<(u32, Port)>,
    /// The lorries of a harbour that are on the road already.
    hauls: Vec<(u64, bool)>,
    /// Those due at a harbour who wait for room to begin their way.
    due: Vec<Due>,
    /// The step up to which it has come, and seconds that all its steps are late.
    tick: i64,
    phase: f64,
    fresh: bool,
    /// Counts who has set out, so that no two are the same.
    count: u64,
    /// The owner who may look for a way first.
    first: usize,
    looks: u32,
}

impl City {
    /// Take over the town as it is now.
    fn hear(&mut self, country: Country, town: &Town) {
        let flows = town.flows.iter().filter(|f| f.country == country);
        let flows: Vec<_> = flows.cloned().collect();
        let held = &self.streets.map.ways;
        let paved = held.len() != flows.len()
            || (held.iter().zip(&flows)).any(|(a, b)| !Arc::ptr_eq(&a.flow, b));
        let places = town.places.iter().filter(|p| p.country() == country);
        let places: Vec<Place> = places.cloned().collect();
        if self.country.is_none() {
            self.fresh = true;
        }
        self.country = Some(country);
        if !paved && places == self.places {
            return;
        }
        let known: HashMap<Cell, (&Place, usize)> = (0..self.places.len())
            .map(|k| (self.places[k].cell, (&self.places[k], k)))
            .collect();
        let map = paved.then(|| Map::new(&flows));
        let ways = map.as_ref().unwrap_or(&self.streets.map);
        let access = |place: &Place| match known.get(&place.cell) {
            Some(&(old, k)) if !paved && (old.lot, old.front) == (place.lot, place.front) => {
                self.accesses[k].clone()
            }
            _ => ways.accesses(place.front, place.lot.at),
        };
        let accesses = places.iter().map(access).collect();
        self.owners = self.settle(country, &places);
        if let Some(map) = map {
            self.pave(map);
        }
        let drivers = DRIVERS * self.cap as f32 / self.owners.len().max(1) as f32;
        for own in &mut self.owners {
            let drives = share(own.own ^ 0x3d) < drivers;
            own.day = if drives { day(own.own) } else { Vec::new() };
        }
        self.accesses = accesses;
        self.index = (0..).zip(&places).map(|(k, p)| (p.cell, k)).collect();
        self.folk = Folk::of(&places);
        self.places = places;
    }

    /// The cars of all homes. Those that were there before stay as they are. Their
    /// numbers stay the same as well, since others know them by those.
    fn settle(&mut self, country: Country, places: &[Place]) -> Vec<Owner> {
        let mut before: HashMap<(Cell, u8), usize> = HashMap::new();
        for (k, owner) in self.owners.iter().enumerate() {
            before.insert((self.places[owner.home as usize].cell, owner.nth), k);
        }
        let mut old: Vec<Option<Owner>> = std::mem::take(&mut self.owners)
            .into_iter()
            .map(Some)
            .collect();
        let mut numbers = vec![None; old.len()];
        let mut out: Vec<Owner> = Vec::new();
        for (home, place) in (0..).zip(places) {
            for nth in 0..place.cars() {
                let known = before.get(&(place.cell, nth)).copied();
                if let Some((k, owner)) = known.and_then(|k| Some((k, old[k].take()?))) {
                    numbers[k] = Some(out.len());
                    out.push(Owner { home, ..owner });
                    continue;
                }
                let (x, z) = place.cell.coordinates();
                let own = scramble(u64::from(x) << 40 | u64::from(z) << 16 | u64::from(nth));
                out.push(Owner {
                    home,
                    nth,
                    own,
                    who: if place.is_house() {
                        traffic::family(country, own)
                    } else {
                        traffic::own(country, Reason::Own, own)
                    },
                    day: Vec::new(),
                    spot: Spot::Home,
                    bay: None,
                    bare: false,
                    waits: 0.0,
                    skips: None,
                });
            }
        }
        for (id, job) in self.jobs.iter_mut().enumerate() {
            if let Some(Job::Own(owner, _)) = job {
                match numbers[*owner] {
                    Some(now) => *owner = now,
                    // Nobody lives there any more.
                    None => {
                        self.streets.remove(id as u32);
                        *job = None;
                    }
                }
            }
        }
        out
    }

    /// The streets are others now. Whoever comes along one that is gone, or was going to,
    /// is where they wanted to be.
    fn pave(&mut self, map: Map) {
        let lane = |w: &map::Way| w.long() * f32::from(w.lanes([0.0, w.long()], true));
        let long: f32 = map.ways.iter().map(lane).sum();
        self.cap = (long / ROOM) as usize;
        self.due.clear();
        let ports = (0..).zip(&map.ways);
        self.gates = ports.filter_map(|(k, w)| Some((k, w.flow.port?))).collect();
        let before: Vec<_> = self
            .streets
            .map
            .ways
            .iter()
            .map(|w| w.flow.clone())
            .collect();
        let same = |way: u32| {
            let own = &before[way as usize];
            let now = map.named(own.name)?;
            let there = &map.way(now).flow;
            (Arc::ptr_eq(there, own) || there.lies_as(own)).then_some(now)
        };
        let names: Vec<Option<u32>> = (0..before.len() as u32).map(same).collect();
        let jobs = std::mem::take(&mut self.jobs);
        let mut jobs = jobs.into_iter();
        let mut next = 0;
        for (id, mut car) in self.streets.rebuild(map) {
            let job = jobs.nth((id - next) as usize).flatten();
            next = id + 1;
            let Some(job) = job else { continue };
            if car.rename(|way| names[way as usize]) {
                let id = self.streets.add(car);
                self.note(id, job);
            } else {
                self.done(job);
            }
        }
    }

    /// Someone is on the road from now on.
    fn note(&mut self, id: u32, job: Job) {
        let id = id as usize;
        if self.jobs.len() <= id {
            self.jobs.resize(id + 1, None);
        }
        self.jobs[id] = Some(job);
        if let Job::Own(owner, _) = job {
            self.owners[owner].spot = Spot::Out(id as u32);
        }
    }

    /// Someone is off the road.
    fn done(&mut self, job: Job) {
        match job {
            Job::Own(owner, to) => {
                let own = &mut self.owners[owner];
                own.spot = to.map_or(Spot::Home, Spot::Away);
                own.waits = 0.0;
            }
            Job::Fleet(reason, _) => self.out[reason as usize] -= 1,
            Job::Harbour => {}
        }
    }

    /// The cars that stand at the homes in view.
    fn see(&mut self, bays: &HashMap<u32, Vec<Driven>>, near: impl Fn(Cell) -> bool) {
        for owner in &mut self.owners {
            let place = &self.places[owner.home as usize];
            let own = bays.get(&owner.home);
            let car = own.and_then(|all| all.get(usize::from(owner.nth)));
            owner.bare = car.is_none() && place.is_house() && near(place.cell);
            let Some(car) = car else {
                owner.bay = None;
                continue;
            };
            let inward = place.inward();
            let nose_in = car.forward[0] * inward[0] + car.forward[2] * inward[1] > 0.0;
            let [x, y, z] = car.position;
            owner.bay = Some(Bay {
                at: [x, y - ROAD_TOP, z],
                inward,
                nose_in,
                hides: false,
                level: car.up[1] > 0.99999,
            });
            // Nobody changes their car on the way.
            if !matches!(owner.spot, Spot::Out(_)) {
                owner.who = (car.vehicle, car.livery);
            }
        }
    }

    /// How one gets into a lot or out of it.
    fn doors(&self, place: u32, bay: Option<Bay>, half: f32, leaves: bool) -> Vec<(Access, Door)> {
        let own = &self.places[place as usize];
        let bay = bay.unwrap_or_else(|| {
            let deep = own.lot.size[1] * 0.5 - 2.2;
            let [x, z] = own.lot.place([own.aside, deep]);
            Bay {
                at: [x, terrain::height(x, z), z],
                inward: own.inward(),
                nose_in: !leaves,
                hides: true,
                level: false,
            }
        });
        let all = &self.accesses[place as usize];
        let map = &self.streets.map;
        let doors = all.iter().filter_map(|&access| {
            let door = map.door((access, all), None, bay, half)?;
            Some((access, door))
        });
        doors.collect()
    }

    /// Someone who goes from one place to another, if there is a way.
    fn travel(&mut self, who: (Vehicle, Livery), from: From, to: To, own: u64) -> Option<Car> {
        self.looks += 1;
        let long = half(who.0);
        let out = match from {
            From::Lot(place, bay) => self.doors(place, bay, long, true),
            From::Road(..) => Vec::new(),
        };
        // Nobody likes to cross the road where there is no junction.
        let spot = |(access, d): &(Access, Door)| {
            let late = if access.near { 0.0 } else { ACROSS };
            (d.way, d.anchor, late)
        };
        let starts: Vec<map::Spot> = match from {
            From::Lot(..) => out.iter().map(spot).collect(),
            From::Road(way, at, _) => vec![(way, at, 0.0)],
        };
        let into = match to {
            To::Lot(place, bay) => self.doors(place, bay, long, false),
            To::Kerb(..) => Vec::new(),
        };
        let map = &self.streets.map;
        let ends: Vec<map::Spot> = match to {
            To::Lot(..) => into.iter().map(spot).collect(),
            To::Kerb(place, _) => {
                let all = self.accesses[place as usize].iter().filter(|a| a.near);
                all.filter_map(|a| Some((a.way, map.kerb(*a, long)?, 0.0)))
                    .collect()
            }
        };
        let legs = map.route(&starts, &ends)?;
        let first = legs[0];
        let last = legs[legs.len() - 1];
        let begins = out
            .into_iter()
            .find(|(_, d)| (d.way, d.anchor) == (first.way, first.from));
        let stops = into
            .into_iter()
            .find(|(_, d)| (d.way, d.anchor) == (last.way, last.to));
        let [begin, end] = [&begins, &stops].map(|d| d.as_ref().map(|(_, d)| d.lane));
        let lanes = [
            match from {
                From::Road(.., lane) => Some(lane),
                From::Lot(..) => begin,
            },
            match to {
                // Beside the sidewalk.
                To::Kerb(..) => Some(u8::MAX),
                To::Lot(..) => end,
            },
        ];
        let mut runs = Run::all(&mut self.streets.map, &legs, lanes, who.0.is_bus(), own);
        let map = &self.streets.map;
        // A door into another lane begins elsewhere.
        let fit = |found: Option<(Access, Door)>, place: u32, lane: u8| match found {
            Some((access, door)) if door.lane != lane => {
                let all = &self.accesses[place as usize];
                let bay = door.bay;
                map.door((access, all), Some(lane), bay, long)
            }
            found => found.map(|(_, door)| door),
        };
        let door = match from {
            From::Lot(place, _) => Some(fit(begins, place, runs[0].lane)?),
            From::Road(..) => None,
        };
        if let Some(door) = &door {
            runs[0].leg.from = door.anchor;
        }
        let goal = match to {
            To::Lot(place, _) => Goal::Park(fit(stops, place, runs[runs.len() - 1].lane)?),
            To::Kerb(_, seconds) => Goal::Call(seconds),
        };
        let car = Car::new((who, long), door, runs, goal, own);
        car.goes_forward().then_some(car)
    }

    /// A place that draws people from another, or from anywhere: the more there are the
    /// more likely, and the less the farther it is.
    fn choose(&self, from: Option<u32>, all: &[u32], (reach, own): (f32, u64)) -> Option<u32> {
        let from = from.map(|k| self.places[k as usize].lot.at);
        let score = |&k: &u32| {
            let place = &self.places[k as usize];
            let far = from.map_or(0.0, |[x, z]| {
                (place.lot.at[0] - x).hypot(place.lot.at[1] - z)
            });
            // Nobody takes the car to the house next door.
            let far = if far < 60.0 && from.is_some() {
                9e3
            } else {
                far
            };
            let Around {
                homes,
                desks,
                works,
                builders,
                clinics,
            } = place.people;
            let people = homes + desks + works + builders + 20.0 * clinics;
            let luck = share(own ^ u64::from(k) << 32).max(1e-6);
            // Whoever has the least of these is drawn as if by lot.
            -luck.ln() / people.max(0.01) * (far / reach).exp()
        };
        let least = |a: &(f32, u32), b: &(f32, u32)| a.0.total_cmp(&b.0);
        let all = all.iter().map(|k| (score(k), *k));
        all.min_by(least).map(|(_, k)| k)
    }

    fn number(&mut self) -> u64 {
        self.count += 1;
        scramble(self.count ^ (self.phase * 1e3) as u64 ^ 0x5bd1_e995)
    }

    /// Where someone drives who goes on an outing.
    fn aim(&self, owner: usize, outing: usize) -> Option<u32> {
        let own = &self.owners[owner];
        let reach = if own.day[outing].works { 360.0 } else { 240.0 };
        let salt = own.own ^ (outing as u64 + 1) << 8;
        self.choose(Some(own.home), &self.folk.works, (reach, salt))
    }

    /// The car of an owner on the way to an outing, or home from where it is.
    fn drive(&mut self, owner: usize, outing: Option<usize>) -> Option<(Car, Job)> {
        let own = self.owners[owner].clone();
        let home = own.home;
        let (from, to, job) = match outing {
            Some(outing) => {
                let to = self.aim(owner, outing)?;
                let cell = self.places[to as usize].cell;
                let job = Job::Own(owner, Some(cell));
                (From::Lot(home, own.bay), To::Lot(to, None), job)
            }
            None => {
                let Spot::Away(cell) = own.spot else {
                    return None;
                };
                let from = *self.index.get(&cell)?;
                let to = if own.bare {
                    To::Kerb(home, 1.0)
                } else {
                    To::Lot(home, own.bay)
                };
                (From::Lot(from, None), to, Job::Own(owner, None))
            }
        };
        let car = self.travel(own.who, from, to, own.own ^ 0x77)?;
        Some((car, job))
    }

    /// Let those set out for whom it is time.
    fn owners_go(&mut self, hour: f32) {
        let count = self.owners.len();
        let on = |city: &Self| {
            let workers: u32 = city.out.iter().sum();
            city.streets.count() - workers as usize
        };
        let most = (self.cap as f32 * (1.0 - WORKERS)) as usize;
        for k in 0..count {
            if self.looks >= LOOKS {
                return;
            }
            let k = (self.first + k) % count;
            let own = &self.owners[k];
            let outing = own.outing(hour);
            let goes = match (own.spot, outing) {
                (Spot::Home, Some(out)) => own.skips != Some(out) && !own.bare,
                (Spot::Away(_), None) => true,
                _ => false,
            };
            if outing.is_none() && own.spot == Spot::Home && own.skips.is_some() {
                self.owners[k].skips = None;
            }
            if !goes || self.streets.count() >= self.cap || on(self) >= most {
                continue;
            }
            self.first = k + 1;
            let Some((car, job)) = self.drive(k, outing) else {
                match outing {
                    // There is no way, so it stays for this time.
                    Some(_) => self.owners[k].skips = outing,
                    None => self.owners[k].spot = Spot::Home,
                }
                continue;
            };
            let waits = self.owners[k].waits;
            if car.may_leave(&self.streets, waits) {
                let id = self.streets.add(car);
                self.note(id, job);
            } else {
                // Others may look while it waits.
                self.owners[k].waits = waits + STEP;
            }
        }
    }

    /// Where someone goes next who works on the road, from some place or from anywhere.
    fn errand(&mut self, reason: Reason, from: Option<u32>, ends: bool) -> Option<To> {
        let own = self.number();
        let Folk {
            homes,
            works,
            sites,
            clinics,
            ..
        } = &self.folk;
        let either = |a: &'_ [u32], b: &'_ [u32], part: f32| {
            let first = share(own ^ 3) < part;
            let [a, b] = if first { [a, b] } else { [b, a] };
            if a.is_empty() { b.to_vec() } else { a.to_vec() }
        };
        let pick = |all: &[u32], reach| self.choose(from, all, (reach, own));
        if ends {
            return Some(To::Lot(pick(&either(works, homes, 1.0), 300.0)?, None));
        }
        Some(match reason {
            Reason::Own | Reason::Taxi => To::Kerb(pick(&either(homes, works, 0.55), 400.0)?, 5.0),
            Reason::Bus => To::Kerb(pick(&either(homes, works, 0.5), 220.0)?, 7.0),
            Reason::Parcel => To::Kerb(pick(&either(homes, works, 0.6), 140.0)?, 8.0),
            Reason::Refuse => To::Kerb(pick(homes, 90.0)?, 7.0),
            Reason::Watch => To::Kerb(pick(&either(homes, works, 0.5), 500.0)?, 1.5),
            Reason::Freight => To::Lot(pick(works, 600.0)?, None),
            Reason::Site => To::Lot(pick(sites, 900.0)?, None),
            Reason::Patient => To::Lot(pick(clinics, 900.0)?, None),
        })
    }

    /// One more who works on the road.
    fn hire(&mut self, reason: Reason) -> Option<Car> {
        let own = self.number();
        let from = match reason {
            Reason::Patient => &self.folk.homes,
            _ if self.folk.works.is_empty() => &self.folk.homes,
            _ => &self.folk.works,
        };
        let from = self.choose(None, from, (1.0, own))?;
        let to = self.errand(reason, Some(from), false)?;
        let who = traffic::own(self.country?, reason, own);
        self.travel(who, From::Lot(from, None), to, own)
    }

    fn wanted(&self, reason: Reason, hour: f32) -> u32 {
        let wants = self.folk.people.wants(reason) * reason.at(hour);
        // So that a small town has one for some of the day.
        let least = if wants > 0.35 { 1 } else { 0 };
        (wants.round() as u32).max(least)
    }

    fn fleets_go(&mut self, hour: f32) {
        for reason in Reason::ALL {
            let missing = self.out[reason as usize] < self.wanted(reason, hour);
            if !missing || self.looks >= LOOKS || self.streets.count() >= self.cap {
                continue;
            }
            if let Some(car) = self.hire(reason)
                && car.may_leave(&self.streets, 0.0)
            {
                let id = self.streets.add(car);
                self.out[reason as usize] += 1;
                self.note(id, Job::Fleet(reason, false));
            }
        }
    }

    /// Someone who works on the road has done what they stopped for.
    fn go_on(&mut self, id: u32, reason: Reason, hour: f32) {
        let ends = self.out[reason as usize] > self.wanted(reason, hour);
        let next = self.streets.car(id).and_then(|car| {
            let (way, at, lane) = car.place()?;
            Some((car.who, From::Road(way, at, lane)))
        });
        let car = next.and_then(|(who, from)| {
            let to = self.errand(reason, None, ends)?;
            let own = self.number();
            self.travel(who, from, to, own)
        });
        let Some(held) = self.streets.car_mut(id) else {
            return;
        };
        match car {
            Some(car) => {
                held.go_on(car);
                self.jobs[id as usize] = Some(Job::Fleet(reason, ends));
            }
            None => held.give_up(),
        }
    }

    /// Those who come out of a harbour or are due there.
    fn callers_go(&mut self, now: f64, hauls: &[Haul]) {
        let gone = |id: &(u64, bool)| hauls.iter().any(|h| (h.trip, h.leaves) == *id);
        self.hauls.retain(gone);
        for (way, who, pass, load) in std::mem::take(&mut self.due) {
            if calls::until(pass, now) > 6.0 {
                self.arrive(way, who, pass, load, 0.0);
            }
        }
        for (way, port) in self.gates.clone() {
            let lead = self.lead(way);
            match (port.gate.side, port.leaves) {
                (Side::Town, true) => {
                    // The last step is over: who left in it?
                    let clock = (now - f64::from(STEP)) as f32;
                    let left = |c: &calls::Call| c.left <= f64::from(STEP);
                    let left: Vec<_> = port.gate.inside(clock).filter(left).collect();
                    for call in left {
                        if let Some(who) = port.gate.caller(call.number) {
                            let drops = ERRANDS[call.place] == Errand::Drop;
                            self.leave(way, who, None, drops);
                        }
                    }
                }
                (Side::Town, false) => {
                    for (number, pass) in due(now + lead, f64::from(STEP)) {
                        self.come(way, number, pass, 0.0);
                    }
                }
                (Side::Yard, leaves) => {
                    let own = hauls
                        .iter()
                        .filter(|h| (h.gate, h.leaves) == (port.gate, leaves));
                    for haul in own {
                        let until = calls::until(haul.moment, now);
                        let soon = if leaves {
                            (-3.0..=0.0).contains(&until)
                        } else {
                            until > 0.0 && until < lead
                        };
                        let id = (haul.trip, leaves);
                        if !soon || self.hauls.contains(&id) {
                            continue;
                        }
                        self.hauls.push(id);
                        if leaves {
                            self.leave(way, haul.who, Some(haul.colour), false);
                        } else {
                            self.arrive(way, haul.who, haul.moment, Some(haul.colour), 0.0);
                        }
                    }
                }
            }
        }
    }

    /// Seconds before the gate of a harbour at which those who are due there have to
    /// begin their way to it.
    fn lead(&self, way: u32) -> f64 {
        let own = self.streets.map.way(way);
        let lights = own.flow.joints.iter().filter(|j| j.light.is_some()).count();
        f64::from(own.long()) / (0.85 * SPEED) + 24.0 * lights as f64 + 14.0
    }

    /// Someone comes out of the gate of a harbour and goes to some place in the town.
    fn leave(&mut self, way: u32, who: (Vehicle, Livery), load: Option<u32>, drops: bool) {
        let own = self.number();
        let Folk {
            homes,
            works,
            sites,
            ..
        } = &self.folk;
        let all = match (load, drops) {
            (Some(_), _) if !sites.is_empty() => sites,
            (Some(_), _) if !works.is_empty() => works,
            (None, true) if !works.is_empty() => works,
            _ => homes,
        };
        let to = self.choose(None, all, (1.0, own));
        let car = to.and_then(|to| {
            let to = To::Lot(to, None);
            self.travel(who, From::Road(way, 0.0, 0), to, own)
        });
        let car = car.unwrap_or_else(|| {
            let long = self.streets.map.way(way).long();
            let runs = Run::one(way, [0.0, long]);
            Car::new((who, half(who.0)), None, runs, Goal::End, own)
        });
        let id = self.streets.add(car.through_gate(load));
        self.note(id, Job::Harbour);
    }

    fn come(&mut self, way: u32, number: i64, pass: f64, ago: f32) {
        let Some((_, port)) = self.gates.iter().find(|g| g.0 == way) else {
            return;
        };
        if let Some(who) = port.gate.caller(number) {
            self.arrive(way, who, pass, None, ago);
        }
    }

    /// Someone begins the way to the gate of a harbour, or did some seconds ago.
    fn arrive(&mut self, way: u32, who: (Vehicle, Livery), pass: f64, load: Option<u32>, ago: f32) {
        let own = self.streets.map.way(way);
        let runs = Run::one(way, [own.begins(), own.long()]);
        let long = half(who.0);
        let own = self.number();
        let mut car = Car::new((who, long), None, runs, Goal::Gate(pass), own);
        car.load = load;
        let there = if ago > 1.0 {
            // Near to where it would be, wherever there is room.
            let mut near = [0.0, -9.0, 9.0, -18.0, 18.0].into_iter();
            near.any(|by| {
                car.begin_at(&self.streets.map, ago * PACE + by) && car.has_room(&self.streets)
            })
        } else {
            car.has_room(&self.streets)
        };
        if there {
            let id = self.streets.add(car);
            self.note(id, Job::Harbour);
        } else if ago == 0.0 {
            self.due.push((way, who, pass, load));
        }
    }

    /// Place everyone as if the day had gone on before.
    fn begin(&mut self, now: f64, hour: f32, hauls: &[Haul]) {
        self.streets.clear();
        self.jobs.clear();
        self.hauls.clear();
        self.due.clear();
        self.out = Default::default();
        self.count = (now * 5.0) as u64;
        self.first = 0;
        for k in 0..self.owners.len() {
            self.looks = 0;
            let own = &mut self.owners[k];
            (own.waits, own.skips, own.spot) = (0.0, None, Spot::Home);
            // Who has just set out or is on the way back is still on the road.
            let since = |from: f32| (hour - from) * HOUR * PACE;
            let outing = own.outing(hour);
            let back = |o: &Outing| (0.0..900.0).contains(&since(o.hours[1]));
            let back = own.day.iter().position(back);
            let (metres, returns) = match (outing, back) {
                (Some(out), _) => (since(own.day[out].hours[0]), false),
                (None, Some(out)) => (since(own.day[out].hours[1]), true),
                _ => continue,
            };
            let bare = own.bare;
            let Some(to) = self.aim(k, outing.or(back).unwrap_or(0)) else {
                continue;
            };
            let there = self.places[to as usize].cell;
            if bare && !returns {
                continue;
            }
            if metres < 30.0 {
                // It sets out in a moment.
                let spot = if returns {
                    Spot::Away(there)
                } else {
                    Spot::Home
                };
                self.owners[k].spot = spot;
                continue;
            }
            self.owners[k].spot = Spot::Away(there);
            if metres > 1_500.0 || self.streets.count() >= self.cap {
                self.owners[k].spot = if returns {
                    Spot::Home
                } else {
                    Spot::Away(there)
                };
                continue;
            }
            let found = self.drive(k, outing.filter(|_| !returns));
            let Some((mut car, job)) = found else {
                self.owners[k].spot = Spot::Home;
                continue;
            };
            if car.begin_at(&self.streets.map, metres) && car.has_room(&self.streets) {
                let id = self.streets.add(car);
                self.note(id, job);
            } else if returns {
                self.owners[k].spot = Spot::Home;
            }
        }
        for reason in Reason::ALL {
            for _ in 0..self.wanted(reason, hour) {
                self.looks = 0;
                let Some(mut car) = self.hire(reason) else {
                    continue;
                };
                let metres = share(self.number()) * car.left();
                if car.begin_at(&self.streets.map, metres) && car.has_room(&self.streets) {
                    let id = self.streets.add(car);
                    self.out[reason as usize] += 1;
                    self.note(id, Job::Fleet(reason, false));
                }
            }
        }
        // The first ones come first, and take the places nearest to the gate.
        for (way, port) in self.gates.clone() {
            let lead = self.lead(way);
            if port.leaves {
                continue;
            }
            if port.gate.side == Side::Town {
                for (number, pass) in due(now + lead, lead) {
                    let ago = lead - calls::until(pass, now);
                    self.come(way, number, pass, ago as f32);
                }
                continue;
            }
            for haul in hauls.iter().filter(|h| h.gate == port.gate && !h.leaves) {
                let until = calls::until(haul.moment, now);
                if (0.0..lead).contains(&until) {
                    self.hauls.push((haul.trip, false));
                    let ago = (lead - until) as f32;
                    self.arrive(way, haul.who, haul.moment, Some(haul.colour), ago);
                }
            }
        }
    }

    /// One step, up to a moment.
    fn step(&mut self, now: f64, hour: f32, hauls: &[Haul]) {
        self.looks = 0;
        self.callers_go(now, hauls);
        self.owners_go(hour);
        self.fleets_go(hour);
        for (id, news) in self.streets.step(now) {
            let Some(job) = self.jobs[id as usize] else {
                continue;
            };
            match (job, news) {
                (Job::Fleet(reason, false), News::There) if self.streets.calls(id) => {
                    self.go_on(id, reason, hour);
                }
                _ => {
                    self.streets.remove(id);
                    self.jobs[id as usize] = None;
                    self.done(job);
                }
            }
        }
    }

    /// Seconds of a step on the clock of the town.
    fn moment(&self, tick: i64) -> f64 {
        tick.rem_euclid(TICKS) as f64 * f64::from(STEP) + self.phase
    }

    /// Go on until the clock shows this. After that everyone is where they are at the
    /// next step, and [`Self::share`] tells how far on the way there.
    fn go_until(&mut self, clock: f64, hour: f32, hauls: &[Haul]) {
        let next = ((clock - self.phase) / f64::from(STEP)).floor() as i64 + 1;
        let missing = (next - self.tick).rem_euclid(TICKS);
        let anew = self.fresh || missing > MOST;
        let missing = if anew { WARM } else { missing };
        // What the hour was so many steps ago.
        let ago = |k: i64| (hour - k as f32 * STEP / HOUR).rem_euclid(24.0);
        if anew {
            self.fresh = false;
            self.begin(self.moment(next - WARM), ago(WARM), hauls);
        }
        for k in (0..missing).rev() {
            self.step(self.moment(next - k), ago(k), hauls);
        }
        self.tick = next;
    }

    fn share(&self, clock: f64) -> f32 {
        let steps = (clock - self.phase) / f64::from(STEP);
        (steps - steps.floor()) as f32
    }
}

/// Those who pass the gate of a harbour on their way in, in some seconds before a moment.
/// The first one comes first.
fn due(to: f64, seconds: f64) -> Vec<(i64, f64)> {
    let mut all: Vec<(i64, f64)> = (0..ERRANDS.len())
        .flat_map(|place| {
            let days = ((to - calls::comes(place)) / DAY).floor() as i64;
            (0..=(seconds / DAY) as i64 + 1).map(move |back| {
                let day = days - back;
                let pass = day as f64 * DAY + calls::comes(place);
                (day * ERRANDS.len() as i64 + place as i64, pass)
            })
        })
        .filter(|&(_, pass)| pass > to - seconds && pass <= to)
        .collect();
    all.sort_by(|a, b| a.1.total_cmp(&b.1));
    all
}

/// A car that stands somewhere, and whose it is: a town and one of its owners.
type Parked = (Driven, Option<(usize, usize)>);

/// Everyone who drives, in all towns.
pub struct Journeys {
    cities: Vec<City>,
    town: Arc<Town>,
    parked: Vec<Parked>,
    /// What is shown now is no town.
    away: bool,
    /// The map that all of them are on.
    ground: u32,
    hour: f32,
    bustle: [f32; 4],
}

impl Default for Journeys {
    fn default() -> Self {
        let city = |k: usize| City {
            // Not all of them in the same picture.
            phase: k as f64 / Country::ALL.len() as f64 * f64::from(STEP),
            ..City::default()
        };
        Self {
            cities: (0..Country::ALL.len()).map(city).collect(),
            town: Arc::default(),
            parked: Vec::new(),
            away: true,
            ground: terrain::turn(),
            hour: Moment::studio().hour,
            bustle: [0.0; 4],
        }
    }
}

impl Journeys {
    /// What the towns are from now on, who walks there, the cars that stand in view, and
    /// the chunks that are drawn with all that is on their lots.
    pub fn hear(
        &mut self,
        town: &Arc<Town>,
        streams: &[Stream],
        (parked, near): (&[Driven], &[usize]),
    ) {
        // A picture of something else does not stop anyone.
        self.away = town.flows.is_empty() && town.places.is_empty();
        if self.away {
            self.parked = parked.iter().map(|&car| (car, None)).collect();
            return;
        }
        if self.ground != terrain::turn() {
            // Nobody comes along from another map.
            let (hour, bustle) = (self.hour, self.bustle);
            *self = Self {
                hour,
                bustle,
                away: false,
                ..Self::default()
            };
            for city in &mut self.cities {
                city.streets.set_bustle(bustle);
            }
        }
        if !Arc::ptr_eq(town, &self.town) {
            self.town = town.clone();
            std::thread::scope(|scope| {
                for (city, country) in self.cities.iter_mut().zip(Country::ALL) {
                    scope.spawn(move || city.hear(country, town));
                }
            });
        }
        for city in &mut self.cities {
            let country = city.country;
            let own = streams.iter().filter(|s| Some(s.flow.country) == country);
            let own: Vec<Stream> = own.cloned().collect();
            city.streets.hear(&own);
        }
        let mut bays: Vec<HashMap<u32, Vec<Driven>>> = vec![HashMap::new(); self.cities.len()];
        let home = |car: &Driven| {
            let [x, _, z] = car.position;
            let cells = cell_at(x, z).into_iter().flat_map(|c| neighbours(c, 1));
            cells.into_iter().find_map(|cell| {
                self.cities.iter().enumerate().find_map(|(k, city)| {
                    let own = *city.index.get(&cell)?;
                    let place = &city.places[own as usize];
                    let [u, v] = place.lot.within([x, z]);
                    let [wide, deep] = place.lot.size.map(|s| s * 0.5);
                    let on = u.abs() < wide && v.abs() < deep;
                    (on && place.people.homes > 0.0).then_some((k, own))
                })
            })
        };
        // A town, one of its homes, and which of the cars there it is.
        type Bays = (usize, u32, usize);
        let mut all: Vec<(Driven, Option<Bays>)> = Vec::new();
        for car in parked {
            let own = home(car).map(|(city, home)| {
                let own = bays[city].entry(home).or_default();
                own.push(*car);
                (city, home, own.len() - 1)
            });
            all.push((*car, own));
        }
        let near = |cell: Cell| near.contains(&cell.chunk_address().0);
        let mut owners: Vec<HashMap<(u32, usize), usize>> = Vec::new();
        for (city, bays) in self.cities.iter_mut().zip(&bays) {
            city.see(bays, near);
            let own = city.owners.iter().enumerate();
            owners.push(
                own.map(|(k, o)| ((o.home, usize::from(o.nth)), k))
                    .collect(),
            );
        }
        let owner = |(city, home, nth): Bays| {
            let own = owners[city].get(&(home, nth))?;
            Some((city, *own))
        };
        self.parked = all
            .into_iter()
            .map(|(car, own)| (car, own.and_then(owner)))
            .collect();
    }

    pub fn set_moment(&mut self, now: &Moment) {
        self.hour = now.hour;
        self.bustle = drive::bustle(now);
        for city in &mut self.cities {
            city.streets.set_bustle(self.bustle);
        }
    }

    /// The next picture does not follow the last one.
    pub fn cut(&mut self) {
        for city in &mut self.cities {
            city.fresh = true;
        }
    }

    /// Go on until the clock of the town shows this.
    pub fn go_on(&mut self, clock: f32, hauls: &[Haul]) {
        let (clock, hour) = (f64::from(clock), self.hour);
        let anew = self.cities.iter().any(|c| c.fresh && c.country.is_some());
        let mut cities = self.cities.iter_mut().filter(|c| c.country.is_some());
        if anew {
            std::thread::scope(|scope| {
                for city in cities {
                    scope.spawn(move || city.go_until(clock, hour, hauls));
                }
            });
        } else {
            cities
                .by_ref()
                .for_each(|city| city.go_until(clock, hour, hauls));
        }
    }

    /// Everyone on the road around the places that `seen` lets pass, and the box that they
    /// carry.
    pub fn driving(&self, clock: f32, seen: impl Fn(V2) -> bool) -> Vec<(Driven, Option<u32>)> {
        let mut out = Vec::new();
        for city in self.cities.iter().filter(|_| !self.away) {
            let share = city.share(f64::from(clock));
            let map = &city.streets.map;
            for (_, car) in city.streets.cars() {
                if seen(car.spot(map)) {
                    out.extend(car.seen(map, share).map(|driven| (driven, car.load)));
                }
            }
        }
        out
    }

    /// The cars that stand in view now.
    pub fn parked(&self) -> impl Iterator<Item = Driven> {
        self.parked.iter().filter_map(|&(car, own)| {
            let Some((city, owner)) = own else {
                return Some(car);
            };
            let own = &self.cities[city].owners[owner];
            let (vehicle, livery) = own.who;
            (own.spot == Spot::Home).then_some(Driven {
                vehicle,
                livery,
                ..car
            })
        })
    }
}

#[cfg(test)]
pub mod tests;
