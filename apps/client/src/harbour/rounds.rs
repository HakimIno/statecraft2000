//! Everyone who [calls](crate::calls) at the terminal of a harbour by road, on their
//! way over the quay: cars to a bay and out again, taxis and buses round the anchor.
//! Nothing here is stored from one moment to the next. The way that each errand takes
//! is worked out once. The [lorries](super::lorries) in the yard drive by the same
//! rules.
//!
//! All ways are drawn for traffic that keeps to the right. Where it keeps to the
//! left the same ways are driven the other way round.
use super::{
    Harbour, Part, RETURN, YARD,
    line::{Corner, Leg, Line, Pace},
};
use crate::{
    calls::{self, Errand, Gate, Side},
    camera::{Vec3, cross, normalize, scale},
    models::Model,
    roads::Plot,
    terrain,
    traffic::{Driven, Livery, ROAD_TOP, scramble, smooth},
    vehicles::Vehicle,
};
use std::f32::consts::FRAC_PI_2;

type V2 = [f32; 2];

/// Metres from the middle of the cell before the gate to where the street ends
/// and the ways of the harbour begin.
pub const GATE: f32 = 14.0;
/// A gate piece rises so much over its metres.
const RISE: f32 = 1.4;
const RAMP: V2 = [12.0, 20.0];
/// The top of the tar above the quay.
pub const TAR: f32 = 0.045;
/// How far the middle of a lane lies from that of the street, and of a way.
pub const STREET: f32 = 1.95;
const LANE: f32 = 1.25;
/// The same beside the hut at a barrier.
const HUT: f32 = 2.5;
/// And of those who pass the terminal, and who stop there.
const PASS: f32 = 3.0;
const KERB: f32 = 5.4;
/// How far before the way to the car park they come round the garden.
const ROUND: f32 = 12.4;
/// How far a car in a bay is from the middle of the lane.
const BAY: f32 = 5.15;
/// The radius with which a car turns into it.
const SWING: f32 = 4.75;
/// Before that it swings out to the other side so far from the middle of the lane.
const OUT: f32 = 1.2;
/// How far before the middle of the bay it begins to swing out, and how far after
/// that turn it is back in its lane.
const BEFORE: f32 = SWING + 6.4;
const AFTER: f32 = 5.4;
/// Metres before that turn to which it backs out again, so that its nose is clear,
/// and how many it backs in all.
const CLEAR: f32 = 1.7;
const BACKS: f32 = SWING * FRAC_PI_2 + (BAY + OUT - SWING) + CLEAR;
/// Seconds that a barrier takes to open or close, and that someone waits at it.
const LIFT: f32 = 1.3;
const WAIT: f32 = 1.4;

/// Where a gate lies along the shore.
pub fn middle(side: Side) -> f32 {
    match side {
        Side::Town => 0.0,
        Side::Yard => YARD,
    }
}

const CAR: Pace = Pace {
    cruise: 5.2,
    push: 1.7,
    brake: 2.2,
    side: 1.8,
};
pub const LORRY: Pace = Pace {
    cruise: 5.0,
    push: 1.2,
    brake: 1.7,
    side: 1.5,
};
pub const BACK: Pace = Pace { cruise: 1.9, ..CAR };

/// How those with an errand drive, and half of the length of the largest of them.
fn kind(errand: Errand) -> (Pace, f32) {
    match errand {
        Errand::Park => (CAR, 2.5),
        Errand::Drop => (LORRY, 6.1),
    }
}

/// A place for a car beside a lane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bay {
    /// Along the shore.
    pub u: f32,
    /// Where the middle of its lane lies.
    pub lane: f32,
    /// On which side of that it is.
    pub side: f32,
}

impl Bay {
    pub fn at(&self) -> V2 {
        [self.u, self.lane + self.side * BAY]
    }
}

/// The arm of a barrier: its hinge, and the way that it points when closed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arm {
    pub at: V2,
    pub way: V2,
}

/// A drive from one stop to the next.
#[derive(Clone, Debug, PartialEq)]
pub struct Stage {
    pub line: usize,
    pub leg: Leg,
    /// Seconds of rest after it.
    pub pause: f32,
    /// A barrier that has to be up when it begins, and the seconds until the
    /// vehicle is through.
    pub opens: Option<(usize, f32)>,
}

/// What someone does before a rest and after it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Round {
    pub come: Vec<Stage>,
    pub go: Vec<Stage>,
}

pub fn seconds(stages: &[Stage]) -> f32 {
    stages.iter().map(|s| s.leg.seconds() + s.pause).sum()
}

/// Where someone is: on which line, how far along, and whether the lights are on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub line: usize,
    pub along: f32,
    pub lit: bool,
}

impl Round {
    /// Where one is who began so many seconds ago and has so many left.
    pub fn place(&self, [since, left]: V2) -> Place {
        let on = |stages: &[Stage], mut into: f32| {
            let last = stages.len() - 1;
            for (k, stage) in stages.iter().enumerate() {
                let whole = stage.leg.seconds() + stage.pause;
                if into < whole || k == last {
                    return (stage.line, stage.leg.at(into));
                }
                into -= whole;
            }
            unreachable!("a round has stages")
        };
        let (come, go) = (seconds(&self.come), seconds(&self.go));
        let rests = since >= come && left > go;
        let (line, along) = if left < go {
            on(&self.go, go - left)
        } else {
            on(&self.come, since)
        };
        Place {
            line,
            along,
            lit: !rests,
        }
    }

    /// How far each barrier on the way stands open, from 0 to 1.
    pub fn opens(&self, [since, left]: V2) -> impl Iterator<Item = (usize, f32)> {
        let go = seconds(&self.go);
        let open = |stages: &[Stage], now: f32| {
            let mut from = 0.0;
            let mut out = Vec::new();
            for stage in stages {
                if let Some((arm, through)) = stage.opens {
                    let into = now - from;
                    let up = smooth((into + LIFT) / LIFT);
                    out.push((arm, up * smooth((through + LIFT - into) / LIFT)));
                }
                from += stage.leg.seconds() + stage.pause;
            }
            out
        };
        let mut out = open(&self.come, since);
        out.extend(open(&self.go, go - left));
        out.into_iter()
    }
}

/// The streets that meet at the gate: how far their lanes lie from the middle for
/// those who come and those who go. Without one they appear or vanish there.
pub type Streets = [Option<f32>; 2];

/// The ground behind one gate: what vehicles drive on there, and the lines that they
/// follow.
#[derive(Clone, Debug, PartialEq)]
pub struct Floor {
    /// Where the gate lies along the shore.
    middle: f32,
    pub left: bool,
    pub plot: Plot,
    pub deck: f32,
    pub streets: Streets,
    pub lines: Vec<Line>,
    pub arms: Vec<Arm>,
}

impl Floor {
    pub fn new(own: &Harbour, side: Side, streets: Streets, arms: Vec<Arm>) -> Self {
        Self {
            middle: middle(side),
            left: own.country.keeps_left(),
            plot: own.plot(),
            deck: own.deck(),
            streets,
            lines: Vec::new(),
            arms,
        }
    }

    /// Another line, and its number.
    pub fn follow(&mut self, line: Line) -> usize {
        self.lines.push(line);
        self.lines.len() - 1
    }

    /// The stages along a line, with a stop at every barrier.
    pub fn drive(
        &self,
        line: usize,
        [from, to]: V2,
        ends: V2,
        (pace, half): (Pace, f32),
    ) -> Vec<Stage> {
        let own = &self.lines[line];
        let mut stops: Vec<(f32, usize)> = Vec::new();
        for (k, arm) in self.arms.iter().enumerate() {
            let meets = own.find(from, |at| {
                let off = [at[0] - arm.at[0], at[1] - arm.at[1]];
                let along = off[0] * arm.way[0] + off[1] * arm.way[1];
                let across = off[0] * arm.way[1] - off[1] * arm.way[0];
                across.abs() < 0.2 && (0.5..4.3).contains(&along)
            });
            stops.extend(meets.filter(|&s| s < to).map(|s| (s - half - 0.8, k)));
        }
        stops.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut out: Vec<Stage> = Vec::new();
        let (mut at, mut speed, mut opens) = (from, ends[0], None);
        for (stop, arm) in stops
            .into_iter()
            .map(|(s, k)| (s, Some(k)))
            .chain([(to, None)])
        {
            let last = arm.is_none();
            let end = if last { ends[1] } else { 0.0 };
            let leg = Leg::new(own, [at, stop], [speed, end], pace);
            let past = leg.after(2.0 * half + 1.2);
            out.push(Stage {
                line,
                pause: if last { 0.0 } else { WAIT },
                opens: opens.map(|arm| (arm, past)),
                leg,
            });
            (at, speed, opens) = (stop, 0.0, arm);
        }
        out
    }

    /// The least and the greatest corner of all around a place on the quay.
    pub fn bounds(&self, u: f32) -> (Vec3, Vec3) {
        const REACH: f32 = 80.0;
        let [x, z] = self.plot.place([u, 55.0]);
        (
            [x - REACH, self.deck - 4.0, z - REACH],
            [x + REACH, self.deck + 6.0, z + REACH],
        )
    }

    /// The lanes of a wide street lie farther out than those behind the gate, so
    /// everyone changes over on the ramp.
    fn on_ramp(&self, [u, v]: V2) -> V2 {
        let off = u - self.middle;
        let comes = (off < 0.0) != self.left;
        let lane = self.streets[usize::from(!comes)].map_or(STREET, f32::abs);
        let still = 1.0 - smooth((v - RAMP[0] - 2.0) / 9.0);
        [u + (lane - STREET) * still * off.signum(), v]
    }

    /// How high the way lies.
    fn height(&self, [u, v]: V2) -> f32 {
        let top = self.deck + TAR;
        if v >= RAMP[1] {
            return top;
        }
        let slope = top - RISE * (RAMP[1] - v) / (RAMP[1] - RAMP[0]);
        let [x, z] = self.plot.place([u, v]);
        slope.max(terrain::height(x, z) + ROAD_TOP)
    }

    /// A direction on the quay as one on the map.
    fn way(&self, [u, v]: V2) -> V2 {
        let (s, c) = self.plot.turn.sin_cos();
        [u * c + v * s, v * c - u * s]
    }

    /// Someone whose axles stand on a line.
    pub fn driven(&self, (vehicle, livery): (Vehicle, Livery), place: Place, half: f32) -> Driven {
        let line = &self.lines[place.line];
        let reach = half * 0.55;
        let [a, b] = [reach, -reach].map(|by| self.on_ramp(line.point(place.along + by)));
        let at = [0, 1].map(|k| (a[k] + b[k]) / 2.0);
        let ends = [a, b].map(|p| self.height(p));
        let [x, z] = self.way([a[0] - b[0], a[1] - b[1]]);
        let forward = normalize([x, ends[0] - ends[1], z]);
        // Without a street it grows and shrinks at the gate.
        let long = line.long();
        let gaps = [place.along, long - place.along].into_iter();
        let fades = gaps.zip([at[1] < GATE + 12.0; 2]).zip(self.streets);
        let size = fades.map(|((gap, near), street)| match street {
            None if near => smooth(gap / 6.4),
            _ => 1.0,
        });
        let [x, z] = self.plot.place(at);
        Driven {
            vehicle,
            livery,
            position: [x, (ends[0] + ends[1]) / 2.0, z],
            forward,
            up: normalize(cross(forward, [forward[2], 0.0, -forward[0]])),
            size: size.product(),
        }
    }

    /// The arms of the barriers, each open so far from 0 to 1.
    pub fn barriers(&self, open: &[f32]) -> impl Iterator<Item = (Driven, bool)> {
        let arms = self.arms.iter().zip(open);
        arms.map(|(arm, open)| (self.arm(arm, *open), false))
    }

    fn arm(&self, arm: &Arm, open: f32) -> Driven {
        let (s, c) = (0.03 + open * 1.4).sin_cos();
        let [x, z] = self.plot.place(arm.at);
        let [across, along] = self.way(arm.way);
        Driven {
            vehicle: Vehicle::BarrierArm,
            livery: Livery {
                paint: 0xc4302b,
                band: 0xf1f0eb,
            },
            position: [x, self.deck + 1.0, z],
            forward: [across * c, s, along * c],
            up: scale([across * s, -c, along * s], -1.0),
            size: 1.0,
        }
    }
}

/// Everyone who calls at the terminal, at any moment.
#[derive(Clone, Debug, PartialEq)]
pub struct Rounds {
    gate: Gate,
    floor: Floor,
    /// One for each place in the timetable.
    rounds: Vec<Round>,
}

/// The ways over the quay of one depth.
struct Ways {
    left: bool,
    /// The middles of the ways by the loop and before it.
    lanes: V2,
}

impl Ways {
    fn new(own: &Harbour) -> Self {
        Self {
            left: own.country.keeps_left(),
            lanes: own.lanes(),
        }
    }

    /// A way, given for those who keep to the right.
    fn driven(&self, mut corners: Vec<Corner>) -> Vec<Corner> {
        if self.left {
            corners.reverse();
        }
        corners
    }

    /// Past the bays and back to the street.
    fn park(&self) -> Vec<Corner> {
        let [v, before] = self.lanes;
        let mut way = vec![(-STREET, GATE, 0.0), (-STREET, before - LANE, 4.0)];
        // Beside the hut a lane lies farther out.
        let hut = |lane: f32, s: f32| {
            [
                (-22.1, lane + s * LANE, 8.0),
                (-25.7, lane + s * HUT, 8.0),
                (-29.5, lane + s * HUT, 8.0),
                (-33.2, lane + s * LANE, 6.0),
            ]
        };
        way.extend(hut(before, -1.0));
        way.extend([
            (RETURN - 1.7, before - LANE, 4.2),
            (RETURN - 1.7, v + LANE, 4.2),
        ]);
        way.extend(hut(v, 1.0).into_iter().rev());
        way.extend([
            (-13.5, v + LANE, 8.0),
            (-8.5, v + PASS, 8.0),
            (13.0, v + PASS, 5.5),
            (13.0, v - ROUND, 5.5),
            (STREET, v - ROUND, 4.0),
            (STREET, GATE, 0.0),
        ]);
        self.driven(way)
    }

    /// Round the garden with the anchor, along the kerb of the terminal.
    fn drop(&self) -> Vec<Corner> {
        let v = self.lanes[0];
        let half = [
            (STREET, GATE, 0.0),
            (STREET, v - ROUND, 5.0),
            (13.0, v - ROUND, 6.0),
            (13.0, v + KERB, 8.0),
        ];
        let come = half.into_iter().map(|(u, v, r)| (-u, v, r));
        self.driven(come.chain(half.into_iter().rev()).collect())
    }

    /// Which way along the shore cars drive past a bay.
    fn past(&self, bay: &Bay) -> f32 {
        if (bay.lane == self.lanes[0]) == self.left {
            -1.0
        } else {
            1.0
        }
    }

    /// The first corner of the straight part of the way beside a bay. `None` where
    /// there is too little room to turn into the bay from there and to drive on.
    fn beside(&self, main: &[Corner], bay: &Bay) -> Option<usize> {
        let way = self.past(bay);
        let k = main.windows(2).position(|two| {
            let along = two[0].1 == two[1].1 && (two[1].0 - two[0].0) * way > 20.0;
            let far = two[0].0.min(two[1].0) < RETURN;
            along && far && (two[0].1 - bay.lane).abs() < 2.0
        })?;
        // A car has to be straight again before it turns, and the bends at the end of
        // the car park take up more of the way.
        let needs = |corner: Corner| if corner.0 < RETURN { 5.6 } else { 3.0 };
        let (from, to) = (main[k], main[k + 1]);
        let before = (bay.u - from.0) * way - BEFORE;
        let behind = (to.0 - bay.u) * way + SWING - AFTER;
        (before >= needs(from) && behind >= needs(to)).then_some(k)
    }

    /// From the way past the bays into one of them, and from there on along the way.
    /// A car swings out, turns in nose first, backs out the way it came and goes on.
    fn bay(&self, main: &[Corner], bay: &Bay) -> Option<[Line; 2]> {
        let k = self.beside(main, bay)?;
        let (way, straight) = (self.past(bay), main[k].1);
        let out = bay.lane - bay.side * OUT;
        let u = |back: f32| bay.u - way * back;
        let mut into = main[..=k].to_vec();
        into.extend([
            (u(BEFORE), straight, 4.0),
            (u(BEFORE - 4.0), out, 4.0),
            (bay.u, out, SWING),
            (bay.u, bay.at()[1], 0.0),
        ]);
        let into = Line::through(&into);
        let mut on = vec![
            (u(SWING + CLEAR), out, 0.0),
            (u(SWING - 0.9), out, 4.0),
            (u(SWING - AFTER), straight, 4.0),
        ];
        on.extend_from_slice(&main[k + 1..]);
        let back = into.long() - BACKS;
        let on = into.part(back - 2.0, back).then(&Line::through(&on));
        Some([into, on])
    }
}

/// All bays of a harbour but those kept free for wheelchairs.
fn bays(own: &Harbour) -> impl Iterator<Item = Bay> {
    let parts = own
        .ways()
        .into_iter()
        .filter(|p| p.model == Model::HarbourBays);
    parts.flat_map(
        |Part {
             at: [u, lane],
             turn,
             ..
         }| {
            let s = if turn == 0.0 { 1.0 } else { -1.0 };
            // As the model has them: a tree stands at one end of each row.
            let all = (0..5).flat_map(|k| [(k, 1.0, -8.0), (k, -1.0, -4.5)]);
            let all = all.filter(|&(k, side, _)| (k, side) != (4, 1.0));
            all.map(move |(k, side, first)| Bay {
                u: u + s * (first + (k as f32 + 0.5) * 2.5),
                lane,
                side: -side * s,
            })
        },
    )
}

/// The bays where nobody comes or goes, and who has left a car there.
pub fn left(own: &Harbour) -> Vec<(Bay, u32)> {
    let mix = own.gate(Side::Town).plan().mix;
    let taken = taken(own, &Ways::new(own), mix);
    let free = bays(own).zip(0..);
    free.filter(|(bay, k)| !taken.contains(bay) && k % 5 != 3)
        .collect()
}

/// The bays where cars come and go, in the order in which they do.
fn taken(own: &Harbour, ways: &Ways, mix: u64) -> Vec<Bay> {
    let main = ways.park();
    let fits = bays(own).filter(|b| ways.beside(&main, b).is_some());
    let mut all: Vec<(u64, Bay)> = (0..).zip(fits).collect();
    all.sort_by_key(|&(k, _)| scramble(mix << 8 | k));
    let cars = calls::ERRANDS.iter().filter(|&&e| e == Errand::Park);
    all.truncate(cars.count());
    all.into_iter().map(|(_, bay)| bay).collect()
}

impl Rounds {
    pub fn new(own: &Harbour, streets: Streets) -> Self {
        Self::mixed(own, streets, own.gate(Side::Town).plan().mix)
    }

    /// With the bays in another order, for the search in the tests.
    fn mixed(own: &Harbour, streets: Streets, mix: u64) -> Self {
        let ways = Ways::new(own);
        // As the models have their posts.
        let huts = own.ways().into_iter();
        let huts = huts.filter(|p| p.model == Model::HarbourPass);
        let arms = huts.flat_map(|Part { at: [u, v], .. }| {
            [-1.0, 1.0].map(|k| Arm {
                at: [u - 1.75 * k, v - 0.45 * k],
                way: [0.0, -k],
            })
        });
        let mut floor = Floor::new(own, Side::Town, streets, arms.collect());
        let gate = calls::AT_GATE as f32;
        // Whoever lets people out stops at the kerb, on the way itself.
        let drop = {
            let kerb = [0.0, ways.lanes[0] + KERB];
            let line = Line::through(&ways.drop());
            let near = |p: V2| (p[0] - kerb[0]).hypot(p[1] - kerb[1]) < 0.3;
            let s = line.find(0.0, near).expect("the way passes its stop");
            let long = line.long();
            let line = floor.follow(line);
            Round {
                come: floor.drive(line, [0.0, s], [gate, 0.0], kind(Errand::Drop)),
                go: floor.drive(line, [s, long], [0.0, gate], kind(Errand::Drop)),
            }
        };
        let park = |floor: &mut Floor, main: &[Corner], bay: &Bay| {
            let [into, on] = ways.bay(main, bay).expect("a car reaches the bay");
            let (long, whole) = (into.long(), on.long());
            let (into, on) = (floor.follow(into), floor.follow(on));
            let mut go = vec![Stage {
                line: into,
                leg: Leg::new(&floor.lines[into], [long, long - BACKS], [0.0, 0.0], BACK),
                pause: 0.5,
                opens: None,
            }];
            go.extend(floor.drive(on, [2.0, whole], [0.0, gate], kind(Errand::Park)));
            Round {
                come: floor.drive(into, [0.0, long], [gate, 0.0], kind(Errand::Park)),
                go,
            }
        };
        let (main, taken) = (ways.park(), taken(own, &ways, mix));
        let mut bays = taken.iter();
        let one = |errand: &Errand| match errand {
            Errand::Park => {
                let bay = bays.next().expect("a bay for each car");
                park(&mut floor, &main, bay)
            }
            Errand::Drop => drop.clone(),
        };
        let rounds = calls::ERRANDS.iter().map(one).collect();
        Self {
            gate: own.gate(Side::Town),
            floor,
            rounds,
        }
    }

    pub fn gate(&self) -> Gate {
        self.gate
    }

    /// The least and the greatest corner of all that they can reach.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        self.floor.bounds(-40.0)
    }

    /// Everyone on the quay and whether they have their lights on, and the arms of
    /// the barriers.
    pub fn at(&self, clock: f32, nose: impl Fn(Vehicle) -> f32) -> Vec<(Driven, bool)> {
        let mut open = vec![0.0_f32; self.floor.arms.len()];
        let mut out = Vec::new();
        for call in self.gate.inside(clock) {
            let Some(who) = self.gate.caller(call.number) else {
                continue;
            };
            let round = &self.rounds[call.place];
            let stay = [call.since as f32, call.left as f32];
            for (arm, up) in round.opens(stay) {
                open[arm] = open[arm].max(up);
            }
            let place = round.place(stay);
            let driven = self.floor.driven(who, place, nose(who.0));
            if driven.size > 0.05 {
                out.push((driven, place.lit));
            }
        }
        out.extend(self.floor.barriers(&open));
        out
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::{
        calls::{DAY, comes},
        harbour::tests::every_kind,
        models::CATALOG,
    };

    pub const STREETS: Streets = [Some(STREET); 2];
    /// The least seconds between two at the gate. Any less, and two could be on one
    /// piece of road.
    const APART: f64 = 4.15;
    /// Seconds between two looks.
    pub const LOOK: f32 = 0.1;

    /// A thing seen from above: its middle, the way it looks, and half of its
    /// length and width.
    pub type Shape = (V2, V2, V2);

    fn corners(&(at, way, half): &Shape) -> [V2; 4] {
        [(1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)].map(|(a, b)| {
            let (a, b) = (a * half[0], b * half[1]);
            [
                at[0] + way[0] * a - way[1] * b,
                at[1] + way[1] * a + way[0] * b,
            ]
        })
    }

    /// How many metres lie between two of them, or less than that. Below zero they
    /// reach into each other.
    pub fn apart(a: &Shape, b: &Shape) -> f32 {
        let far = (a.0[0] - b.0[0]).hypot(a.0[1] - b.0[1]);
        let near = far - a.2[0].hypot(a.2[1]) - b.2[0].hypot(b.2[1]);
        if near > 0.5 {
            return near;
        }
        let (p, q) = (corners(a), corners(b));
        let axes = [a.1, [-a.1[1], a.1[0]], b.1, [-b.1[1], b.1[0]]];
        let gap = axes.into_iter().map(|axis| {
            let on = |all: &[V2; 4]| {
                let all = all.map(|c| c[0] * axis[0] + c[1] * axis[1]);
                let least = all.into_iter().fold(f32::MAX, f32::min);
                (least, all.into_iter().fold(f32::MIN, f32::max))
            };
            let (a, b) = (on(&p), on(&q));
            (a.0 - b.1).max(b.0 - a.1)
        });
        gap.fold(f32::MIN, f32::max)
    }

    impl Floor {
        /// Someone so large who stands on a line.
        pub fn shape(&self, place: Place, half: V2) -> Shape {
            let (at, way) = self.lines[place.line].stand(place.along, half[0] * 0.55);
            (at, way, half)
        }
    }

    impl Rounds {
        /// The largest that may come for an errand, where one with this place is.
        fn shape(&self, place: usize, stay: V2) -> Shape {
            let errand = calls::ERRANDS[place];
            let wide = match errand {
                Errand::Park => 0.93,
                Errand::Drop => 1.27,
            };
            let place = self.rounds[place].place(stay);
            self.floor.shape(place, [kind(errand).1, wide])
        }
    }

    /// All that one place does, look by look from coming on and until leaving.
    struct Film {
        come: Vec<Shape>,
        go: Vec<Shape>,
    }

    impl Film {
        fn new(rounds: &Rounds, place: usize) -> Self {
            let round = &rounds.rounds[place];
            let film = |stages: &[Stage], back: bool| {
                let count = (seconds(stages) / LOOK).ceil() as usize + 1;
                let looks = (0..count).map(|k| {
                    let now = k as f32 * LOOK;
                    let stay = if back { [1e4, now] } else { [now, 1e4] };
                    rounds.shape(place, stay)
                });
                looks.collect()
            };
            Self {
                come: film(&round.come, false),
                go: film(&round.go, true),
            }
        }

        fn all(rounds: &Rounds) -> Vec<Self> {
            let count = rounds.rounds.len();
            (0..count).map(|k| Self::new(rounds, k)).collect()
        }

        /// Seconds on the way.
        fn busy(&self) -> f32 {
            (self.come.len() + self.go.len()) as f32 * LOOK
        }

        fn at(&self, since: f32, stay: f32) -> &Shape {
            let [left, come] = [stay - since, since].map(|s| (s / LOOK).round() as usize);
            let rest = self.come.len() - 1;
            self.go.get(left).unwrap_or(&self.come[come.min(rest)])
        }
    }

    /// Whether two places stay farther than this from each other with these stays,
    /// and else when they do not. The second one is so many seconds early.
    fn clear(
        films: &[Film],
        [a, b]: [usize; 2],
        stays: V2,
        (room, early): (f32, f32),
    ) -> Result<(), f32> {
        let day = DAY as f32;
        let ahead = (comes(a) - comes(b)) as f32 + early;
        for k in 0..(stays[0] / LOOK).round() as usize {
            let since = k as f32 * LOOK;
            let other = (since + ahead).rem_euclid(day);
            if other < stays[1] {
                let [x, y] = [films[a].at(since, stays[0]), films[b].at(other, stays[1])];
                if apart(x, y) < room {
                    return Err(since);
                }
            }
        }
        Ok(())
    }

    /// Every harbour that there may be, with a name.
    fn every_one() -> impl Iterator<Item = (Harbour, String)> {
        let named = |own: Harbour| (own, format!("{} {:?}", own.lies.depth, own.country));
        every_kind().into_iter().map(named)
    }

    #[test]
    fn nobody_meets_anybody() {
        for (own, name) in every_one() {
            let rounds = Rounds::new(&own, STREETS);
            let films = Film::all(&rounds);
            let stays = own.gate(Side::Town).plan().stays;
            for (a, film) in films.iter().enumerate() {
                let rest = stays[a] as f32 - film.busy();
                assert!(rest > 3.0, "{name}: {a} stays for {rest} s");
                for b in 0..a {
                    let leaves = [a, b].map(|k| comes(k) + stays[k]);
                    let gap = (leaves[0] - leaves[1]).rem_euclid(DAY);
                    assert!(gap.min(DAY - gap) > 4.1, "{name}: {a} and {b} leave as one");
                    let both = [stays[a], stays[b]].map(|s| s as f32);
                    let met = clear(&films, [a, b], both, (0.05, 0.0));
                    assert_eq!(met, Ok(()), "{name}: {a} meets {b}");
                }
            }
        }
    }

    #[test]
    fn everyone_drives_without_a_jump_and_passes_the_gate_at_its_speed() {
        for (own, name) in every_one() {
            let rounds = Rounds::new(&own, STREETS);
            for (place, film) in Film::all(&rounds).iter().enumerate() {
                let stay = film.busy() + 6.0;
                let name = format!("{name} {place}");
                let mut last = film.at(0.0, stay);
                let mut pace = calls::AT_GATE as f32;
                for k in 1..(stay / LOOK) as usize {
                    let now = film.at(k as f32 * LOOK, stay);
                    let step = [now.0[0] - last.0[0], now.0[1] - last.0[1]];
                    // Both axles stand on the way, so the middle cuts its corners.
                    let speed = step[0].hypot(step[1]) / LOOK;
                    let jump = (speed - pace).abs();
                    assert!(jump < 0.75, "{name}: {pace} to {speed} at {now:?}");
                    let turn = last.1[0] * now.1[1] - last.1[1] * now.1[0];
                    assert!(turn.abs() < 0.12, "{name} spins by {turn} at {now:?}");
                    (last, pace) = (now, speed);
                }
                let gate = calls::AT_GATE as f32;
                assert!((pace - gate).abs() < 0.35, "{name} leaves at {pace}");
                let ends = [film.at(0.0, stay), last].map(|shape| shape.0);
                for (end, lane) in ends.into_iter().zip([-STREET, STREET]) {
                    let lane = if rounds.floor.left { -lane } else { lane };
                    let off = (end[0] - lane).hypot(end[1] - GATE);
                    assert!(off < 1.2, "{name} is at {end:?} in the gate");
                }
            }
        }
    }

    /// Heights above the tar in which a car, a lorry and a wheel run into something.
    const BANDS: [V2; 3] = [[0.32, 2.6], [0.32, 3.9], [0.08, 0.6]];
    /// What there is in each of them.
    type Solid = [Vec<V2>; 3];

    /// Where a model that stands so high above the tar has something in each band.
    fn solid(model: Model, above: f32) -> Solid {
        const NEAR: f32 = 0.12;
        let catalog = CATALOG.as_ref().expect("the models load");
        let mut all = [(); 3].map(|()| std::collections::HashSet::new());
        for mesh in &catalog.design(model).meshes {
            let corner = |k: u16| {
                let [x, y, z] = mesh.vertices[usize::from(k)].position;
                [x, above + mesh.rise + y, z]
            };
            let sides = mesh.indices.as_chunks::<3>().0.iter().flat_map(|t| {
                let [a, b, c] = t.map(corner);
                [[a, b], [b, c], [c, a]]
            });
            let near = |[a, b]: &[Vec3; 2]| a[1].max(b[1]) > 0.08 && a[1].min(b[1]) < 3.9;
            for [a, b] in sides.filter(near) {
                let far = (0..3).map(|i| (a[i] - b[i]).abs()).fold(0.0, f32::max);
                let count = (far / NEAR).ceil().max(1.0) as u32;
                for k in 0..=count {
                    let at = k as f32 / count as f32;
                    let [x, up, z] = [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * at);
                    for (band, all) in BANDS.iter().zip(&mut all) {
                        if (band[0]..band[1]).contains(&up) {
                            all.insert([x, z].map(|m| (m / NEAR).round() as i32));
                        }
                    }
                }
            }
        }
        all.map(|all| {
            all.into_iter()
                .map(|p| p.map(|m| m as f32 * NEAR))
                .collect()
        })
    }

    /// Places on a quay where something stands, by squares of so many metres.
    #[derive(Default)]
    pub struct Taken(std::collections::HashMap<(i32, i32), Vec<V2>>);

    impl Taken {
        const SIDE: f32 = 4.0;

        /// One for each band.
        pub fn new(own: &Harbour) -> [Self; 3] {
            let mut out: [Self; 3] = Default::default();
            let mut known: Vec<((Model, f32), Solid)> = Vec::new();
            for part in own.stands() {
                let kind = (part.model, part.y - own.deck() - TAR);
                let k = known.iter().position(|(k, _)| *k == kind);
                let k = k.unwrap_or_else(|| {
                    known.push((kind, solid(kind.0, kind.1)));
                    known.len() - 1
                });
                let (s, c) = part.turn.sin_cos();
                for (out, points) in out.iter_mut().zip(&known[k].1) {
                    for [x, z] in points {
                        let [u, v] = part.at;
                        let at = [u + x * c + z * s, v + z * c - x * s];
                        out.0.entry(Self::square(at)).or_default().push(at);
                    }
                }
            }
            out
        }

        fn square(at: V2) -> (i32, i32) {
            let [u, v] = at.map(|m| (m / Self::SIDE).floor() as i32);
            (u, v)
        }

        /// Something that a vehicle reaches into.
        pub fn under(&self, &(at, way, half): &Shape) -> Option<V2> {
            let far = half[0].hypot(half[1]);
            let (low, high) = (at.map(|m| m - far), at.map(|m| m + far));
            let (low, high) = (Self::square(low), Self::square(high));
            let squares = (low.0..=high.0).flat_map(|u| (low.1..=high.1).map(move |v| (u, v)));
            let mut all = squares.filter_map(|k| self.0.get(&k)).flatten().copied();
            all.find(|p| {
                let off = [p[0] - at[0], p[1] - at[1]];
                let ahead = off[0] * way[0] + off[1] * way[1];
                let aside = off[1] * way[0] - off[0] * way[1];
                ahead.abs() < half[0] && aside.abs() < half[1]
            })
        }
    }

    pub fn wheels(&(at, way, half): &Shape) -> [Shape; 4] {
        let axles = (at, way, [half[0] * 0.55, half[1] - 0.15]);
        corners(&axles).map(|at| (at, way, [0.2, 0.1]))
    }

    #[test]
    fn they_keep_clear_of_all_that_stands_there() {
        let check = |own: Harbour| {
            let [low, high, kerbs] = Taken::new(&own);
            let cars = left(&own).into_iter().map(|(bay, _)| {
                let shape: Shape = (bay.at(), [0.0, 1.0], [2.54, 0.93]);
                shape
            });
            let cars: Vec<Shape> = cars.collect();
            let mut out = Vec::new();
            let films = Film::all(&Rounds::new(&own, STREETS));
            for (film, errand) in films.iter().zip(calls::ERRANDS) {
                let tall = if errand == Errand::Park { &low } else { &high };
                let hits = |shape: &Shape| {
                    let kerb = || wheels(shape).iter().find_map(|w| kerbs.under(w));
                    let car = || cars.iter().find(|car| apart(shape, car) < 0.0);
                    let thing = tall.under(shape).map(|at| ("runs into", at));
                    let thing = thing.or_else(|| kerb().map(|at| ("drives over", at)));
                    thing.or_else(|| car().map(|car| ("touches the car", car.0)))
                };
                let mut looks = film.come.iter().chain(&film.go);
                if let Some((shape, hit)) = looks.find_map(|s| hits(s).map(|hit| (s, hit))) {
                    let (depth, country) = (own.lies.depth, own.country);
                    let what = format!("{depth} {country:?} {errand:?} {shape:?} {hit:?}");
                    if !out.contains(&what) {
                        out.push(what);
                    }
                }
            }
            out
        };
        let all = std::thread::scope(|scope| {
            let all = every_kind().into_iter();
            let all: Vec<_> = all.map(|own| scope.spawn(move || check(own))).collect();
            let all = all.into_iter().flat_map(|one| one.join().unwrap());
            all.collect::<Vec<_>>()
        });
        assert!(all.is_empty(), "{all:#?}");
    }

    /// Print plans with which nobody meets anybody, for every harbour there is.
    #[test]
    #[ignore = "a search for the plans in `calls`, to be run when the ways change"]
    fn search_for_plans() {
        let found = std::thread::scope(|scope| {
            let all = every_one().map(|(own, name)| {
                scope.spawn(move || {
                    let begun = std::time::Instant::now();
                    let mut mixes = (0..99).take_while(|_| begun.elapsed().as_secs() < 40);
                    let found = mixes.find_map(|mix| {
                        let rounds = Rounds::mixed(&own, STREETS, mix);
                        search(&rounds).map(|stays| (mix, stays))
                    });
                    match found {
                        Some((mix, stays)) => {
                            format!("Plan {{ mix: {mix}, stays: &{stays:?} }}, // {name}")
                        }
                        None => format!("nothing for {name}"),
                    }
                })
            });
            let all: Vec<_> = all.collect();
            let all = all.into_iter().map(|one| one.join().unwrap());
            all.collect::<Vec<_>>()
        });
        println!("{}", found.join("\n"));
    }

    /// Begins with any stays, and as long as some do not go together gives one of
    /// those another stay that goes with more of the rest.
    fn search(rounds: &Rounds) -> Option<Vec<f32>> {
        const MOST: usize = 63;
        /// A bay is free for a while before the next one comes.
        const FREE: f32 = 7.0;
        let films = Film::all(rounds);
        let count = films.len();
        let choices: Vec<Vec<f32>> = films
            .iter()
            .zip(calls::ERRANDS)
            .map(|(film, errand)| {
                let rest = match errand {
                    Errand::Park => 10.0,
                    Errand::Drop => 5.0,
                };
                let all = (0..MOST).map(|n| film.busy() + rest + n as f32 * 0.5);
                all.filter(|s| *s < DAY as f32 - FREE).collect()
            })
            .collect();
        // For each choice of one the choices of another that go with it.
        let leaves = |k: usize, stay: f32| comes(k) + f64::from(stay);
        let mut fits = vec![vec![[0_u64; MOST]; count]; count];
        for (a, b) in (0..count).flat_map(|a| (0..a).map(move |b| (a, b))) {
            for (i, &x) in choices[a].iter().enumerate() {
                for (j, &y) in choices[b].iter().enumerate() {
                    let gap = (leaves(a, x) - leaves(b, y)).rem_euclid(DAY);
                    let gate = gap.min(DAY - gap) >= APART;
                    let near = |early| {
                        let room = (0.08, early);
                        clear(&films, [a, b], [x, y], room).is_ok()
                    };
                    if gate && [-0.2, 0.0, 0.2].into_iter().all(near) {
                        fits[a][b][i] |= 1 << j;
                        fits[b][a][j] |= 1 << i;
                    }
                }
            }
        }
        let mut dice = 0;
        let mut dice = |sides: usize| {
            dice += 1;
            scramble(dice) as usize % sides
        };
        let mut chosen: Vec<usize> = choices.iter().map(|c| dice(c.len())).collect();
        for _ in 0..200_000 {
            let against = |k: usize, i: usize| {
                let others = (0..count).filter(|&o| o != k);
                others
                    .filter(|&o| fits[k][o][i] >> chosen[o] & 1 == 0)
                    .count()
            };
            let bad = (0..count).filter(|&k| against(k, chosen[k]) > 0);
            let bad: Vec<usize> = bad.collect();
            if bad.is_empty() {
                let round = |s: f32| (s * 10.0).round() / 10.0;
                let stays = choices.iter().zip(&chosen).map(|(c, &i)| round(c[i]));
                return Some(stays.collect());
            }
            let k = bad[dice(bad.len())];
            let own = choices[k].len();
            chosen[k] = if dice(20) == 0 {
                dice(own)
            } else {
                let first = dice(own);
                let all = (0..own).map(|i| (first + i) % own);
                all.min_by_key(|&i| against(k, i))
                    .expect("there are choices")
            };
        }
        None
    }
}
