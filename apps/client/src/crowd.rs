//! Who walks along the [roads](crate::roads) and who stays on open ground: what
//! they wear, where each one is at a moment and how their joints bend. Ambient
//! only: nobody here is a simulated resident, and nobody is ever stored.
use crate::{
    camera::Vec3,
    models::Pose,
    people::{Joints, Person},
    roads::Flow,
    scene::{Instance, VisualKey, Walker},
    terrain,
    traffic::{scramble, smooth},
};
use std::f32::consts::{PI, TAU};

/// Metres per second, for everyone in a stream: nobody overtakes.
const PACE: f64 = 1.3;
/// Metres from one place in a stream to the next, and how far one may stray.
const GAP: f64 = 8.0;
const STRAY: f64 = 4.5;
/// The road lies this far above the ground.
const ROAD_TOP: f32 = 0.06;
/// How far a foot lands ahead of the hip and leaves behind it, in lengths of the
/// leg from hip to ankle.
const AHEAD: f32 = 0.30;
const BEHIND: f32 = 0.50;
/// How far the heel has risen by then, and how far the foot is lifted.
const HEEL: f32 = 0.0875;
const LIFT: f32 = 0.06;
/// Arms hang a little away from the hips.
const REST: f32 = 0.07;

/// What someone's skin, hair, top and trousers look like.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Colours {
    pub skin: u32,
    pub hair: u32,
    pub top: u32,
    pub bottom: u32,
}

/// How far the joints are bent, in radians. The left side comes first, and
/// forward is above zero.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stance {
    pub hips: [f32; 2],
    pub knees: [f32; 2],
    pub feet: [f32; 2],
    pub shoulders: [f32; 2],
    pub elbows: [f32; 2],
    /// Arms lifted to the side.
    pub raised: [f32; 2],
    /// The shoulders against the hips, about the vertical.
    pub twist: f32,
    /// How far the body sinks, in metres.
    pub sink: f32,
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
    pub stance: Stance,
}

const SKIN: &[u32] = &[
    0xdfb595, 0xd9ac8a, 0xd3a380, 0xcc9a75, 0xc18d68, 0xb37c58, 0x9f6b49, 0x7a4e35,
];
const HAIR: &[u32] = &[
    0x15110f, 0x15110f, 0x1b1512, 0x1d1613, 0x241a15, 0x2f211a, 0x48301f, 0x6b4527,
];
const GREY: &[u32] = &[0xb9b6b0, 0xa19d97, 0xd2cfc9, 0x86827c, 0x57524d];
const DENIM: &[u32] = &[
    0x2c3e5a, 0x3a5072, 0x223046, 0x5b7391, 0x1f2125, 0x2a2c31, 0x8a7a61, 0x6d6a5e, 0x4b5144,
];
const SUITS: &[u32] = &[0x232a38, 0x2b2e34, 0x1a1b1f, 0x3a3f49, 0x4a4440, 0x2c3b52];

impl Person {
    /// Who walks along a street, and how often.
    const STREET: &'static [(Person, u8)] = &[
        (Person::Casual, 11),
        (Person::Student, 9),
        (Person::Clerk, 8),
        (Person::Engineer, 8),
        (Person::Puffer, 5),
        (Person::Builder, 3),
        (Person::Grandfather, 5),
        (Person::Dress, 9),
        (Person::Manager, 8),
        (Person::Trench, 6),
        (Person::Jumper, 9),
        (Person::Runner, 5),
        (Person::Gardener, 5),
        (Person::Grandmother, 5),
        (Person::Schoolgirl, 4),
        (Person::Schoolboy, 4),
    ];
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

    /// What the right hand holds keeps that arm still.
    fn carries(self) -> bool {
        matches!(
            self,
            Self::Clerk | Self::Manager | Self::Jumper | Self::Grandmother
        )
    }

    /// The colours of the top and of the trousers or skirt.
    fn cloth(self) -> (&'static [u32], &'static [u32]) {
        const MUTED: &[u32] = &[0x26282d, 0x3a3a3c, 0x4d4a44, 0x2c3a4c, 0x5a5148];
        match self {
            Self::Student => (
                &[
                    0x8f9499, 0x2b2d31, 0x3c5a45, 0x7d2b32, 0x31476b, 0xe2dfd6, 0xc98a2f,
                ],
                DENIM,
            ),
            Self::Clerk => (SUITS, SUITS),
            Self::Casual => (
                &[
                    0xf1efe9, 0xf1efe9, 0x202225, 0x2f4b73, 0x9aa7a0, 0xb8473d, 0xd8b25a, 0x5b7f6c,
                ],
                DENIM,
            ),
            Self::Engineer => (
                &[0xdfe7ef, 0xf0efe9, 0xb7c9dd, 0x7f96b3, 0xd9cdbd, 0x54606e],
                &[0x2a2f3a, 0x35373b, 0x6f6452, 0x44474b, 0x23262c],
            ),
            Self::Puffer => (
                &[0x1f2226, 0x2c4a6e, 0xb5402f, 0x4d5b43, 0xc9932e, 0x74787c],
                DENIM,
            ),
            Self::Builder => (
                &[0x4a5562, 0x2d3c55, 0x6b6a64],
                &[0x33415a, 0x55524a, 0x2b2e33],
            ),
            Self::Grandfather => (
                &[0x6d5c48, 0x5b6350, 0x7a7468, 0x4a4f5b, 0x7c4238],
                &[0x4d4a44, 0x3a3b3d, 0x6c6252],
            ),
            Self::Dress => (
                &[
                    0xf0ead9, 0xc8574e, 0xe9b9b2, 0x6f93b6, 0x4f7a63, 0xe2bf57, 0x2f3b57,
                ],
                MUTED,
            ),
            Self::Manager => (
                &[0x23262d, 0xd9cfbf, 0x6b7382, 0x7a3b42, 0x32435e, 0xe9e5db],
                &[0x1e2025, 0x2c3140, 0x4a443f],
            ),
            Self::Trench => (
                &[0xc7a878, 0xc7a878, 0x8a6e4d, 0x2b3142, 0xa9a49a, 0x5e2f33],
                &[0x1f2024, 0x2c3a4c, 0xe5e0d5],
            ),
            Self::Jumper => (
                &[0xece5d8, 0xe3b7b0, 0x9db4a3, 0xb7a6cf, 0xd99a4e, 0x7b8fa8],
                &[0x2b3448, 0x6d5648, 0x9c9282, 0x33483d, 0xcfc5b2],
            ),
            Self::Runner => (
                &[0xe56f61, 0x47b0a5, 0xf0efe9, 0x7a69b8, 0x2f6fb0, 0xf0c23c],
                &[0x1c1d21, 0x23283a, 0x44474d],
            ),
            Self::Gardener => (
                &[0xf3f0e8, 0xe7c9a7, 0xa9c3cf, 0xd78a7e, 0xcfd3a8],
                &[0xe4dccb, 0x7f8f7a, 0x4a5a74, 0xb08a62],
            ),
            Self::Grandmother => (
                &[0x8d2f45, 0x5c3d6e, 0x2f6d6a, 0xb4574a, 0x3d4a77, 0x9b6a8a],
                MUTED,
            ),
            Self::Schoolgirl => (
                &[0xf3f1eb, 0xf3f1eb, 0xf2d9dc],
                &[0x27324d, 0x7a2a33, 0x3b5a4a],
            ),
            Self::Schoolboy => (
                &[0x4f9bd0, 0xe2574c, 0xf1efe9, 0x57a56c, 0xf0b73a],
                &[0x27324d, 0x7c6b50, 0x3f4247],
            ),
        }
    }

    fn colours(self, own: u64) -> Colours {
        let one = |list: &[u32], shift: u32| list[(own >> shift) as usize % 251 % list.len()];
        let (tops, bottoms) = self.cloth();
        let old = matches!(self, Self::Grandfather | Self::Grandmother);
        let top = one(tops, 24);
        Colours {
            // Most are fair, and a few are not.
            skin: SKIN[((own >> 8 & 7).min(own >> 11 & 7)) as usize],
            hair: one(if old { GREY } else { HAIR }, 16),
            top,
            // A suit is of one cloth.
            bottom: if self == Self::Clerk {
                top
            } else {
                one(bottoms, 32)
            },
        }
    }
}

/// One leg at a share of its cycle, as the angles of hip, knee and foot. It
/// lands at 0 and leaves the ground at a half. The body stands `sink` metres
/// lower than with straight legs.
fn leg(j: &Joints, cycle: f32, sink: f32) -> [f32; 3] {
    let (thigh, shin) = (j.hip - j.knee, j.knee - j.ankle);
    let long = thigh + shin;
    let t = cycle.rem_euclid(1.0) * 2.0;
    // Where the ankle is from the hip, and how the sole tilts.
    let (ahead, up, sole) = if t < 1.0 {
        // The ground carries it back at an even pace.
        let heel = smooth((t - 0.55) / 0.45);
        let sole = 0.24 * (1.0 - smooth(t / 0.16)) - 0.52 * heel;
        (AHEAD - (AHEAD + BEHIND) * t, HEEL * heel, sole)
    } else {
        let t = t - 1.0;
        let ahead = (AHEAD + BEHIND) * smooth(t) - BEHIND;
        let up = HEEL * (1.0 - smooth(t)) + LIFT * (PI * t).sin();
        (ahead, up, 0.76 * smooth(t) - 0.52)
    };
    let (x, y) = (ahead * long, long - sink - up * long);
    let far = x.hypot(y).min(long * 0.999);
    let corner = |a: f32, b: f32, c: f32| ((a * a + b * b - c * c) / (2.0 * a * b)).clamp(-1., 1.);
    let knee = PI - corner(thigh, shin, far).acos();
    let hip = x.atan2(y) + corner(thigh, far, shin).acos();
    [hip, knee, sole - (hip - knee)]
}

impl Stance {
    /// How far one goes in a full cycle of both legs, in metres.
    fn stride(j: &Joints) -> f32 {
        2.0 * (AHEAD + BEHIND) * (j.hip - j.ankle)
    }

    /// Someone after this many cycles. Whatever stands on the ground stays there.
    fn walking(person: Person, j: &Joints, cycles: f32) -> Self {
        let long = j.hip - j.ankle;
        let turn = TAU * cycles;
        // Lowest with both feet on the ground.
        let sink = long * (0.034 + 0.012 * (2.0 * turn).cos());
        let [left, right] = [0.0, 0.5].map(|half| leg(j, cycles + half, sink));
        // Each arm swings with the other leg.
        let swing = turn.cos();
        let mut out = Self {
            hips: [left[0], right[0]],
            knees: [left[1], right[1]],
            feet: [left[2], right[2]],
            shoulders: [-0.40 * swing - 0.03, 0.40 * swing - 0.03],
            elbows: [0.34 - 0.20 * swing, 0.34 + 0.20 * swing],
            raised: [REST; 2],
            twist: 0.09 * swing,
            sink,
        };
        if person.carries() {
            out.shoulders[1] = 0.07 * swing;
            out.elbows[1] = 0.05;
        }
        if person == Person::Engineer {
            out.read();
        }
        out
    }

    /// On the way from this to another, at a share between 0 and 1.
    fn toward(&self, other: &Self, t: f32) -> Self {
        let one = |a: f32, b: f32| a + (b - a) * t;
        let both = |a: [f32; 2], b: [f32; 2]| [one(a[0], b[0]), one(a[1], b[1])];
        Self {
            hips: both(self.hips, other.hips),
            knees: both(self.knees, other.knees),
            feet: both(self.feet, other.feet),
            shoulders: both(self.shoulders, other.shoulders),
            elbows: both(self.elbows, other.elbows),
            raised: both(self.raised, other.raised),
            twist: one(self.twist, other.twist),
            sink: one(self.sink, other.sink),
        }
    }

    /// The right hand holds a phone before the face.
    fn read(&mut self) {
        self.shoulders[1] = 0.42;
        self.elbows[1] = 1.55;
        self.twist *= 0.3;
    }

    /// Someone who stands and breathes.
    fn standing(person: Person, clock: f32, own: f32) -> Self {
        let sway = (clock * 0.9 + own * 40.0).sin();
        let mut out = Self {
            shoulders: [0.05 + 0.03 * sway, 0.03 - 0.02 * sway],
            elbows: [0.22 + 0.04 * sway, 0.18 - 0.03 * sway],
            raised: [REST; 2],
            twist: 0.05 * (clock * 0.37 + own * 20.0).sin(),
            ..Self::default()
        };
        if person == Person::Engineer {
            out.read();
        }
        out
    }

    /// A step to either side with the arms up. Everyone keeps the same time.
    fn dancing(person: Person, clock: f32) -> Self {
        let beat = clock * 2.1;
        // One knee after the other.
        let lift = [beat.sin().max(0.0), (-beat.sin()).max(0.0)].map(|v| 0.7 * v * v);
        let wave = (beat * 2.0).sin();
        let mut out = Self {
            hips: lift,
            knees: lift.map(|v| 1.7 * v),
            feet: lift.map(|v| 0.7 * v),
            shoulders: [0.30 + 0.25 * wave, 0.30 - 0.25 * wave],
            elbows: [0.75 + 0.30 * wave, 0.75 - 0.30 * wave],
            raised: [1.15 + 0.55 * beat.sin(), 1.15 - 0.55 * beat.sin()],
            twist: 0.22 * beat.sin(),
            sink: 0.0,
        };
        if person.carries() {
            out.shoulders[1] = 0.10 * wave;
            out.elbows[1] = 0.10;
            out.raised[1] = 0.12;
        }
        out
    }
}

/// A number in 0..1 from eight bits.
fn share(own: u64, shift: u32) -> f32 {
    (own >> shift & 255) as f32 / 255.0
}

/// The number of those who walk beside a stream, and how far their first place is into
/// it at zero. Vehicles of the same stream are picked with other numbers.
fn numbered(stream: u16) -> (u64, f64) {
    let stream = u64::from(stream) + (1 << 24);
    (stream, (scramble(stream) % 1024) as f64 / 1024.0 * GAP)
}

/// Who has a place there, if anyone, and how many metres they are ahead of an even
/// row. `spacing` are the metres from one to the next.
fn place(stream: u64, k: i64, spacing: u8) -> Option<(u64, f64)> {
    let own = scramble(stream << 32 ^ k as u64);
    let taken = GAP * 65536.0 / f64::from(spacing);
    let there = ((own & 0xffff) as f64) < taken;
    there.then(|| (scramble(own), (own >> 48) as f64 / 65536.0 * STRAY))
}

/// Everyone who comes to the beginning of a stream between two moments if nothing
/// holds them up: the second, and a number of their own.
pub fn places(stream: u16, spacing: u8, [from, to]: [f64; 2]) -> impl Iterator<Item = (f64, u64)> {
    let (stream, start) = numbered(stream);
    let first = ((-from * PACE - start) / GAP).ceil() as i64;
    let last = ((-to * PACE - start - STRAY) / GAP).floor() as i64;
    (last..=first).rev().filter_map(move |k| {
        let (own, stray) = place(stream, k, spacing)?;
        let moment = -(k as f64 * GAP + stray + start) / PACE;
        (from..to).contains(&moment).then_some((moment, own))
    })
}

impl Walker {
    /// Everyone in this cell now, where nobody waits. `joints` tells how a person is
    /// built.
    pub fn at(
        &self,
        clock: f32,
        flow: Option<&Flow>,
        joints: impl Fn(Person) -> Joints + Copy,
    ) -> impl Iterator<Item = Someone> {
        let hop = self.hop;
        let (stream, start) = numbered(hop.stream);
        let gone = f64::from(clock) * PACE + start;
        let behind = f64::from(hop.start) - gone;
        let first = ((behind - STRAY) / GAP).ceil() as i64;
        let last = ((behind + f64::from(hop.length)) / GAP).floor() as i64;
        (first..=last).filter_map(move |k| {
            let (own, stray) = place(stream, k, self.spacing)?;
            let along = k as f64 * GAP + stray;
            let into = (along - behind) as f32;
            if !(0.0..hop.length).contains(&into) {
                return None;
            }
            let gone = f64::from(clock) * PACE + along;
            self.walks(own, into, (gone, 1.0), clock, flow, joints)
        })
    }

    /// Someone who is so many metres into this cell, by their number. `gone` are the
    /// metres that their legs have made, and with it how fast they go as a share of
    /// the usual pace.
    pub fn walks(
        &self,
        own: u64,
        into: f32,
        (gone, pace): (f64, f32),
        clock: f32,
        flow: Option<&Flow>,
        joints: impl Fn(Person) -> Joints,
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
        let person = Person::among(Person::STREET, own >> 40);
        let j = joints(person);
        let point = |into: f32| {
            let t = into / hop.length;
            let (at, way) = hop.course(t);
            let [middle, wide] = hop.row(t).walk;
            let mut apart = middle + wide * (share(own, 0) - 0.5);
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
        let size = (0.95 + 0.09 * share(own, 8)) * shown;
        let full = gone / f64::from(Stance::stride(&j) * size);
        let mut stance = Stance::walking(person, &j, full.rem_euclid(1.0) as f32);
        if pace < 0.99 {
            let still = Stance::standing(person, clock, share(own, 16));
            stance = still.toward(&stance, smooth(pace));
        }
        Some(Someone {
            person,
            colours: person.colours(own),
            position: [x, y + ROAD_TOP, z],
            forward: way.map(|v| v / long),
            size,
            stance,
        })
    }
}

/// Someone who stays at a place, if this instance is one.
pub fn staying(i: &Instance) -> Option<Staying> {
    let VisualKey::Person { pose, turn } = i.key else {
        return None;
    };
    let place = |v: f32| (v * 7.0).floor() as i64 as u64 & 0xffff_ffff;
    Some(Staying {
        pose,
        turn: f32::from(turn) * TAU / 256.0,
        position: i.center,
        own: scramble(place(i.center[0]) << 32 ^ place(i.center[2])),
    })
}

/// Someone on open ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Staying {
    pub pose: Pose,
    /// From the south toward the east.
    pub turn: f32,
    pub position: Vec3,
    pub own: u64,
}

impl Staying {
    pub fn at(&self, clock: f32, joints: impl Fn(Person) -> Joints) -> Someone {
        let Self { own, position, .. } = *self;
        let [x, y, z] = position;
        let way = [self.turn.sin(), self.turn.cos()];
        let mut size = 0.95 + 0.09 * share(own, 8);
        let who = match self.pose {
            Pose::Stand => Person::GARDEN,
            Pose::Dance => Person::DANCERS,
            Pose::Play => Person::CHILDREN,
        };
        let person = Person::among(who, own >> 40);
        let j = joints(person);
        let (position, forward, stance) = match self.pose {
            Pose::Stand => (
                position,
                way,
                Stance::standing(person, clock, share(own, 16)),
            ),
            Pose::Dance => {
                let aside = 0.26 * (clock * 2.1).sin();
                let at = [x - way[1] * aside, y, z + way[0] * aside];
                (at, way, Stance::dancing(person, clock))
            }
            // Round and round at a run, each at a pace of their own.
            Pose::Play => {
                const ROUND: f32 = 0.9;
                size *= 0.94;
                let round = clock * (1.3 + 0.7 * share(own, 16)) + share(own, 24) * TAU;
                let (s, c) = round.sin_cos();
                let cycles = round * ROUND / (Stance::stride(&j) * size);
                let at = [x + c * ROUND, y, z + s * ROUND];
                (at, [-s, c], Stance::walking(person, &j, cycles))
            }
        };
        Someone {
            person,
            colours: person.colours(own),
            position,
            forward,
            size,
            stance,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{people::PEOPLE, roads::Passage};
    use std::collections::{HashMap, HashSet};

    fn joints(person: Person) -> Joints {
        PEOPLE.design(person).joints
    }

    /// Walkers of a straight eastward road, away from both of its ends.
    fn street(cells: usize, spacing: u8) -> Vec<Walker> {
        let mut street: Vec<Walker> = Passage::street(cells + 2)
            .into_iter()
            .map(|p| Walker {
                hop: p.hop,
                spacing,
            })
            .collect();
        street.remove(0);
        street.pop();
        street
    }

    /// Where the ankle of a leg is from the ground below the hip: ahead and up.
    fn ankle(j: &Joints, s: &Stance, side: usize) -> [f32; 2] {
        let (thigh, shin) = (j.hip - j.knee, j.knee - j.ankle);
        let (h, k) = (s.hips[side], s.hips[side] - s.knees[side]);
        [
            thigh * h.sin() + shin * k.sin(),
            j.hip - s.sink - thigh * h.cos() - shin * k.cos(),
        ]
    }

    #[test]
    fn feet_on_the_ground_do_not_slide() {
        for person in Person::ALL {
            let j = joints(person);
            let stride = Stance::stride(&j);
            // The first leg stands from 0 to a half.
            let at = |c: f32| ankle(&j, &Stance::walking(person, &j, c), 0);
            let planted = at(0.1)[0] + 0.1 * stride;
            for i in 0..=26 {
                let c = i as f32 / 100.0;
                let [ahead, up] = at(c);
                assert!(
                    (ahead + c * stride - planted).abs() < 0.02,
                    "{person:?} {c}"
                );
                assert!((up - j.ankle).abs() < 0.012, "{person:?} {c} {up}");
            }
            // Off the ground it never digs in, and it comes round smoothly.
            for i in 0..200 {
                let (a, b) = (at(i as f32 / 200.0), at((i + 1) as f32 / 200.0));
                assert!(a[1] > j.ankle - 0.012, "{person:?} {i}");
                assert!((a[0] - b[0]).hypot(a[1] - b[1]) < 0.05, "{person:?} {i}");
            }
            for i in 0..100 {
                let s = Stance::walking(person, &j, i as f32 / 100.0);
                assert!(s.knees.iter().all(|k| (0.0..1.4).contains(k)), "{s:?}");
                assert!(s.hips.iter().all(|h| h.abs() < 0.9), "{s:?}");
            }
        }
    }

    #[test]
    fn walkers_go_on_from_cell_to_cell_and_stay_the_same() {
        let street = street(120, 28);
        let walk = |clock: f32| -> Vec<Someone> {
            street
                .iter()
                .flat_map(|w| w.at(clock, None, joints))
                .collect()
        };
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
        street.iter().map(|w| w.at(5.0, None, joints).count()).sum()
    }

    #[test]
    fn a_street_shows_everyone_in_many_colours() {
        let street = street(150, 28);
        let mut seen = HashSet::new();
        let mut tops: HashMap<Person, HashSet<u32>> = HashMap::new();
        for half_hour in 0..30 {
            for w in &street {
                for s in w.at(half_hour as f32 * 1800.0, None, joints) {
                    seen.insert(s.person);
                    tops.entry(s.person).or_default().insert(s.colours.top);
                    assert!((0.94..1.05).contains(&s.size));
                }
            }
        }
        assert_eq!(seen.len(), Person::ALL.len(), "nobody is left at home");
        for (person, tops) in tops {
            assert_eq!(
                tops.len(),
                person.cloth().0.iter().collect::<HashSet<_>>().len(),
                "{person:?}"
            );
        }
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
                key: VisualKey::Person { pose, turn: 64 },
                layer: crate::scene::Layer::Opaque,
            };
            let staying = staying(&instance).unwrap();
            let first = staying.at(0.0, joints);
            for i in 0..200 {
                let s = staying.at(i as f32 * 0.05, joints);
                assert_eq!((s.person, s.colours), (first.person, first.colours));
                let away = (s.position[0] - place[0]).hypot(s.position[2] - place[2]);
                assert!(away < 1.0 && s.position[1] == 4.0, "{pose:?} {away}");
            }
            let child = matches!(first.person, Person::Schoolgirl | Person::Schoolboy);
            assert_eq!(child, pose == Pose::Play);
        }
    }
}
