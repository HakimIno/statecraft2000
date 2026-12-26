//! Who waits on foot at the [lights](crate::roads::lights), and how long. Beside a stream
//! without lights nobody needs any of this: everyone there goes at an even pace. In one
//! with lights whoever comes on red stands, and whoever comes behind stands behind. Those
//! who [drive](crate::journeys) have a state of their own.
//!
//! Nobody has a state. For half a minute at a time the way of everyone in a stream
//! is worked out from the presentation clock, beginning with some who have long left,
//! so the same comes out whenever it is asked for.
use crate::{
    crowd::Passer,
    roads::{Flow, lights::Light},
    traffic::scramble,
};
use std::{collections::HashMap, sync::Arc};

/// How people move.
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

/// People do not begin to cross when the green man blinks.
pub const WALKING: Manner = Manner {
    speed: 1.3,
    react: 0.35,
    space: 0.75,
    soft: 0.6,
    open: 8.0,
};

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
    /// The way of someone past some lights, behind whoever goes `ahead` with so many
    /// metres between the middles of both.
    fn new(
        first: f64,
        holds: impl Iterator<Item = (f64, Light)>,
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
        for (place, light) in holds {
            follow(&mut out, &mut delay, place);
            let come = place / by.speed + delay;
            let go = light.next(come, by.open);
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
pub const SPAN: f64 = 30.0;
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

    /// Work out all ways again.
    pub fn forget(&mut self) {
        self.ways.clear();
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

/// Someone who walks beside a stream with lights.
#[derive(Clone, Debug)]
pub struct Pedestrian {
    pub who: Passer,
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

/// Everyone who may walk beside a stream during some seconds. At a quiet hour many of
/// them stay at home, and leave a gap where they would stand.
pub fn sidewalk(stream: &Stream, span: Span) -> Vec<Pedestrian> {
    let flow = &*stream.flow;
    let holds = || {
        let lit = flow.crossings.iter().filter_map(|c| Some((c, c.light?)));
        lit.map(|(c, light)| (f64::from(c.kerbs[0]), light))
    };
    let from = span.first(flow, WALKING, holds().count());
    let spacing = crate::city::spacing(usize::from(stream.activity & !15));
    let mut out: Vec<Pedestrian> = Vec::new();
    for (first, who) in crate::crowd::places(flow.stream, spacing, [from, span.to]) {
        let ahead = out.last().map(|p| (&p.path, WALKING.space));
        let path = Path::new(first, holds(), ahead, WALKING);
        out.push(Pedestrian { who, path });
    }
    let gone = f64::from(flow.length) / WALKING.speed + 2.0 * WALKING.soft;
    out.retain(|p| p.path.last() + gone > span.from);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roads::Roads;
    use std::sync::LazyLock;

    /// The streams with lights on the played map.
    static LIT: LazyLock<Vec<Stream>> = LazyLock::new(|| {
        let snapshot = simulation::Simulation::from_toml(simulation::TERM_SCENARIO, None)
            .unwrap()
            .snapshot();
        let mut roads = Roads::default();
        roads.refresh(&snapshot);
        let all = roads.flows().filter(|f| !f.stops.is_empty());
        // As busy as it ever gets.
        let stream = |flow: &Arc<Flow>| Stream {
            flow: flow.clone(),
            activity: 200,
        };
        all.map(stream).collect()
    });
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
    /// People show up when they pass the beginning, and are gone at the end.
    fn there(flow: &Flow, at: f64) -> bool {
        (0.0..f64::from(flow.length)).contains(&at)
    }

    #[test]
    fn everyone_goes_on_from_one_half_minute_to_the_next() {
        let clock = SPANS[1].from;
        let (mut all, mut other) = (0, 0);
        for stream in LIT.iter() {
            let [a, b] = SPANS.map(|span| -> Vec<f64> {
                let people = sidewalk(stream, span);
                let at = people.iter().map(|p| p.at(clock));
                at.filter(|&x| there(&stream.flow, x)).collect()
            });
            all += a.len();
            let found = |x: &&f64| b.iter().any(|y| (*x - y).abs() < 0.01);
            other += a.iter().filter(|x| !found(x)).count() + a.len().abs_diff(b.len());
        }
        assert!(all > 1_000, "{all}");
        assert_eq!(other, 0, "of {all} jump");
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
