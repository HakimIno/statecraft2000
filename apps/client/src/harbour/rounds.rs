//! Everyone who [calls](crate::calls) at a harbour by road, on their way over the
//! quay: cars to a bay and out again, taxis and buses round the anchor before the
//! terminal, and lorries through the yard and under the cranes. Nothing here is
//! stored from one moment to the next. The way that each errand takes is worked out
//! once.
//!
//! All ways are drawn for traffic that keeps to the right. Where it keeps to the
//! left the same ways are driven the other way round.
use super::{
    Cargo, Harbour, Part, RETURN, YARD,
    crane::{self, Crane},
    line::{Corner, Leg, Line, Pace},
};
use crate::{
    calls::{self, Call, Errand, Gate, Side},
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
const STREET: f32 = 1.95;
const LANE: f32 = 1.25;
/// The same beside the hut at a barrier, and beside that of the yard.
const HUT: f32 = 2.5;
const SCALE: f32 = 3.3;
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
/// How far from the middle of the yard the lorries come up to the cranes and go
/// back, on either side, and how far out the lane behind their gate lies.
pub const SIDE: f32 = 23.0;
pub const CROSS: f32 = 38.0;
/// Metres from the edge of the quay to the two lanes under the cranes. The first
/// lies right under their hooks.
pub const UNDER: V2 = [7.6, 11.1];
/// How far the middle of a container is behind that of its lorry.
pub const LOAD: f32 = 1.16;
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
const LORRY: Pace = Pace {
    cruise: 5.0,
    push: 1.2,
    brake: 1.7,
    side: 1.5,
};
const BACK: Pace = Pace { cruise: 1.9, ..CAR };

/// Half of the length of the largest that come for an errand.
fn half(errand: Errand) -> f32 {
    match errand {
        Errand::Park => 2.5,
        Errand::Haul => 4.3,
        Errand::Drop => 6.1,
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
struct Arm {
    at: V2,
    way: V2,
}

/// A drive from one stop to the next.
#[derive(Clone, Debug, PartialEq)]
struct Stage {
    line: usize,
    leg: Leg,
    /// Seconds of rest after it.
    pause: f32,
    /// A barrier that has to be up when it begins, and the seconds until the
    /// vehicle is through.
    opens: Option<(usize, f32)>,
}

/// What one with an errand does between the gate and the gate.
#[derive(Clone, Debug, Default, PartialEq)]
struct Round {
    come: Vec<Stage>,
    go: Vec<Stage>,
}

fn seconds(stages: &[Stage]) -> f32 {
    stages.iter().map(|s| s.leg.seconds() + s.pause).sum()
}

/// Where someone is: on which line, how far along, and whether the lights are on.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    line: usize,
    along: f32,
    lit: bool,
}

impl Round {
    fn place(&self, call: &Call) -> Place {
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
        let (since, left) = (call.since as f32, call.left as f32);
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
    fn opens(&self, call: &Call) -> impl Iterator<Item = (usize, f32)> {
        let (since, left) = (call.since as f32, call.left as f32);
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

/// Everyone behind one gate at any moment.
#[derive(Clone, Debug, PartialEq)]
pub struct Rounds {
    gate: Gate,
    left: bool,
    plot: Plot,
    deck: f32,
    streets: Streets,
    lines: Vec<Line>,
    /// One for each place in the timetable.
    rounds: Vec<Round>,
    arms: Vec<Arm>,
    crane: Option<Crane>,
}

/// The ways over the quay of one depth.
struct Ways {
    left: bool,
    /// The middles of the ways by the loop and before it, and the edge of the quay.
    lanes: V2,
    edge: f32,
    arms: Vec<Arm>,
}

impl Ways {
    fn new(own: &Harbour, side: Side) -> Self {
        let huts = own.ways().into_iter();
        let huts = huts.filter(|p| p.model == Model::HarbourPass);
        // As the models have their posts.
        let arms = match side {
            Side::Town => huts
                .flat_map(|Part { at: [u, v], .. }| {
                    [-1.0, 1.0].map(|k| Arm {
                        at: [u - 1.75 * k, v - 0.45 * k],
                        way: [0.0, -k],
                    })
                })
                .collect(),
            Side::Yard => [-1.0, 1.0]
                .map(|k| Arm {
                    at: [YARD + 0.65 * k, 28.0 + 1.8 * k],
                    way: [k, 0.0],
                })
                .to_vec(),
        };
        Self {
            left: own.country.keeps_left(),
            lanes: own.lanes(),
            edge: own.edge(),
            arms,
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

    /// Past the hut of the yard, up to the cranes, along under them, and back on the
    /// other side of the containers.
    fn haul(&self, under: f32) -> Vec<Corner> {
        let under = self.edge - under;
        let half = [
            (STREET, GATE, 0.0),
            (STREET, 18.5, 12.0),
            (SCALE, 24.0, 12.0),
            (SCALE, CROSS, 6.2),
            (SIDE, CROSS, 6.2),
            (SIDE, under, 6.0),
        ];
        let come = half.into_iter().map(|(u, v, r)| (YARD - u, v, r));
        let go = half.into_iter().rev().map(|(u, v, r)| (YARD + u, v, r));
        self.driven(come.chain(go).collect())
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

    /// The stages along a line, with a stop at every barrier.
    fn drive(
        &self,
        lines: &[Line],
        line: usize,
        [from, to]: V2,
        ends: V2,
        errand: Errand,
    ) -> Vec<Stage> {
        let own = &lines[line];
        let pace = if errand == Errand::Park { CAR } else { LORRY };
        let mut stops: Vec<(f32, usize)> = Vec::new();
        for (k, arm) in self.arms.iter().enumerate() {
            let meets = own.find(from, |at| {
                let off = [at[0] - arm.at[0], at[1] - arm.at[1]];
                let along = off[0] * arm.way[0] + off[1] * arm.way[1];
                let across = off[0] * arm.way[1] - off[1] * arm.way[0];
                across.abs() < 0.2 && (0.5..4.3).contains(&along)
            });
            stops.extend(
                meets
                    .filter(|&s| s < to)
                    .map(|s| (s - half(errand) - 0.8, k)),
            );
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
            let past = leg.after(2.0 * half(errand) + 1.2);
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
    let taken = taken(own, &Ways::new(own, Side::Town), mix);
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
    let cars = Side::Town.errands().iter().filter(|&&e| e == Errand::Park);
    all.truncate(cars.count());
    all.into_iter().map(|(_, bay)| bay).collect()
}

impl Rounds {
    pub fn new(own: &Harbour, side: Side, streets: Streets) -> Self {
        Self::mixed(own, side, streets, own.gate(side).plan().mix)
    }

    /// With the bays in another order, for the search in the tests.
    fn mixed(own: &Harbour, side: Side, streets: Streets, mix: u64) -> Self {
        let ways = Ways::new(own, side);
        let mut lines: Vec<Line> = Vec::new();
        let gate = calls::AT_GATE as f32;
        // Whoever stops on the way itself, where `at` holds.
        let stop = |lines: &mut Vec<Line>, errand: Errand, corners: Vec<Corner>, at: V2| {
            let near = |p: V2| (p[0] - at[0]).hypot(p[1] - at[1]) < 0.3;
            let line = Line::through(&corners);
            let s = line.find(0.0, near).expect("the way passes its stop");
            // It leads straight on to the very place.
            let there = line.point(s);
            let s = s + (there[0] - at[0]).hypot(there[1] - at[1]);
            let (first, long) = (lines.len(), line.long());
            lines.push(line);
            Round {
                come: ways.drive(lines, first, [0.0, s], [gate, 0.0], errand),
                go: ways.drive(lines, first, [s, long], [0.0, gate], errand),
            }
        };
        let park = |lines: &mut Vec<Line>, main: &[Corner], bay: &Bay| {
            let [into, on] = ways.bay(main, bay).expect("a car reaches the bay");
            let first = lines.len();
            let (long, whole) = (into.long(), on.long());
            lines.extend([into, on]);
            let mut go = vec![Stage {
                line: first,
                leg: Leg::new(&lines[first], [long, long - BACKS], [0.0, 0.0], BACK),
                pause: 0.5,
                opens: None,
            }];
            let on = ways.drive(lines, first + 1, [2.0, whole], [0.0, gate], Errand::Park);
            go.extend(on);
            Round {
                come: ways.drive(lines, first, [0.0, long], [gate, 0.0], Errand::Park),
                go,
            }
        };
        let rounds: Vec<Round> = match side {
            Side::Town => {
                let kerb = [0.0, ways.lanes[0] + KERB];
                let drop = stop(&mut lines, Errand::Drop, ways.drop(), kerb);
                let (main, taken) = (ways.park(), taken(own, &ways, mix));
                let mut bays = taken.iter();
                let one = |errand: &Errand| match errand {
                    Errand::Park => {
                        let bay = bays.next().expect("a bay for each car");
                        park(&mut lines, &main, bay)
                    }
                    _ => drop.clone(),
                };
                side.errands().iter().map(one).collect()
            }
            Side::Yard => {
                let ahead = if ways.left { -LOAD } else { LOAD };
                let both = UNDER.map(|under| {
                    let hook = [YARD + ahead, ways.edge - under];
                    stop(&mut lines, Errand::Haul, ways.haul(under), hook)
                });
                let count = side.errands().len();
                both.iter().cycle().take(count).cloned().collect()
            }
        };
        let crane = (side == Side::Yard).then(|| {
            // A turn of the crane begins when both of its lorries will be in time.
            let begins = [0, 1].map(|place| {
                side.comes(place) as f32 + seconds(&rounds[place].come) - crane::STANDS[place][0]
            });
            Crane {
                nation: own.nation,
                plot: own.plot(),
                deck: own.deck(),
                edge: own.edge(),
                way: if ways.left { -1.0 } else { 1.0 },
                count: own.cranes(),
                begins: begins[0].max(begins[1]),
            }
        });
        Self {
            crane,
            gate: own.gate(side),
            left: ways.left,
            plot: own.plot(),
            deck: own.deck(),
            streets,
            lines,
            rounds,
            arms: ways.arms,
        }
    }

    pub fn gate(&self) -> Gate {
        self.gate
    }

    /// The cranes that these come to.
    pub fn crane(&self) -> Option<Crane> {
        self.crane
    }

    /// The least and the greatest corner of all that they can reach.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        const REACH: f32 = 80.0;
        let u = match self.gate.side {
            Side::Town => -40.0,
            Side::Yard => YARD,
        };
        let [x, z] = self.plot.place([u, 55.0]);
        (
            [x - REACH, self.deck - 4.0, z - REACH],
            [x + REACH, self.deck + 6.0, z + REACH],
        )
    }

    /// The lanes of a wide street lie farther out than those behind the gate, so
    /// everyone changes over on the ramp.
    fn on_ramp(&self, [u, v]: V2) -> V2 {
        let off = u - middle(self.gate.side);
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
    fn driven(&self, (vehicle, livery): (Vehicle, Livery), place: Place, half: f32) -> Driven {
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

    /// Everyone on the quay and whether they have their lights on, what lorries carry,
    /// and the arms of the barriers.
    pub fn at(
        &self,
        clock: f32,
        cargo: Option<&Cargo>,
        nose: impl Fn(Vehicle) -> f32,
    ) -> Vec<(Driven, bool)> {
        let mut open = vec![0.0_f32; self.arms.len()];
        let mut out = Vec::new();
        for call in self.gate.inside(clock) {
            let Some(who) = self.gate.caller(call.number) else {
                continue;
            };
            let round = &self.rounds[call.place];
            for (arm, up) in round.opens(&call) {
                open[arm] = open[arm].max(up);
            }
            let place = round.place(&call);
            let driven = self.driven(who, place, nose(who.0));
            if driven.size > 0.05 {
                out.push((driven, place.lit));
                let load = cargo.filter(|_| driven.vehicle == Vehicle::ContainerLorry);
                let load = load.and_then(|cargo| cargo.stands(&call));
                out.extend(load.map(|colour| (crane::on(&driven, colour), false)));
            }
        }
        let arms = self.arms.iter().zip(open);
        out.extend(arms.map(|(arm, open)| (self.arm(arm, open), false)));
        out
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{calls::DAY, harbour::tests::every_kind, models::CATALOG};

    const STREETS: Streets = [Some(STREET); 2];
    /// The least seconds between two at the gate. Any less, and two could be on one
    /// piece of road.
    const APART: f64 = 4.15;
    /// Seconds between two looks.
    const LOOK: f32 = 0.1;

    /// A thing seen from above: its middle, the way it looks, and half of its
    /// length and width.
    type Shape = (V2, V2, V2);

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
    fn apart(a: &Shape, b: &Shape) -> f32 {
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

    impl Rounds {
        /// Seconds that a lorry has to stand under the crane.
        fn served(&self, place: usize) -> f32 {
            let crane = self.crane.expect("lorries come to one");
            let pair = place / 2 * 2;
            let begins =
                crane.begins + (self.gate.side.comes(pair) - self.gate.side.comes(0)) as f32;
            let comes = self.gate.side.comes(place) as f32 + seconds(&self.rounds[place].come);
            begins + crane::STANDS[place % 2][1] - comes
        }

        /// The largest that may come for an errand, where one with this place is.
        fn shape(&self, place: usize, call: &Call) -> Shape {
            let errand = self.gate.side.errands()[place];
            let wide = match errand {
                Errand::Park => 0.93,
                _ => 1.27,
            };
            let half = half(errand);
            let Place { line, along, .. } = self.rounds[place].place(call);
            let (at, way) = self.lines[line].stand(along, half * 0.55);
            (at, way, [half, wide])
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
                    let now = f64::from(k as f32 * LOOK);
                    let (since, left) = if back { (1e4, now) } else { (now, 1e4) };
                    let call = Call {
                        place,
                        number: 0,
                        since,
                        left,
                    };
                    rounds.shape(place, &call)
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
        (films, side): (&[Film], Side),
        [a, b]: [usize; 2],
        stays: V2,
        (room, early): (f32, f32),
    ) -> Result<(), f32> {
        let day = DAY as f32;
        let ahead = (side.comes(a) - side.comes(b)) as f32 + early;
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

    /// Every gate that a harbour may have, with its harbour and a name.
    fn every_gate() -> impl Iterator<Item = (Harbour, Side, String)> {
        let both = |own: Harbour| {
            Side::BOTH.map(|side| {
                let (depth, country) = (own.lies.depth, own.country);
                (own, side, format!("{depth} {country:?} {side:?}"))
            })
        };
        every_kind().into_iter().flat_map(both)
    }

    #[test]
    fn nobody_meets_anybody() {
        for (own, side, name) in every_gate() {
            let rounds = Rounds::new(&own, side, STREETS);
            let films = Film::all(&rounds);
            let stays = own.gate(side).plan().stays;
            for (a, film) in films.iter().enumerate() {
                let rest = stays[a] as f32 - film.busy();
                let least = match side {
                    Side::Town => 3.0,
                    Side::Yard => rounds.served(a),
                };
                assert!(rest > least, "{name}: {a} stays for {rest} s, not {least}");
                for b in 0..a {
                    let leaves = [a, b].map(|k| side.comes(k) + stays[k]);
                    let gap = (leaves[0] - leaves[1]).rem_euclid(DAY);
                    assert!(gap.min(DAY - gap) > 4.1, "{name}: {a} and {b} leave as one");
                    let both = [stays[a], stays[b]].map(|s| s as f32);
                    let met = clear((&films, side), [a, b], both, (0.05, 0.0));
                    assert_eq!(met, Ok(()), "{name}: {a} meets {b}");
                }
            }
        }
    }

    #[test]
    fn everyone_drives_without_a_jump_and_passes_the_gate_at_its_speed() {
        for (own, side, name) in every_gate() {
            let rounds = Rounds::new(&own, side, STREETS);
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
                    let lane = middle(side) + if rounds.left { -lane } else { lane };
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
    struct Taken(std::collections::HashMap<(i32, i32), Vec<V2>>);

    impl Taken {
        const SIDE: f32 = 4.0;

        /// One for each band.
        fn new(own: &Harbour) -> [Self; 3] {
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
        fn under(&self, &(at, way, half): &Shape) -> Option<V2> {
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

    fn wheels(&(at, way, half): &Shape) -> [Shape; 4] {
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
            for side in Side::BOTH {
                let films = Film::all(&Rounds::new(&own, side, STREETS));
                for (film, errand) in films.iter().zip(side.errands()) {
                    let tall = if *errand == Errand::Park { &low } else { &high };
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
            let all = every_gate().map(|(own, side, name)| {
                scope.spawn(move || {
                    let begun = std::time::Instant::now();
                    let mut mixes = (0..99).take_while(|_| begun.elapsed().as_secs() < 40);
                    let found = mixes.find_map(|mix| {
                        let rounds = Rounds::mixed(&own, side, STREETS, mix);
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
        /// A bay or a hook is free for a while before the next one comes.
        const FREE: f32 = 7.0;
        let side = rounds.gate.side;
        let films = Film::all(rounds);
        let count = films.len();
        let choices: Vec<Vec<f32>> = films
            .iter()
            .zip(side.errands())
            .enumerate()
            .map(|(place, (film, errand))| {
                let rest = match errand {
                    Errand::Park => 10.0,
                    Errand::Haul => rounds.served(place) + 0.3,
                    Errand::Drop => 5.0,
                };
                let all = (0..MOST).map(|n| film.busy() + rest + n as f32 * 0.5);
                all.filter(|s| *s < DAY as f32 - FREE).collect()
            })
            .collect();
        // For each choice of one the choices of another that go with it.
        let leaves = |k: usize, stay: f32| side.comes(k) + f64::from(stay);
        let mut fits = vec![vec![[0_u64; MOST]; count]; count];
        for (a, b) in (0..count).flat_map(|a| (0..a).map(move |b| (a, b))) {
            for (i, &x) in choices[a].iter().enumerate() {
                for (j, &y) in choices[b].iter().enumerate() {
                    let gap = (leaves(a, x) - leaves(b, y)).rem_euclid(DAY);
                    let gate = gap.min(DAY - gap) >= APART;
                    let near = |early| {
                        let room = (0.08, early);
                        clear((&films, side), [a, b], [x, y], room).is_ok()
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
