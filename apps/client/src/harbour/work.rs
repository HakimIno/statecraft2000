//! What goes on in the yard of a harbour. As long as a town plans nothing its lorries
//! stand in their bays and the crane is still. The more there is to do, the more of
//! them are out at once: each takes a container through the gate and brings it back
//! some time later.
//!
//! Presentation only: nobody in the simulation waits for a lorry. But unlike the rest of
//! the [traffic](crate::traffic) this has a state. A lorry that is out has to come home
//! even if all work is done by then, and it goes out as soon as there is some.
use super::{
    Harbour,
    crane::{self, AFTER, BEFORE, Move, Now, Stock, TURN, Turn},
    lorries::{FLEET, Lorries, Where},
};
use crate::{
    calls::{Gate, ROUND, Side},
    camera::Vec3,
    models::Model,
    roads::{self, Roads},
    ships::{self, Sailing},
    terrain,
    traffic::{self, Driven, Livery},
    vehicles::Vehicle,
};
use game_core::{
    NationId,
    commands::Zone,
    grid::{CHUNK_COUNT, CHUNK_SIDE, TILES, TILES_PER_CHUNK, Tile},
};
use simulation::Snapshot;
use std::{collections::VecDeque, sync::Arc};

/// Turns after which a lorry is back at the crane, and after which it may go again.
const AWAY: f64 = 3.0;
const AGAIN: f64 = FLEET as f64;
/// Turns for which a trip is remembered. By then its lorry is home again.
const PAST: f64 = 10.0;
/// Seconds from when a lorry switches its lights on until it leaves its bay.
const LIGHTS: f64 = 1.5;

/// How many lorries a town has work for, from 0 to all. The first one goes as soon as
/// anything is planned. There is one for each building that goes up, and more once
/// there are shops and factories that trade.
fn demand(snapshot: &Snapshot, id: NationId) -> usize {
    let Some(nation) = snapshot.nation(id) else {
        return 0;
    };
    let sites =
        nation.projects.len() + nation.business_projects.len() + nation.clinic_works().count();
    let trade = nation.workplaces.len().div_ceil(4).min(3);
    if sites + trade >= FLEET {
        return FLEET;
    }
    let planned = sites + trade > 0 || plans(snapshot, id);
    (sites.max(usize::from(planned)) + trade).min(FLEET)
}

/// Whether a nation has painted any land to build on.
fn plans(snapshot: &Snapshot, id: NationId) -> bool {
    (0..CHUNK_COUNT).any(|chunk| {
        let Some(paint) = snapshot.land_use().painted(chunk) else {
            return false;
        };
        let (x, z) = crate::land::chunk_origin(chunk);
        let side = CHUNK_SIDE * TILES;
        (0..TILES_PER_CHUNK).any(|offset| {
            if matches!(paint.at(offset), Zone::Unzoned | Zone::Park) {
                return false;
            }
            let own = offset as u32;
            let tile = Tile::new(x * TILES + own % side, z * TILES + own / side);
            tile.is_some_and(|tile| snapshot.map().land(tile.cell()).owner == id)
        })
    })
}

/// The lorries of all harbours, and how many of each are wanted.
#[derive(Default)]
pub struct Yards {
    harbours: Vec<Harbour>,
    ground: u32,
    all: Arc<Vec<(Arc<Lorries>, usize)>>,
}

impl Yards {
    /// Follow a snapshot. Returns whether anything is different now. `paved` tells that
    /// roads have changed.
    pub fn refresh(&mut self, snapshot: &Snapshot, roads: &Roads, paved: bool) -> bool {
        let harbours = Harbour::all(snapshot);
        let ground = terrain::turn();
        let stays = !paved && self.ground == ground && self.harbours == harbours;
        let ways = |(k, own): (usize, &Harbour)| {
            if stays {
                return self.all[k].0.clone();
            }
            let gate = own.gate(Side::Yard);
            let around = roads.around(own.at.chunk_address().0);
            Arc::new(Lorries::new(own, roads::lanes_at(&around, gate)))
        };
        let all = harbours.iter().enumerate();
        let all: Vec<_> = all
            .map(|own| (ways(own), demand(snapshot, own.1.nation)))
            .collect();
        let changed = *self.all != all;
        if changed {
            self.all = Arc::new(all);
        }
        (self.harbours, self.ground) = (harbours, ground);
        changed
    }

    pub fn all(&self) -> &Arc<Vec<(Arc<Lorries>, usize)>> {
        &self.all
    }
}

/// A lorry that was sent out.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Trip {
    lorry: usize,
    /// When the turn of the crane begins in which it is loaded.
    out: f64,
    /// Its box, which it brings back.
    colour: u32,
}

impl Trip {
    /// When the turn begins in which it is unloaded.
    fn back(&self) -> f64 {
        self.out + AWAY * f64::from(TURN)
    }
}

/// A lorry on the street between its harbour and somewhere in the town.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Haul {
    /// The same number as long as it is out.
    pub trip: u64,
    pub gate: Gate,
    /// It goes out, or it has to be back.
    pub leaves: bool,
    /// The second on the clock of the town in which it passes the gate.
    pub moment: f64,
    pub who: (Vehicle, Livery),
    /// Its box.
    pub colour: u32,
}

/// One harbour at work, as it is at some moment.
#[derive(Clone, Debug)]
pub struct Work {
    lorries: Arc<Lorries>,
    /// The freighters that tie up under the crane.
    freight: Option<ships::Line>,
    /// How many lorries there is work for.
    demand: usize,
    /// The clock of the town, and the seconds that it had before it started again.
    clock: f32,
    before: f64,
    /// When the turn began that goes on, that turn, and the next one.
    begins: f64,
    turns: [Turn; 2],
    /// The boxes as this turn found them.
    stock: Stock,
    /// How many lorries have been sent out, and the last of their trips.
    sent: usize,
    trips: VecDeque<Trip>,
}

/// The freighters of a harbour among all ships.
fn freight(lorries: &Lorries, lines: &[ships::Line]) -> Option<ships::Line> {
    let crane = &lorries.crane;
    let near = |line: &&ships::Line| {
        let [u, v] = crane.plot.within(line.berth());
        line.model() == Model::Freighter && (u - super::YARD).hypot(v - crane.edge) < 40.0
    };
    lines.iter().find(near).cloned()
}

impl Work {
    /// When a harbour is seen for the first time all its lorries are at home.
    pub fn new(lorries: &Arc<Lorries>, demand: usize, lines: &[ships::Line], clock: f32) -> Self {
        let mut own = Self {
            lorries: lorries.clone(),
            freight: freight(lorries, lines),
            demand: 0,
            clock,
            before: 0.0,
            begins: f64::from(clock),
            turns: [Turn::default(); 2],
            stock: Stock::new(lorries.crane.nation),
            sent: 0,
            trips: VecDeque::new(),
        };
        own.hear(lorries, demand, lines);
        own
    }

    /// Whether these lorries drive in the same yard.
    pub fn is_of(&self, lorries: &Lorries) -> bool {
        self.lorries.lie_as(lorries)
    }

    /// Hear how things are now: the streets, the ships, and how much there is to do.
    pub fn hear(&mut self, lorries: &Arc<Lorries>, demand: usize, lines: &[ships::Line]) {
        self.freight = freight(lorries, lines);
        self.lorries = lorries.clone();
        self.demand = if lorries.may_go() { demand } else { 0 };
        self.wake();
    }

    fn now(&self) -> f64 {
        self.before + f64::from(self.clock)
    }

    /// Go on until the town's clock shows this.
    pub fn go_on(&mut self, clock: f32) {
        if clock < self.clock {
            self.before += ROUND;
        }
        self.clock = clock;
        self.catch_up();
    }

    fn catch_up(&mut self) {
        let turn = f64::from(TURN);
        while self.now() >= self.begins + turn {
            self.stock.follow(&self.turns[0], TURN);
            self.begins += turn;
            self.turns[0] = self.turns[1];
            self.turns[1] = self.plan(self.begins + turn);
            let begins = self.begins;
            self.trips.retain(|t| t.out + PAST * turn > begins);
        }
        if let Some(line) = &self.freight {
            let seen: Vec<usize> = line.calls(self.clock).map(|(call, ..)| call).collect();
            self.stock.forget(|call| seen.contains(&call));
        }
    }

    /// If nothing goes on, the first lorry does not wait for the next turn. It sets off
    /// at once, and the crane begins when it gets there.
    fn wake(&mut self) {
        let idle = self.turns == [Turn::default(); 2];
        if self.demand == 0 || !idle {
            return;
        }
        let turn = f64::from(TURN);
        let ahead = f64::from(self.lorries.ahead(self.sent % FLEET));
        let begins = self.now() + LIGHTS + ahead;
        // The last one has to be in its bay by then.
        let home = |t: &Trip| t.back() + 2.0 * turn <= begins;
        if self.trips.iter().all(home) {
            self.begins = begins - turn;
            self.turns[1] = self.plan(begins);
        }
    }

    /// The turn that begins then, which is the one after that which goes on.
    fn plan(&mut self, begins: f64) -> Turn {
        let turn = f64::from(TURN);
        let mut stock = self.stock.clone();
        stock.follow(&self.turns[0], TURN);
        let ship = self.freight.as_ref().and_then(|line| {
            let [from, to] = [begins - f64::from(BEFORE), begins + f64::from(AFTER)];
            let from = from.rem_euclid(ROUND) as f32;
            line.lies(from, from + (to - begins) as f32 + BEFORE)
        });
        let gone = |t: &&Trip| t.out < begins - 1.0 && t.back() > begins - 1.0;
        let mut out = self.trips.iter().filter(gone).count();
        let lately = |t: &&Trip| t.out > begins - AGAIN * turn + 1.0;
        let busy = self.trips.iter().filter(lately).count();
        let comes = |t: &&Trip| (t.back() - begins).abs() < 1.0;
        let comes = self.trips.iter().find(comes).copied();
        let mut next = Turn::default();
        if busy < self.demand {
            let own = stock.next(ship, out);
            next.fetches = Some(own);
            stock.follow(&next, TURN);
            self.trips.push_back(Trip {
                lorry: self.sent % FLEET,
                out: begins,
                colour: own.colour,
            });
            self.sent += 1;
            out += 1;
        }
        next.brings = comes.map(|trip| Move {
            place: stock.room(ship, out),
            colour: trip.colour,
        });
        next
    }

    fn who(&self, lorry: usize) -> (Vehicle, Livery) {
        traffic::lorry(self.lorries.crane.nation, lorry)
    }

    /// The trip of a lorry that is on its way over the quay, whether it comes back, and
    /// how it is with it there.
    fn driving(&self, lorry: usize) -> Option<(Trip, bool, Where)> {
        let own = self.trips.iter().rev().filter(|t| t.lorry == lorry);
        let mut ways = own.flat_map(|&t| [(t, true), (t, false)]);
        ways.find_map(|(trip, back)| {
            let begins = if back { trip.back() } else { trip.out };
            match self.lorries.whereabouts(lorry, back, self.now() - begins) {
                // Before it comes back it has to have gone.
                Where::Street(_) if back => None,
                Where::Bay if !back => None,
                other => Some((trip, back, other)),
            }
        })
    }

    /// The lorries on the quay, whether they have their lights on, what they carry, and
    /// the arms of the barriers.
    pub fn at(&self) -> Vec<(Driven, bool)> {
        let mut open = vec![0.0; self.lorries.arms()];
        let mut out = Vec::new();
        for lorry in 0..FLEET {
            let who = self.who(lorry);
            let (driven, lit, load) = match self.driving(lorry) {
                None | Some((_, _, Where::Bay)) => {
                    let soon = self.trips.iter().any(|t| {
                        let leaves = t.out - f64::from(self.lorries.ahead(lorry)) - self.now();
                        t.lorry == lorry && (0.0..LIGHTS + 0.1).contains(&leaves)
                    });
                    (self.lorries.parked(lorry, who), soon, None)
                }
                Some((_, _, Where::Street(_))) => continue,
                Some((trip, back, Where::Quay(stay))) => {
                    let begins = if back { trip.back() } else { trip.out };
                    let into = (self.now() - begins) as f32;
                    let load = crane::laden(!back, into).then_some(trip.colour);
                    let driven = self.lorries.driven((lorry, back), stay, who, &mut open);
                    (driven, true, load)
                }
            };
            if driven.size > 0.05 {
                out.push((driven, lit));
                out.extend(load.map(|colour| (crane::on(&driven, colour), false)));
            }
        }
        out.extend(self.lorries.barriers(&open));
        out
    }

    /// The lorries on the street: when each left through the gate, and when it comes back.
    pub fn hauls(&self) -> impl Iterator<Item = Haul> {
        let ways = self.trips.iter().flat_map(|t| [(t, true), (t, false)]);
        ways.filter_map(|(trip, leaves)| {
            let begins = if leaves { trip.out } else { trip.back() };
            let own = self.now() - begins;
            let Where::Street(seconds) = self.lorries.whereabouts(trip.lorry, !leaves, own) else {
                return None;
            };
            let moment = if leaves { -seconds } else { seconds };
            Some(Haul {
                trip: trip.out.to_bits(),
                gate: self.lorries.gate(),
                leaves,
                moment: (f64::from(self.clock) + moment).rem_euclid(ROUND),
                who: self.who(trip.lorry),
                colour: trip.colour,
            })
        })
    }

    /// The boxes as they are now, with the turn that goes on.
    fn lie(&self) -> (Stock, f32) {
        let into = (self.now() - self.begins) as f32;
        let mut stock = self.stock.clone();
        stock.follow(&self.turns[0], into);
        (stock, into)
    }

    /// Everything that moves by the crane or waits for it on the quay. `waves` is the
    /// clock of the water.
    pub fn lifted(&self, waves: f32) -> Vec<Driven> {
        let (stock, into) = self.lie();
        self.lorries.crane.at(&Now {
            turns: &self.turns,
            into,
            stock: &stock,
            ship: self
                .freight
                .as_ref()
                .map(|line| line.berthed().frame(waves)),
        })
    }

    /// The boxes on the ships of its line, wherever they are, that `seen` lets pass.
    pub fn afloat(&self, waves: f32, seen: impl Fn(&Sailing) -> bool, out: &mut Vec<Driven>) {
        let Some(line) = &self.freight else { return };
        let (stock, _) = self.lie();
        let berthed = line.berthed().frame(waves);
        for (call, _, ship) in line.calls(self.clock).filter(|(.., ship)| seen(ship)) {
            let frames = [&ship.frame(waves), &berthed];
            out.extend(self.lorries.crane.afloat(&stock, call, frames));
        }
    }

    /// The least and the greatest corner of all that moves on the quay.
    pub fn bounds(&self) -> [(Vec3, Vec3); 2] {
        [self.lorries.bounds(), self.lorries.crane.bounds()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        calls,
        harbour::{
            crane::{BED, COMES, GIVES, LEGS, REST, Spot, TAKES_OTHER, TALL},
            lorries::UNDER,
            rounds::{self, tests::STREETS},
        },
        ships::tests as ships_tests,
        vehicles::FLEET as MODELS,
    };
    use game_core::{
        commands::{ActorId, Command, Request},
        grid::{Cell, Density},
        lots::Lots,
    };
    use simulation::Simulation;
    use std::collections::HashMap;

    /// How much there is to do in a town, and the seconds from which on it is so.
    const DEMANDS: [(f32, usize); 9] = [
        (0.0, 0),
        (47.0, 1),
        (700.0, 3),
        (1100.0, 5),
        (1700.0, 0),
        (2230.0, 2),
        (2500.0, 1),
        (2800.0, 5),
        (3300.0, 4),
    ];

    /// A town that has just been founded in each country, with many ships, with few and
    /// with none.
    fn yards() -> Vec<(String, Work, Vec<ships::Line>)> {
        let kinds = |(harbour, lines): &(Harbour, Vec<ships::Line>)| {
            let quiet = ships_tests::quiet(lines);
            let lorries = Arc::new(Lorries::new(harbour, STREETS));
            let country = harbour.country();
            [("busy", lines.clone()), ("quiet", quiet), ("empty", vec![])].map(|(name, lines)| {
                let work = Work::new(&lorries, 0, &lines, 0.0);
                (format!("{country:?} {name}"), work, lines)
            })
        };
        ships_tests::TOWNS.iter().flat_map(kinds).collect()
    }

    /// Let the clock go round in steps, tell each town what there is to do, and look.
    fn each(step: f32, look: impl Fn(&str, &Work, u32) + Sync) {
        std::thread::scope(|scope| {
            for (name, mut work, lines) in yards() {
                let look = &look;
                scope.spawn(move || {
                    let mut demands = DEMANDS.into_iter().peekable();
                    for k in 0..(4000.0 / step) as u32 {
                        let seconds = k as f32 * step;
                        work.go_on(seconds % ROUND as f32);
                        if let Some((_, demand)) = demands.next_if(|d| d.0 <= seconds) {
                            let lorries = work.lorries.clone();
                            work.hear(&lorries, demand, &lines);
                        }
                        look(&name, &work, k);
                    }
                });
            }
        });
    }

    /// All boxes at a moment: on lorries, by the crane and on ships.
    fn boxes(work: &Work) -> Vec<(Vec3, u32)> {
        let mut all: Vec<Driven> = work.at().into_iter().map(|(driven, _)| driven).collect();
        all.extend(work.lifted(work.clock));
        work.afloat(work.clock, |_| true, &mut all);
        all.retain(|d| d.vehicle == Vehicle::Container);
        all.into_iter()
            .map(|d| (d.position, d.livery.band))
            .collect()
    }

    fn far(a: Vec3, b: Vec3) -> f32 {
        let [x, y, z] = [0, 1, 2].map(|k| a[k] - b[k]);
        (x * x + y * y + z * z).sqrt()
    }

    #[test]
    fn a_box_never_appears_or_goes_or_turns_into_another() {
        let last = std::sync::Mutex::new(std::collections::HashMap::new());
        each(0.1, |name, work, k| {
            let now = boxes(work);
            let crane = &work.lorries.crane;
            let away = |at: Vec3| {
                let [u, v, _] = crane.spot(at);
                // Through the gate, or on a ship out at sea.
                v + crane.edge < rounds::GATE + 6.0 || v > 60.0 || u.abs() > 100.0
            };
            let before = last.lock().unwrap().insert(name.to_owned(), now.clone());
            let before: Vec<(Vec3, u32)> = before.unwrap_or_else(|| now.clone());
            for (these, those) in [(&now, &before), (&before, &now)] {
                for &(at, colour) in these.iter().filter(|(at, _)| !away(*at)) {
                    let same = |b: &(Vec3, u32)| b.1 == colour && far(at, b.0) < 1.0;
                    let into = work.now() - work.begins;
                    assert!(
                        those.iter().any(same),
                        "{name} at {}: {colour:x} at {:?}, {into} s into {:?}",
                        k as f32 * 0.1,
                        crane.spot(at),
                        work.turns
                    );
                }
            }
        });
    }

    #[test]
    fn it_finds_every_lorry_in_its_place() {
        each(0.05, |name, work, _| {
            let into = (work.now() - work.begins) as f32;
            let [turn, _] = &work.turns;
            let near = |at: f32| (at..at + 0.05).contains(&into);
            let lanes = [
                turn.fetches.is_some() && near(GIVES),
                turn.brings.is_some() && near(TAKES_OTHER - 0.05),
            ];
            for lane in (0..2).filter(|&lane| lanes[lane]) {
                let place = work.lorries.crane.point([0.0, -UNDER[lane], BED]);
                let lies = |(d, _): &(Driven, bool)| {
                    d.vehicle == Vehicle::Container && far(d.position, place) < 0.05
                };
                assert!(work.at().iter().any(lies), "{name}: lane {lane} at {into}");
            }
        });
    }

    #[test]
    fn five_lorries_belong_to_a_harbour_and_rest_when_there_is_nothing_to_do() {
        each(0.5, |name, work, k| {
            let seconds = k as f32 * 0.5;
            let out = |t: &&Trip| {
                let since = work.now() - t.out;
                let gone = work.lorries.whereabouts(t.lorry, false, since);
                let back = work
                    .lorries
                    .whereabouts(t.lorry, true, work.now() - t.back());
                matches!((gone, back), (Where::Street(_), Where::Street(_)))
            };
            let out = work.trips.iter().filter(out).count();
            let here = work.at();
            let lorries = here
                .iter()
                .filter(|(d, _)| d.vehicle == Vehicle::ContainerLorry);
            let here: Vec<_> = lorries.collect();
            assert_eq!(here.len() + out, FLEET, "{name} at {seconds}");
            let paints: std::collections::HashSet<_> = here
                .iter()
                .map(|(d, _)| (d.livery.paint, d.livery.band))
                .collect();
            assert_eq!(paints.len(), here.len(), "one is there twice");
            // Before anything is planned, and a while after everything is done.
            if seconds < 47.0 || (2000.0..2230.0).contains(&seconds) {
                assert!(here.iter().all(|(_, lit)| !lit) && here.len() == FLEET);
                let still = (0..FLEET).all(|k| {
                    let own = work.lorries.parked(k, work.who(k));
                    here.iter().any(|(d, _)| d.position == own.position)
                });
                assert!(still, "{name} at {seconds}");
                assert_eq!(hook(work, seconds), (REST, None), "{name} at {seconds}");
            }
            // With work for all of them most are on their way.
            if (1450.0..1700.0).contains(&seconds) {
                let parked = here.iter().filter(|(_, lit)| !lit).count();
                assert!(parked <= 2, "{name}: {parked} stand there at {seconds}");
            }
        });
    }

    fn hook(work: &Work, waves: f32) -> (Spot, Option<u32>) {
        let (stock, into) = work.lie();
        work.lorries.crane.holds(&Now {
            turns: &work.turns,
            into,
            stock: &stock,
            ship: work.freight.as_ref().map(|l| l.berthed().frame(waves)),
        })
    }

    #[test]
    fn the_first_one_sets_off_as_soon_as_something_is_planned() {
        for (name, mut work, lines) in yards() {
            let lorries = work.lorries.clone();
            // At any moment of a turn that nobody uses.
            for begins in [3.0, 21.0, 36.5, 49.9] {
                let mut work = work.clone();
                work.go_on(begins);
                assert!(work.at().iter().all(|(_, lit)| !lit));
                work.hear(&lorries, 1, &lines);
                let bay = work.at()[0].0;
                assert!(work.at()[0].1, "{name}: its lights are on");
                work.go_on(begins + 4.0);
                let gone = far(work.at()[0].0.position, bay.position);
                assert!((1.0..12.0).contains(&gone), "{name}: {gone} m");
                let lifts = (0..60).find(|&k| {
                    work.go_on(begins + 4.0 + k as f32);
                    hook(&work, 0.0).1.is_some()
                });
                let lifts = lifts.expect("the crane begins") + 4;
                assert!(lifts < 45, "{name}: the crane lifts after {lifts} s");
            }
            // Without a street nobody goes.
            let at = ships_tests::TOWNS.iter().map(|(own, _)| own);
            let own = at.map(|own| Arc::new(Lorries::new(own, [None; 2])));
            let own: Vec<_> = own.filter(|own| own.lie_as(&lorries)).collect();
            work.hear(&own[0], 5, &lines);
            assert_eq!(work.turns, [Turn::default(); 2]);
        }
    }

    #[test]
    fn what_it_moves_keeps_clear_of_its_legs_and_of_other_boxes() {
        const LOOK: f32 = 0.05;
        let last = std::sync::Mutex::new(std::collections::HashMap::new());
        each(LOOK, |name, work, k| {
            let waves = k as f32 * LOOK;
            let crane = &work.lorries.crane;
            let (spot, held) = hook(work, waves);
            let [_, v, up] = spot;
            let into = work.now() - work.begins;
            let what = format!("{name}, {into} s into {:?}: {spot:?}", work.turns);
            assert!((-22.3..11.0).contains(&v), "off the boom, {what}");
            let low = if held.is_some() { up } else { up + TALL };
            let beam = LEGS.iter().any(|leg| (v + leg).abs() < 1.82);
            assert!(!beam || low > 13.05, "through a beam, {what}");
            if let Some(last) = last.lock().unwrap().insert(name.to_owned(), spot) {
                let speed = far(last, spot) / LOOK;
                // When it sets off for the first time it may wait anywhere.
                assert!(speed < 6.2, "{speed} m/s, {what}");
            }
            // Whatever hangs there is no lower than the tops of those beside it.
            let mut all = work.lifted(waves);
            work.afloat(waves, |ship| ship.moored, &mut all);
            for other in all.iter().filter(|d| d.vehicle == Vehicle::Container) {
                let at = crane.spot(other.position);
                let (aside, over) = ((v - at[1]).abs(), low - at[2]);
                let itself = aside < 0.05 && (over - (low - up)).abs() < 0.05;
                assert!(
                    itself || aside > 2.45 || over > TALL - 0.12,
                    "into {at:?}, {what}"
                );
            }
            // It waits for a lorry, and not the other way round.
            if work.turns[0].brings.is_some()
                && (f64::from(COMES)..COMES as f64 + 1.0).contains(&into)
            {
                assert!((v + UNDER[1]).abs() < 0.01, "{what}");
            }
        });
    }

    #[test]
    fn it_works_on_ships_and_on_the_pile_with_boxes_of_many_colours() {
        for (name, mut work, lines) in yards() {
            let lorries = work.lorries.clone();
            work.hear(&lorries, FLEET, &lines);
            let (mut ships, mut turns) = (0, 0);
            let mut colours = std::collections::HashSet::new();
            let mut last = work.begins;
            for k in 0..3600 {
                work.go_on(k as f32);
                assert!((1..=8).contains(&work.lie().0.piled()), "{name}");
                if work.begins == last {
                    continue;
                }
                last = work.begins;
                let [turn, _] = work.turns;
                for own in [turn.fetches, turn.brings].into_iter().flatten() {
                    turns += 1;
                    ships += usize::from(matches!(own.place, crane::Place::Ship(..)));
                    colours.insert(own.colour);
                }
            }
            assert!(turns > 130, "{name}: {turns}");
            assert!(colours.len() > 3, "{name}: {}", colours.len());
            if name.ends_with("empty") {
                assert_eq!(ships, 0, "{name}");
            } else {
                let calls = ROUND as f32 / work.freight.as_ref().unwrap().period();
                assert!(
                    ships as f32 > calls && ships < turns,
                    "{name}: {ships} of {turns}"
                );
            }
        }
    }

    #[test]
    fn who_leaves_the_yard_is_the_same_on_the_street() {
        // The second in which each passes the gate, as long as it is on the street.
        let seen = std::sync::Mutex::new(HashMap::new());
        each(0.5, |name, work, _| {
            for haul in work.hauls() {
                let until = calls::until(haul.moment, f64::from(work.clock));
                assert_eq!(until <= 0.0, haul.leaves, "{name}: {until}");
                let key = (name.to_owned(), haul.trip, haul.leaves);
                let mut seen = seen.lock().unwrap();
                let before = *seen.entry(key).or_insert(haul.moment);
                assert!(calls::until(haul.moment, before).abs() < 1e-3, "{name}");
                let trip = work.trips.iter().find(|t| t.out.to_bits() == haul.trip);
                let trip = trip.expect("it is on a trip");
                let own = (work.who(trip.lorry), trip.colour);
                assert_eq!(own, (haul.who, haul.colour), "{name}");
                let nose = MODELS.design(haul.who.0).reach[2];
                assert!((nose - super::super::lorries::HALF).abs() < 0.3, "{nose}");
            }
        });
        let seen = seen.into_inner().unwrap();
        let out = seen.keys().filter(|k| k.2).count();
        assert!(out > 100 && out < seen.len(), "{out} of {}", seen.len());
    }

    #[test]
    fn there_is_work_as_soon_as_land_is_painted_and_more_with_every_site() {
        let mut sim = Simulation::from_toml(simulation::NEW_CITY_SCENARIO, None).unwrap();
        let nation = sim.snapshot().nations()[0];
        let governor = ActorId(sim.snapshot().nation(nation).unwrap().governor.unwrap());
        let order = |sim: &mut Simulation, command| {
            let request = Request {
                sequence: sim.next_sequence(governor).unwrap(),
                execute_at: sim.snapshot().tick().next().unwrap(),
                command,
            };
            sim.submit(governor, request).unwrap();
            sim.step().unwrap();
        };
        let (mut yards, mut roads) = (Yards::default(), Roads::default());
        let mut look = |sim: &Simulation| {
            let s = sim.snapshot();
            let paved = roads.refresh(&s);
            let changed = yards.refresh(&s, &roads, paved);
            (changed, yards.all().clone())
        };
        assert!(look(&sim).1.is_empty(), "no town has begun");
        let c = |x, z| Cell::new(x, z).unwrap();
        let at = c(24, 85);
        order(&mut sim, Command::FoundTown { nation, at });
        let (changed, all) = look(&sim);
        assert!(changed && all.len() == 1);
        assert_eq!(all[0].1, 0, "nothing is planned");
        assert!(all[0].0.may_go(), "the first road leads to their gate");
        assert!(!look(&sim).0);
        let paint = |zone, from, to| Command::SetZone {
            nation,
            lots: Lots::between(from, to).unwrap(),
            zone,
        };
        order(&mut sim, paint(Zone::Park, c(26, 88), c(28, 88)));
        assert_eq!(look(&sim).1[0].1, 0, "nobody builds in a park");
        let low = Zone::Residential(Density::Low);
        order(&mut sim, paint(low, c(26, 83), c(28, 87)));
        let (changed, all) = look(&sim);
        assert!(changed && all[0].1 == 1, "{}", all[0].1);
        // The most lorries for the most building sites, until shops open.
        let mut most = 0;
        while sim.snapshot().tick().get() < 1_200 {
            sim.step().unwrap();
            let s = sim.snapshot();
            let town = s.nation(nation).unwrap();
            let sites = town.projects.len() + town.business_projects.len();
            if town.workplaces.is_empty() {
                assert_eq!(demand(&s, nation), sites.clamp(1, FLEET));
            }
            most = most.max(sites);
        }
        assert!(most > 1, "{most}");
    }
}
