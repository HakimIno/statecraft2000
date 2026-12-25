//! What a few clicks make of a road beyond its own line: how high it may get on
//! its way, a bridge that climbs, passes over and comes down, and a second road
//! beside the first.
use game_core::{
    curve::{Curve, ONE, Point, Way},
    net::{GRADE, RoadNet, SHORTEST},
    road::{Course, HIGHEST, RoadKind},
};

/// The height nearest to `to` that a road of `long` centimetres reaches from
/// `from`, both in metres above the ground.
pub fn within_reach(from: u8, to: u8, long: i64) -> u8 {
    let most = (long / (GRADE * 100)).clamp(0, i64::from(HIGHEST)) as u8;
    to.clamp(from.saturating_sub(most), from.saturating_add(most))
}

/// A road that climbs, runs level over whatever lies there, and comes down.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Flyover {
    ends: [Point; 2],
    rise: [u8; 2],
    /// Metres above the ground between its ramps.
    high: u8,
    /// Centimetres of ramp for each metre.
    run: i64,
}

impl Flyover {
    /// Gentle ramps where there is room, and the steepest that may be.
    const RUNS: [i64; 2] = [1_000, GRADE * 100];
    /// Least centimetres between the ramps: the width of a wide road.
    const LEVEL: i64 = 2_400;

    /// As high as `wanted`, or as high as fits between its ends.
    pub fn new(ends: [Point; 2], rise: [u8; 2], wanted: u8) -> Self {
        let low = rise[0].max(rise[1]);
        let long = ends[0].distance(ends[1]);
        let all = (low..=wanted.max(low)).rev();
        let all = all.flat_map(|high| Self::RUNS.map(|run| (high, run)));
        let own = all.map(|(high, run)| Self {
            ends,
            rise,
            high,
            run,
        });
        let mut fits = own.filter(|o| {
            let [up, down] = o.ramps();
            up + down + Self::LEVEL <= long
        });
        fits.next().unwrap_or(Self {
            ends,
            rise,
            high: low,
            run: 0,
        })
    }

    /// Centimetres of ramp at both ends.
    fn ramps(&self) -> [i64; 2] {
        self.rise.map(|r| i64::from(self.high - r) * self.run)
    }

    pub fn high(&self) -> u8 {
        self.high
    }

    /// Up, over and down.
    pub fn courses(&self) -> Vec<Course> {
        let ([a, c], [from, to]) = (self.ends, self.rise);
        let [up, down] = self.ramps();
        let level = [self.high; 2];
        let places = [a, a.along(a.to(c), up), c.along(c.to(a), down), c];
        let rises = [[from, self.high], level, [self.high, to]];
        if up + down == 0 {
            return Course::of(&[Curve::straight(a, c)], self.rise)
                .into_iter()
                .collect();
        }
        let legs = places.windows(2).zip(rises);
        legs.filter(|(p, _)| p[0].distance(p[1]) >= SHORTEST)
            .filter_map(|(p, rise)| Course::of(&[Curve::straight(p[0], p[1])], rise))
            .collect()
    }
}

/// Centimetres between the middles of two roads side by side: a block with two
/// rows of lots, or no more than a gap where nobody builds.
pub fn apart(kind: RoadKind) -> i64 {
    const GAP: i64 = 300;
    if kind.spec().lots {
        2 * kind.front() + 1_600
    } else {
        2 * kind.half() + GAP
    }
}

/// To the right of who goes along a way.
fn right((x, z): Way) -> Way {
    (-z, x)
}

fn unit((x, z): Way) -> [f64; 2] {
    let long = (x as f64).hypot(z as f64).max(1.0);
    [x as f64 / long, z as f64 / long]
}

/// A road so many centimetres to the right of another, or to its left where
/// that is negative. Both reach the roads that the first one meets.
pub fn beside(net: &RoadNet, course: &Course, off: i64) -> Option<Course> {
    let mut curves: Vec<Curve> = course.curves().map(|c| moved(&c, off)).collect();
    let last = curves.len() - 1;
    let [from, to] = course.ends();
    let (a, way) = (curves[0].a, curves[0].way(0));
    let a = joined(net, from, a, way, off.abs());
    let (c, way) = (curves[last].c, curves[last].way(ONE));
    let c = joined(net, to, c, way, off.abs());
    let straight = |c: &Curve| c.line().length() - c.a.distance(c.c) < 2;
    let bends = [straight(&curves[0]), straight(&curves[last])].map(|s| !s);
    curves[0].a = a;
    curves[last].c = c;
    for (own, bent) in [(0, bends[0]), (last, bends[1])] {
        if !bent {
            curves[own] = Curve::straight(curves[own].a, curves[own].c);
        }
    }
    Course::of(&curves, course.rise)
}

fn moved(curve: &Curve, off: i64) -> Curve {
    let [first, last] = [curve.way(0), curve.way(ONE)].map(right);
    let (u, v) = (unit(first), unit(last));
    let mid = [u[0] + v[0], u[1] + v[1]];
    // Where the lines beside both of its legs meet.
    let half = mid[0].hypot(mid[1]).max(0.2) / 2.0;
    let way = mid.map(|v| (v * 100_000.0).round() as i64);
    Curve {
        a: curve.a.along(first, off),
        b: (curve.b).along((way[0], way[1]), (off as f64 / half).round() as i64),
        c: curve.c.along(last, off),
    }
}

/// Where the second road ends: at the end of one that is there already, or on
/// the road that the first one meets at `own`, before or behind.
fn joined(net: &RoadNet, own: Point, at: Point, way: Way, off: i64) -> Point {
    /// Centimetres to an end that it goes on from.
    const NEAR: i64 = 900;
    let around = net.near([at, at], NEAR);
    let ends = around.iter().filter_map(|&id| net.get(id));
    let ends = ends.flat_map(|r| [r.curve.a, r.curve.c]);
    let ends = ends.filter(|e| e.square(at) < NEAR * NEAR && *e != own);
    if let Some(end) = ends.min_by_key(|e| e.square(at)) {
        return end;
    }
    let ray = Curve::straight(at.along(way, -off), at.along(way, off));
    let line = ray.line();
    let met = net.near([own, own], 0).into_iter().filter_map(|id| {
        let road = net.line(id)?;
        // Not one that only passes near the end.
        let near = road.nearest(own).square < 200 * 200;
        let hits = near.then(|| line.crossings(road)).into_iter().flatten();
        hits.map(|(t, _)| ray.at(t)).min_by_key(|p| p.square(at))
    });
    met.min_by_key(|p| p.square(at)).unwrap_or(at)
}

/// The same road from its other end.
pub fn reversed(course: &Course) -> Option<Course> {
    let mut curves: Vec<Curve> = course.curves().map(|c| c.reversed()).collect();
    curves.reverse();
    let [from, to] = course.rise;
    Course::of(&curves, [to, from])
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::NationId;

    fn p(x: i32, z: i32) -> Point {
        Point::new(x * 100, z * 100)
    }

    #[test]
    fn a_road_gets_as_high_as_its_length_allows() {
        assert_eq!(within_reach(0, 9, 10_000), 9);
        assert_eq!(within_reach(0, 9, 4_000), 5);
        assert_eq!(within_reach(9, 0, 4_000), 4);
        assert_eq!(within_reach(9, 0, 100_000), 0);
        assert_eq!(within_reach(3, 3, 0), 3);
    }

    #[test]
    fn a_flyover_climbs_passes_over_and_comes_down() {
        let own = Flyover::new([p(0, 0), p(200, 0)], [0, 0], 6);
        let courses = own.courses();
        let rises: Vec<_> = courses.iter().map(|c| c.rise).collect();
        assert_eq!(rises, [[0, 6], [6, 6], [6, 0]]);
        assert_eq!(courses[0].ends(), [p(0, 0), p(60, 0)]);
        assert_eq!(courses[2].ends(), [p(140, 0), p(200, 0)]);
        // With less room its ramps are steeper, and then it stays lower.
        let short = |long| Flyover::new([p(0, 0), p(long, 0)], [0, 0], 6);
        assert_eq!(short(125).high(), 6);
        assert_eq!(short(125).courses()[0].ends()[1], p(48, 0));
        assert!((1..6).contains(&short(100).high()));
        let flat = short(20).courses();
        assert_eq!((flat.len(), flat[0].rise), (1, [0, 0]));
        // From a raised road it needs no ramp.
        let on = Flyover::new([p(0, 0), p(200, 0)], [6, 0], 6).courses();
        assert_eq!(on.len(), 2);
        assert_eq!((on[0].rise, on[1].rise), ([6, 6], [6, 0]));
    }

    #[test]
    fn a_flyover_can_be_laid_over_a_street() {
        let nation = NationId::new(1).unwrap();
        let mut street = RoadNet::default();
        let below = Course::straight(p(1_100, 920), p(1_100, 1_080)).unwrap();
        street.lay(
            &street.trace(&below, RoadKind::Street),
            nation,
            RoadKind::Street,
        );
        for (long, high) in [(200, 6), (125, 6), (320, 12)] {
            let ends = [p(1_100 - long / 2, 1_000), p(1_100 + long / 2, 1_000)];
            let own = Flyover::new(ends, [0, 0], high);
            assert_eq!(own.high(), high);
            let mut net = street.clone();
            for course in own.courses() {
                let trace = net.trace(&course, RoadKind::Street);
                assert_eq!(trace.refused, None, "{long}: {course:?}");
                net.lay(&trace, nation, RoadKind::Street);
            }
            assert_eq!(net.iter().count(), 4, "the street below stays whole");
        }
    }

    #[test]
    fn a_second_road_keeps_its_distance_all_along() {
        let net = RoadNet::default();
        let bend = Curve {
            a: p(100, 100),
            b: p(200, 100),
            c: p(200, 200),
        };
        let course = Course::of(&[bend], [0, 5]).unwrap();
        for off in [-2_000, 1_500] {
            let other = beside(&net, &course, off).unwrap();
            assert_eq!(other.rise, course.rise);
            let line = bend.line();
            for curve in other.curves() {
                for k in 0..=10 {
                    let at = curve.at(ONE * k / 10);
                    let far = line.nearest(at).square.isqrt();
                    assert!(far.abs_diff(off.abs()) < 260, "{far} for {off} at {k}");
                }
            }
        }
        let back = reversed(&course).unwrap();
        assert_eq!(back.ends(), [p(200, 200), p(100, 100)]);
        assert_eq!(back.rise, [5, 0]);
    }

    #[test]
    fn roads_with_lots_leave_a_block_and_others_a_gap() {
        assert!(apart(RoadKind::Carriageway) < 2 * RoadKind::Carriageway.half() + 500);
        assert!(apart(RoadKind::Street) >= 4_800);
    }
}
