//! Kinds of road, and the course that an order for one describes.
use crate::{
    curve::{Curve, Point},
    grid::{CELL_METRES, WORLD_METRES},
};
use serde::{Deserialize, Serialize};

/// What a road is for, and so what runs on it and stands beside it.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq, Serialize, Deserialize)]
pub enum RoadKind {
    /// For people on foot, through parks and between houses.
    Path,
    /// Gravel, between places.
    Track,
    /// Hardly room for two cars to pass.
    Lane,
    /// Two lanes.
    #[default]
    Street,
    /// Two lanes that run the same way.
    OneWay,
    /// Two lanes, cycle lanes and rows of trees.
    Green,
    /// A shopping street without cars.
    Market,
    /// Four lanes.
    Avenue,
    /// Three lanes that run the same way.
    OneWayAvenue,
    /// Four lanes, the outer two for buses.
    BusAvenue,
    /// Four lanes with trees between them.
    ParkAvenue,
    /// Six lanes.
    Boulevard,
    /// Four fast lanes with a barrier between them. No house stands on it.
    Expressway,
    /// Two fast lanes that run the same way.
    Carriageway,
    /// One lane on or off a fast road.
    Ramp,
}

/// Which of a scenario's three prices a kind of road goes by.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Tier {
    Lane,
    Street,
    Avenue,
}

/// The measures of a kind of road. Lengths are centimetres.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Spec {
    /// From the middle to the edge of the tar.
    pub tar: i64,
    /// The sidewalk or shoulder beyond it.
    pub border: i64,
    /// Lanes that run along the road, and those that run against it.
    pub lanes: [u8; 2],
    /// Half of what lies between the two ways.
    pub median: i64,
    /// Houses, shops and works may stand along it.
    pub lots: bool,
    /// The tightest bend, as a radius.
    pub radius: i64,
    pub tier: Tier,
    /// Its price and its upkeep, as a percentage of the tier's.
    pub percent: u64,
}

impl RoadKind {
    /// As the player finds them, the small ones first.
    pub const ALL: [Self; 15] = [
        Self::Path,
        Self::Track,
        Self::Lane,
        Self::Street,
        Self::OneWay,
        Self::Green,
        Self::Market,
        Self::Avenue,
        Self::OneWayAvenue,
        Self::BusAvenue,
        Self::ParkAvenue,
        Self::Boulevard,
        Self::Expressway,
        Self::Carriageway,
        Self::Ramp,
    ];

    pub const fn spec(self) -> Spec {
        use Tier::{Avenue, Lane, Street};
        let (tar, border, lanes, median, lots, radius, tier, percent) = match self {
            Self::Path => (150, 40, [0, 0], 0, false, 300, Lane, 50),
            Self::Track => (260, 75, [1, 1], 0, true, 800, Lane, 60),
            Self::Lane => (260, 100, [1, 1], 0, true, 700, Lane, 100),
            Self::Street => (390, 170, [1, 1], 0, true, 900, Street, 100),
            Self::OneWay => (360, 170, [2, 0], 0, true, 900, Street, 90),
            Self::Green => (520, 280, [1, 1], 0, true, 1200, Street, 160),
            Self::Market => (430, 130, [0, 0], 0, true, 900, Street, 140),
            Self::Avenue => (660, 190, [2, 2], 0, true, 1400, Avenue, 100),
            Self::OneWayAvenue => (520, 190, [3, 0], 0, true, 1300, Avenue, 85),
            Self::BusAvenue => (700, 190, [2, 2], 0, true, 1500, Avenue, 120),
            Self::ParkAvenue => (890, 190, [2, 2], 230, true, 1700, Avenue, 150),
            Self::Boulevard => (1060, 220, [3, 3], 60, true, 2000, Avenue, 190),
            Self::Expressway => (920, 90, [2, 2], 60, false, 4500, Avenue, 220),
            Self::Carriageway => (480, 90, [2, 0], 0, false, 4500, Avenue, 120),
            Self::Ramp => (260, 80, [1, 0], 0, false, 2000, Street, 130),
        };
        Spec {
            tar,
            border,
            lanes,
            median,
            lots,
            radius,
            tier,
            percent,
        }
    }

    /// Traffic runs only from its start to its end.
    pub const fn is_one_way(self) -> bool {
        let [along, against] = self.spec().lanes;
        along > 0 && against == 0
    }

    pub const fn carries_cars(self) -> bool {
        self.spec().lanes[0] > 0
    }

    /// From the middle line to the outer edge.
    pub const fn half(self) -> i64 {
        let spec = self.spec();
        spec.tar + spec.border
    }

    /// From the middle line to the middle of the lots beside it.
    pub const fn front(self) -> i64 {
        let (cell, own) = (CELL_METRES as i64 * 100, self.half() + 770);
        if own > cell { own } else { cell }
    }
}

/// The most metres that a road rises over the ground.
pub const HIGHEST: u8 = 30;
/// Metres that must stay free above a road for another to pass over it.
pub const HEADROOM: u8 = 6;

/// The course of a new road: curves from one point to the next, and how many
/// metres it lies above the ground at its two ends. It rises evenly between
/// them. Its size is fixed, so that an order can be copied.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Written", into = "Written")]
pub struct Course {
    start: Point,
    legs: [Leg; Course::MOST],
    count: u8,
    pub rise: [u8; 2],
}

/// Where a curve bends to, and where it ends.
pub type Leg = [Point; 2];

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    start: Point,
    legs: Vec<Leg>,
    #[serde(default, skip_serializing_if = "is_level")]
    rise: [u8; 2],
}

fn is_level(rise: &[u8; 2]) -> bool {
    *rise == [0, 0]
}

impl Course {
    /// Enough for a round place where roads meet.
    pub const MOST: usize = 8;

    /// `None` without legs, with too many of them, off the map or too high.
    pub fn new(start: Point, legs: &[Leg], rise: [u8; 2]) -> Option<Self> {
        let side = WORLD_METRES as i32 * 100;
        let on = |p: Point| (0..side).contains(&p.x) && (0..side).contains(&p.z);
        let all = std::iter::once(&start).chain(legs.iter().flatten());
        if legs.is_empty() || legs.len() > Self::MOST || !all.copied().all(on) {
            return None;
        }
        if rise.iter().any(|&r| r > HIGHEST) {
            return None;
        }
        let mut own = [[Point::default(); 2]; Self::MOST];
        own[..legs.len()].copy_from_slice(legs);
        Some(Self {
            start,
            legs: own,
            count: legs.len() as u8,
            rise,
        })
    }

    pub fn straight(a: Point, b: Point) -> Option<Self> {
        Self::new(a, &[[a.middle(b), b]], [0, 0])
    }

    pub fn of(curves: &[Curve], rise: [u8; 2]) -> Option<Self> {
        let legs: Vec<Leg> = curves.iter().map(|c| [c.b, c.c]).collect();
        Self::new(curves.first()?.a, &legs, rise)
    }

    pub fn curves(&self) -> impl Iterator<Item = Curve> + '_ {
        let mut a = self.start;
        self.legs[..usize::from(self.count)].iter().map(move |leg| {
            let [b, c] = *leg;
            let own = Curve { a, b, c };
            a = c;
            own
        })
    }

    pub fn ends(&self) -> [Point; 2] {
        [self.start, self.legs[usize::from(self.count) - 1][1]]
    }
}

impl From<Course> for Written {
    fn from(course: Course) -> Self {
        Self {
            start: course.start,
            legs: course.legs[..usize::from(course.count)].to_vec(),
            rise: course.rise,
        }
    }
}

impl TryFrom<Written> for Course {
    type Error = &'static str;
    fn try_from(from: Written) -> Result<Self, Self::Error> {
        Self::new(from.start, &from.legs, from.rise).ok_or("not a course of a road")
    }
}

/// Roads that one order changes or takes up, by their numbers.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Vec<u32>", into = "Vec<u32>")]
pub struct Picked {
    ids: [u32; Picked::MOST],
    count: u8,
}

impl Picked {
    pub const MOST: usize = 24;

    /// `None` without roads, or with too many of them. One given twice counts
    /// once.
    pub fn of(ids: impl IntoIterator<Item = u32>) -> Option<Self> {
        let mut all: Vec<u32> = ids.into_iter().collect();
        all.sort_unstable();
        all.dedup();
        if all.is_empty() || all.len() > Self::MOST {
            return None;
        }
        let mut own = [0; Self::MOST];
        own[..all.len()].copy_from_slice(&all);
        Some(Self {
            ids: own,
            count: all.len() as u8,
        })
    }

    /// In ascending order.
    pub fn ids(&self) -> &[u32] {
        &self.ids[..usize::from(self.count)]
    }
}

impl From<Picked> for Vec<u32> {
    fn from(picked: Picked) -> Self {
        picked.ids().to_vec()
    }
}

impl TryFrom<Vec<u32>> for Picked {
    type Error = &'static str;
    fn try_from(ids: Vec<u32>) -> Result<Self, Self::Error> {
        Self::of(ids).ok_or("an order names some roads, but not too many")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_course_keeps_its_curves_and_stays_on_the_map() {
        let p = Point::new;
        let legs = [[p(200, 100), p(300, 300)], [p(400, 500), p(300, 700)]];
        let course = Course::new(p(100, 100), &legs, [0, 8]).unwrap();
        let curves: Vec<Curve> = course.curves().collect();
        assert_eq!(curves[1].a, curves[0].c);
        assert_eq!(course.ends(), [p(100, 100), p(300, 700)]);
        assert_eq!(Course::of(&curves, [0, 8]), Some(course));
        assert!(Course::new(p(0, 0), &[], [0, 0]).is_none());
        assert!(Course::new(p(0, 0), &[legs[0]; 9], [0, 0]).is_none());
        assert!(Course::new(p(-1, 0), &legs, [0, 0]).is_none());
        assert!(Course::new(p(0, 0), &[[p(0, 0), p(1_600_000, 0)]], [0, 0]).is_none());
        assert!(Course::new(p(0, 0), &legs, [0, HIGHEST + 1]).is_none());
    }

    #[test]
    fn an_order_names_each_road_once() {
        assert_eq!(Picked::of([7, 3, 7]).unwrap().ids(), [3, 7]);
        assert!(Picked::of([]).is_none());
        assert!(Picked::of(0..25).is_none());
    }

    #[test]
    fn every_kind_has_room_for_its_lanes_and_its_lots() {
        for kind in RoadKind::ALL {
            let s = kind.spec();
            let [along, against] = s.lanes.map(i64::from);
            // A lane is 2.4 m wide or more.
            let ways = if against > 0 {
                s.tar - s.median
            } else {
                2 * s.tar
            };
            assert!(ways >= along.max(against) * 240, "{kind:?}");
            assert!(s.radius >= s.tar && s.percent > 0, "{kind:?}");
            assert!(kind.front() >= kind.half() + 750, "{kind:?}");
            assert_eq!(kind.is_one_way(), along > 0 && against == 0);
        }
    }
}
