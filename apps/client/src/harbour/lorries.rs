//! The lorries that belong to a harbour. Each has a bay of its own beside the lane that
//! leads back from the cranes. One that is sent out pulls out of its bay, drives round
//! the containers to the crane, is loaded there and goes on through the gate. When it
//! comes back it goes to the crane first, and then backs into its bay.
//!
//! Only the ways are worked out here, once for a harbour. When someone goes is for the
//! [work](super::work) to say.
use super::{
    Harbour, V2, YARD,
    crane::{Crane, STANDS},
    line::{Corner, Leg, Line},
    rounds::{Arm, BACK, Floor, GATE, LORRY, Place, Round, STREET, Stage, Streets, seconds},
};
use crate::{
    calls::{self, Gate, Side},
    camera::Vec3,
    traffic::Driven,
    vehicles::Vehicle,
};

/// How many there are.
pub const FLEET: usize = 5;
/// Half of the length of one.
pub const HALF: f32 = 4.3;
/// How far the middle of a container is behind that of its lorry.
pub const LOAD: f32 = 1.16;
/// How far from the middle of the yard they come up to the cranes and go back, on
/// either side, and how far out the lane behind their gate lies.
pub const SIDE: f32 = 23.0;
pub const CROSS: f32 = 38.0;
/// Metres from the edge of the quay to the two lanes under the cranes. The first
/// lies right under their hooks.
pub const UNDER: V2 = [7.6, 11.1];
/// How far the lanes beside the hut lie from the middle.
const SCALE: f32 = 3.3;
/// How far out the middle one of the bays lies, metres from one to the next, and how far
/// a lorry stands there from the middle of the yard.
pub const BAYS: f32 = 61.0;
pub const PITCH: f32 = 4.0;
const STAND: f32 = SIDE + 10.2;
/// The radius with which it pulls out into the lane, and how far beyond that arc it
/// comes to a stop before it backs in.
const SWING: f32 = 7.0;
const BEYOND: f32 = 2.6;

/// Where a lorry is on its way out, or on its way back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Where {
    /// In its bay.
    Bay,
    /// On its way over the quay: the seconds since that began, and those until it ends.
    Quay(V2),
    /// Beyond the gate, which it left so many seconds ago or will come to in so many.
    Street(f64),
}

/// The ways of the lorries of one harbour.
#[derive(Clone, Debug, PartialEq)]
pub struct Lorries {
    gate: Gate,
    pub crane: Crane,
    floor: Floor,
    /// From each bay to the crane, and from there out of the gate.
    out: Vec<Round>,
    /// From the gate to the crane, and from there to each bay.
    back: Vec<Round>,
}

/// On which side of the yard, along the shore, they go back from the cranes.
pub fn down(own: &Harbour) -> f32 {
    if own.country.keeps_left() { -1.0 } else { 1.0 }
}

impl Lorries {
    pub fn new(own: &Harbour, streets: Streets) -> Self {
        let down = down(own);
        let arms = [-1.0, 1.0].map(|k| Arm {
            at: [YARD + 0.65 * k, 28.0 + 1.8 * k],
            way: [k, 0.0],
        });
        let mut floor = Floor::new(own, Side::Yard, streets, arms.to_vec());
        let place = |(side, v, radius): Corner| (YARD + down * side, v, radius);
        let along = |corners: &[Corner]| {
            let corners: Vec<Corner> = corners.iter().map(|&c| place(c)).collect();
            Line::through(&corners)
        };
        let under = UNDER.map(|under| own.edge() - under);
        // Past the hut, on the way in. The way out is the same on the other side.
        let hut = [
            (-STREET, GATE, 0.0),
            (-STREET, 18.5, 12.0),
            (-SCALE, 24.0, 12.0),
            (-SCALE, CROSS, 6.2),
        ];
        let up = |v: f32| [(-SIDE, CROSS, 6.2), (-SIDE, v, 6.0), (SIDE, v, 6.0)];
        let leaves = hut.map(|(side, v, radius)| (-side, v, radius));
        // The box, and not the lorry, has to be under the hook.
        let stop = |line: &Line, v: f32| {
            let (u, _, _) = place((LOAD, 0.0, 0.0));
            let near = |at: V2| (at[0] - u).hypot(at[1] - v) < 0.3;
            let s = line.find(0.0, near).expect("the way passes the crane");
            let there = line.point(s);
            s + (there[0] - u).hypot(there[1] - v)
        };
        let (gate, lorry) = (calls::AT_GATE as f32, (LORRY, HALF));
        let mut rounds = (Vec::new(), Vec::new());
        for k in 0..FLEET {
            let bay = BAYS + PITCH * (k as f32 - (FLEET - 1) as f32 / 2.0);
            let pulls = [(STAND, bay, 0.0), (SIDE, bay, SWING), (SIDE, CROSS, 6.2)];
            let all = [&pulls[..], &up(under[0]), &[(SIDE, CROSS, 6.2)]].concat();
            let leaves = leaves.iter().rev().copied();
            let line = along(&all.into_iter().chain(leaves).collect::<Vec<_>>());
            let (hook, long) = (stop(&line, under[0]), line.long());
            let line = floor.follow(line);
            rounds.0.push(Round {
                come: floor.drive(line, [0.0, hook], [0.0, 0.0], lorry),
                go: floor.drive(line, [hook, long], [0.0, gate], lorry),
            });

            // It goes past its bay and backs in on the way on which it pulls out.
            let turns = bay - SWING - BEYOND;
            let own = &floor.lines[line];
            let backs = own.find(0.0, |at| at[1] <= turns);
            let backs = backs.expect("it pulls out into the lane");
            let turns = own.point(backs)[1];
            let on = [(SIDE, CROSS, 6.2), (0.0, CROSS, 0.0)];
            let into = along(&[&hut[..], &up(under[1]), &on].concat());
            let hook = stop(&into, under[1]);
            let there = into.find(hook, |at| at[1] <= turns + 0.05);
            let there = there.expect("it comes past its bay");
            let there = there + into.point(there)[1] - turns;
            let into = floor.follow(into);
            let mut go = floor.drive(into, [hook, there], [0.0, 0.0], lorry);
            go.last_mut().expect("it drives there").pause = 0.8;
            go.push(Stage {
                line,
                leg: Leg::new(&floor.lines[line], [backs, 0.0], [0.0, 0.0], BACK),
                pause: 0.0,
                opens: None,
            });
            rounds.1.push(Round {
                come: floor.drive(into, [0.0, hook], [gate, 0.0], lorry),
                go,
            });
        }
        let crane = Crane {
            nation: own.nation,
            plot: own.plot(),
            deck: own.deck(),
            edge: own.edge(),
            way: down,
            count: own.cranes(),
        };
        Self {
            gate: own.gate(Side::Yard),
            crane,
            floor,
            out: rounds.0,
            back: rounds.1,
        }
    }

    pub fn gate(&self) -> Gate {
        self.gate
    }

    /// Whether a street leads to their gate and away from it.
    pub fn may_go(&self) -> bool {
        self.floor.streets.iter().all(Option::is_some)
    }

    /// Whether they drive in the same yard, whatever has been built around it.
    pub fn lie_as(&self, other: &Self) -> bool {
        let yard = |own: &Self| (own.gate, own.crane.plot, own.crane.deck);
        yard(self) == yard(other)
    }

    /// The least and the greatest corner of all that they can reach.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        self.floor.bounds(YARD)
    }

    /// How long before the turn of the crane a lorry has to leave its bay.
    pub fn ahead(&self, lorry: usize) -> f32 {
        seconds(&self.out[lorry].come) - STANDS[0][0]
    }

    /// Where a lorry is so many seconds after the turn began in which the crane loads it
    /// or, on its way back, unloads it.
    pub fn whereabouts(&self, lorry: usize, back: bool, into: f64) -> Where {
        let round = if back { &self.back } else { &self.out };
        let round = &round[lorry];
        let [from, to] = STANDS[usize::from(back)].map(f64::from);
        let since = into - from + f64::from(seconds(&round.come));
        let left = to + f64::from(seconds(&round.go)) - into;
        match (since < 0.0, left < 0.0) {
            (true, _) if back => Where::Street(-since),
            (_, true) if !back => Where::Street(-left),
            (false, false) => Where::Quay([since as f32, left as f32]),
            _ => Where::Bay,
        }
    }

    /// Someone in its bay.
    pub fn parked(&self, lorry: usize, who: (Vehicle, crate::traffic::Livery)) -> Driven {
        let place = Place {
            line: self.out[lorry].come[0].line,
            along: 0.0,
            lit: false,
        };
        self.floor.driven(who, place, HALF)
    }

    /// Someone on its way over the quay. It opens the barriers that it passes.
    pub fn driven(
        &self,
        (lorry, back): (usize, bool),
        stay: V2,
        who: (Vehicle, crate::traffic::Livery),
        open: &mut [f32],
    ) -> Driven {
        let round = if back { &self.back } else { &self.out };
        let round = &round[lorry];
        for (arm, up) in round.opens(stay) {
            open[arm] = open[arm].max(up);
        }
        self.floor.driven(who, round.place(stay), HALF)
    }

    pub fn barriers(&self, open: &[f32]) -> impl Iterator<Item = (Driven, bool)> {
        self.floor.barriers(open)
    }

    /// How many barriers there are.
    pub fn arms(&self) -> usize {
        self.floor.arms.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harbour::{
        crane::TURN,
        rounds::tests::{LOOK, STREETS, Shape, Taken, apart, wheels},
        tests::every_kind,
    };

    /// The way of one lorry, out or back, look by look. `None` while it is beyond the
    /// gate.
    struct Film {
        lorry: usize,
        first: f32,
        looks: Vec<Option<Shape>>,
    }

    impl Lorries {
        fn shape(&self, lorry: usize, back: bool, into: f32) -> Option<Shape> {
            let half = [HALF, 1.27];
            let rounds = if back { &self.back } else { &self.out };
            match self.whereabouts(lorry, back, into.into()) {
                Where::Street(_) => None,
                Where::Quay(stay) => Some(self.floor.shape(rounds[lorry].place(stay), half)),
                Where::Bay => {
                    let line = self.out[lorry].come[0].line;
                    let (along, lit) = (0.0, false);
                    Some(self.floor.shape(Place { line, along, lit }, half))
                }
            }
        }

        fn films(&self) -> Vec<Film> {
            // From before it leaves its bay until after it is in there again.
            const FIRST: f32 = -60.0;
            let film = |lorry, back| Film {
                lorry,
                first: FIRST,
                looks: (0..1400)
                    .map(|k| self.shape(lorry, back, FIRST + k as f32 * LOOK))
                    .collect(),
            };
            [false, true]
                .into_iter()
                .flat_map(|back| (0..FLEET).map(move |lorry| (lorry, back)))
                .map(|(lorry, back)| film(lorry, back))
                .collect()
        }
    }

    impl Film {
        fn at(&self, into: f32) -> Option<Shape> {
            let k = ((into - self.first) / LOOK).round().max(0.0) as usize;
            self.looks[k.min(self.looks.len() - 1)]
        }
    }

    /// Check every harbour that there may be, side by side.
    fn each(check: impl Fn(&str, &Harbour, &Lorries) + Sync) {
        std::thread::scope(|scope| {
            for own in every_kind() {
                let check = &check;
                scope.spawn(move || {
                    let name = format!("{} {:?}", own.lies.depth, own.country);
                    check(&name, &own, &Lorries::new(&own, STREETS));
                });
            }
        });
    }

    #[test]
    fn whoever_goes_and_whoever_comes_nobody_meets_in_the_yard() {
        each(|name, _, lorries| {
            let films = lorries.films();
            // Every turn may send out any lorry and bring back any other one.
            for (a, one) in films.iter().enumerate() {
                for (b, other) in films.iter().enumerate() {
                    // One goes and one comes in a turn, and never the same.
                    let least = if a < FLEET && b >= FLEET { 0 } else { 1 };
                    let least = if one.lorry == other.lorry { 4 } else { least };
                    for turn in least..=3 {
                        for (k, look) in one.looks.iter().enumerate() {
                            let into = one.first + k as f32 * LOOK;
                            let then = other.at(into - turn as f32 * TURN);
                            let (Some(x), Some(y)) = (look, then) else {
                                continue;
                            };
                            let room = apart(x, &y);
                            assert!(
                                room > 0.4,
                                "{name}: {a} meets {b}, {turn} turns later, {into} s into \
                                 its own: {x:?} {y:?}"
                            );
                        }
                    }
                }
            }
        });
    }

    #[test]
    fn a_lorry_is_home_before_it_has_to_go_again() {
        each(|name, _, lorries| {
            for k in 0..FLEET {
                let ahead = lorries.ahead(k);
                assert!((15.0..TURN - 4.0).contains(&ahead), "{name}: {ahead} s");
                let parks = STANDS[1][1] + seconds(&lorries.back[k].go);
                // Two turns lie between.
                assert!(
                    parks + ahead + 4.0 < 2.0 * TURN,
                    "{name}: {parks} + {ahead}"
                );
                println!("{name} {k}: leaves {ahead} s before, parks {parks} s after");
            }
        });
    }

    #[test]
    fn they_drive_without_a_jump_and_pass_the_gate_at_its_speed() {
        each(|name, _, lorries| {
            for (which, film) in lorries.films().iter().enumerate() {
                let mut last: Option<(Shape, f32)> = None;
                for (k, look) in film.looks.iter().enumerate() {
                    let what = format!("{name}: {which} at {}", film.first + k as f32 * LOOK);
                    let Some(now) = look else {
                        if let Some((_, pace)) = last {
                            assert!((pace - 5.0).abs() < 0.35, "{what} leaves at {pace}");
                        }
                        last = None;
                        continue;
                    };
                    let Some((before, pace)) = last else {
                        // In its bay, or just come through the gate.
                        let pace = if k == 0 { 0.0 } else { 5.0 };
                        last = Some((*now, pace));
                        continue;
                    };
                    let step = [now.0[0] - before.0[0], now.0[1] - before.0[1]];
                    let speed = step[0].hypot(step[1]) / LOOK;
                    assert!((speed - pace).abs() < 0.75, "{what}: {pace} to {speed}");
                    let turn = before.1[0] * now.1[1] - before.1[1] * now.1[0];
                    assert!(turn.abs() < 0.12, "{what} spins by {turn}");
                    last = Some((*now, speed));
                }
            }
        });
    }

    #[test]
    fn they_keep_clear_of_all_that_stands_in_the_yard() {
        each(|name, own, lorries| {
            let [_, high, kerbs] = Taken::new(own);
            for (which, film) in lorries.films().iter().enumerate() {
                for shape in film.looks.iter().flatten() {
                    let hit = high.under(shape);
                    assert!(
                        hit.is_none(),
                        "{name}: {which} runs into {hit:?} at {shape:?}"
                    );
                    let kerb = wheels(shape).iter().find_map(|w| kerbs.under(w));
                    assert!(kerb.is_none(), "{name}: {which} drives over {kerb:?}");
                }
            }
        });
    }
}
