//! Where people stay a while: on benches, at bus stops, before shop windows and on
//! building sites, and how those who pass go round them. Ambient only. Who is there at
//! an hour is up to [the habits](super::habits).
use super::{ROAD_TOP, scramble, smooth};
use crate::{
    camera::Vec3,
    models::{Country, Pose, Street, Talk},
    roads::{Furniture, Hop, Post},
    scene::{Instance, Layer, VisualKey},
    terrain,
};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Somebody who stays at a place, and the way they look, from the south toward the east.
pub fn stand(pose: Pose, at: Vec3, turn: f32, country: Country) -> Instance {
    Instance {
        center: at,
        half: [0.4, 1.0, 0.4],
        turn: 0.0,
        key: VisualKey::Person {
            pose,
            turn: (turn / TAU * 256.0).round() as i32 as u8,
            country,
        },
        layer: Layer::Opaque,
    }
}

/// Some who stand together and talk. Each gets their place from the middle and the way
/// they look. Two stand face to face along the way of `turn`.
pub fn group(
    group: u16,
    of: u8,
    works: bool,
    turn: f32,
) -> impl Iterator<Item = (Pose, [f32; 2], f32)> {
    let apart = if of < 3 { 0.54 } else { 0.62 };
    (0..of).map(move |one| {
        // Nobody stands on an even circle.
        let own = scramble(u64::from(group) << 8 | u64::from(one));
        let by = (own % 100) as f32 / 100.0 - 0.5;
        let way = turn + f32::from(one) / f32::from(of) * TAU + by * 0.4;
        let far = apart + by * 0.12;
        let talk = Talk {
            group,
            one,
            of,
            works,
        };
        (
            Pose::Talk(talk),
            [way.sin() * far, way.cos() * far],
            way + PI,
        )
    })
}

/// Seats at a bus stop, along it and out toward the road, as the
/// [models](../../../../tools/buildings/streets.py) have them.
fn seats(country: Country) -> &'static [[f32; 2]] {
    match country {
        Country::China => &[[-0.62, -0.38], [0.02, -0.38], [0.66, -0.38]],
        Country::Japan => &[[-1.30, -0.38], [-0.62, -0.38], [0.08, -0.38]],
        Country::Korea => &[[-1.68, -0.38], [-0.92, -0.38], [-0.20, -0.38]],
        // A rail to lean on is all there is.
        Country::Singapore => &[],
    }
}

/// Where the others wait there, and the way they look against the way to the road.
fn waiting(country: Country) -> &'static [([f32; 2], f32)] {
    const AHEAD: f32 = -FRAC_PI_2;
    match country {
        // Close together, and whoever is first gets on.
        Country::China => &[
            ([1.42, 0.02], 0.3),
            ([1.95, -0.30], -0.2),
            ([-1.38, 0.10], 0.5),
            ([-1.92, -0.22], 0.1),
            ([2.30, 0.16], 0.6),
        ],
        // One behind the other from the pole.
        Country::Japan => &[
            ([0.86, 0.10], 0.0),
            ([1.58, 0.13], AHEAD),
            ([2.32, 0.10], AHEAD),
            ([3.04, 0.14], AHEAD),
        ],
        Country::Korea => &[
            ([0.62, 0.04], 0.2),
            ([1.40, -0.24], -0.3),
            ([2.20, 0.12], 0.7),
        ],
        Country::Singapore => &[
            ([-0.24, 0.02], 0.1),
            ([0.62, 0.04], -0.2),
            ([1.70, -0.10], 0.6),
            ([-1.60, 0.12], 0.4),
        ],
    }
}

/// Those who stay at something beside a road. `busy` is the share of the places there
/// that anybody ever takes, which is less in a quiet street.
pub fn beside(out: &mut Vec<Instance>, country: Country, post: &Post, busy: f32) {
    let ground = |[x, z]: [f32; 2]| terrain::height(x, z) + ROAD_TOP;
    let (s, c) = post.turn.sin_cos();
    let spot = |[u, v]: [f32; 2]| [post.at[0] + u * c + v * s, post.at[1] - u * s + v * c];
    let own = |k: usize| scramble(u64::from(post.own) << 24 ^ u64::from(post.line) ^ k as u64);
    let taken = |k: usize| ((own(k) % 1000) as f32) < busy * 1000.0;
    // Seats are as high as what they belong to stands.
    let seat = ground(post.at);
    let mut put = |pose, at: [f32; 2], y: Option<f32>, turn: f32| {
        let [x, z] = spot(at);
        let y = y.unwrap_or_else(|| ground([x, z]));
        out.push(stand(pose, [x, y, z], post.turn + turn, country));
    };
    match post.what {
        Furniture::Street(Street::Bench) => {
            for (k, u) in [-0.40, 0.40].into_iter().enumerate() {
                if taken(k) {
                    put(Pose::Sit, [u, 0.02], Some(seat), 0.0);
                }
            }
        }
        Furniture::Street(Street::Shelter) => {
            for (k, &at) in seats(country).iter().enumerate() {
                if taken(k) {
                    put(Pose::Sit, at, Some(seat), 0.0);
                }
            }
            for (k, &(at, turn)) in waiting(country).iter().enumerate() {
                if taken(k + 8) {
                    put(Pose::Wait, at, None, turn);
                }
            }
        }
        Furniture::Group if taken(0) => {
            let (number, of) = (own(1) as u16, if own(2) % 3 == 0 { 3 } else { 2 });
            let turn = FRAC_PI_2 + (own(3) % 100) as f32 / 100.0 - 0.5;
            for (pose, at, turn) in group(number, of, false, turn) {
                put(pose, at, None, turn);
            }
        }
        Furniture::Sweeper if taken(0) => {
            let along = if own(1).is_multiple_of(2) { 1.0 } else { -1.0 };
            put(Pose::Sweep, [0.0; 2], None, along * (FRAC_PI_2 - 0.35));
        }
        _ => {}
    }
}

/// A place beside a stretch of road where the sidewalk is narrower.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Narrow {
    /// Metres into the stretch, and half of how long it is.
    into: f32,
    long: f32,
    /// Metres from the middle line that those who pass have left.
    limit: f32,
}

/// The narrow places of a stretch of road, and those just before and after it.
pub type Narrows = [Option<Narrow>; 4];

/// Metres in which those who pass give way.
const EASE: f32 = 2.6;

/// What stands on the sidewalk of a stretch of road.
pub fn narrows<'a>(hop: &Hop, posts: impl Iterator<Item = &'a Post>) -> Narrows {
    let middle = hop.row(0.5).walk[0];
    let mut out = [None; 4];
    let found = posts.filter_map(|post| {
        // How long it is, and how far it reaches toward the road.
        let (long, reach) = match post.what {
            Furniture::Street(Street::Bench) => (0.9, 0.80),
            Furniture::Street(Street::Shelter) => (3.0, 0.52),
            Furniture::Group => (1.0, 0.70),
            Furniture::Sweeper => (1.2, 0.55),
            _ => return None,
        };
        let (into, apart) = beyond(hop, post.at)?;
        let near = -(long + EASE)..hop.length + long + EASE;
        let beside = apart * middle > 0.0 && (apart.abs() - middle.abs()).abs() < 2.5;
        (near.contains(&into) && beside).then_some(Narrow {
            into,
            long,
            limit: apart.abs() - reach,
        })
    });
    for (to, narrow) in out.iter_mut().zip(found) {
        *to = Some(narrow);
    }
    out
}

/// How many metres into a stretch of road a point lies, or before and after it, and how
/// far from its middle line. None if it is far away.
fn beyond(hop: &Hop, at: [f32; 2]) -> Option<(f32, f32)> {
    let [x, z] = hop.course(0.5).0;
    if (at[0] - x).hypot(at[1] - z) > hop.length * 0.5 + 12.0 {
        return None;
    }
    let mut t = 0.5;
    let mut found = (0.0, 0.0);
    // A few steps along the way lead to the nearest point of a gentle curve.
    for _ in 0..4 {
        let ([x, z], way) = hop.course(t);
        let to = [at[0] - x, at[1] - z];
        let along = to[0] * way[0] + to[1] * way[1];
        found = (t * hop.length + along, to[1] * way[0] - to[0] * way[1]);
        t = (t + along / hop.length).clamp(0.0, 1.0);
    }
    Some(found)
}

/// How far from the middle line someone goes who would usually keep `apart` from it.
/// `walk` are the middle and the width of the sidewalk that they use.
pub fn aside(narrows: &Narrows, into: f32, apart: f32, walk: [f32; 2]) -> f32 {
    let [middle, wide] = [walk[0].abs(), walk[1].abs()];
    let (inner, outer) = (middle - wide / 2.0, middle + wide / 2.0);
    let mut far = apart.abs();
    for n in narrows.iter().flatten() {
        let by = 1.0 - smooth(((into - n.into).abs() - n.long) / EASE);
        if by <= 0.0 || n.limit >= outer || outer - inner < 0.01 {
            continue;
        }
        let low = inner.min(n.limit - 0.10).max(inner - 0.25);
        let share = (apart.abs() - inner) / (outer - inner);
        let own = low + share * (n.limit - low).max(0.0);
        far += (own.min(far) - far) * by;
    }
    far * apart.signum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roads::Passage;

    fn post(what: Furniture, at: [f32; 2], turn: f32) -> Post {
        Post {
            what,
            at,
            turn,
            own: 7,
            line: 9,
            middle: false,
            paved: true,
        }
    }

    /// Someone of a scene: their place and the way they look.
    fn way(i: &Instance) -> [f32; 2] {
        let VisualKey::Person { turn, .. } = i.key else {
            panic!("nobody");
        };
        let turn = f32::from(turn) * TAU / 256.0;
        [turn.sin(), turn.cos()]
    }

    #[test]
    fn a_full_stop_has_people_who_sit_and_wait() {
        let shelter = Furniture::Street(Street::Shelter);
        for country in Country::ALL {
            let mut out = Vec::new();
            // The road is to the east.
            let at = [1300.0, 1400.0];
            beside(&mut out, country, &post(shelter, at, FRAC_PI_2), 1.0);
            assert_eq!(out.len(), seats(country).len() + waiting(country).len());
            for (i, a) in out.iter().enumerate() {
                assert!((a.center[0] - at[0]).abs() < 0.5, "off the sidewalk");
                assert!((a.center[2] - at[1]).abs() < 3.4);
                for b in &out[i + 1..] {
                    let gap = (a.center[0] - b.center[0]).hypot(a.center[2] - b.center[2]);
                    assert!(gap > 0.55, "{country:?} {gap}");
                }
            }
            let ahead = out.iter().filter(|i| way(i)[0] > 0.7).count();
            // In Japan they look at the back of whoever came before.
            let row = usize::from(country == Country::Japan) * 3;
            assert_eq!(ahead + row, out.len(), "{country:?}");
            let mut none = Vec::new();
            beside(&mut none, country, &post(shelter, at, 0.0), 0.0);
            assert!(none.is_empty());
        }
    }

    #[test]
    fn those_who_talk_look_at_each_other() {
        for of in [2, 3] {
            let all: Vec<_> = group(501, of, false, 0.7).collect();
            assert_eq!(all.len(), usize::from(of));
            for &(_, [x, z], turn) in &all {
                let far = x.hypot(z);
                assert!((0.45..0.7).contains(&far));
                // Toward the middle.
                let toward = -(x * turn.sin() + z * turn.cos()) / far;
                assert!(toward > 0.99, "{toward}");
            }
        }
    }

    #[test]
    fn whoever_passes_a_bench_keeps_off_it_without_a_jump() {
        let street = Passage::street(4);
        let (a, b) = (street[1].hop, street[2].hop);
        for side in [-1.0, 1.0] {
            let [middle, wide] = a.row(0.5).walk;
            let walk = [middle.abs() * side, wide];
            // A bench right where one stretch goes over into the next.
            let ([x, z], way) = a.course(1.0);
            let off = side * (middle.abs() + wide / 2.0 + 0.5);
            let at = [x - way[1] * off, z + way[0] * off];
            let bench = post(Furniture::Street(Street::Bench), at, 0.0);
            let mirrored = |hop: Hop| {
                let mut hop = hop;
                hop.rows.iter_mut().for_each(|r| r.walk = walk);
                (hop, narrows(&hop, [&bench].into_iter()))
            };
            let both = [mirrored(a), mirrored(b)];
            assert!(both.iter().all(|(_, n)| n[0].is_some()), "{both:?}");
            for share in [-0.5, 0.0, 0.5] {
                let usual = walk[0] + side * wide * share;
                let mut last: Option<f32> = None;
                for i in 0..(2.0 * a.length * 10.0) as i32 {
                    let along = i as f32 / 10.0;
                    let (k, into) = if along < a.length {
                        (0, along)
                    } else {
                        (1, along - a.length)
                    };
                    let now = aside(&both[k].1, into, usual, walk);
                    if let Some(last) = last {
                        assert!((now - last).abs() < 0.1, "jumps from {last} to {now}");
                    }
                    if (along - a.length).abs() < 0.5 {
                        assert!(now.abs() < off.abs() - 0.75, "walks through");
                    }
                    if (along - a.length).abs() > 4.0 {
                        assert_eq!(now, usual);
                    }
                    last = Some(now);
                }
            }
        }
    }
}
