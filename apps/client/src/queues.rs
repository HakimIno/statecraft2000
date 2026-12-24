//! Who waits at the [lights](crate::roads::lights), and how long. A stream without
//! lights needs none of this: everyone there goes at an even pace. In one with lights
//! whoever comes on red stands, and whoever comes behind stands behind.
//!
//! Nobody has a state. For half a minute at a time the way of everyone in a stream
//! is worked out from the presentation clock, beginning with some who have long left,
//! so the same comes out whenever it is asked for.
use crate::{
    calls::{self, DAY, ERRANDS, Gate},
    roads::{
        Flow,
        lights::{AMBER, Light},
    },
    traffic::{self, Livery, scramble},
    vehicles::Vehicle,
};
use std::{collections::HashMap, sync::Arc};

/// How vehicles or people move.
#[derive(Clone, Copy, Debug)]
pub struct Manner {
    /// Metres per second.
    pub speed: f64,
    /// Seconds after which one follows who goes ahead.
    pub react: f64,
    /// Metres between two who stand.
    pub space: f64,
    /// Seconds in which one stops or starts.
    pub soft: f64,
    /// Seconds of green in which one still goes.
    pub open: f64,
}

/// What starts softly passes a line half of that time after it could have.
pub const DRIVING: Manner = Manner {
    speed: traffic::SPEED,
    react: 1.2,
    space: 2.2,
    soft: 3.0,
    open: AMBER - 1.5,
};
/// People do not begin to cross when the green man blinks.
pub const WALKING: Manner = Manner {
    speed: 1.3,
    react: 0.35,
    space: 0.75,
    soft: 0.6,
    open: 8.0,
};

/// What holds someone up at a place.
#[derive(Clone, Copy, Debug)]
enum Hold {
    Light(Light),
    /// The same for whoever goes back in time.
    Undone(Light),
    Until(f64),
}

impl Hold {
    /// The first moment from `clock` on at which one may go on.
    fn next(self, clock: f64, open: f64) -> f64 {
        match self {
            Self::Light(light) => light.next(clock, open),
            // Rounding must not close a light that was open on the way back.
            Self::Undone(light) => -light.last(-clock, open - 0.05),
            Self::Until(moment) => clock.max(moment),
        }
    }
}

/// Where someone is over time: always at the same speed, but for the places where
/// they stand.
#[derive(Clone, Debug, PartialEq)]
pub struct Path {
    /// The second in which they would pass the beginning.
    first: f64,
    /// Where they stand, and the second in which they would have passed the beginning
    /// to go on from there without a stop.
    stops: Vec<(f64, f64)>,
}

impl Path {
    /// The way of someone past some holds, behind whoever goes `ahead` with so many
    /// metres between the middles of both.
    fn new(
        first: f64,
        holds: impl Iterator<Item = (f64, Hold)>,
        ahead: Option<(&Self, f64)>,
        by: Manner,
    ) -> Self {
        let mut out = Self {
            first,
            stops: Vec::new(),
        };
        let mut delay = first;
        let (gap, push) = ahead.map_or((0.0, 0.0), |(_, gap)| (gap, gap / by.speed + by.react));
        let mut before: &[(f64, f64)] = &[];
        if let Some((other, _)) = ahead {
            before = &other.stops;
            delay = delay.max(other.first + push);
            out.first = delay;
        }
        // Whoever goes ahead leaves each place some seconds earlier.
        let mut follow = |out: &mut Self, delay: &mut f64, place: f64| {
            while let Some(&(there, later)) = before.first().filter(|s| s.0 - gap <= place) {
                before = &before[1..];
                if later + push > *delay {
                    *delay = later + push;
                    out.stops.push((there - gap, *delay));
                }
            }
        };
        for (place, hold) in holds {
            follow(&mut out, &mut delay, place);
            let come = place / by.speed + delay;
            let go = hold.next(come, by.open);
            if go > come {
                delay = go - place / by.speed;
                out.stops.push((place, delay));
            }
        }
        follow(&mut out, &mut delay, f64::INFINITY);
        out
    }

    fn last(&self) -> f64 {
        self.stops.last().map_or(self.first, |s| s.1)
    }

    /// Metres from the beginning at a moment. The mean over the seconds before it, so
    /// that nobody stops or starts at once.
    pub fn at(&self, clock: f64, by: Manner) -> f64 {
        let end = clock;
        let mut now = clock - by.soft;
        let mut delay = self.first;
        let mut sum = 0.0;
        for &(place, later) in &self.stops {
            if now >= end {
                break;
            }
            let come = (place / by.speed + delay).min(end);
            if now < come {
                sum += (come - now) * by.speed * ((now + come) * 0.5 - delay);
                now = come;
            }
            let go = (place / by.speed + later).min(end);
            if now < go {
                sum += (go - now) * place;
                now = go;
            }
            delay = later;
        }
        if now < end {
            sum += (end - now) * by.speed * ((now + end) * 0.5 - delay);
        }
        sum / by.soft
    }
}

/// A stream, and how many structures stand around it.
#[derive(Clone, Debug, PartialEq)]
pub struct Stream {
    pub flow: Arc<Flow>,
    pub activity: u16,
}

/// Seconds for which ways are worked out at a time, and those of the ones before them
/// who may still hold somebody up.
const SPAN: f64 = 30.0;
const WARM: f64 = 150.0;
/// The longest that anyone waits for one light.
const RED: f64 = 30.0;

/// Which places in a stream could matter in some seconds.
#[derive(Clone, Copy, Debug)]
pub struct Span {
    pub from: f64,
    pub to: f64,
}

impl Span {
    /// Whoever came to the beginning of a stream before this moment has left it.
    fn first(self, flow: &Flow, by: Manner, holds: usize) -> f64 {
        self.from - f64::from(flow.length) / by.speed - holds as f64 * RED - WARM
    }
}

/// The ways of everyone in each stream with lights, as long as they are needed.
#[derive(Debug)]
pub struct Queues<T> {
    streams: HashMap<u64, Stream>,
    ways: HashMap<(u64, u8), (i64, Vec<T>)>,
}

impl<T> Default for Queues<T> {
    fn default() -> Self {
        Self {
            streams: HashMap::new(),
            ways: HashMap::new(),
        }
    }
}

impl<T> Queues<T> {
    /// What the streams are from now on. Ways in those that stay the same are kept.
    pub fn hear(&mut self, all: &[Stream]) {
        let before = std::mem::take(&mut self.streams);
        self.streams = all.iter().map(|s| (s.flow.key, s.clone())).collect();
        let same = |key: &u64| match (before.get(key), self.streams.get(key)) {
            (Some(a), Some(b)) => a.activity == b.activity && Arc::ptr_eq(&a.flow, &b.flow),
            _ => false,
        };
        self.ways.retain(|(key, _), _| same(key));
    }

    pub fn flow(&self, key: Option<u64>) -> Option<&Arc<Flow>> {
        self.streams.get(&key?).map(|s| &s.flow)
    }

    /// Everyone in a row of a stream around a moment, the first ones first.
    pub fn row(
        &mut self,
        (key, row): (u64, u8),
        clock: f64,
        solve: impl FnOnce(&Stream, Span) -> Vec<T>,
    ) -> &[T] {
        let Some(stream) = self.streams.get(&key) else {
            return &[];
        };
        // Not all of them in the same picture.
        let own = (scramble(key ^ u64::from(row) << 60) % 256) as f64 / 256.0 * SPAN;
        let part = ((clock - own) / SPAN).floor() as i64;
        let from = part as f64 * SPAN + own;
        let held = self.ways.entry((key, row)).or_insert((i64::MIN, vec![]));
        if held.0 != part {
            let to = from + SPAN;
            *held = (part, solve(stream, Span { from, to }));
        }
        &held.1
    }
}

/// Those between two places, of some who are given with the first ones first.
pub fn between<T>(
    all: &[T],
    [from, to]: [f64; 2],
    at: impl Fn(&T) -> f64,
) -> impl Iterator<Item = (&T, f64)> {
    let first = all.partition_point(|one| at(one) >= to);
    let near = all[first..].iter().map(move |one| (one, at(one)));
    near.take_while(move |&(_, place)| place >= from)
}

/// Someone who drives in a stream with lights.
#[derive(Clone, Debug)]
pub struct Car {
    pub who: (Vehicle, Livery),
    /// Metres from its middle to its front.
    half: f64,
    path: Path,
    /// When it came through the gate of a harbour.
    left: Option<f64>,
}

impl Car {
    /// Metres of its middle from where the stream begins.
    pub fn at(&self, clock: f64) -> f64 {
        let ahead = self.left.map_or(0.0, |gate| calls::ahead(clock - gate));
        self.path.at(clock, DRIVING) + ahead
    }
}

/// Of 256 places in a lane with lights no more are ever taken. All of them have left
/// before the next red, as long as they do not come all at once.
const MOST: u16 = 160;

/// Everyone in one lane of a stream during some seconds.
pub fn lane(stream: &Stream, row: u8, span: Span, nose: impl Fn(Vehicle) -> f32) -> Vec<Car> {
    let flow = &*stream.flow;
    let nose = |v| f64::from(nose(v));
    let gate = flow.port.filter(|_| row == 0);
    let mut out: Vec<Car> = Vec::new();
    match gate {
        Some((gate, false)) => out = arrive(flow, gate, span, nose),
        Some((gate, true)) => {
            let from = span.first(flow, DRIVING, flow.stops.len());
            for (left, who) in callers(gate, true, [from, span.to]) {
                let first = left + calls::LOST / DRIVING.speed - DRIVING.soft * 0.5;
                join(&mut out, flow, first, (who, nose(who.0)), Some(left));
            }
        }
        None => {
            // A few places more or less change the ways of all behind them.
            let busy = traffic::busy(usize::from(stream.activity)).min(MOST) & !15;
            let from = span.first(flow, DRIVING, flow.stops.len());
            let places = traffic::places(flow.stream, row, [from, span.to]);
            for (first, own) in places.filter(|p| p.1 % 256 < u64::from(busy)) {
                let who = traffic::own(flow.country, flow.bus == Some(row), own);
                join(&mut out, flow, first, (who, nose(who.0)), None);
            }
        }
    }
    let gone = f64::from(flow.length) / DRIVING.speed + 2.0 * DRIVING.soft;
    out.retain(|car| car.path.last() + gone > span.from);
    out
}

/// The holds of someone with so many metres before their middle.
fn holds(flow: &Flow, half: f64) -> impl DoubleEndedIterator<Item = (f64, Light)> {
    let stops = flow.stops.iter();
    stops.map(move |s| (f64::from(s.line) - half, s.light))
}

fn apart(a: f64, b: f64) -> f64 {
    a + b + DRIVING.space
}

/// One more behind all others.
fn join(
    all: &mut Vec<Car>,
    flow: &Flow,
    first: f64,
    (who, half): ((Vehicle, Livery), f64),
    left: Option<f64>,
) {
    let ahead = all.last().map(|c| (&c.path, apart(c.half, half)));
    let holds = holds(flow, half).map(|(place, light)| (place, Hold::Light(light)));
    let path = Path::new(first, holds, ahead, DRIVING);
    all.push(Car {
        who,
        half,
        path,
        left,
    });
}

/// Who comes from the terminal of a harbour or goes there between two moments, and
/// the second in which they pass its gate.
fn callers(gate: Gate, leaves: bool, [from, to]: [f64; 2]) -> Vec<(f64, (Vehicle, Livery))> {
    let stays = gate.plan().stays;
    let days = (from / DAY).floor() as i64 - 1..=(to / DAY).ceil() as i64;
    let mut out: Vec<_> = days
        .flat_map(|day| (0..ERRANDS.len()).map(move |place| (day, place)))
        .filter_map(|(day, place)| {
            let stay = if leaves { stays[place] } else { 0.0 };
            let pass = day as f64 * DAY + calls::comes(place) + stay;
            let number = day * ERRANDS.len() as i64 + place as i64;
            let near = (from..to).contains(&pass);
            Some((pass, gate.caller(number).filter(|_| near)?))
        })
        .collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// Those who go to a harbour come to its gate in a given second, whatever the lights
/// show. So their way is first found backward from the gate: how late each may leave.
/// With all of time turned around this is the same as going forward. From there they
/// go as everyone does, and stand before the gate for a moment. Only where a light is
/// so near to the gate that those who stand there reach back to it, one may be late.
fn arrive(flow: &Flow, gate: Gate, span: Span, nose: impl Fn(Vehicle) -> f64) -> Vec<Car> {
    let by = DRIVING;
    let from = span.from - WARM;
    let long = f64::from(flow.length);
    let to = 2.0 * span.to - span.first(flow, by, flow.stops.len());
    let all = callers(gate, false, [from, to]);
    // Where each stands before the gate, and when it leaves there.
    let halt = |half: f64, pass: f64| {
        let way = half + 1.0;
        (long - way, pass - (2.0 * by.soft * way / by.speed).sqrt())
    };
    let mut undone: Vec<(Path, f64)> = Vec::new();
    for &(pass, who) in all.iter().rev() {
        let half = nose(who.0);
        let (place, go) = halt(half, pass);
        let come = go - by.soft - 0.5;
        let ahead = undone
            .last()
            .map(|(path, other)| (path, apart(*other, half)));
        let holds = holds(flow, half).rev();
        let holds = holds.map(|(place, light)| (-place, Hold::Undone(light)));
        let path = Path::new(-come + place / by.speed, holds, ahead, by);
        undone.push((path, half));
    }
    let mut out: Vec<Car> = Vec::new();
    for ((pass, who), (back, half)) in all.into_iter().zip(undone.into_iter().rev()) {
        let (place, go) = halt(half, pass);
        let ahead = out.last().map(|c| (&c.path, apart(c.half, half)));
        let holds = holds(flow, half).map(|(place, light)| (place, Hold::Light(light)));
        let holds = holds.chain([(place, Hold::Until(go))]);
        out.push(Car {
            who,
            half,
            path: Path::new(-back.last(), holds, ahead, by),
            left: None,
        });
    }
    out
}

/// Someone who walks beside a stream with lights.
#[derive(Clone, Debug)]
pub struct Pedestrian {
    pub own: u64,
    path: Path,
}

impl Pedestrian {
    pub fn at(&self, clock: f64) -> f64 {
        self.path.at(clock, WALKING)
    }

    /// How fast they go, as a share of their usual pace.
    pub fn pace(&self, clock: f64) -> f32 {
        const STEP: f64 = 0.2;
        ((self.at(clock) - self.at(clock - STEP)) / (STEP * WALKING.speed)) as f32
    }
}

/// Everyone who walks beside a stream during some seconds.
pub fn sidewalk(stream: &Stream, span: Span) -> Vec<Pedestrian> {
    let flow = &*stream.flow;
    let holds = || {
        let lit = flow.crossings.iter().filter_map(|c| Some((c, c.light?)));
        lit.map(|(c, light)| (f64::from(c.kerbs[0]), Hold::Light(light)))
    };
    let from = span.first(flow, WALKING, holds().count());
    let spacing = crate::city::spacing(usize::from(stream.activity & !15));
    let mut out: Vec<Pedestrian> = Vec::new();
    for (first, own) in crate::crowd::places(flow.stream, spacing, [from, span.to]) {
        let ahead = out.last().map(|p| (&p.path, WALKING.space));
        let path = Path::new(first, holds(), ahead, WALKING);
        out.push(Pedestrian { own, path });
    }
    let gone = f64::from(flow.length) / WALKING.speed + 2.0 * WALKING.soft;
    out.retain(|p| p.path.last() + gone > span.from);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{roads::Roads, vehicles::FLEET};
    use std::sync::LazyLock;

    /// The streams with lights on the played map.
    static LIT: LazyLock<Vec<Stream>> = LazyLock::new(|| {
        let snapshot = simulation::Simulation::from_toml(simulation::TERM_SCENARIO, None)
            .unwrap()
            .snapshot();
        let mut roads = Roads::default();
        roads.refresh(&snapshot);
        let all = roads.flows().filter(|f| f.has_lights());
        // As busy as it ever gets.
        let stream = |flow: &Arc<Flow>| Stream {
            flow: flow.clone(),
            activity: 200,
        };
        all.map(stream).collect()
    });
    fn nose(v: Vehicle) -> f32 {
        FLEET.design(v).reach[2]
    }
    const SPANS: [Span; 2] = [
        Span {
            from: 1_230.0,
            to: 1_260.0,
        },
        Span {
            from: 1_260.0,
            to: 1_290.0,
        },
    ];
    /// Cars show up when their middle passes the beginning, and are gone at the end.
    fn there(flow: &Flow, at: f64) -> bool {
        (0.0..f64::from(flow.length)).contains(&at)
    }

    #[test]
    fn nobody_drives_past_a_red_light_or_into_anyone() {
        assert!(LIT.len() > 60, "{}", LIT.len());
        let (mut passed, mut stood, mut seen) = (0, 0, 0);
        for stream in LIT.iter() {
            let flow = &stream.flow;
            for row in 0..2 {
                let cars = lane(stream, row, SPANS[0], nose);
                let mut before: Vec<f64> = Vec::new();
                for step in 0..300 {
                    let clock = SPANS[0].from + f64::from(step) * 0.1;
                    let now: Vec<f64> = cars.iter().map(|c| c.at(clock)).collect();
                    for (k, pair) in now.windows(2).enumerate() {
                        let both = there(flow, pair[0]) && there(flow, pair[1]);
                        let free = pair[0] - pair[1] - cars[k].half - cars[k + 1].half;
                        assert!(!both || free > 1.9, "{free} {:?}", flow.port);
                    }
                    for (car, (&was, &is)) in cars.iter().zip(before.iter().zip(&now)) {
                        assert!(is >= was - 1e-6 && is - was < 0.86, "{was} {is}");
                        seen += u32::from(there(flow, is));
                        stood += u32::from(there(flow, is) && is - was < 0.01);
                        for stop in &flow.stops {
                            let line = f64::from(stop.line) - car.half;
                            if was < line - 1e-3 && is >= line + 1e-3 {
                                passed += 1;
                                let since = stop.light.since(clock);
                                assert!(since < AMBER + 0.2, "{since} s into the cycle");
                            }
                        }
                    }
                    before = now;
                }
            }
        }
        assert!(passed > 300, "{passed}");
        let share = f64::from(stood) / f64::from(seen);
        assert!((0.1..0.6).contains(&share), "{share} stand");
    }

    #[test]
    fn everyone_goes_on_from_one_half_minute_to_the_next() {
        let clock = SPANS[1].from;
        let (mut all, mut other) = (0, 0);
        for stream in LIT.iter() {
            let mut same = |a: Vec<f64>, b: Vec<f64>| {
                let near = |v: Vec<f64>| -> Vec<f64> {
                    v.into_iter().filter(|&x| there(&stream.flow, x)).collect()
                };
                let (a, b) = (near(a), near(b));
                all += a.len();
                let found = |x: &&f64| b.iter().any(|y| (*x - y).abs() < 0.01);
                other += a.iter().filter(|x| !found(x)).count();
                other += a.len().abs_diff(b.len());
            };
            for row in 0..2 {
                let [a, b] = SPANS.map(|span| {
                    let cars = lane(stream, row, span, nose);
                    cars.iter().map(|c| c.at(clock)).collect()
                });
                same(a, b);
            }
            let [a, b] = SPANS.map(|span| {
                let people = sidewalk(stream, span);
                people.iter().map(|p| p.at(clock)).collect()
            });
            same(a, b);
        }
        assert!(all > 2_000, "{all}");
        assert_eq!(other, 0, "of {all} jump");
    }

    #[test]
    fn whoever_calls_at_a_harbour_comes_to_its_gate_in_time() {
        // No harbour of this map lies behind a light, so some streams pretend to lead
        // to one.
        let gate = |nation| Gate {
            nation: game_core::NationId::new(nation).unwrap(),
            depth: 80,
            side: calls::Side::Town,
        };
        let mut count = 0;
        for (k, stream) in LIT.iter().enumerate() {
            let (gate, leaves) = (gate(k as u32 % 4 + 1), k % 3 == 0);
            // A gate lies away from any junction, and some may wait before it.
            let free = 40.0..stream.flow.length - 40.0;
            let stops = stream.flow.stops.iter().copied();
            let stream = &Stream {
                flow: Arc::new(Flow {
                    port: Some((gate, leaves)),
                    stops: stops.filter(|s| free.contains(&s.line)).collect(),
                    ..Flow::clone(&stream.flow)
                }),
                activity: 200,
            };
            let long = f64::from(stream.flow.length);
            for span in SPANS {
                let cars = lane(stream, 0, span, nose);
                for (pass, who) in callers(gate, leaves, [span.from, span.to]) {
                    let place = if leaves { 0.0 } else { long };
                    let near = |c: &&Car| c.who == who && (c.at(pass) - place).abs() < 0.3;
                    assert!(cars.iter().any(|c| near(&c)), "{pass} {leaves}");
                    count += 1;
                }
            }
        }
        assert!(count > 100, "{count}");
    }

    #[test]
    fn people_wait_at_the_kerb_until_the_light_is_green() {
        let (mut crossed, mut waited) = (0, 0);
        for stream in LIT.iter() {
            let flow = &stream.flow;
            let people = sidewalk(stream, SPANS[0]);
            for person in &people {
                let mut was = person.at(SPANS[0].from);
                for step in 1..100 {
                    let clock = SPANS[0].from + f64::from(step) * 0.3;
                    let is = person.at(clock);
                    waited += u32::from(is - was < 1e-3 && there(flow, is));
                    for over in &flow.crossings {
                        let Some(light) = over.light else { continue };
                        let kerb = f64::from(over.kerbs[0]);
                        if was < kerb - 1e-3 && is > kerb + 1e-3 {
                            crossed += 1;
                            assert!(light.since(clock) < WALKING.open + 1.0);
                        }
                    }
                    was = is;
                }
            }
        }
        assert!(crossed > 50 && waited > 1_000, "{crossed} {waited}");
    }
}
