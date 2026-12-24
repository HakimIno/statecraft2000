//! Lines that help to draw a road: round angles from its last point, the ways
//! that roads nearby would go on or turn off square, and places beside them
//! that leave room for whole squares. The pointer takes hold of one of them, or
//! of the place where two meet. How near it must be is a matter of what the
//! player sees, so it shrinks as the view comes closer.
use game_core::{
    curve::{Curve, ONE, Point, Way, cross, dot, length},
    net::{RoadNet, SHORTEST, taken},
    road::RoadKind,
    squares::SIDE,
};
use std::collections::BTreeSet;

/// What the pointer takes hold of besides the roads themselves.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Snaps {
    /// Round angles with the road that it leaves.
    pub angles: bool,
    /// Lengths of whole squares.
    pub lengths: bool,
    /// Lines from the roads nearby.
    pub lines: bool,
}

impl Snaps {
    pub const ALL: Self = Self {
        angles: true,
        lengths: true,
        lines: true,
    };
    pub const NONE: Self = Self {
        angles: false,
        lengths: false,
        lines: false,
    };
}

/// Pixels within which the pointer takes hold of something.
const PIXELS: f32 = 14.0;
/// How far from a road, in centimetres, its lines still help.
const FAR: i64 = 20_000;
/// Squares between two roads side by side: as many rows on each of them.
const ROWS: [i64; 4] = [4, 6, 8, 12];
/// A guide goes on past the place that it holds.
const BEYOND: i64 = 1_600;

/// Centimetres that the pointer reaches, where a pixel covers so many metres.
pub fn grip(pixel: f32) -> i64 {
    ((pixel * PIXELS * 100.0) as i64).clamp(50, 900)
}

/// A line to show, from one point to another.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Guide {
    pub from: Point,
    pub to: Point,
}

pub type Guides = [Option<Guide>; 2];

/// Where a line comes from.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Kind {
    /// A round angle at the last point.
    Own,
    /// On from the end of a road, or square to it.
    Road,
    /// Beside a road, as far as this other end of it.
    Beside(Point),
}

/// A line that may hold the pointer. It begins at a point, but one beside a
/// road goes both ways.
#[derive(Clone, Copy, Debug)]
struct Ray {
    from: Point,
    way: Way,
    kind: Kind,
    /// Centimetres from the pointer, less for what matters more.
    off: i64,
}

impl Ray {
    /// Centimetres along it to the point that is nearest to another.
    fn ahead(&self, p: Point) -> i64 {
        dot(self.from.to(p), self.way) / length(self.way).max(1)
    }

    fn off(&self, p: Point) -> i64 {
        cross(self.way, self.from.to(p)).abs() / length(self.way).max(1)
    }

    fn guide(&self, held: Point) -> Option<Guide> {
        let on = |from: Point| held.along(from.to(held), BEYOND);
        match self.kind {
            Kind::Own => None,
            Kind::Road => Some(Guide {
                from: self.from,
                to: on(self.from),
            }),
            Kind::Beside(end) => {
                let far = |p: &Point| p.square(held);
                let from = [self.from, end].into_iter().max_by_key(far)?;
                Some(Guide { from, to: on(from) })
            }
        }
    }

    fn meets(&self, other: &Self) -> Option<Point> {
        let whole = cross(self.way, other.way) as f64;
        let long = length(self.way) as f64 * length(other.way) as f64;
        // Lines at less than ten degrees meet anywhere.
        if whole.abs() < 0.17 * long.max(1.0) {
            return None;
        }
        let share = cross(self.from.to(other.from), other.way) as f64 / whole;
        let step = |v: i64| (v as f64 * share).round() as i32;
        let at = Point::new(
            self.from.x + step(self.way.0),
            self.from.z + step(self.way.1),
        );
        let on = |ray: &Self| matches!(ray.kind, Kind::Beside(_)) || ray.ahead(at) > 0;
        (on(self) && on(other)).then_some(at)
    }
}

/// A length of whole squares, where that is near.
pub fn whole_squares(long: i64, grip: i64) -> i64 {
    let near = (long + SIDE / 2).div_euclid(SIDE) * SIDE;
    let reach = (grip * 6 / 10).min(SIDE / 2);
    if near > 0 && (near - long).abs() <= reach {
        near
    } else {
        long
    }
}

/// A way of a hundred thousand steps, `degrees` to the right of another.
pub fn turned(way: Way, degrees: f64) -> Way {
    let (s, c) = degrees.to_radians().sin_cos();
    let long = (way.0 as f64).hypot(way.1 as f64).max(1.0);
    let (x, z) = (way.0 as f64 / long, way.1 as f64 / long);
    let to = |v: f64| (v * 100_000.0).round() as i64;
    (to(x * c - z * s), to(x * s + z * c))
}

/// Degrees from one way to another, to the right.
pub fn degrees(from: Way, to: Way) -> f64 {
    (cross(from, to) as f64)
        .atan2(dot(from, to) as f64)
        .to_degrees()
}

/// The last point of a drawing and what a road from there would keep to.
#[derive(Clone, Copy, Debug)]
pub struct Last<'a> {
    pub at: Point,
    pub ways: &'a [Way],
    /// Another length that suits it, such as that of the leg before.
    pub long: Option<i64>,
}

/// The round angle from the last point that lies nearest to the pointer.
pub fn lead(last: &Last, p: Point, grip: i64) -> Option<Way> {
    own_rays(last, p, grip).first().map(|ray| ray.way)
}

fn own_rays(last: &Last, p: Point, grip: i64) -> Vec<Ray> {
    let goes = last.at.to(p);
    let mut out = Vec::new();
    for &way in last.ways {
        let off = degrees(way, goes);
        // The rounder it is, the farther it reaches.
        for (step, most, reach) in [
            (90.0, 7.0, grip * 3 / 2),
            (45.0, 5.0, grip * 6 / 5),
            (15.0, 2.5, grip * 4 / 5),
        ] {
            let round = (off / step).round() * step;
            let ray = Ray {
                from: last.at,
                way: turned(way, round),
                kind: Kind::Own,
                off: 0,
            };
            let away = ray.off(p);
            if (off - round).abs() < most && away <= reach {
                let off = away * grip / reach.max(1);
                out.push(Ray { off, ..ray });
                break;
            }
        }
    }
    out.sort_by_key(|ray| ray.off);
    out
}

/// The ways out of a place along its roads.
pub fn ways_out(net: &RoadNet, at: Point) -> Vec<Way> {
    let roads = net.at_node(at).iter().filter_map(|&id| net.get(id));
    roads
        .map(|road| {
            if road.curve.a == at {
                road.curve.way(0)
            } else {
                road.curve.reversed().way(0)
            }
        })
        .collect()
}

/// Lines from the roads around a place, for a new road of some kind.
fn road_rays(net: &RoadNet, p: Point, kind: RoadKind, grip: i64, but: Option<Point>) -> Vec<Ray> {
    let mut out = Vec::new();
    let reach = grip * 4 / 5;
    let near = net.near([p, p], FAR);
    let roads = || near.iter().filter_map(|&id| Some((id, net.get(id)?)));
    let ends: BTreeSet<Point> = roads().flat_map(|(_, r)| [r.curve.a, r.curve.c]).collect();
    for at in ends {
        if Some(at) == but || at.square(p) > FAR * FAR {
            continue;
        }
        let ways = ways_out(net, at);
        for &(x, z) in &ways {
            for way in [(-x, -z), (-z, x), (z, -x)] {
                // A road that goes there already needs no line.
                if ways.iter().any(|&own| degrees(own, way).abs() < 20.0) {
                    continue;
                }
                let ray = Ray {
                    from: at,
                    way,
                    kind: Kind::Road,
                    off: 0,
                };
                let off = ray.off(p);
                if off <= reach && ray.ahead(p) > SHORTEST {
                    out.push(Ray { off, ..ray });
                }
            }
        }
    }
    for (id, road) in roads() {
        let Curve { a, c, .. } = road.curve;
        let bent = road.curve.at(ONE / 2).square(a.middle(c)) > 100 * 100;
        if bent || !road.kind.spec().lots || !kind.spec().lots || road.is_raised() {
            continue;
        }
        let Some(foot) = net.line(id).map(|line| line.nearest(p)) else {
            continue;
        };
        if foot.at == a || foot.at == c {
            continue;
        }
        let (x, z) = a.to(c);
        let side = if cross((x, z), a.to(p)) >= 0 {
            (-z, x)
        } else {
            (z, -x)
        };
        let away = foot.square.isqrt();
        for rows in ROWS {
            let there = taken(road.kind) + taken(kind) + rows * SIDE;
            let off = (away - there).abs();
            if off <= reach.min(SIDE / 2) {
                let [from, end] = [a, c].map(|e| e.along(side, there));
                out.push(Ray {
                    from,
                    way: (x, z),
                    kind: Kind::Beside(end),
                    off,
                });
            }
        }
    }
    out
}

/// Where the pointer comes to rest on open ground, and the lines that hold it.
pub fn rest(
    net: &RoadNet,
    p: Point,
    kind: RoadKind,
    grip: i64,
    snaps: Snaps,
    last: Option<&Last>,
) -> (Point, Guides) {
    let mut rays = match last {
        Some(last) if snaps.angles => own_rays(last, p, grip),
        _ => Vec::new(),
    };
    if snaps.lines {
        rays.extend(road_rays(net, p, kind, grip, last.map(|l| l.at)));
    }
    rays.sort_by_key(|ray| ray.off);
    let suits = |long: i64| {
        let same = last.and_then(|l| l.long);
        match same.filter(|s| (s - long).abs() <= grip) {
            Some(same) => same,
            None => whole_squares(long, grip),
        }
    };
    let Some(first) = rays.first() else {
        let at = last.filter(|_| snaps.lengths).map(|last| {
            let way = last.at.to(p);
            last.at.along(way, suits(length(way)))
        });
        return (at.unwrap_or(p), [None; 2]);
    };
    let met = rays[1..].iter().filter_map(|ray| {
        let at = first.meets(ray)?;
        let near = at.square(p) <= (2 * grip) * (2 * grip);
        near.then_some((at.square(p), at, ray))
    });
    if let Some((_, at, second)) = met.min_by_key(|m| m.0) {
        return (at, [first.guide(at), second.guide(at)]);
    }
    let into = first.ahead(p);
    let into = match first.kind {
        Kind::Own if snaps.lengths => suits(into),
        Kind::Road if snaps.lengths => whole_squares(into, grip),
        _ => into,
    };
    let at = first.from.along(first.way, into);
    (at, [first.guide(at), None])
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::{NationId, road::Course};

    const STREET: RoadKind = RoadKind::Street;

    /// Metres, on open land in the middle of the map.
    fn p(x: f64, z: f64) -> Point {
        let cm = |v: f64| 500_000 + (v * 100.0).round() as i32;
        Point::new(cm(x), cm(z))
    }

    /// One street of 200 m to the east.
    fn street() -> RoadNet {
        let mut net = RoadNet::default();
        let course = Course::straight(p(0.0, 0.0), p(200.0, 0.0)).unwrap();
        let trace = net.trace(&course, STREET);
        net.lay(&trace, NationId::new(1).unwrap(), STREET);
        net
    }

    fn hold(net: &RoadNet, at: Point, pixel: f32, last: Option<&Last>) -> (Point, usize) {
        let (at, guides) = rest(net, at, STREET, grip(pixel), Snaps::ALL, last);
        (at, guides.iter().flatten().count())
    }

    #[test]
    fn the_pointer_is_free_between_whole_squares_and_the_more_so_from_near() {
        let net = RoadNet::default();
        let last = Last {
            at: p(0.0, 0.0),
            ways: &[(1, 0)],
            long: None,
        };
        // Pixels of 5 cm: 3 m off a whole length is a length of its own.
        let near = |x: f64, z: f64| hold(&net, p(x, z), 0.05, Some(&last)).0;
        assert_eq!(near(83.0, 0.0), p(83.0, 0.0));
        assert_eq!(near(80.3, 0.0), p(80.0, 0.0));
        assert_eq!(near(83.0, 0.5), p(83.0, 0.0), "it keeps straight");
        assert_eq!(near(83.0, 3.0), p(83.0, 3.0), "unless it means to turn");
        // From afar, where 3 m is a few pixels, it comes to rest on both.
        let far = hold(&net, p(83.0, 3.0), 0.5, Some(&last)).0;
        assert_eq!(far, p(80.0, 0.0));
        let none = |snaps| rest(&net, p(80.3, 0.2), STREET, grip(0.05), snaps, Some(&last)).0;
        assert_eq!(none(Snaps::NONE), p(80.3, 0.2));
    }

    #[test]
    fn roads_nearby_lead_on_and_square_off_their_ends() {
        let net = street();
        for (x, z, held) in [
            (264.0, 0.8, (264.0, 0.0)),
            (200.7, 56.2, (200.0, 56.0)),
            (-0.6, -83.0, (0.0, -83.0)),
        ] {
            let (at, guides) = hold(&net, p(x, z), 0.1, None);
            assert_eq!((at, guides), (p(held.0, held.1), 1), "{x} {z}");
        }
        // Neither back along the road nor far away.
        for (x, z) in [(230.0, 20.0), (500.0, 0.5), (100.0, 25.0)] {
            assert_eq!(hold(&net, p(x, z), 0.1, None), (p(x, z), 0), "{x} {z}");
        }
    }

    #[test]
    fn a_street_beside_another_leaves_whole_squares_between_them() {
        let net = street();
        let side = 2.0 * taken(STREET) as f64 / 100.0;
        for rows in ROWS {
            let there = side + 8.0 * rows as f64;
            for z in [there, -there] {
                let (at, guides) = hold(&net, p(103.0, z + 0.6), 0.1, None);
                assert_eq!((at, guides), (p(103.0, z), 1), "{rows}");
            }
        }
    }

    #[test]
    fn two_lines_hold_the_pointer_where_they_meet() {
        let net = street();
        // Down from the start of the street, and on beside it: the corner
        // lies below the end of the street.
        let there = 2.0 * taken(STREET) as f64 / 100.0 + 32.0;
        let last = Last {
            at: p(0.0, there),
            ways: &[(0, 1)],
            long: None,
        };
        let (at, guides) = hold(&net, p(201.0, there - 0.9), 0.1, Some(&last));
        assert_eq!((at, guides), (p(200.0, there), 1));
        // Without a last point both lines come from roads, and both show.
        let (at, guides) = hold(&net, p(0.8, there - 0.7), 0.1, None);
        assert_eq!(at, p(0.0, there));
        assert!(guides >= 1);
    }

    #[test]
    fn the_second_leg_of_a_bend_may_be_as_long_as_the_first() {
        let net = RoadNet::default();
        let last = Last {
            at: p(0.0, 0.0),
            ways: &[(1, 0)],
            long: Some(5_300),
        };
        let held = |x| hold(&net, p(0.2, x), 0.1, Some(&last)).0;
        assert_eq!(held(53.9), p(0.0, 53.0));
        assert_eq!(held(63.8), p(0.0, 64.0));
    }
}
