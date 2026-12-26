//! Who walks along the [roads](crate::roads) and who stays on open ground: where each
//! one is at a moment and what they do. Each country has [habits](habits) and
//! [clothes](clothes) of its own. Ambient only: nobody here is a simulated resident, and
//! only [those in view](faces) are remembered.
mod clothes;
mod faces;
mod habits;
mod places;

pub use faces::Faces;
pub use places::{Narrows, beside, group, narrows, stand};

use crate::{
    camera::Vec3,
    models::{Country, Pose, Talk},
    people::{Move, PEOPLE, People, Person, Thing},
    roads::Flow,
    scene::{Instance, VisualKey, Walker},
    terrain,
    traffic::{scramble, smooth},
};
use std::f32::consts::TAU;

/// Metres per second, for everyone in a stream: nobody overtakes.
const PACE: f64 = 1.3;
/// Metres from one place in a stream to the next, and how far one may stray.
const GAP: f64 = 8.0;
const STRAY: f64 = 4.5;
/// The road lies this far above the ground.
const ROAD_TOP: f32 = 0.06;
/// What someone's skin, hair, top and trousers look like.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Colours {
    pub skin: u32,
    pub hair: u32,
    pub top: u32,
    pub bottom: u32,
}

/// What someone does at a moment: a recording and how many rounds of it they have made,
/// and on the way to it another. All of the first is left at a share of 0, and at 1 all
/// of the second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    pub now: (Move, f32),
    pub next: (Move, f32),
    pub share: f32,
}

/// Who someone is while they are in view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guise {
    pub person: Person,
    pub country: Country,
    /// Below 1 while they come or go.
    pub size: f32,
}

/// A person at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Someone {
    pub person: Person,
    pub colours: Colours,
    pub position: Vec3,
    /// On the ground, of length one.
    pub forward: [f32; 2],
    pub size: f32,
    /// How broad they are, against others of their design.
    pub girth: f32,
    pub motion: Motion,
}

impl Someone {
    pub fn holds(&self) -> Option<Thing> {
        self.motion.now.0.holds()
    }
}

impl Person {
    const GARDEN: &'static [(Person, u8)] = &[
        (Person::Grandfather, 4),
        (Person::Grandmother, 3),
        (Person::Gardener, 4),
        (Person::Casual, 3),
        (Person::Engineer, 3),
        (Person::Jumper, 3),
        (Person::Dress, 3),
        (Person::Student, 2),
    ];
    const DANCERS: &'static [(Person, u8)] = &[
        (Person::Grandmother, 6),
        (Person::Runner, 3),
        (Person::Gardener, 1),
        (Person::Dress, 2),
        (Person::Grandfather, 1),
    ];
    const CHILDREN: &'static [(Person, u8)] = &[(Person::Schoolgirl, 1), (Person::Schoolboy, 1)];

    /// One of them, by a number.
    fn among(who: &[(Self, u8)], own: u64) -> Self {
        let total: u64 = who.iter().map(|&(_, w)| u64::from(w)).sum();
        let mut pick = own % total;
        for &(person, weight) in who {
            if pick < u64::from(weight) {
                return person;
            }
            pick -= u64::from(weight);
        }
        unreachable!("weights add up to their total")
    }
}

impl Motion {
    fn only(what: Move, rounds: f32) -> Self {
        Self {
            now: (what, rounds),
            next: (what, rounds),
            share: 0.0,
        }
    }

    /// One of the ways to stand, by a number.
    fn idle(own: u64) -> Move {
        [Move::Stand, Move::Shift, Move::Wait][(own % 3) as usize]
    }

    /// Something for `long` seconds and then something else, or the same once more.
    /// `what` tells it by a number, and takes `change` seconds to begin.
    fn by_turns(
        (people, person): (&People, Person),
        time: f32,
        [long, change]: [f32; 2],
        what: impl Fn(u64) -> Move,
    ) -> Self {
        let design = people.design(person);
        let turn = (time / long).floor();
        let way = |turn: f32| {
            let what = what(turn as i64 as u64);
            (what, time / design.recording(what).seconds)
        };
        Self {
            now: way(turn),
            next: way(turn + 1.0),
            share: smooth((time - turn * long - (long - change)) / change),
        }
    }

    /// Someone who stays. Now and then they stand in another way, each in a time of
    /// their own.
    fn standing(people: &People, person: Person, clock: f32, own: u64) -> Self {
        let what = |turn: u64| Self::idle(scramble(own ^ turn << 32));
        Self::by_turns((people, person), pace(clock, own), [13.0, 1.3], what)
    }

    /// Someone on a seat, who leans on their knees for a while.
    fn sitting(people: &People, person: Person, clock: f32, own: u64) -> Self {
        let what = |turn: u64| match scramble(own ^ turn << 32) % 3 {
            0 => Move::Lean,
            _ => Move::Sit,
        };
        Self::by_turns((people, person), pace(clock, own), [21.0, 1.6], what)
    }

    /// One of a group. They speak one after the other, and the others listen.
    fn talking(people: &People, person: Person, clock: f32, own: u64, talk: Talk) -> Self {
        let group = u64::from(talk.group);
        // All of them keep one time.
        let time = clock + (group % 640) as f32 * 0.1;
        let what = |turn: u64| {
            let speaks = scramble(turn << 16 ^ group) % u64::from(talk.of.max(1));
            if speaks == u64::from(talk.one) {
                Move::Talk
            } else {
                Self::idle(own >> 32)
            }
        };
        Self::by_turns((people, person), time, [5.2, 0.9], what)
    }

    /// Someone with a cup, who drinks now and then and holds it meanwhile.
    fn drinking(people: &People, person: Person, clock: f32, own: u64) -> Self {
        let long = people.design(person).recording(Move::Drink).seconds;
        let whole = long + 9.0 + 7.0 * share(own, 16);
        let into = pace(clock, own).rem_euclid(whole);
        let rounds = if into < long {
            into / long
        } else {
            0.05 * ((into - long) / (whole - long) * 2.0 * TAU).sin()
        };
        Self::only(Move::Drink, rounds)
    }
}

/// Seconds that go by a little faster or slower for each, and began at another moment.
fn pace(clock: f32, own: u64) -> f32 {
    clock * (0.88 + 0.24 * share(own, 16)) + share(own, 24) * 60.0
}

/// A number in 0..1 from eight bits.
fn share(own: u64, shift: u32) -> f32 {
    (own >> shift & 255) as f32 / 255.0
}

/// Not everyone who likes the same clothes is as broad.
fn girth(own: u64) -> f32 {
    0.94 + 0.14 * share(own, 32)
}

/// The number of those who walk beside a stream, and how far their first place is into
/// it at zero. Vehicles of the same stream are picked with other numbers.
fn numbered(stream: u16) -> (u64, f64) {
    let stream = u64::from(stream) + (1 << 24);
    (stream, (scramble(stream) % 1024) as f64 / 1024.0 * GAP)
}

/// Someone who has a place in a stream at the busiest hour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Passer {
    /// A number of their own.
    pub own: u64,
    /// They are out while the street is at least this busy, against a usual late
    /// morning.
    pub share: f32,
}

/// Who has a place there, if anyone, and how many metres they are ahead of an even
/// row. `spacing` are the metres from one to the next on a usual late morning.
fn place(stream: u64, k: i64, spacing: u8) -> Option<(Passer, f64)> {
    let own = scramble(stream << 32 ^ k as u64);
    let share = (own & 0xffff) as f32 / 65536.0 * f32::from(spacing) / GAP as f32;
    let passer = Passer {
        own: scramble(own),
        share,
    };
    (share < habits::MOST).then_some((passer, (own >> 48) as f64 / 65536.0 * STRAY))
}

/// Everyone who may come to the beginning of a stream between two moments if nothing
/// holds them up, and the second in which they do.
pub fn places(
    stream: u16,
    spacing: u8,
    [from, to]: [f64; 2],
) -> impl Iterator<Item = (f64, Passer)> {
    let (stream, start) = numbered(stream);
    let first = ((-from * PACE - start) / GAP).ceil() as i64;
    let last = ((-to * PACE - start - STRAY) / GAP).floor() as i64;
    (last..=first).rev().filter_map(move |k| {
        let (passer, stray) = place(stream, k, spacing)?;
        let moment = -(k as f64 * GAP + stray + start) / PACE;
        (from..to).contains(&moment).then_some((moment, passer))
    })
}

impl Walker {
    /// Everyone who may be in this cell now, where nobody waits, how many metres they
    /// are into it, and how many their legs have made.
    pub fn at(&self, clock: f32) -> impl Iterator<Item = (Passer, f32, f64)> {
        let hop = self.hop;
        let spacing = self.spacing;
        let (stream, start) = numbered(hop.stream);
        let gone = f64::from(clock) * PACE + start;
        let behind = f64::from(hop.start) - gone;
        let first = ((behind - STRAY) / GAP).ceil() as i64;
        let last = ((behind + f64::from(hop.length)) / GAP).floor() as i64;
        (first..=last).filter_map(move |k| {
            let (passer, stray) = place(stream, k, spacing)?;
            let along = k as f64 * GAP + stray;
            let into = (along - behind) as f32;
            let inside = (0.0..hop.length).contains(&into);
            inside.then(|| (passer, into, f64::from(clock) * PACE + along))
        })
    }

    /// Who that is, if they are out at this hour.
    pub fn meet(&self, faces: &mut Faces, passer: Passer) -> Option<Guise> {
        let (country, now) = (self.country, faces.now());
        let shares = (passer.share, country.bustle(&now));
        let who = || country.passer(&now, passer.own);
        let (person, size) = faces.meet(passer.own, shares, who)?;
        Some(Guise {
            person,
            country,
            size,
        })
    }

    /// Someone who is so many metres into this cell, by their number. `gone` are the
    /// metres that their legs have made, and with it how fast they go as a share of
    /// the usual pace.
    pub fn walks(
        &self,
        (own, guise): (u64, Guise),
        into: f32,
        (gone, pace): (f64, f32),
        clock: f32,
        flow: Option<&Flow>,
        people: &People,
    ) -> Option<Someone> {
        let hop = self.hop;
        // Where a stream begins or ends they grow and shrink out of sight, before they
        // come out into a junction.
        let [begins, ends] = flow.map_or([0.0; 2], |f| f.mouths);
        let ends = [
            (hop.starts || begins > 0.0, hop.start + into - begins),
            (hop.ends || ends > 0.0, {
                let long = flow.map_or(hop.start + hop.length, |f| f.length);
                long - ends - hop.start - into
            }),
        ];
        let shown = ends.map(|(end, gap)| if end { smooth(gap / 6.0) } else { 1.0 });
        let shown = shown[0] * shown[1];
        if shown < 0.05 {
            return None;
        }
        let person = guise.person;
        let point = |into: f32| {
            let t = into / hop.length;
            let (at, way) = hop.course(t);
            let [middle, wide] = hop.row(t).walk;
            let apart = middle + wide * (share(own, 0) - 0.5);
            let mut apart = places::aside(&self.narrows, into, apart, [middle, wide]);
            if let Some(flow) = flow {
                apart += flow.detour(hop.start + into, middle);
            }
            [at[0] - way[1] * apart, at[1] + way[0] * apart]
        };
        let ([x, z], ahead) = (point(into), point(into + 0.2));
        let way = [ahead[0] - x, ahead[1] - z];
        let long = way[0].hypot(way[1]).max(1e-4);
        let height = hop.height(into / hop.length);
        let y = height.unwrap_or_else(|| terrain::height(x, z));
        let size = (0.95 + 0.09 * share(own, 8)) * shown * guise.size;
        let design = people.design(person);
        let stride = f64::from(design.recording(Move::Walk).stride * size);
        let steps = (Move::Walk, (gone / stride).rem_euclid(1.0) as f32);
        let mut motion = Motion::only(steps.0, steps.1);
        if pace < 0.99 {
            let what = Motion::idle(own >> 32);
            let time = clock + share(own, 24) * 60.0;
            motion.now = (what, time / design.recording(what).seconds);
            motion.share = smooth(pace);
        }
        Some(Someone {
            person,
            colours: person.colours(guise.country, own),
            position: [x, y + ROAD_TOP, z],
            forward: way.map(|v| v / long),
            size,
            girth: girth(own),
            motion,
        })
    }
}

/// Someone who stays at a place, if this instance is one.
pub fn staying(i: &Instance) -> Option<Staying> {
    let VisualKey::Person {
        pose,
        turn,
        country,
    } = i.key
    else {
        return None;
    };
    let place = |v: f32| (v * 7.0).floor() as i64 as u64 & 0xffff_ffff;
    let mut own = scramble(place(i.center[0]) << 32 ^ place(i.center[2]));
    if let Pose::Talk(talk) = pose {
        // A group comes and goes together, which the upper bits tell.
        const UPPER: u64 = 0xffff << 48;
        own = own & !UPPER | scramble(u64::from(talk.group)) & UPPER;
    }
    Some(Staying {
        pose,
        country,
        turn: f32::from(turn) * TAU / 256.0,
        position: i.center,
        own,
    })
}

/// Someone who stays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Staying {
    pub pose: Pose,
    pub country: Country,
    /// From the south toward the east.
    pub turn: f32,
    pub position: Vec3,
    pub own: u64,
}

impl Staying {
    /// Who that is, if they are there at this hour.
    pub fn meet(&self, faces: &mut Faces) -> Option<Guise> {
        let Self { own, country, .. } = *self;
        let now = faces.now();
        let can = |what: Move| move |p: Person| PEOPLE.design(p).can(what);
        let grown = |p: Person| !Person::CHILDREN.iter().any(|&(child, _)| child == p);
        // The upper bits of a group are alike, and its people are not.
        let mixed = scramble(own);
        let who = || match self.pose {
            Pose::Stand => Person::among(Person::GARDEN, own >> 40),
            Pose::Dance => Person::among(Person::DANCERS, own >> 40),
            Pose::Play => Person::among(Person::CHILDREN, own >> 40),
            Pose::Sit => country.one_of(&now, mixed, can(Move::Sit)),
            Pose::Sweep => country.one_of(&now, mixed, can(Move::Sweep)),
            Pose::Hammer | Pose::Watch => Person::Builder,
            Pose::Talk(talk) if talk.works => Person::Builder,
            Pose::Talk(_) | Pose::Browse => country.one_of(&now, mixed, grown),
            Pose::Wait => country.passer(&now, mixed),
        };
        let level = country.stays(self.pose, &now);
        let (person, size) = faces.meet(own, (share(own, 48) * 0.99, level), who)?;
        Some(Guise {
            person,
            country,
            size,
        })
    }

    pub fn at(&self, guise: Guise, clock: f32, people: &People) -> Someone {
        let Self { own, position, .. } = *self;
        let [x, y, z] = position;
        let way = [self.turn.sin(), self.turn.cos()];
        let mut size = (0.95 + 0.09 * share(own, 8)) * guise.size;
        let person = guise.person;
        let cup = share(own, 40) < 0.2 && people.design(person).can(Move::Drink);
        let (position, forward, motion) = match self.pose {
            Pose::Wait | Pose::Browse if cup => {
                (position, way, Motion::drinking(people, person, clock, own))
            }
            Pose::Stand | Pose::Wait | Pose::Browse | Pose::Watch => {
                (position, way, Motion::standing(people, person, clock, own))
            }
            Pose::Talk(talk) => {
                let motion = Motion::talking(people, person, clock, own, talk);
                (position, way, motion)
            }
            Pose::Sit => {
                // The seat is as high for everyone.
                size = guise.size;
                (position, way, Motion::sitting(people, person, clock, own))
            }
            Pose::Sweep | Pose::Hammer => {
                size = guise.size;
                let what = if self.pose == Pose::Sweep {
                    Move::Sweep
                } else {
                    Move::Hammer
                };
                let rounds = pace(clock, own) / people.design(person).recording(what).seconds;
                (position, way, Motion::only(what, rounds))
            }
            // Everyone keeps the same time.
            Pose::Dance => (position, way, Motion::only(Move::Dance, clock * 2.1 / TAU)),
            // Round and round at a run, each at a pace of their own.
            Pose::Play => {
                const ROUND: f32 = 0.9;
                size *= 0.94;
                let round = clock * (1.3 + 0.7 * share(own, 16)) + share(own, 24) * TAU;
                let (s, c) = round.sin_cos();
                let stride = people.design(person).recording(Move::Run).stride;
                let at = [x + c * ROUND, y, z + s * ROUND];
                let run = Motion::only(Move::Run, round * ROUND / (stride * size));
                (at, [-s, c], run)
            }
        };
        Someone {
            person,
            colours: person.colours(guise.country, own),
            position,
            forward,
            size,
            girth: girth(own),
            motion,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{people::PEOPLE, roads::Passage, sky::Moment};
    use std::collections::{HashMap, HashSet};

    /// Walkers of a straight eastward road, away from both of its ends.
    fn street(cells: usize, spacing: u8) -> Vec<Walker> {
        let mut street: Vec<Walker> = Passage::street(cells + 2)
            .into_iter()
            .map(|p| Walker {
                hop: p.hop,
                spacing,
                country: Country::China,
                narrows: Narrows::default(),
            })
            .collect();
        street.remove(0);
        street.pop();
        street
    }

    /// Everyone on it who is out.
    fn walk(street: &[Walker], faces: &mut Faces, clock: f32) -> Vec<Someone> {
        let mut out = Vec::new();
        for w in street {
            for (passer, into, gone) in w.at(clock) {
                let Some(guise) = w.meet(faces, passer) else {
                    continue;
                };
                let who = (passer.own, guise);
                out.extend(w.walks(who, into, (gone, 1.0), clock, None, &PEOPLE));
            }
        }
        out
    }

    #[test]
    fn those_who_wait_for_a_light_come_to_a_stand() {
        let street = street(6, 28);
        let guise = Guise {
            person: Person::Casual,
            country: Country::China,
            size: 1.0,
        };
        let at = |pace: f32| {
            let who = (77, guise);
            let someone = street[2].walks(who, 3.0, (100.0, pace), 9.0, None, &PEOPLE);
            someone.unwrap().motion
        };
        assert_eq!(at(1.0).now.0, Move::Walk);
        let (slow, still) = (at(0.5), at(0.0));
        assert!(slow.now.0 != Move::Walk && slow.next.0 == Move::Walk);
        assert!(slow.share > 0.0 && slow.share < 1.0);
        assert_eq!((still.now.0, still.share), (slow.now.0, 0.0));
        // Their legs stop where they were.
        assert_eq!(slow.next, still.next);
    }

    #[test]
    fn those_who_stand_change_now_and_then_without_a_jump() {
        for own in 0..20u64 {
            let own = scramble(own);
            let mut seen = HashSet::new();
            let mut last: Option<Motion> = None;
            for i in 0..4000 {
                let m = Motion::standing(&PEOPLE, Person::Dress, i as f32 * 0.05, own);
                seen.insert(m.now.0);
                assert!((0.0..=1.0).contains(&m.share));
                if let Some(last) = last.filter(|l| l.now.0 != m.now.0) {
                    assert!(last.share > 0.9 && m.share < 0.1, "{last:?} {m:?}");
                    assert_eq!(last.next.0, m.now.0);
                }
                last = Some(m);
            }
            assert!(seen.len() > 1, "{own}");
        }
    }

    #[test]
    fn walkers_go_on_from_cell_to_cell_and_stay_the_same() {
        let street = street(120, 28);
        let walk = |clock: f32| walk(&street, &mut Faces::default(), clock);
        for start in [0.0, 900.0] {
            let (one, two) = (walk(start), walk(start + 0.1));
            // About one in 28 m.
            assert!((45..=95).contains(&one.len()), "{}", one.len());
            let same = one.iter().filter(|a| {
                two.iter().any(|b| {
                    let step = b.position[0] - a.position[0];
                    b.person == a.person && b.colours == a.colours && (step - 0.13).abs() < 0.01
                })
            });
            assert!(same.count() + 2 >= one.len());
            for (i, a) in one.iter().enumerate() {
                for b in &one[i + 1..] {
                    assert!((a.position[0] - b.position[0]).abs() > 3.0, "too close");
                }
            }
        }
        let quiet: usize = street_count(120);
        assert!((5..=40).contains(&quiet), "{quiet}");
    }

    fn street_count(spacing: u8) -> usize {
        let street = street(120, spacing);
        walk(&street, &mut Faces::default(), 5.0).len()
    }

    #[test]
    fn streets_show_everyone_in_many_colours_over_a_year() {
        for country in Country::ALL {
            let mut street = street(150, 28);
            street.iter_mut().for_each(|w| w.country = country);
            let mut seen = HashSet::new();
            let mut tops: HashMap<Person, HashSet<u32>> = HashMap::new();
            for part in 0..60 {
                let now = Moment {
                    hour: 6.0 + part as f32 * 0.25,
                    degrees: (part % 4) as f32 * 9.0,
                    falling: 0.0,
                };
                let mut faces = Faces::default();
                faces.begin(now, 0.0);
                for s in walk(&street, &mut faces, part as f32 * 900.0) {
                    seen.insert(s.person);
                    tops.entry(s.person).or_default().insert(s.colours.top);
                    assert!((0.94..1.05).contains(&s.size));
                }
            }
            let coats = [Person::Puffer, Person::Trench];
            for person in Person::ALL {
                let warm = country == Country::Singapore && coats.contains(&person);
                assert_eq!(seen.contains(&person), !warm, "{person:?} {country:?}");
            }
            for (person, tops) in tops {
                let all: HashSet<_> = person.cloth(country).0.iter().collect();
                assert_eq!(tops.len(), all.len(), "{person:?} {country:?}");
            }
        }
    }

    #[test]
    fn a_street_is_full_in_the_morning_and_empty_at_night() {
        let street = street(120, 28);
        let count = |hour: f32| {
            let mut faces = Faces::default();
            faces.begin(
                Moment {
                    hour,
                    ..Moment::studio()
                },
                0.0,
            );
            walk(&street, &mut faces, 700.0).len()
        };
        let (rush, noon, night) = (count(8.0), count(10.5), count(3.0));
        assert!(rush as f32 > 1.6 * noon as f32, "{rush} {noon}");
        assert!(night * 8 < noon, "{night} {noon}");
    }

    /// All that someone can do at a place.
    fn poses() -> Vec<Pose> {
        let talk = |one, works| {
            Pose::Talk(Talk {
                group: 77,
                one,
                of: 2,
                works,
            })
        };
        let more = [
            Pose::Sit,
            Pose::Browse,
            Pose::Wait,
            Pose::Sweep,
            Pose::Hammer,
            Pose::Watch,
        ];
        let mut all = vec![talk(0, false), talk(1, false), talk(0, true)];
        all.extend(more);
        all
    }

    #[test]
    fn everyone_does_what_they_came_for_with_what_it_takes() {
        for country in Country::ALL {
            for (pose, own) in poses()
                .into_iter()
                .flat_map(|p| (0..60).map(move |n| (p, n)))
            {
                let staying = Staying {
                    pose,
                    country,
                    turn: 0.0,
                    position: [1300.0, 4.0, 1400.0],
                    // Low enough to be there.
                    own: scramble(own) & !(0xff << 48),
                };
                let mut faces = Faces::default();
                faces.begin(Moment::studio(), 0.0);
                let guise = staying.meet(&mut faces).expect("someone at half past ten");
                let design = PEOPLE.design(guise.person);
                let works = matches!(pose, Pose::Hammer | Pose::Watch)
                    || matches!(pose, Pose::Talk(t) if t.works);
                assert!(!works || guise.person == Person::Builder);
                let mut last: Option<Motion> = None;
                for i in 0..600 {
                    let s = staying.at(guise, i as f32 * 0.1, &PEOPLE);
                    let m = s.motion;
                    for (what, _) in [m.now, m.next] {
                        assert!(design.can(what), "{:?} cannot {what:?}", guise.person);
                    }
                    match pose {
                        Pose::Sweep => assert_eq!(s.holds(), Some(Thing::Broom)),
                        Pose::Hammer => assert_eq!(s.holds(), Some(Thing::Hammer)),
                        Pose::Wait | Pose::Browse => {
                            assert!(matches!(s.holds(), None | Some(Thing::Cup)));
                        }
                        _ => assert_eq!(s.holds(), None),
                    }
                    if let Some(last) = last.filter(|l| l.now.0 != m.now.0) {
                        assert_eq!(last.next.0, m.now.0, "{pose:?} jumps");
                        assert!(last.share > 0.8 && m.share < 0.2);
                    }
                    last = Some(m);
                }
            }
        }
    }

    #[test]
    fn a_group_comes_together_and_takes_turns_to_speak() {
        let mut spoke = HashSet::new();
        for group in 0..40 {
            let all: Vec<Staying> = places::group(group, 3, false, 0.3)
                .map(|(pose, [x, z], turn)| {
                    let at = [1300.0 + x, 4.0, 1400.0 + z];
                    staying(&stand(pose, at, turn, Country::Korea)).unwrap()
                })
                .collect();
            let mut faces = Faces::default();
            faces.begin(Moment::studio(), 0.0);
            let met: Vec<_> = all.iter().map(|s| s.meet(&mut faces)).collect();
            let there = met.iter().flatten().count();
            assert!(there == 0 || there == 3, "{there} of a group");
            let Some(met) = met.into_iter().collect::<Option<Vec<_>>>() else {
                continue;
            };
            for i in 0..300 {
                let speak = all.iter().zip(&met).enumerate().filter(|(_, (s, guise))| {
                    let motion = s.at(**guise, i as f32 * 0.25, &PEOPLE).motion;
                    motion.now.0 == Move::Talk
                });
                let speak: Vec<usize> = speak.map(|(k, _)| k).collect();
                assert_eq!(speak.len(), 1, "speak at once");
                spoke.insert(speak[0]);
            }
        }
        assert_eq!(spoke.len(), 3);
    }

    #[test]
    fn those_who_stay_keep_to_their_place() {
        for (n, pose) in [Pose::Stand, Pose::Dance, Pose::Play]
            .into_iter()
            .enumerate()
        {
            let place = [1300.0 + n as f32 * 3.0, 4.0, 1400.0];
            let instance = Instance {
                center: place,
                half: [0.4, 1.0, 0.4],
                turn: 0.0,
                key: VisualKey::Person {
                    pose,
                    turn: 64,
                    country: Country::Japan,
                },
                layer: crate::scene::Layer::Opaque,
            };
            let staying = staying(&instance).unwrap();
            // Before breakfast, after school or by day.
            let hour = [12.0, 7.0, 16.5][n];
            let mut faces = Faces::default();
            faces.begin(
                Moment {
                    hour,
                    ..Moment::studio()
                },
                0.0,
            );
            // Not every place is taken, even then.
            let staying = Staying { own: 77, ..staying };
            let guise = staying.meet(&mut faces).unwrap();
            let first = staying.at(guise, 0.0, &PEOPLE);
            for i in 0..200 {
                let s = staying.at(guise, i as f32 * 0.05, &PEOPLE);
                assert_eq!((s.person, s.colours), (first.person, first.colours));
                let away = (s.position[0] - place[0]).hypot(s.position[2] - place[2]);
                assert!(away < 1.0 && s.position[1] == 4.0, "{pose:?} {away}");
            }
            let child = matches!(first.person, Person::Schoolgirl | Person::Schoolboy);
            assert_eq!(child, pose == Pose::Play);
        }
    }
}
