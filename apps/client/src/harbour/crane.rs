//! The crane that moves containers between the lorries of a harbour and a ship, or
//! a pile behind it while no freighter lies there. Presentation only and, like the
//! [rounds](super::rounds) of the lorries, without a state: who brings and who
//! fetches a box is a matter of the clock, and so is where every box is.
//!
//! The crane does the same in every turn of [`TURN`] seconds. One lorry comes empty
//! and one with a container. The crane sets a box down on the first, takes that of
//! the second, and puts it where there is room. It never takes the box that it has
//! just put down.
use super::{
    V2, YARD,
    rounds::{LOAD, SIDE, TAR, UNDER},
};
use crate::{
    calls::{self, Call},
    camera::{Vec3, add, scale},
    models::Model,
    roads::Plot,
    ships::{self, Sailing},
    traffic::{Driven, Livery, scramble},
    vehicles::Vehicle,
};
use game_core::NationId;

/// Seconds in which one lorry is loaded and one unloaded.
pub const TURN: f32 = (calls::DAY / 3.0) as f32;
/// Turns until everything repeats: as many as the clock has before it starts again.
const TURNS: usize = 72;
/// Seconds to take hold of a box or to let go of it, to carry one, to go from the
/// first lorry to the second, and what is left to go for the next box.
const HOLD: f32 = 1.3;
const CARRY: f32 = 14.0;
const OVER: f32 = 5.0;
/// When it has the box, has set it down, has the other and has set that down.
const TAKES: f32 = HOLD;
const GIVES: f32 = TAKES + CARRY;
const TAKES_OTHER: f32 = GIVES + HOLD + OVER + HOLD;
const PUTS: f32 = TAKES_OTHER + CARRY;
const FREE: f32 = PUTS + HOLD;
/// When the lorries have to stand under it, from and to.
pub const STANDS: [V2; 2] = [[8.5, GIVES + HOLD + 1.4], [19.5, TAKES_OTHER + 2.1]];
/// A ship lies there so long before its turn begins and after the box is down.
const BEFORE: f32 = 3.0;
const AFTER: f32 = PUTS + HOLD + 3.0;

/// How high a box is, and how high the bed of a lorry and the top of the pile are.
const TALL: f32 = 2.59;
const BED: f32 = TAR + 1.17;
const PILE: f32 = 5.2;
/// Metres from the edge of the quay to the middle of the pile, and from one of its
/// rows to the next.
pub const BEHIND: f32 = 19.6;
const ROW: f32 = 2.6;
/// The legs of the crane, from the edge of the quay, and how far from the middle of
/// their beams the middle of a box keeps while it is lower than they are high.
const LEGS: V2 = [3.0, 15.0];
const BEAM: f32 = 1.9;
const HIGH: f32 = 13.3;
/// Where the lowest point of the trolley is above the quay, and its floor.
const TROLLEY: f32 = 21.3;
const DRUM: f32 = 2.2;
/// How long a piece of rope is, and where it begins above a box.
const ROPE: f32 = 3.0;
const HUNG: f32 = 0.55;

/// The colours of containers, as `tools/buildings/harbour.py` has them.
const BOXES: [u32; 9] = [
    0xa83b30, 0x2b5c8e, 0x3c7a5b, 0xc9702f, 0xd3d6d3, 0x6a9fb8, 0x77403a, 0xbf9c40, 0x4a5560,
];
const PAINT: Livery = Livery {
    paint: 0xcb4430,
    band: 0xf1f0eb,
};
const YELLOW: Livery = Livery {
    paint: 0xe3a92b,
    band: 0xf1f0eb,
};

/// A speed that is gained and lost evenly: metres a second, and that each second.
#[derive(Clone, Copy)]
struct Drive {
    top: f32,
    push: f32,
}

impl Drive {
    /// Metres until it is as fast as it gets on so long a way.
    fn ramp(self, far: f32) -> f32 {
        (self.top * self.top / self.push).min(far) / 2.0
    }

    fn seconds(self, far: f32) -> f32 {
        let ramp = self.ramp(far);
        let speed = (2.0 * self.push * ramp).sqrt();
        2.0 * speed / self.push + (far - 2.0 * ramp) / speed.max(1e-3)
    }

    /// How far it is after so many seconds.
    fn at(self, far: f32, seconds: f32) -> f32 {
        let whole = self.seconds(far);
        let t = seconds.clamp(0.0, whole);
        let ramp = self.ramp(far);
        let speed = (2.0 * self.push * ramp).sqrt();
        let gains = speed / self.push;
        let early = |t: f32| self.push * t * t / 2.0;
        if t < gains {
            early(t)
        } else if whole - t < gains {
            far - early(whole - t)
        } else {
            ramp + speed * (t - gains)
        }
    }

    /// The seconds for the first metres of a way.
    fn after(self, far: f32, metres: f32) -> f32 {
        let ramp = self.ramp(far);
        let early = |m: f32| (2.0 * m.max(0.0) / self.push).sqrt();
        if metres <= ramp {
            early(metres)
        } else if metres >= far - ramp {
            self.seconds(far) - early(far - metres)
        } else {
            early(ramp) + (metres - ramp) / (2.0 * self.push * ramp).sqrt()
        }
    }
}

/// How the crane moves with a box, and without one: the hoist and the trolley, how
/// high it lifts to pass its legs, and by how much before it moves aside.
struct Gait {
    hoist: Drive,
    run: Drive,
    high: f32,
    clear: f32,
}

const LADEN: Gait = Gait {
    hoist: Drive {
        top: 3.0,
        push: 1.6,
    },
    run: Drive {
        top: 3.6,
        push: 1.1,
    },
    high: HIGH,
    clear: TALL + 0.3,
};
const EMPTY: Gait = Gait {
    hoist: Drive {
        top: 3.6,
        push: 1.8,
    },
    run: Drive {
        top: 4.6,
        push: 1.3,
    },
    high: HIGH - TALL + 0.2,
    clear: 0.9,
};

/// Where the box is that the crane holds or would hold: along the shore, out to sea
/// from the edge of the quay, and the height of its bottom above the quay.
type Spot = [f32; 3];

impl Gait {
    /// The way from one spot to another after some of the `within` seconds that there
    /// are for it. Up, along and down again, each as soon as nothing is in the way.
    fn between(&self, from: Spot, to: Spot, seconds: f32, within: f32) -> Spot {
        let far = (to[1] - from[1]).abs();
        let onward = (to[1] - from[1]).signum();
        // Metres along the way at which it comes to a beam and is past it.
        let beams = LEGS.map(|leg| {
            let at = (-leg - from[1]) * onward;
            [at - BEAM, at + BEAM]
        });
        let on_the_way = || beams.iter().filter(|b| b[1] > 0.0 && b[0] < far);
        let crosses = on_the_way().next().is_some();
        let over = from[2].max(to[2]) + self.clear + 0.3;
        let top = if crosses { over.max(self.high) } else { over };
        let (up, down) = (top - from[2], top - to[2]);
        let lifted = self.hoist.seconds(up);
        let first = on_the_way().map(|b| b[0].max(0.0)).fold(far, f32::min);
        let last = on_the_way().map(|b| b[1].min(far)).fold(0.0, f32::max);
        let mut starts = self.hoist.after(up, self.clear);
        if crosses {
            starts = starts.max(lifted - self.run.after(far, first));
        }
        let there = starts + self.run.seconds(far);
        let lowers = (starts + self.run.after(far, last))
            .max(there - self.hoist.after(down, down - self.clear))
            .max(lifted);
        let whole = there.max(lowers + self.hoist.seconds(down));
        // A long way is done a little faster.
        let now = seconds * (whole / within).max(1.0);
        let along = self.run.at(far, now - starts) / far.max(1e-3);
        let rises = if now < lowers {
            from[2] + self.hoist.at(up, now)
        } else {
            top - self.hoist.at(down, now - lowers)
        };
        [
            from[0] + (to[0] - from[0]) * along,
            from[1] + (to[1] - from[1]) * along,
            rises,
        ]
    }
}

/// Where a row of the pile is.
fn pile(row: usize) -> f32 {
    ROW * (row as f32 - 1.0) - BEHIND
}

/// The cranes of one harbour, and when their lorries come.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crane {
    pub nation: NationId,
    pub plot: Plot,
    pub deck: f32,
    /// Metres from the gate to the edge of the quay.
    pub edge: f32,
    /// Which way along the shore the lorries pass under it.
    pub way: f32,
    /// How many there are. The first one works.
    pub count: usize,
    /// When the first turn of the clock begins.
    pub begins: f32,
}

impl Crane {
    /// A direction on the quay as one on the map.
    fn way(&self, [u, v]: V2) -> Vec3 {
        let (s, c) = self.plot.turn.sin_cos();
        [u * c + v * s, 0.0, v * c - u * s]
    }

    /// The way that the lorries look, and the boxes with them.
    fn along(&self) -> Vec3 {
        self.way([self.way, 0.0])
    }

    fn point(&self, [u, v, up]: Spot) -> Vec3 {
        let [x, z] = self.plot.place([YARD + u, self.edge + v]);
        [x, self.deck + up, z]
    }

    fn spot(&self, [x, y, z]: Vec3) -> Spot {
        let [u, v] = self.plot.within([x, z]);
        [u - YARD, v - self.edge, y - self.deck]
    }

    /// The least and the greatest corner of all that moves there, but for the ships.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        const REACH: f32 = 60.0;
        let [x, y, z] = self.point([0.0, -5.0, 0.0]);
        (
            [x - REACH, y - 4.0, z - REACH],
            [x + REACH, y + 30.0, z + REACH],
        )
    }
}

/// Where the crane takes boxes and puts them.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Place {
    /// On the pile. Turns there have numbers of their own.
    Pile(usize),
    /// On a ship: which of those that call, and the number of the turn there.
    Ship(usize, usize),
}

/// What is moved on in one turn: the colours of both boxes.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Turn {
    place: Place,
    fetched: u32,
    brought: u32,
}

/// All that the crane of a harbour does while the clock goes round once.
#[derive(Clone, Debug)]
pub struct Cargo {
    pub crane: Crane,
    freight: Option<ships::Line>,
    turns: Vec<Turn>,
    /// Turns at the pile.
    piled: usize,
}

/// Rows on the pile and on a ship. One of them is always free.
const ROWS: [usize; 2] = [3, ships::SLOTS];

/// A colour for a box that has this number.
fn colour(nation: NationId, number: usize) -> u32 {
    let own = scramble(u64::from(nation.get()) << 32 | number as u64);
    BOXES[own as usize % BOXES.len()]
}

/// What a lorry brings in some turn.
fn brought(nation: NationId, turn: usize) -> u32 {
    colour(nation, turn % TURNS)
}

/// Whether a lorry comes to fetch a box, and in which turn.
fn errand(number: i64) -> (bool, usize) {
    let number = number.rem_euclid(2 * TURNS as i64) as usize;
    (number.is_multiple_of(2), number / 2)
}

/// The box on a lorry on the street, as long as nobody knows of its crane.
pub fn unknown(nation: NationId, number: i64, leaves: bool) -> Option<u32> {
    let (fetches, turn) = errand(number);
    (fetches == leaves).then(|| brought(nation, turn + usize::from(fetches)))
}

/// A box on a lorry.
pub fn on(lorry: &Driven, colour: u32) -> Driven {
    let by = |way: Vec3, far: f32| scale(way, far * lorry.size);
    let back = by(lorry.forward, -LOAD);
    boxed(
        add(add(lorry.position, back), by(lorry.up, BED - TAR)),
        (lorry.forward, lorry.up),
        colour,
        lorry.size,
    )
}

fn boxed(position: Vec3, (forward, up): (Vec3, Vec3), colour: u32, size: f32) -> Driven {
    Driven {
        vehicle: Vehicle::Container,
        livery: Livery {
            paint: colour,
            band: colour,
        },
        position,
        forward,
        up,
        size,
    }
}

impl Cargo {
    pub fn new(crane: Crane, lines: &[ships::Line]) -> Self {
        // The freighters that tie up under it.
        let [x, z] = crane.plot.place([YARD, crane.edge]);
        let freight = lines.iter().find(|line| {
            let at = line.berth();
            line.model() == Model::Freighter && (at[0] - x).hypot(at[1] - z) < 40.0
        });
        let calls: Vec<Option<usize>> = (0..TURNS)
            .map(|turn| {
                let begins = crane.begins + turn as f32 * TURN;
                freight?.lies(begins - BEFORE, begins + AFTER)
            })
            .collect();
        let mut piled = 0;
        let mut places: Vec<Place> = Vec::with_capacity(TURNS);
        for (turn, call) in calls.iter().enumerate() {
            let Some(call) = *call else {
                places.push(Place::Pile(piled));
                piled += 1;
                continue;
            };
            // One may lie there when the clock starts again.
            let same = |back: &usize| calls[(turn + TURNS - back) % TURNS] == Some(call);
            let before = (1..TURNS).take_while(same).count();
            let for_good = before == TURNS - 1;
            places.push(Place::Ship(call, if for_good { turn } else { before }));
        }
        let mut own = Self {
            crane,
            freight: freight.cloned(),
            turns: Vec::new(),
            piled,
        };
        let all = places.iter().enumerate().map(|(turn, &place)| Turn {
            place,
            fetched: own.held(&places, place),
            brought: brought(crane.nation, turn),
        });
        own.turns = all.collect();
        own
    }

    /// The box that the crane takes in a turn at some place: one that it put there
    /// as many turns ago as there are boxes, or one that was there before.
    fn held(&self, places: &[Place], place: Place) -> u32 {
        let nation = self.crane.nation;
        let put = |place: Place| places.iter().position(|p| *p == place);
        let found = match place {
            Place::Pile(k) if self.piled > 0 => {
                put(Place::Pile((k + self.piled - (ROWS[0] - 1)) % self.piled))
            }
            Place::Pile(_) => None,
            Place::Ship(call, k) => {
                let before = if self.piled == 0 { k + TURNS } else { k };
                let before = before.checked_sub(ROWS[1] - 1);
                before.and_then(|k| put(Place::Ship(call, k % TURNS)))
            }
        };
        let fresh = || match place {
            Place::Pile(k) => 1000 + k % ROWS[0],
            Place::Ship(call, k) => 2000 + 10 * call + k % ROWS[1],
        };
        found.map_or_else(|| colour(nation, fresh()), |turn| brought(nation, turn))
    }

    /// The turn at a moment, and the seconds since it began.
    fn turn(&self, clock: f32) -> (usize, f32) {
        let whole = TURNS as f32 * TURN;
        let now = (clock - self.crane.begins).rem_euclid(whole);
        let turn = ((now / TURN) as usize).min(TURNS - 1);
        (turn, now - turn as f32 * TURN)
    }

    /// The box on a lorry on the street.
    pub fn passes(&self, number: i64, leaves: bool) -> Option<u32> {
        let (fetches, turn) = errand(number);
        let turn = self.turns[turn];
        match (fetches, leaves) {
            (true, true) => Some(turn.fetched),
            (false, false) => Some(turn.brought),
            _ => None,
        }
    }

    /// The box on a lorry in the yard.
    pub fn stands(&self, call: &Call) -> Option<u32> {
        let (fetches, turn) = errand(call.number);
        let turn = self.turns[turn];
        let since = calls::Side::Yard.comes(usize::from(!fetches)) + call.since;
        let into = since as f32 - self.crane.begins;
        if fetches {
            (into >= GIVES).then_some(turn.fetched)
        } else {
            (into < TAKES_OTHER).then_some(turn.brought)
        }
    }

    /// The boxes in the rows of a place, as they are so many seconds into its turn
    /// with this number.
    fn rows(&self, place: Place, into: f32) -> [Option<u32>; ships::SLOTS] {
        let places: Vec<Place> = self.turns.iter().map(|t| t.place).collect();
        let next = |by: usize| match place {
            Place::Pile(k) => Place::Pile((k + by) % self.piled.max(ROWS[0])),
            Place::Ship(call, k) => Place::Ship(call, k + by),
        };
        let (Place::Pile(k) | Place::Ship(_, k)) = place;
        let count = self.count(place);
        let mut out = [None; ships::SLOTS];
        for by in 0..count - 1 {
            if by > 0 || into < TAKES {
                out[(k + by) % count] = Some(self.held(&places, next(by)));
            }
        }
        if into >= PUTS {
            let turn = places.iter().position(|p| *p == place);
            out[(k + count - 1) % count] = turn.map(|t| self.turns[t].brought);
        }
        out
    }

    fn count(&self, place: Place) -> usize {
        match place {
            Place::Pile(_) => ROWS[0],
            Place::Ship(..) => ROWS[1],
        }
    }

    /// Where the row of a place is from which a turn takes, and to which it puts.
    fn spots(&self, place: Place, waves: f32) -> [Spot; 2] {
        let (Place::Pile(k) | Place::Ship(_, k)) = place;
        let count = self.count(place);
        [k % count, (k + count - 1) % count].map(|row| match (place, &self.freight) {
            (Place::Ship(..), Some(line)) => self.crane.spot(line.berthed().frame(waves).slot(row)),
            _ => [0.0, pile(row), PILE],
        })
    }

    /// Where the crane is, and the box that it holds.
    fn holds(&self, clock: f32, waves: f32) -> (Spot, Option<u32>) {
        let (k, into) = self.turn(clock);
        let turn = self.turns[k];
        let [from, to] = self.spots(turn.place, waves);
        let lorries = UNDER.map(|under| [0.0, -under, BED]);
        let carry = |a, b, since| LADEN.between(a, b, into - since, CARRY);
        if into < TAKES {
            (from, None)
        } else if into < GIVES {
            (carry(from, lorries[0], TAKES), Some(turn.fetched))
        } else if into < GIVES + HOLD {
            (lorries[0], None)
        } else if into < TAKES_OTHER {
            let since = into - GIVES - HOLD;
            (EMPTY.between(lorries[0], lorries[1], since, OVER), None)
        } else if into < PUTS {
            (carry(lorries[1], to, TAKES_OTHER), Some(turn.brought))
        } else if into < FREE {
            (to, None)
        } else {
            let next = self.turns[(k + 1) % TURNS].place;
            let next = self.spots(next, waves)[0];
            (EMPTY.between(to, next, into - FREE, TURN - FREE), None)
        }
    }

    /// Everything that moves by the crane or waits for it: the trolleys with what
    /// hangs from them, and the boxes on the pile and on the ships.
    pub fn at(&self, clock: f32, waves: f32) -> Vec<Driven> {
        let own = &self.crane;
        let mut out = Vec::with_capacity(48);
        let (spot, held) = self.holds(clock, waves);
        self.hang(spot, held, &mut out);
        // The others wait for more ships than there are.
        for by in [-SIDE, SIDE].into_iter().take(own.count - 1) {
            self.hang([by, -7.6, HIGH + 1.2], None, &mut out);
        }
        let (k, into) = self.turn(clock);
        let ahead = (own.along(), [0.0, 1.0, 0.0]);
        // Between two turns there the pile is as the next one finds it.
        let piled = (0..TURNS).map(|by| (k + by) % TURNS);
        let piled = piled.map(|t| self.turns[t].place).enumerate();
        let mut piled = piled.filter(|(_, p)| matches!(p, Place::Pile(_)));
        let (by, place) = piled.next().unwrap_or((1, Place::Pile(0)));
        let rows = self.rows(place, if by == 0 { into } else { 0.0 });
        for (row, colour) in rows.into_iter().enumerate() {
            let Some(colour) = colour else { continue };
            let at = own.point([0.0, pile(row), PILE]);
            out.push(boxed(at, ahead, colour, 1.0));
        }
        out
    }

    /// The boxes on the ships of its line, wherever they are, that `seen` lets pass.
    pub fn afloat(
        &self,
        clock: f32,
        waves: f32,
        seen: impl Fn(&Sailing) -> bool,
        out: &mut Vec<Driven>,
    ) {
        let Some(line) = &self.freight else { return };
        let along = self.crane.along();
        let bow = line.berthed().frame(waves).ahead;
        let same = bow[0] * along[0] + bow[2] * along[2] > 0.0;
        for (call, since, ship) in line.calls(clock) {
            if !seen(&ship) {
                continue;
            }
            let frame = ship.frame(waves);
            let forward = scale(frame.ahead, if same { 1.0 } else { -1.0 });
            for (row, colour) in self.aboard(call, since, clock).into_iter().enumerate() {
                let Some(colour) = colour else { continue };
                out.push(boxed(frame.slot(row), (forward, frame.up), colour, 1.0));
            }
        }
    }

    /// What lies in the rows of a ship that came alongside so many seconds ago, or
    /// will.
    fn aboard(&self, call: usize, since: f32, clock: f32) -> [Option<u32>; ships::SLOTS] {
        let here = |t: &Turn| matches!(t.place, Place::Ship(c, _) if c == call);
        let turns = self.turns.iter().filter(|t| here(t)).count();
        if self.piled == 0 {
            let (k, into) = self.turn(clock);
            return self.rows(self.turns[k].place, into);
        }
        let first = self
            .turns
            .iter()
            .position(|t| t.place == Place::Ship(call, 0));
        let line = self.freight.as_ref();
        let (Some(first), Some(line)) = (first, line) else {
            return self.rows(Place::Ship(call, 0), 0.0);
        };
        // Seconds from when it came alongside to its first turn.
        let begins = self.crane.begins + first as f32 * TURN - line.comes(call);
        let begins = begins.rem_euclid(TURNS as f32 * TURN);
        let k = ((since - begins) / TURN).floor().clamp(-1.0, turns as f32);
        let into = if k < 0.0 || k as usize == turns {
            0.0
        } else {
            since - begins - k * TURN
        };
        self.rows(Place::Ship(call, k.max(0.0) as usize), into)
    }

    /// A trolley with its ropes, what holds a box, and the box.
    fn hang(&self, spot: Spot, held: Option<u32>, out: &mut Vec<Driven>) {
        let own = &self.crane;
        let up = [0.0, 1.0, 0.0];
        let ahead = own.along();
        let at = |height: f32| own.point([spot[0], spot[1], height]);
        let part = |vehicle, livery, height, forward| Driven {
            vehicle,
            livery,
            position: at(height),
            forward,
            up,
            size: 1.0,
        };
        let top = spot[2] + TALL;
        out.push(part(Vehicle::Trolley, PAINT, TROLLEY, own.way([0.0, 1.0])));
        out.push(part(Vehicle::Spreader, YELLOW, top, ahead));
        // The last piece reaches up to the drums and overlaps with the one below.
        let (low, high) = (top + HUNG, TROLLEY + DRUM);
        let count = ((high - low) / ROPE).ceil().max(1.0) as u32;
        out.extend((0..count).map(|k| {
            let height = (low + ROPE * k as f32).min(high - ROPE);
            part(Vehicle::Ropes, PAINT, height, ahead)
        }));
        out.extend(held.map(|colour| boxed(at(spot[2]), (ahead, up), colour, 1.0)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        harbour::{Harbour, Rounds},
        ships::{Line, tests as ships_tests},
        vehicles::FLEET,
    };

    /// The yards of all countries with many ships, with few and with none.
    fn yards() -> Vec<(String, Rounds, Cargo)> {
        let kinds = |(harbour, lines): &(Harbour, Vec<Line>)| {
            let quiet = ships_tests::quiet(lines);
            let harbour = *harbour;
            [("busy", lines.clone()), ("quiet", quiet), ("empty", vec![])].map(|(name, lines)| {
                let rounds = Rounds::new(&harbour, calls::Side::Yard, [Some(1.95); 2]);
                let cargo = Cargo::new(rounds.crane().unwrap(), &lines);
                (format!("{:?} {name}", harbour.country()), rounds, cargo)
            })
        };
        ships_tests::TOWNS.iter().flat_map(kinds).collect()
    }

    fn each(check: impl Fn(&str, &Rounds, &Cargo) + Sync) {
        let yards = yards();
        std::thread::scope(|scope| {
            for (name, rounds, cargo) in &yards {
                let check = &check;
                scope.spawn(move || check(name, rounds, cargo));
            }
        });
    }

    /// All boxes at a moment: on lorries, by the crane and on ships.
    fn boxes(rounds: &Rounds, cargo: &Cargo, clock: f32) -> Vec<(Vec3, u32)> {
        let nose = |v| FLEET.design(v).reach[2];
        let lorries = rounds.at(clock, Some(cargo), nose).into_iter();
        let mut all: Vec<Driven> = lorries.map(|(driven, _)| driven).collect();
        all.extend(cargo.at(clock, clock));
        cargo.afloat(clock, clock, |_| true, &mut all);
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
        const LOOK: f32 = 0.1;
        each(|name, rounds, cargo| {
            let mut last: Option<Vec<(Vec3, u32)>> = None;
            // Until every ship has called, and when the clock starts again.
            let looks = (0..13_000).chain(35_900..36_100);
            for look in looks {
                let clock = (look as f32 * LOOK) % 3600.0;
                let now = boxes(rounds, cargo, clock);
                let away = |at: Vec3| {
                    let [u, v, _] = cargo.crane.spot(at);
                    // Through the gate, or on a ship out at sea.
                    let gate = v + cargo.crane.edge < super::super::rounds::GATE + 6.0;
                    gate || v > 60.0 || u.abs() > 100.0
                };
                if let Some(last) = last.filter(|_| look != 35_900) {
                    for (these, those) in [(&now, &last), (&last, &now)] {
                        for &(at, colour) in these.iter().filter(|(at, _)| !away(*at)) {
                            let same = |b: &&(Vec3, u32)| b.1 == colour && far(at, b.0) < 1.0;
                            let spot = cargo.crane.spot(at);
                            let turn = cargo.turn(clock);
                            assert!(
                                those.iter().any(|b| same(&b)),
                                "{name} at {clock}: {colour:x} at {spot:?} in {turn:?}"
                            );
                        }
                    }
                }
                last = Some(now);
            }
        });
    }

    #[test]
    fn it_finds_every_lorry_in_its_place() {
        each(|name, rounds, cargo| {
            let nose = |v| FLEET.design(v).reach[2];
            for turn in 0..TURNS {
                let begins = cargo.crane.begins + turn as f32 * TURN;
                for (at, lane) in [(GIVES, 0), (TAKES_OTHER - 0.05, 1)] {
                    let clock = (begins + at + 0.01) % 3600.0;
                    let lorries = rounds.at(clock, Some(cargo), nose);
                    let place = cargo.crane.point([0.0, -UNDER[lane], BED]);
                    let near = |(d, _): &(Driven, bool)| {
                        d.vehicle == Vehicle::Container && far(d.position, place) < 0.05
                    };
                    assert!(lorries.iter().any(near), "{name}: {turn} lane {lane}");
                }
            }
        });
    }

    #[test]
    fn what_it_moves_keeps_clear_of_its_legs_and_of_other_boxes() {
        const LOOK: f32 = 0.05;
        each(|name, _, cargo| {
            let mut last: Option<Spot> = None;
            for look in 0..(700.0 / LOOK) as u32 {
                let clock = look as f32 * LOOK;
                let (spot, held) = cargo.holds(clock, clock);
                let [_, v, up] = spot;
                let what = format!("{name} at {:?}: {spot:?}", cargo.turn(clock));
                assert!((-22.3..11.0).contains(&v), "off the boom, {what}");
                let low = if held.is_some() { up } else { up + TALL };
                let beam = LEGS.iter().any(|leg| (v + leg).abs() < 1.82);
                assert!(!beam || low > 13.05, "through a beam, {what}");
                if let Some(last) = last {
                    let speed = far(last, spot) / LOOK;
                    assert!(speed < 6.2, "{speed} m/s, {what}");
                }
                last = Some(spot);
                // Whatever hangs there is no lower than the tops of those beside it.
                let mut all = cargo.at(clock, clock);
                cargo.afloat(clock, clock, |ship| ship.moored, &mut all);
                for other in all.iter().filter(|d| d.vehicle == Vehicle::Container) {
                    let at = cargo.crane.spot(other.position);
                    let (aside, over) = ((v - at[1]).abs(), low - at[2]);
                    let itself = aside < 0.05 && (over - (low - up)).abs() < 0.05;
                    assert!(
                        itself || aside > 2.45 || over > TALL - 0.12,
                        "into {at:?}, {what}"
                    );
                }
            }
        });
    }

    #[test]
    fn it_works_on_ships_and_on_the_pile_with_boxes_of_many_colours() {
        for (name, _, cargo) in yards() {
            let ships = cargo
                .turns
                .iter()
                .filter(|t| matches!(t.place, Place::Ship(..)));
            let ships = ships.count();
            if name.ends_with("empty") {
                assert_eq!(ships, 0, "{name}");
            } else {
                let calls = 3600.0 / cargo.freight.as_ref().unwrap().period();
                assert!(
                    ships as f32 >= calls,
                    "{name}: {ships} turns for {calls} ships"
                );
                assert!(cargo.piled > 0, "{name}");
                println!("{name}: {ships} turns at ships, {calls} calls");
            }
            let colours: std::collections::HashSet<u32> = cargo
                .turns
                .iter()
                .flat_map(|t| [t.brought, t.fetched])
                .collect();
            assert!(colours.len() > 6, "{name}: {}", colours.len());
            for number in 0..2 * TURNS as i64 {
                let own = [false, true].map(|leaves| cargo.passes(number, leaves).is_some());
                assert_eq!(own, [number % 2 == 1, number % 2 == 0], "one way only");
            }
        }
    }

    #[test]
    fn a_drive_ends_where_it_should_and_knows_when_it_is_where() {
        let drive = LADEN.run;
        for far in [0.0, 0.4, 3.5, 30.0] {
            let whole = drive.seconds(far);
            assert!((drive.at(far, whole) - far).abs() < 1e-3 && drive.at(far, -1.0) == 0.0);
            for k in 0..=20 {
                let metres = far * k as f32 / 20.0;
                let there = drive.at(far, drive.after(far, metres));
                assert!((there - metres).abs() < 0.01, "{metres} of {far}: {there}");
            }
        }
    }
}
