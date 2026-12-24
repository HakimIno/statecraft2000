//! Curves of roads in whole centimetres. Every host must find the same roads,
//! so nothing here rounds by the rules of a processor.
use serde::{Deserialize, Serialize};

/// Centimetres to the east and to the south.
#[derive(
    Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize, Deserialize,
)]
#[serde(from = "[i32; 2]", into = "[i32; 2]")]
pub struct Point {
    pub x: i32,
    pub z: i32,
}

impl From<[i32; 2]> for Point {
    fn from([x, z]: [i32; 2]) -> Self {
        Self { x, z }
    }
}

impl From<Point> for [i32; 2] {
    fn from(p: Point) -> Self {
        [p.x, p.z]
    }
}

/// The way from one point to another, or a direction of any length.
pub type Way = (i64, i64);

impl Point {
    pub const fn new(x: i32, z: i32) -> Self {
        Self { x, z }
    }

    pub fn to(self, other: Self) -> Way {
        (
            i64::from(other.x) - i64::from(self.x),
            i64::from(other.z) - i64::from(self.z),
        )
    }

    pub fn square(self, other: Self) -> i64 {
        let (x, z) = self.to(other);
        x * x + z * z
    }

    pub fn distance(self, other: Self) -> i64 {
        self.square(other).isqrt()
    }

    pub fn middle(self, other: Self) -> Self {
        let half = |a: i32, b: i32| ((i64::from(a) + i64::from(b)) >> 1) as i32;
        Self::new(half(self.x, other.x), half(self.z, other.z))
    }

    /// So many centimetres along a way. The point itself where there is none.
    pub fn along(self, way: Way, centimetres: i64) -> Self {
        let long = length(way).max(1);
        let step = |v: i64| rounded(v * centimetres, long) as i32;
        Self::new(self.x + step(way.0), self.z + step(way.1))
    }
}

/// `a / b` to the nearest whole number, for `b > 0`.
pub(crate) fn rounded(a: i64, b: i64) -> i64 {
    (a + b / 2).div_euclid(b)
}

pub fn length((x, z): Way) -> i64 {
    (x * x + z * z).isqrt()
}

pub fn dot(a: Way, b: Way) -> i64 {
    a.0 * b.0 + a.1 * b.1
}

/// Positive where `b` turns from `a` toward the right hand of who walks along
/// `a`, on a map whose south is down.
pub fn cross(a: Way, b: Way) -> i64 {
    a.0 * b.1 - a.1 * b.0
}

/// The share of a curve that lies behind a point, from 0 to [`ONE`].
pub type Share = i64;
pub const ONE: Share = 1 << 16;

/// From `a` to `c`, drawn toward `b` on the way.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(from = "[Point; 3]", into = "[Point; 3]")]
pub struct Curve {
    pub a: Point,
    pub b: Point,
    pub c: Point,
}

impl From<[Point; 3]> for Curve {
    fn from([a, b, c]: [Point; 3]) -> Self {
        Self { a, b, c }
    }
}

impl From<Curve> for [Point; 3] {
    fn from(own: Curve) -> Self {
        [own.a, own.b, own.c]
    }
}

/// Centimetres that the legs of a line may lie off its curve.
const FLAT: i64 = 5;
const MOST_LEGS: i64 = 64;

impl Curve {
    pub fn straight(a: Point, c: Point) -> Self {
        Self {
            a,
            b: a.middle(c),
            c,
        }
    }

    /// Where the curve is after `s` and `t`: with both the same a point on it,
    /// else the point that draws the part between them.
    fn blossom(&self, s: Share, t: Share) -> Point {
        let (u, v) = (ONE - s, ONE - t);
        let part = |a: i32, b: i32, c: i32| {
            let sum = u * v * i64::from(a) + (u * t + s * v) * i64::from(b) + s * t * i64::from(c);
            rounded(sum, ONE * ONE) as i32
        };
        Point::new(
            part(self.a.x, self.b.x, self.c.x),
            part(self.a.z, self.b.z, self.c.z),
        )
    }

    pub fn at(&self, t: Share) -> Point {
        self.blossom(t, t)
    }

    /// The curve from one share of it to another. Parts of one curve meet.
    pub fn part(&self, from: Share, to: Share) -> Self {
        Self {
            a: self.at(from),
            b: self.blossom(from, to),
            c: self.at(to),
        }
    }

    pub fn reversed(&self) -> Self {
        Self {
            a: self.c,
            b: self.b,
            c: self.a,
        }
    }

    /// The way it goes at a point. Never nothing, unless the curve is a point.
    pub fn way(&self, t: Share) -> Way {
        let (one, two) = (self.a.to(self.b), self.b.to(self.c));
        let mix = |p: i64, q: i64| p * (ONE - t) + q * t;
        let way = (mix(one.0, two.0) >> 8, mix(one.1, two.1) >> 8);
        if way == (0, 0) {
            self.a.to(self.c)
        } else {
            way
        }
    }

    /// The least corner and the greatest of a box that holds it.
    pub fn bounds(&self) -> [Point; 2] {
        let all = [self.a, self.b, self.c];
        let pick = |f: fn(i32, i32) -> i32| {
            let fold = |k: fn(&Point) -> i32| all.iter().map(k).reduce(f).expect("three points");
            Point::new(fold(|p| p.x), fold(|p| p.z))
        };
        [pick(i32::min), pick(i32::max)]
    }

    pub fn line(&self) -> Line {
        let bend = {
            let (one, two) = (self.a.to(self.b), self.b.to(self.c));
            length((two.0 - one.0, two.1 - one.1))
        };
        let legs = (bend / (4 * FLAT)).isqrt().clamp(0, MOST_LEGS - 1) + 1;
        let legs = if bend < 4 * FLAT { 1 } else { legs };
        let points: Vec<Point> = (0..=legs).map(|i| self.at(i * ONE / legs)).collect();
        let mut long = 0;
        let mut marks = vec![0];
        for pair in points.windows(2) {
            long += pair[0].distance(pair[1]);
            marks.push(long);
        }
        Line { points, marks }
    }
}

/// A curve as straight legs of equal shares.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Line {
    points: Vec<Point>,
    /// Centimetres from the start to each point.
    marks: Vec<i64>,
}

/// The point of a line that is nearest to another.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Foot {
    pub at: Point,
    pub share: Share,
    /// Centimetres from the start of the line.
    pub along: i64,
    pub square: i64,
}

impl Line {
    pub fn points(&self) -> &[Point] {
        &self.points
    }

    pub fn length(&self) -> i64 {
        self.marks[self.marks.len() - 1]
    }

    /// The share of the curve so many centimetres from its start.
    pub fn share(&self, along: i64) -> Share {
        let along = along.clamp(0, self.length());
        let leg = self.marks.partition_point(|&m| m < along).max(1) - 1;
        let long = (self.marks[leg + 1] - self.marks[leg]).max(1);
        self.whole(leg, along - self.marks[leg], long)
    }

    fn whole(&self, leg: usize, part: i64, of: i64) -> Share {
        let legs = self.points.len() as i64 - 1;
        // Shares of a leg are exact enough to a part in 65,536 of it.
        (leg as i64 * ONE + rounded(part * ONE, of)) / legs
    }

    pub fn nearest(&self, p: Point) -> Foot {
        let mut best: Option<Foot> = None;
        for (i, leg) in self.points.windows(2).enumerate() {
            let way = leg[0].to(leg[1]);
            let long = dot(way, way);
            let into = dot(leg[0].to(p), way).clamp(0, long);
            let at = if long == 0 {
                leg[0]
            } else {
                Point::new(
                    leg[0].x + rounded(way.0 * into, long) as i32,
                    leg[0].z + rounded(way.1 * into, long) as i32,
                )
            };
            let square = at.square(p);
            if best.is_none_or(|b| square < b.square) {
                best = Some(Foot {
                    at,
                    share: self.whole(i, into, long.max(1)),
                    along: self.marks[i] + leg[0].distance(at),
                    square,
                });
            }
        }
        best.expect("a line has a leg")
    }

    /// Where two lines cross: the share of each. Lines on top of each other do
    /// not cross.
    pub fn crossings(&self, other: &Self) -> Vec<(Share, Share)> {
        let mut out = Vec::new();
        for (i, a) in self.points.windows(2).enumerate() {
            let r = a[0].to(a[1]);
            for (j, b) in other.points.windows(2).enumerate() {
                let apart = |f: fn(&Point) -> i32| {
                    f(&a[0]).max(f(&a[1])) < f(&b[0]).min(f(&b[1]))
                        || f(&b[0]).max(f(&b[1])) < f(&a[0]).min(f(&a[1]))
                };
                if apart(|p| p.x) || apart(|p| p.z) {
                    continue;
                }
                let s = b[0].to(b[1]);
                let mut whole = cross(r, s);
                if whole == 0 {
                    continue;
                }
                let gap = a[0].to(b[0]);
                let (mut on, mut off) = (cross(gap, s), cross(gap, r));
                if whole < 0 {
                    (whole, on, off) = (-whole, -on, -off);
                }
                if (0..=whole).contains(&on) && (0..=whole).contains(&off) {
                    // A crossing in a joint of the line counts once.
                    let found = (self.scaled(i, on, whole), other.scaled(j, off, whole));
                    if out.last() != Some(&found) {
                        out.push(found);
                    }
                }
            }
        }
        out
    }

    /// As `whole`, for numbers too large to multiply again.
    fn scaled(&self, leg: usize, part: i64, of: i64) -> Share {
        let part = (i128::from(part) * i128::from(ONE) / i128::from(of)) as i64;
        self.whole(leg, part, ONE)
    }

    /// Points along the line, both ends among them, at most `step` centimetres
    /// apart, with how far along they lie.
    pub fn steps(&self, step: i64) -> impl Iterator<Item = (Point, i64)> + '_ {
        let legs = self.points.windows(2).zip(self.marks.windows(2));
        let first = std::iter::once((self.points[0], 0));
        first.chain(legs.flat_map(move |(leg, mark)| {
            let long = mark[1] - mark[0];
            let parts = (long + step - 1) / step;
            let way = leg[0].to(leg[1]);
            (1..=parts.max(1)).map(move |k| {
                let parts = parts.max(1);
                let at = Point::new(
                    leg[0].x + rounded(way.0 * k, parts) as i32,
                    leg[0].z + rounded(way.1 * k, parts) as i32,
                );
                (at, mark[0] + long * k / parts)
            })
        }))
    }

    /// The least radius of a bend, in centimetres. `None` for a straight line.
    pub fn tightest(&self) -> Option<i64> {
        let bends = self.points.windows(3).filter_map(|p| {
            let (u, v) = (p[0].to(p[1]), p[1].to(p[2]));
            let turn = cross(u, v).abs();
            let (long, wide) = (length(u) + length(v), length(u) * length(v));
            if dot(u, v) <= 0 {
                return Some(0);
            }
            (turn > 0).then(|| (i128::from(long) * i128::from(wide) / i128::from(2 * turn)) as i64)
        });
        bends.min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: i32, z: i32) -> Point {
        Point::new(x, z)
    }

    const BEND: Curve = Curve {
        a: Point::new(100_000, 100_000),
        b: Point::new(110_000, 100_000),
        c: Point::new(110_000, 110_000),
    };

    #[test]
    fn parts_of_a_curve_meet_and_lie_on_it() {
        assert_eq!((BEND.at(0), BEND.at(ONE)), (BEND.a, BEND.c));
        assert_eq!(BEND.at(ONE / 2), p(107_500, 102_500));
        let (one, two) = (BEND.part(0, 20_000), BEND.part(20_000, ONE));
        assert_eq!((one.a, two.c, one.c), (BEND.a, BEND.c, two.a));
        for (at, _) in one.line().steps(300).chain(two.line().steps(300)) {
            assert!(BEND.line().nearest(at).square < 12 * 12, "{at:?}");
        }
        let long = BEND.line().length();
        assert!((one.line().length() + two.line().length() - long).abs() < 20);
        assert!((16_200..16_300).contains(&long), "{long}");
        assert_eq!(BEND.line().share(long), ONE);
        let half = BEND.at(BEND.line().share(long / 2));
        assert!(half.distance(p(107_500, 102_500)) < 5);
    }

    #[test]
    fn the_nearest_point_and_the_way_there() {
        let line = Curve::straight(p(0, 0), p(10_000, 0)).line();
        assert_eq!(line.points().len(), 2, "no bend, no more legs");
        let foot = line.nearest(p(2_500, 700));
        assert_eq!(
            (foot.at, foot.along, foot.square),
            (p(2_500, 0), 2_500, 490_000)
        );
        assert_eq!(foot.share, ONE / 4);
        assert_eq!(line.nearest(p(-300, 400)).at, p(0, 0));
        assert_eq!(line.nearest(p(-300, 400)).square, 250_000);
        assert_eq!(BEND.way(0).1, 0);
        assert_eq!(BEND.way(ONE).0, 0);
        // The right hand of who walks east points south.
        assert!(cross((1, 0), (0, 1)) > 0);
        assert_eq!(p(0, 0).along((3, 4), 500), p(300, 400));
        assert_eq!(p(0, 0).along((-3, -4), 500), p(-300, -400));
    }

    #[test]
    fn lines_cross_at_shares_of_both() {
        let one = Curve::straight(p(0, 0), p(10_000, 0));
        let two = Curve::straight(p(2_500, -1_000), p(2_500, 3_000));
        assert_eq!(one.line().crossings(&two.line()), [(ONE / 4, ONE / 4)]);
        let beside = Curve::straight(p(0, 0), p(9_000, 0));
        assert!(one.line().crossings(&beside.line()).is_empty());
        // Twice through a bend.
        let through = Curve::straight(p(102_000, 99_000), p(111_000, 108_000));
        let found = BEND.line().crossings(&through.line());
        assert_eq!(found.len(), 2, "{found:?}");
        for (s, t) in found {
            assert!(BEND.at(s).distance(through.at(t)) < 10);
        }
    }

    #[test]
    fn a_tight_bend_has_a_small_radius() {
        assert_eq!(
            Curve::straight(p(0, 0), p(5_000, 100)).line().tightest(),
            None
        );
        // Tightest in its middle, at 0.35 of the way to the corner.
        let radius = BEND.line().tightest().unwrap();
        assert!((6_500..7_600).contains(&radius), "{radius}");
        let steps: Vec<_> = BEND.line().steps(400).collect();
        assert_eq!((steps[0].0, steps.last().unwrap().0), (BEND.a, BEND.c));
        assert!(steps.windows(2).all(|s| s[0].0.distance(s[1].0) <= 401));
    }
}
