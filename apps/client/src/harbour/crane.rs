//! The crane that moves containers between the lorries of a harbour and a ship, or
//! a pile behind it while no freighter lies there. Presentation only.
//!
//! Its work goes in turns of [`TURN`] seconds. In each a lorry may come to be loaded
//! and another one to be unloaded. The crane sets a box down on the first, takes that
//! of the second, and puts it where there is room. When there is nothing to do it
//! waits with an empty hook. Which lorry comes in which turn is for the
//! [work](super::work) of the harbour to say. Where everything is within a turn
//! follows from the seconds since it began.
use super::{
    V2, YARD,
    lorries::{LOAD, SIDE, UNDER},
    rounds::TAR,
};
use crate::{
    calls,
    camera::{Vec3, add, scale},
    roads::Plot,
    ships,
    traffic::{Driven, Livery, scramble},
    vehicles::Vehicle,
};
use game_core::NationId;

/// Seconds in which one lorry is loaded and one unloaded.
pub const TURN: f32 = (calls::DAY / 3.0) as f32;
/// Seconds to take hold of a box or to let go of it, to carry one, to go from the
/// first lorry to the second.
const HOLD: f32 = 1.3;
const CARRY: f32 = 14.0;
const OVER: f32 = 5.0;
/// When it has the box, has set it down, comes for the other, has it, and has set that
/// down.
pub const TAKES: f32 = HOLD;
pub const GIVES: f32 = TAKES + CARRY;
const LEAVES: f32 = GIVES + HOLD;
pub const COMES: f32 = LEAVES + OVER;
pub const TAKES_OTHER: f32 = COMES + HOLD;
pub const PUTS: f32 = TAKES_OTHER + CARRY;
const FREE: f32 = PUTS + HOLD;
/// When the lorries have to stand under it, from and to.
pub const STANDS: [V2; 2] = [[8.5, LEAVES + 1.4], [19.5, TAKES_OTHER + 2.1]];
/// A ship lies there so long before its turn begins and after the box is down.
pub const BEFORE: f32 = 3.0;
pub const AFTER: f32 = PUTS + HOLD + 3.0;

/// How high a box is, and how high the bed of a lorry and the boxes are that never
/// leave the pile.
pub const TALL: f32 = 2.59;
pub const BED: f32 = TAR + 1.17;
const PILE: f32 = 2.6;
/// Metres from the edge of the quay to the middle of the pile, and from one of its
/// rows to the next.
pub const BEHIND: f32 = 19.6;
const ROW: f32 = 2.6;
/// From one layer of boxes to the next.
const LAYER: f32 = 2.6;
/// The legs of the crane, from the edge of the quay, and how far from the middle of
/// their beams the middle of a box keeps while it is lower than they are high.
pub const LEGS: V2 = [3.0, 15.0];
const BEAM: f32 = 1.9;
const HIGH: f32 = 13.3;
/// Where the hook waits.
pub const REST: Spot = [0.0, -UNDER[0], HIGH + 1.2];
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
    /// How far what hangs there begins above the spot of a box.
    under: f32,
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
    under: 0.0,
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
    under: TALL,
};

/// Where the box is that the crane holds or would hold: along the shore, out to sea
/// from the edge of the quay, and the height of its bottom above the quay.
pub type Spot = [f32; 3];

impl Gait {
    /// The way from one spot to another after some of the `within` seconds that there
    /// are for it.
    fn between(&self, [from, to]: [Spot; 2], tops: f32, seconds: f32, within: f32) -> Spot {
        let (_, whole) = self.way([from, to], tops, 0.0);
        // A long way is done a little faster.
        self.way([from, to], tops, seconds * (whole / within).max(1.0))
            .0
    }

    /// Where it is after so many seconds, and how many the whole way takes. Up, along
    /// and down again, each as soon as nothing is in the way. On the pile nothing
    /// reaches higher than `tops`.
    fn way(&self, [from, to]: [Spot; 2], tops: f32, seconds: f32) -> (Spot, f32) {
        let far = (to[1] - from[1]).abs();
        let onward = (to[1] - from[1]).signum();
        // Metres along the way at which it comes to a beam and is past it.
        let beams = LEGS.map(|leg| {
            let at = (-leg - from[1]) * onward;
            [at - BEAM, at + BEAM]
        });
        let on_the_way = || beams.iter().filter(|b| b[1] > 0.0 && b[0] < far);
        let crosses = on_the_way().next().is_some();
        // Off a low place on the pile it has to pass those beside it.
        let clear = [from, to].map(|end| {
            let piled = end[1] < -LEGS[1];
            let beside = tops + 0.3 - self.under - end[2];
            self.clear.max(if piled { beside } else { 0.0 })
        });
        let high = from[2].max(to[2]);
        let over = (from[2] + clear[0]).max(to[2] + clear[1]) + 0.3;
        let top = match crosses {
            _ if high >= self.high => high,
            true => over.max(self.high),
            false => over,
        };
        let (up, down) = (top - from[2], top - to[2]);
        let lifted = self.hoist.seconds(up);
        let first = on_the_way().map(|b| b[0].max(0.0)).fold(far, f32::min);
        let last = on_the_way().map(|b| b[1].min(far)).fold(0.0, f32::max);
        let mut starts = self.hoist.after(up, clear[0]);
        if crosses {
            starts = starts.max(lifted - self.run.after(far, first));
        }
        let there = starts + self.run.seconds(far);
        let lowers = (starts + self.run.after(far, last))
            .max(there - self.hoist.after(down, down - clear[1]))
            .max(lifted);
        let whole = there.max(lowers + self.hoist.seconds(down));
        let along = self.run.at(far, seconds - starts) / far.max(1e-3);
        let rises = if seconds < lowers {
            from[2] + self.hoist.at(up, seconds)
        } else {
            top - self.hoist.at(down, seconds - lowers)
        };
        let spot = [
            from[0] + (to[0] - from[0]) * along,
            from[1] + (to[1] - from[1]) * along,
            rises,
        ];
        (spot, whole)
    }
}

/// Where a box on the pile is.
fn piled(row: usize, under: usize) -> Spot {
    let v = ROW * (row as f32 - 1.0) - BEHIND;
    [0.0, v, PILE + LAYER * under as f32]
}

/// Where the empty hook is on its way from a spot, which it leaves at some second of
/// the turn, to another one where it has to be at a later one. If there is time it goes
/// back to its rest and waits there.
fn swing((from, leaves): (Spot, f32), (to, there): (Spot, f32), tops: f32, into: f32) -> Spot {
    let within = there - leaves;
    let last = EMPTY.way([REST, to], tops, 0.0).1;
    let rests = from == REST || EMPTY.way([from, REST], tops, 0.0).1 + last < within;
    if !rests {
        return EMPTY.between([from, to], tops, into - leaves, within);
    }
    if into < there - last {
        EMPTY.between([from, REST], tops, into - leaves, within)
    } else {
        EMPTY.between([REST, to], tops, into - there + last, last)
    }
}

/// The cranes of one harbour.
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

    pub fn point(&self, [u, v, up]: Spot) -> Vec3 {
        let [x, z] = self.plot.place([YARD + u, self.edge + v]);
        [x, self.deck + up, z]
    }

    pub fn spot(&self, [x, y, z]: Vec3) -> Spot {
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

/// Where a box is that the crane takes or puts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    /// On the pile: its row, and how many lie under it there.
    Pile(usize, usize),
    /// On a ship: which of those that call, and the row.
    Ship(usize, usize),
}

/// A box that the crane moves between a place and a lorry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Move {
    pub place: Place,
    pub colour: u32,
}

/// What the crane does in one turn: load a lorry, and unload another one.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Turn {
    pub fetches: Option<Move>,
    pub brings: Option<Move>,
}

/// Rows of the pile.
const ROWS: usize = 3;
/// Boxes in the harbour when all lorries are at home, at least and at most. As many
/// lorries as are ever out at once can take one of the least, and the crane can still
/// leave alone that which it put down last. A new harbour has one more than the least,
/// so that something can go to the first ship.
const STORE: [usize; 2] = [5, 7];

/// The boxes on a ship, row by row.
type Deck = [Option<u32>; ships::SLOTS];

/// The boxes that lie in a harbour and on its freighters.
#[derive(Clone, Debug, PartialEq)]
pub struct Stock {
    nation: NationId,
    pile: [Vec<u32>; ROWS],
    /// Those ships that are not as they came.
    ships: Vec<(usize, Deck)>,
    /// Where the last one was put.
    last: Option<Place>,
}

/// A colour for a box that has this number.
fn colour(nation: NationId, number: usize) -> u32 {
    let own = scramble(u64::from(nation.get()) << 32 | number as u64);
    BOXES[own as usize % BOXES.len()]
}

impl Stock {
    pub fn new(nation: NationId) -> Self {
        let mut pile = [(); ROWS].map(|()| Vec::new());
        // No two of these look the same.
        let first = scramble(nation.get().into()) as usize % BOXES.len();
        for k in 0..=STORE[0] {
            pile[k % ROWS].push(BOXES[(first + 2 * k) % BOXES.len()]);
        }
        Self {
            nation,
            pile,
            ships: Vec::new(),
            last: None,
        }
    }

    pub fn piled(&self) -> usize {
        self.pile.iter().map(Vec::len).sum()
    }

    /// How high the pile is.
    fn tops(&self) -> f32 {
        let most = self.pile.iter().map(Vec::len).max().unwrap_or(0);
        PILE + LAYER * most as f32
    }

    /// What lies on the ship of a call. It comes with one row free.
    fn aboard(&self, call: usize) -> Deck {
        let known = self.ships.iter().find(|(own, _)| *own == call);
        known.map_or_else(
            || {
                let fresh = |row| colour(self.nation, 100 + 10 * call + row);
                std::array::from_fn(|row| (row > 0).then(|| fresh(row)))
            },
            |&(_, deck)| deck,
        )
    }

    /// The box for the next lorry, while so many are out: off the ship if one lies
    /// there and the harbour has room, or off the pile. That which was put there last
    /// stays, if there is another one.
    pub fn next(&self, ship: Option<usize>, out: usize) -> Move {
        let import = ship.filter(|_| self.piled() + out < STORE[1]);
        let aboard = import.and_then(|call| {
            let deck = self.aboard(call);
            let mut all = (0..deck.len()).filter_map(|row| {
                let (place, colour) = (Place::Ship(call, row), deck[row]?);
                (Some(place) != self.last).then_some(Move { place, colour })
            });
            all.next_back()
        });
        let piled = || {
            let all = self.pile.iter().enumerate().filter_map(|(row, boxes)| {
                let place = Place::Pile(row, boxes.len().checked_sub(1)?);
                let colour = *boxes.last()?;
                Some((
                    (Some(place) != self.last, boxes.len()),
                    Move { place, colour },
                ))
            });
            all.max_by_key(|(rank, _)| *rank).map(|(_, own)| own)
        };
        aboard
            .or_else(piled)
            .expect("the pile holds a box for each lorry")
    }

    /// Where a lorry's box goes, while so many are out with this one.
    pub fn room(&self, ship: Option<usize>, out: usize) -> Place {
        let export = ship.filter(|_| self.piled() + out > STORE[0]);
        let aboard = export.and_then(|call| {
            let free = self.aboard(call).iter().position(Option::is_none);
            free.map(|row| Place::Ship(call, row))
        });
        let piled = || {
            let lowest = (0..ROWS).min_by_key(|&row| self.pile[row].len());
            let row = lowest.expect("the pile has rows");
            Place::Pile(row, self.pile[row].len())
        };
        aboard.unwrap_or_else(piled)
    }

    /// Do what the crane has done so many seconds into a turn.
    pub fn follow(&mut self, turn: &Turn, into: f32) {
        if let Some(own) = turn.fetches.filter(|_| into >= TAKES) {
            match own.place {
                Place::Pile(row, _) => {
                    self.pile[row].pop();
                }
                Place::Ship(call, row) => self.set(call, row, None),
            }
        }
        if let Some(own) = turn.brings.filter(|_| into >= PUTS) {
            match own.place {
                Place::Pile(row, _) => self.pile[row].push(own.colour),
                Place::Ship(call, row) => self.set(call, row, Some(own.colour)),
            }
            self.last = Some(own.place);
        }
    }

    fn set(&mut self, call: usize, row: usize, own: Option<u32>) {
        let mut deck = self.aboard(call);
        deck[row] = own;
        self.ships.retain(|(k, _)| *k != call);
        self.ships.push((call, deck));
    }

    /// Forget the ships that are out of sight. They come back with other boxes.
    pub fn forget(&mut self, seen: impl Fn(usize) -> bool) {
        self.ships.retain(|(call, _)| seen(*call));
    }
}

/// Whether the box of a lorry is on it, so many seconds into the turn in which it is
/// loaded or, if not, unloaded.
pub fn laden(loads: bool, into: f32) -> bool {
    if loads {
        into >= GIVES
    } else {
        into < TAKES_OTHER
    }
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

/// All that the crane needs to know at a moment: this turn and the next one, the
/// seconds since this one began, and the boxes as they are now.
#[derive(Clone, Copy)]
pub struct Now<'a> {
    pub turns: &'a [Turn; 2],
    pub into: f32,
    pub stock: &'a Stock,
    /// The ship at the berth.
    pub ship: Option<ships::Frame>,
}

impl Crane {
    fn place(&self, now: &Now, place: Place) -> Spot {
        match (place, &now.ship) {
            (Place::Ship(_, row), Some(ship)) => self.spot(ship.slot(row)),
            (Place::Pile(row, under), _) => piled(row, under),
            (Place::Ship(..), None) => REST,
        }
    }

    /// Where the hook is, and the box that it holds.
    pub fn holds(&self, now: &Now) -> (Spot, Option<u32>) {
        let ([turn, next], into, tops) = (now.turns, now.into, now.stock.tops());
        let lorries = UNDER.map(|under| [0.0, -under, BED]);
        let carry = |from, to, since| LADEN.between([from, to], tops, into - since, CARRY);
        // Where the empty hook comes from, and since when.
        let mut begins = (REST, 0.0);
        if let Some(own) = turn.fetches {
            let from = self.place(now, own.place);
            if into < TAKES {
                return (from, None);
            } else if into < GIVES {
                return (carry(from, lorries[0], TAKES), Some(own.colour));
            } else if into < LEAVES {
                return (lorries[0], None);
            }
            begins = (lorries[0], LEAVES);
        }
        if let Some(own) = turn.brings {
            let to = self.place(now, own.place);
            if into < TAKES_OTHER {
                return (swing(begins, (lorries[1], COMES), tops, into), None);
            } else if into < PUTS {
                return (carry(lorries[1], to, TAKES_OTHER), Some(own.colour));
            } else if into < FREE {
                return (to, None);
            }
            begins = (to, FREE);
        }
        let to = next.fetches.map_or(REST, |own| self.place(now, own.place));
        (swing(begins, (to, TURN), tops, into), None)
    }

    /// Everything that moves by the crane or waits for it: the trolleys with what
    /// hangs from them, and the boxes on the pile.
    pub fn at(&self, now: &Now) -> Vec<Driven> {
        let mut out = Vec::with_capacity(48);
        let (spot, held) = self.holds(now);
        self.hang(spot, held, &mut out);
        // The others wait for more ships than there are.
        for by in [-SIDE, SIDE].into_iter().take(self.count - 1) {
            self.hang([by, REST[1], REST[2]], None, &mut out);
        }
        let ahead = (self.along(), [0.0, 1.0, 0.0]);
        for (row, boxes) in now.stock.pile.iter().enumerate() {
            let all = boxes.iter().enumerate();
            out.extend(all.map(|(under, &colour)| {
                let at = self.point(piled(row, under));
                boxed(at, ahead, colour, 1.0)
            }));
        }
        out
    }

    /// The boxes on a ship, wherever it is. `berthed` is where one lies under the
    /// crane: boxes look the same way there as on the quay.
    pub fn afloat(
        &self,
        stock: &Stock,
        call: usize,
        [ship, berthed]: [&ships::Frame; 2],
    ) -> impl Iterator<Item = Driven> {
        let (along, bow) = (self.along(), berthed.ahead);
        let same = bow[0] * along[0] + bow[2] * along[2] > 0.0;
        let look = (scale(ship.ahead, if same { 1.0 } else { -1.0 }), ship.up);
        let slots = std::array::from_fn::<_, { ships::SLOTS }, _>(|row| ship.slot(row));
        let rows = slots.into_iter().zip(stock.aboard(call));
        rows.filter_map(move |(at, colour)| Some(boxed(at, look, colour?, 1.0)))
    }

    /// A trolley with its ropes, what holds a box, and the box.
    fn hang(&self, spot: Spot, held: Option<u32>, out: &mut Vec<Driven>) {
        let up = [0.0, 1.0, 0.0];
        let ahead = self.along();
        let at = |height: f32| self.point([spot[0], spot[1], height]);
        let part = |vehicle, livery, height, forward| Driven {
            vehicle,
            livery,
            position: at(height),
            forward,
            up,
            size: 1.0,
        };
        let top = spot[2] + TALL;
        out.push(part(Vehicle::Trolley, PAINT, TROLLEY, self.way([0.0, 1.0])));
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

    #[test]
    fn a_hook_with_nothing_to_do_stays_where_it_is() {
        for into in 0..500 {
            let into = into as f32 / 10.0;
            assert_eq!(swing((REST, 0.0), (REST, TURN), 7.8, into), REST);
        }
    }

    #[test]
    fn the_box_that_came_last_is_not_the_next_to_go() {
        let mut stock = Stock::new(NationId::new(1).unwrap());
        // With three lorries out at any time it is as empty as it ever gets.
        let mut taken = Vec::new();
        for _ in 0..4 {
            let own = stock.next(None, taken.len());
            let turn = Turn {
                fetches: Some(own),
                ..Turn::default()
            };
            stock.follow(&turn, TURN);
            taken.push(own.colour);
        }
        assert_eq!(stock.piled(), 2);
        let mut last = None;
        for k in 0..20 {
            let fetches = stock.next(None, 3);
            assert_ne!(Some(fetches.place), last, "{k}");
            let first = Turn {
                fetches: Some(fetches),
                ..Turn::default()
            };
            let mut after = stock.clone();
            after.follow(&first, TURN);
            let place = after.room(None, 4);
            taken.push(fetches.colour);
            let colour = taken.remove(0);
            let brings = Some(Move { place, colour });
            stock.follow(&Turn { brings, ..first }, TURN);
            assert_eq!(stock.piled(), 2);
            last = Some(place);
        }
    }
}
