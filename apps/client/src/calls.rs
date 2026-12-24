//! Who calls at the terminal of a harbour by road, and when. A timetable gives every
//! caller the second in which it comes to the gate and the second in which it leaves,
//! so the [street](crate::traffic) and the [quay](crate::harbour) show the same
//! vehicle on both sides of the gate. Presentation only, and like all traffic without
//! a state: everything follows from the presentation clock.
//!
//! The lorries of the yard belong to the harbour. They have a gate of their own and
//! no timetable: they [go when there is work](crate::harbour::Work).
use crate::{
    models::Country,
    traffic::{self, Livery, scramble},
    vehicles::Vehicle,
};
use game_core::NationId;

/// Seconds in which everyone who has a place in the timetable comes once. The clock
/// starts again after a whole number of these.
pub const DAY: f64 = 150.0;
const DAYS: i64 = 24;

/// What a caller comes for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Errand {
    /// To leave a car in a bay for a while.
    Park,
    /// To let people out before the terminal: a taxi or a bus.
    Drop,
}

/// What those come for who have a place in the timetable, one after another.
pub const ERRANDS: [Errand; 12] = {
    use Errand::*;
    [
        Park, Drop, Park, Park, Park, Drop, Park, Park, Park, Drop, Park, Park,
    ]
};

/// When a place comes to the gate. Each is a little late, or they would come like a
/// machine, and whoever follows a bus leaves it time to stop.
pub fn comes(place: usize) -> f64 {
    const LATE: [f64; 4] = [0.7, 0.0, 3.2, 1.4];
    DAY / ERRANDS.len() as f64 * place as f64 + LATE[place % LATE.len()]
}

/// Lorries have a gate of their own.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Side {
    Town,
    Yard,
}

impl Side {
    pub const BOTH: [Self; 2] = [Self::Town, Self::Yard];
}

/// Metres per second at the gate. On the street everyone goes faster, and gains
/// or loses the difference in the seconds next to the gate.
pub const AT_GATE: f64 = 5.0;
const RAMP: f64 = 4.0;

/// Seconds between coming and leaving for each place, and which order of the bays
/// goes with them, so that nobody on the quay runs into anybody else. Found by the
/// search in the tests of the [harbour](crate::harbour).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub mix: u64,
    pub stays: &'static [f64],
}

/// For every depth that a harbour may have, where traffic keeps to the right and
/// where it keeps to the left.
const DEPTHS: [u8; 4] = [80, 88, 96, 104];
#[rustfmt::skip]
static PLANS: [[Plan; 2]; DEPTHS.len()] = [
    [
        Plan { mix: 0, stays: &[106.3, 40.1, 104.8, 99.3, 108.8, 40.1, 106.8, 127.5, 107.5, 40.1, 104.8, 124.5] },
        Plan { mix: 0, stays: &[115.6, 42.1, 108.0, 107.0, 113.7, 40.1, 117.1, 111.4, 120.9, 40.1, 106.6, 120.7] },
    ],
    [
        Plan { mix: 0, stays: &[126.9, 43.3, 107.9, 102.4, 111.9, 43.3, 109.9, 130.6, 110.6, 43.3, 107.9, 127.6] },
        Plan { mix: 0, stays: &[118.7, 45.8, 111.5, 110.0, 116.7, 43.3, 120.3, 115.0, 124.0, 43.3, 109.8, 123.7] },
    ],
    [
        Plan { mix: 0, stays: &[112.5, 46.5, 111.4, 106.0, 115.0, 46.5, 113.0, 133.7, 113.6, 46.5, 111.0, 130.7] },
        Plan { mix: 0, stays: &[121.7, 48.5, 114.5, 113.1, 119.8, 46.5, 123.3, 117.6, 127.1, 46.5, 112.8, 126.8] },
    ],
    [
        Plan { mix: 0, stays: &[116.0, 49.7, 114.1, 108.5, 118.0, 49.7, 116.5, 136.7, 116.7, 49.7, 114.0, 133.8] },
        Plan { mix: 0, stays: &[124.9, 51.7, 117.2, 116.2, 122.9, 49.7, 126.4, 120.7, 130.2, 49.7, 115.9, 129.9] },
    ],
];

/// A gate of a harbour, as far as those who pass it care.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Gate {
    pub nation: NationId,
    /// Metres from the gate to the quay.
    pub depth: u8,
    pub side: Side,
}

/// One who calls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Call {
    /// Its place in the timetable.
    pub place: usize,
    /// Stays the same from when it comes until it has left.
    pub number: i64,
    /// Seconds since it came through the gate, and until it leaves.
    pub since: f64,
    pub left: f64,
}

impl Gate {
    fn country(self) -> Country {
        Country::of(self.nation)
    }

    /// The plan for those who call at the terminal.
    pub fn plan(self) -> &'static Plan {
        let depth = DEPTHS.iter().position(|&d| d == self.depth);
        let depth = depth.expect("a harbour is as deep as the simulation makes them");
        &PLANS[depth][usize::from(self.country().keeps_left())]
    }

    /// Everyone between coming to the terminal and leaving at a moment, whether taken
    /// or not.
    pub fn inside(self, clock: f32) -> impl Iterator<Item = Call> {
        let stays = self.plan().stays;
        // Nobody stays for more than a day.
        stays.iter().enumerate().filter_map(move |(place, stay)| {
            let into = f64::from(clock) - comes(place);
            let day = (into / DAY).floor();
            let since = into - day * DAY;
            let left = stay - since;
            (left > 0.0).then_some(Call {
                place,
                number: day as i64 * stays.len() as i64 + place as i64,
                since,
                left,
            })
        })
    }

    /// Who comes with a number. Nobody does with some.
    pub fn caller(self, number: i64) -> Option<(Vehicle, Livery)> {
        let number = number.rem_euclid(DAYS * ERRANDS.len() as i64) as u64;
        let from = u64::from(self.nation.get()) << 32;
        let own = scramble(from | number << 1 | 1);
        let errand = ERRANDS[number as usize % ERRANDS.len()];
        let share = match errand {
            Errand::Park => 200,
            Errand::Drop => 235,
        };
        (own % 256 < share).then(|| traffic::caller(self.country(), errand, own >> 8))
    }
}

/// A stream of the street that comes from the gate of a harbour or leads to it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Port {
    pub gate: Gate,
    /// It comes from there.
    pub leaves: bool,
    /// Metres from the gate to where the piece of road begins, along the stream.
    pub far: f32,
}

/// How far from the gate someone is so many seconds before or after passing it.
fn far(seconds: f64) -> f64 {
    let ramp = seconds.min(RAMP);
    let push = (traffic::SPEED - AT_GATE) / RAMP;
    AT_GATE * ramp + push * ramp * ramp / 2.0 + (seconds - ramp) * traffic::SPEED
}

/// Metres that someone who leaves is behind one who passed the gate as fast as
/// everyone goes on the street.
pub const LOST: f64 = (traffic::SPEED - AT_GATE) * RAMP / 2.0;

/// What is still missing of that some seconds after passing it.
pub fn ahead(seconds: f64) -> f64 {
    let seconds = seconds.clamp(0.0, RAMP);
    far(seconds) + LOST - traffic::SPEED * seconds
}

/// The seconds for so many metres.
fn seconds(metres: f64) -> f64 {
    let push = (traffic::SPEED - AT_GATE) / RAMP;
    let ramp = far(RAMP);
    if metres > ramp {
        return RAMP + (metres - ramp) / traffic::SPEED;
    }
    (((AT_GATE * AT_GATE + 2.0 * push * metres).sqrt()) - AT_GATE) / push
}

impl Port {
    /// Where someone is on a piece of road of some length, in metres from where it
    /// begins, who left the gate so many seconds ago or comes to it so many later.
    pub fn into(&self, seconds: f64, length: f32) -> Option<f32> {
        let from = f64::from(self.far);
        let into = if self.leaves {
            far(seconds) - from
        } else {
            from - far(seconds)
        };
        let here = seconds >= 0.0 && (0.0..f64::from(length)).contains(&into);
        here.then_some(into as f32)
    }

    /// Who is on a piece of road of some length now on the way to the terminal or
    /// from there, and how many metres from where it begins.
    pub fn passing(&self, clock: f32, length: f32) -> Option<(i64, f32)> {
        if self.gate.side == Side::Yard {
            return None;
        }
        let clock = f64::from(clock);
        let [from, long] = [self.far, length].map(f64::from);
        let stays = self.gate.plan().stays;
        (0..stays.len()).find_map(|place| {
            // Of all with this place only one can be so near to this piece.
            let (day, gone) = if self.leaves {
                let ago = clock - comes(place) - stays[place];
                let day = ((ago - seconds(from)) / DAY).floor();
                (day, ago - day * DAY)
            } else {
                let until = comes(place) - clock;
                let last = seconds((from - long).max(0.0));
                let day = ((last - until) / DAY).ceil();
                (day, until + day * DAY)
            };
            let number = day as i64 * stays.len() as i64 + place as i64;
            let into = self.into(gone, length)?;
            self.gate.caller(number).map(|_| (number, into))
        })
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    #[test]
    fn metres_and_seconds_from_the_gate_agree() {
        for k in 0..400 {
            let metres = f64::from(k) * 0.37;
            assert!((far(seconds(metres)) - metres).abs() < 1e-9, "{metres}");
        }
        let days = DAYS as f64 * DAY;
        assert_eq!(days, 3600.0, "the clock starts again unnoticed");
    }

    #[test]
    fn who_goes_through_a_gate_is_the_same_on_both_sides() {
        let kinds = DEPTHS
            .into_iter()
            .flat_map(|d| (1..=4).map(move |n| (d, n)));
        let gates = kinds.flat_map(|(depth, nation)| {
            NationId::new(nation).map(|nation| Gate {
                nation,
                depth,
                side: Side::Town,
            })
        });
        for gate in gates {
            let stays = gate.plan().stays;
            assert_eq!(stays.len(), ERRANDS.len());
            for (place, &stay) in stays.iter().enumerate() {
                assert!((1.0..DAY - 5.0).contains(&stay));
                let come = 7.0 * DAY + comes(place);
                let number = 7 * stays.len() as i64 + place as i64;
                for (leaves, pass) in [(false, come), (true, come + stay)] {
                    let port = |far| Port { gate, leaves, far };
                    let now = |by: f64| (pass + by) as f32;
                    let inside = |by: f64| gate.inside(now(by)).any(|c| c.number == number);
                    assert_eq!([inside(-0.05), inside(0.05)], [leaves, !leaves]);
                    // On the first or the last piece of road, 6 m from the gate.
                    let (by, far) = if leaves { (1.1, 0.0) } else { (-1.1, 20.0) };
                    let seen = port(far).passing(now(by), 20.0);
                    let seen = seen.filter(|s| s.0 == number);
                    assert_eq!(seen.is_some(), gate.caller(number).is_some());
                    if let Some((_, into)) = seen {
                        let gap = if leaves { into } else { 20.0 - into };
                        assert!((5.5..6.2).contains(&gap), "{gap}");
                    }
                    let behind = port(far).passing(now(-by), 20.0);
                    assert!(behind.is_none_or(|s| s.0 != number));
                }
            }
        }
    }
}
