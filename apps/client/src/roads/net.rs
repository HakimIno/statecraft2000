//! The roads as lines to draw. Pieces of road that follow one another make one
//! strand, from a junction or an end to the next, and a sharp bend between two
//! of them is rounded.
use super::{Class, V2, distance, lerp};
use crate::{calls::Gate, models::Country};
use game_core::{curve::Point, net::Segment, road::RoadKind};
use std::collections::BTreeMap;

/// Two arms that turn by less than this go on through a junction as one road.
/// The cosine between the ways out of it.
const THROUGH: f32 = -0.64;
/// Metres that a curve may differ from the straight legs drawn for it.
const FLAT: f32 = 0.035;
/// A bend between two pieces of road that is rounded, as a sine.
const KINK: f32 = 0.03;
/// Metres before and after a bend that its rounding may take.
const ROUND: f32 = 14.0;

/// A curve: from the first point to the last, drawn toward the second.
pub type Arc3 = [V2; 3];

pub fn point(c: Arc3, t: f32) -> V2 {
    lerp(lerp(c[0], c[1], t), lerp(c[1], c[2], t), t)
}

/// The way that a curve goes, one metre long.
pub fn way(c: Arc3, t: f32) -> V2 {
    let way = [0, 1].map(|k| (c[1][k] - c[0][k]) * (1.0 - t) + (c[2][k] - c[1][k]) * t);
    let long = way[0].hypot(way[1]);
    if long > 1e-4 {
        return way.map(|v| v / long);
    }
    let long = distance(c[0], c[2]).max(1e-6);
    [0, 1].map(|k| (c[2][k] - c[0][k]) / long)
}

/// The curve from one share of it to another.
pub fn part(c: Arc3, from: f32, to: f32) -> Arc3 {
    let blossom = |s: f32, t: f32| lerp(lerp(c[0], c[1], s), lerp(c[1], c[2], s), t);
    [point(c, from), blossom(from, to), point(c, to)]
}

pub fn long(c: Arc3) -> f32 {
    const LOOKS: usize = 16;
    let step = |i: usize| point(c, i as f32 / LOOKS as f32);
    (0..LOOKS).map(|i| distance(step(i), step(i + 1))).sum()
}

/// The share of a curve that so many metres of it take.
pub fn share(c: Arc3, metres: f32) -> f32 {
    const LOOKS: usize = 16;
    let step = |i: usize| point(c, i as f32 / LOOKS as f32);
    let mut left = metres;
    for i in 0..LOOKS {
        let leg = distance(step(i), step(i + 1));
        if left <= leg {
            return (i as f32 + left / leg.max(1e-6)) / LOOKS as f32;
        }
        left -= leg;
    }
    1.0
}

/// One road of the rules, and how it shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Road {
    /// Its number in the rules. Nothing on the map while it is only planned.
    pub id: u32,
    pub class: Class,
    pub curve: Arc3,
    pub ends: [Point; 2],
    /// Metres above the ground at both ends.
    pub rise: [f32; 2],
    /// Whose sidewalks, lines and side of the road it has.
    pub country: Country,
    /// The harbours in whose gates it ends.
    pub gates: [Option<Gate>; 2],
}

impl Road {
    pub fn new(id: u32, own: &Segment, class: Class, country: Country) -> Self {
        let c = own.curve;
        Self {
            id,
            class,
            curve: [c.a, c.b, c.c].map(metres),
            ends: [c.a, c.c],
            rise: own.rise.map(f32::from),
            country,
            gates: [None; 2],
        }
    }

    /// The country as [`super::Shape::look`] has it.
    pub fn nation(&self) -> f32 {
        f32::from(4 * self.country as u8 + u8::from(self.country.keeps_left()))
    }

    /// Whether both may cross, or come as near as the piers of one do to the
    /// other.
    pub fn passes(&self, other: &Self) -> bool {
        const NEAR: f32 = 20.0;
        let span = |r: &Self, k: usize| {
            let all = r.curve.map(|p| p[k]);
            let least = all.into_iter().fold(f32::INFINITY, f32::min);
            [least, all.into_iter().fold(f32::NEG_INFINITY, f32::max)]
        };
        (0..2).all(|k| {
            let (a, b) = (span(self, k), span(other, k));
            a[0] < b[1] + NEAR && b[0] < a[1] + NEAR
        })
    }
}

pub fn metres(p: Point) -> V2 {
    [p.x, p.z].map(|v| v as f32 / 100.0)
}

/// A curve of a strand.
#[derive(Clone, Copy, Debug)]
pub struct Bit {
    pub line: Arc3,
    pub road: u32,
    /// The strand goes against the way that the road was drawn.
    pub back: bool,
    /// Metres above the ground at both ends.
    pub level: [f32; 2],
    /// Metres from the start of the strand.
    pub along: f32,
    pub length: f32,
}

impl Bit {
    /// A part of it, by metres from the start of the strand.
    pub fn cut(&self, from: f32, to: f32) -> Self {
        let ends = [from, to].map(|v| (v - self.along).clamp(0.0, self.length));
        let level =
            |s: f32| self.level[0] + (self.level[1] - self.level[0]) * s / self.length.max(1e-6);
        let at = |s: f32| match s {
            s if s <= 0.0 => 0.0,
            s if s >= self.length => 1.0,
            s => share(self.line, s),
        };
        Self {
            line: part(self.line, at(ends[0]), at(ends[1])),
            level: ends.map(level),
            along: self.along + ends[0],
            length: ends[1] - ends[0],
            ..*self
        }
    }
}

/// A point of a road's line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    pub at: V2,
    /// Metres from the start of the strand.
    pub along: f32,
    /// Metres above the ground.
    pub level: f32,
    /// The road of the leg up to this point, and whether that leg goes against
    /// the way it was drawn.
    pub road: u32,
    pub back: bool,
}

/// A road between two junctions or ends.
#[derive(Clone, Debug)]
pub struct Strand {
    /// The nodes it ends in.
    pub ends: [u32; 2],
    /// It has no end.
    pub ring: bool,
    pub bits: Vec<Bit>,
    pub line: Vec<Step>,
}

impl Strand {
    pub fn length(&self) -> f32 {
        self.line.last().map_or(0.0, |s| s.along)
    }

    /// Its curves from one place to another, in metres from its start.
    pub fn cut(&self, from: f32, to: f32) -> impl Iterator<Item = Bit> + '_ {
        let own = move |b: &&Bit| b.along + b.length > from + 1e-3 && b.along < to - 1e-3;
        self.bits.iter().filter(own).map(move |b| b.cut(from, to))
    }
}

/// One way out of a node: a strand, and whether that ends there.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Arm {
    pub strand: u32,
    pub back: bool,
}

/// Where roads end or meet.
#[derive(Clone, Debug)]
pub struct Node {
    pub at: V2,
    /// Metres above the ground.
    pub level: f32,
    pub arms: Vec<Arm>,
    /// Pairs of arms that are one road, by their places in the list.
    pub through: Vec<[u8; 2]>,
}

/// Every road of a group.
#[derive(Default)]
pub struct Net {
    pub roads: Vec<Road>,
    pub nodes: Vec<Node>,
    pub strands: Vec<Strand>,
}

/// A road, and whether it is walked against the way it was drawn.
type Walked = (usize, bool);

impl Net {
    pub fn new(roads: Vec<Road>) -> Self {
        let mut places: BTreeMap<Point, Vec<Walked>> = BTreeMap::new();
        for (i, road) in roads.iter().enumerate() {
            for (end, back) in road.ends.into_iter().zip([false, true]) {
                places.entry(end).or_default().push((i, back));
            }
        }
        let is_node = |ways: &[Walked]| ways.len() != 2;
        let mut nodes = Vec::new();
        let mut numbers = BTreeMap::new();
        for (&at, ways) in places.iter().filter(|(_, w)| is_node(w)) {
            numbers.insert(at, nodes.len() as u32);
            let (road, back) = ways[0];
            nodes.push(Node {
                at: metres(at),
                level: roads[road].rise[usize::from(back)],
                arms: Vec::new(),
                through: Vec::new(),
            });
        }
        let mut done = vec![false; roads.len()];
        let mut strands = Vec::new();
        // Walk on from a road until the next node, or until it is a ring.
        let mut walk = |first: Walked| {
            if done[first.0] {
                return;
            }
            let mut chain = Vec::new();
            let mut at = first;
            let last = loop {
                done[at.0] = true;
                chain.push(at);
                let end = roads[at.0].ends[usize::from(!at.1)];
                let ways = &places[&end];
                if is_node(ways) {
                    break Some(end);
                }
                // The other road there goes on.
                let from = (at.0, !at.1);
                let next = if ways[0] == from { ways[1] } else { ways[0] };
                if next == first {
                    break None;
                }
                at = next;
            };
            let start = roads[first.0].ends[usize::from(first.1)];
            let ends = last.map(|end| [numbers[&start], numbers[&end]]);
            strands.push(strand(&roads, &chain, ends));
        };
        for ways in places.values().filter(|w| is_node(w)) {
            ways.iter().for_each(|&way| walk(way));
        }
        (0..roads.len()).for_each(|i| walk((i, false)));
        for (i, strand) in strands.iter().enumerate().filter(|(_, s)| !s.ring) {
            for (end, back) in strand.ends.into_iter().zip([false, true]) {
                let strand = i as u32;
                nodes[end as usize].arms.push(Arm { strand, back });
            }
        }
        let mut own = Self {
            roads,
            nodes,
            strands,
        };
        for i in 0..own.nodes.len() {
            own.nodes[i].through = own.through(&own.nodes[i]);
        }
        own
    }

    pub fn class(&self, road: u32) -> Class {
        self.roads[road as usize].class
    }

    /// The road by which an arm leaves its node, and whether it goes against the
    /// way it was drawn on the way out.
    pub fn road_of(&self, arm: Arm) -> (&Road, bool) {
        let bits = &self.strands[arm.strand as usize].bits;
        let bit = if arm.back { bits.last() } else { bits.first() };
        let bit = bit.expect("a strand has a curve");
        (&self.roads[bit.road as usize], bit.back != arm.back)
    }

    /// The way out of a node some metres along an arm.
    fn out(&self, arm: Arm) -> V2 {
        let strand = &self.strands[arm.strand as usize];
        let long = strand.length();
        let ahead = 6.0_f32.min(long * 0.5);
        let line = &strand.line;
        let (from, along) = if arm.back {
            (line[line.len() - 1].at, long - ahead)
        } else {
            (line[0].at, ahead)
        };
        let to = place(line, along);
        let d = distance(from, to).max(1e-3);
        [(to[0] - from[0]) / d, (to[1] - from[1]) / d]
    }

    /// The straightest pairs of arms, each arm in one pair at most.
    fn through(&self, node: &Node) -> Vec<[u8; 2]> {
        if node.arms.len() < 3 {
            return Vec::new();
        }
        let ways: Vec<V2> = node.arms.iter().map(|&a| self.out(a)).collect();
        let walked = |i: usize| self.road_of(node.arms[i]).0.class.kind == RoadKind::Path;
        let mut pairs: Vec<(f32, [u8; 2])> = Vec::new();
        for i in 0..ways.len() {
            for j in i + 1..ways.len() {
                let turn = ways[i][0] * ways[j][0] + ways[i][1] * ways[j][1];
                if turn < THROUGH && walked(i) == walked(j) {
                    pairs.push((turn, [i as u8, j as u8]));
                }
            }
        }
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut out: Vec<[u8; 2]> = Vec::new();
        for (_, pair) in pairs {
            if !out.iter().flatten().any(|a| pair.contains(a)) {
                out.push(pair);
            }
        }
        out
    }
}

/// The point of a line so many metres from its start.
pub fn place(line: &[Step], along: f32) -> V2 {
    let next = line.partition_point(|s| s.along < along);
    let i = next.clamp(1, line.len() - 1);
    let (a, b) = (line[i - 1], line[i]);
    let t = (along - a.along) / (b.along - a.along).max(1e-6);
    lerp(a.at, b.at, t.clamp(0.0, 1.0))
}

/// One line along roads that follow each other. Without ends it is a ring.
fn strand(roads: &[Road], chain: &[Walked], ends: Option<[u32; 2]>) -> Strand {
    let ring = ends.is_none();
    let curve = |(i, back): Walked| {
        let [a, b, c] = roads[i].curve;
        if back { [c, b, a] } else { [a, b, c] }
    };
    let rise = |(i, back): Walked| {
        let [a, b] = roads[i].rise;
        if back { [b, a] } else { [a, b] }
    };
    let longs: Vec<f32> = chain.iter().map(|&w| long(curve(w))).collect();
    let count = chain.len();
    // Metres that the rounding of the bend after each road takes from both.
    let round: Vec<f32> = (0..count)
        .map(|i| {
            let next = (i + 1) % count;
            if i + 1 == count && (!ring || count == 1) {
                return 0.0;
            }
            let (u, v) = (way(curve(chain[i]), 1.0), way(curve(chain[next]), 0.0));
            let (turn, on) = (u[0] * v[1] - u[1] * v[0], u[0] * v[0] + u[1] * v[1]);
            if turn.abs() < KINK && on > 0.0 {
                return 0.0;
            }
            let radius = |w: Walked| roads[w.0].class.kind.spec().radius as f32 / 100.0;
            let radius = radius(chain[i]).max(radius(chain[next]));
            let half = (turn.abs().atan2(on) * 0.5).tan();
            let room = longs[i].min(longs[next]) * 0.45;
            (radius * half).min(ROUND).min(room)
        })
        .collect();
    let mut bits: Vec<Bit> = Vec::new();
    let mut push = |line: Arc3, (road, back): Walked, level: [f32; 2]| {
        let along = bits.last().map_or(0.0, |b: &Bit| b.along + b.length);
        let length = long(line);
        if length > 0.01 {
            bits.push(Bit {
                line,
                road: road as u32,
                back,
                level,
                along,
                length,
            });
        }
    };
    for (i, &own) in chain.iter().enumerate() {
        let c = curve(own);
        let level = |s: f32| {
            let [a, b] = rise(own);
            a + (b - a) * s / longs[i].max(1e-6)
        };
        let before = round[(i + count - 1) % count];
        let (from, to) = (before, longs[i] - round[i]);
        let cut = |s: f32| match s {
            s if s <= 0.0 => 0.0,
            s if s >= longs[i] => 1.0,
            s => share(c, s),
        };
        push(part(c, cut(from), cut(to)), own, [level(from), level(to)]);
        if round[i] > 0.0 {
            let next = chain[(i + 1) % count];
            let on = curve(next);
            let bend = [point(c, cut(to)), c[2], point(on, share(on, round[i]))];
            let up = rise(own)[1];
            push(part(bend, 0.0, 0.5), own, [level(to), up]);
            push(part(bend, 0.5, 1.0), next, [up, up]);
        }
    }
    let mut line: Vec<Step> = Vec::new();
    for bit in &bits {
        flatten(&mut line, bit);
    }
    // Lengths of the legs, so that marks and places agree.
    Strand {
        ends: ends.unwrap_or_default(),
        ring,
        bits,
        line,
    }
}

/// Metres of a leg, at most.
const ON_LAND: f32 = 16.0;
const OVER_WATER: f32 = 6.0;

fn flatten(line: &mut Vec<Step>, bit: &Bit) {
    let [a, p, b] = bit.line;
    let bend = (a[0] - 2.0 * p[0] + b[0]).hypot(a[1] - 2.0 * p[1] + b[1]);
    // Short legs follow the shore, the slope of a road that hangs and a change
    // of its width.
    let looks = (bit.length / OVER_WATER).ceil() as u32;
    let wet = |i: u32| {
        let [x, z] = point(bit.line, i as f32 / looks as f32);
        crate::terrain::freeboard(x, z) < 0.5
    };
    let hangs = bit.level[0].max(bit.level[1]) > 0.0 || (0..=looks).any(wet);
    let most = if hangs { OVER_WATER } else { ON_LAND };
    let legs = (bend * 0.25 / FLAT).sqrt().max(bit.length / most);
    let legs = legs.ceil().max(1.0);
    let step = |t: f32| Step {
        at: point(bit.line, t),
        along: bit.along,
        level: bit.level[0] + (bit.level[1] - bit.level[0]) * t,
        road: bit.road,
        back: bit.back,
    };
    if line.is_empty() {
        line.push(step(0.0));
    }
    let first = line.len();
    let mut along = 0.0;
    for i in 1..=legs as u32 {
        let own = step(i as f32 / legs);
        along += distance(line[line.len() - 1].at, own.at);
        line.push(Step { along, ..own });
    }
    // The legs are a little shorter than the curve. Both end at one mark.
    let stretch = bit.length / along.max(1e-6);
    for step in &mut line[first..] {
        step.along = bit.along + step.along * stretch;
    }
}
