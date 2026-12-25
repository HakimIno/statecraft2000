//! What the shader needs to paint the roads: legs of middle lines, rounded
//! corners and turning places, listed for every cell that one of them touches.
use super::{
    Bed, Bridge, Class, V2,
    bridges::{self, End, LIFTED, Leg, Reach},
    distance,
    lights::{self, Approach},
    net::{Arm as Way, Net, Road, Strand},
    posts::Posts,
    streams,
};
use crate::{paving::Paving, terrain};
use bytemuck::{Pod, Zeroable};
use game_core::{
    grid::{CELL_METRES, CELLS_PER_SIDE, Cell},
    road::RoadKind,
};
use std::collections::BTreeMap;

const CELL: f32 = CELL_METRES as f32;
/// Radii of a kerb at a corner, widest first. The first that fits is taken.
const CORNERS: [f32; 5] = [5.0, 3.8, 2.6, 1.6, 0.9];
/// Metres out of a junction that a corner may reach.
const MOUTH: f32 = 17.0;
/// Blurred edges reach a little beyond the road.
const SOFT: f32 = 0.8;
/// Metres from the middle of a place to turn round to the edge of its tar.
const BULB: f32 = game_core::plot::BULB as f32 / 100.0;
/// Metres between two junctions that leave room for crossings.
const ROOM: f32 = 17.0;
/// Far from any junction.
const NOWHERE: f32 = 1000.0;

/// The lowest number of a planned setting. See [`Class`].
pub const FIRST_PLAN: u32 = 4;
/// The step from one kind of road to the next, and what a bridge adds.
pub const KIND: u32 = 8;
pub const BRIDGE: u32 = 128;

const LEG: f32 = 0.0;
const CORNER: f32 = 1.0;
const TURNING: f32 = 2.0;

/// Metres from where a road ends to the edge of its tar.
pub fn bulb(class: Class) -> f32 {
    if class.has_sidewalk() && class.kind.spec().lanes[1] > 0 {
        class.tar().max(BULB)
    } else {
        class.tar()
    }
}

/// One shape of the road surface. Matches `Shape` in `boxes.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Shape {
    /// A leg from one point to another, or a corner's middle and the way from
    /// there to the foot on one road.
    pub ends: [f32; 4],
    /// A leg: metres along the road, metres from the crossing of the nearest
    /// junction and how that changes along the leg. A corner: the way to the
    /// foot on the other road, its radius and the metres inside the kerb that it
    /// covers.
    pub more: [f32; 4],
    /// The kind of shape, the class of road, whether there is room for a
    /// crossing, and a number: one where traffic keeps to the left, two more
    /// where the leg goes against the way of the road, four times the place of
    /// its [country](crate::models::Country), and sixteen times how its
    /// sidewalks are [paved](Paving::code).
    pub look: [f32; 4],
    /// Half of the tar where a leg begins and where it ends, and the width of
    /// what lies beside it at both.
    pub bed: [f32; 4],
}

/// The part of the surface in one cell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Patch {
    pub cell: Cell,
    pub first: u32,
    pub count: u32,
}

/// Shapes by the cell they touch, keyed by Z and X.
pub type Surface = BTreeMap<(u32, u32), Vec<Shape>>;

struct Sheet<'a> {
    out: &'a mut Surface,
}

impl Sheet<'_> {
    /// List a shape in every cell within `reach` of the line from `a` to `b`.
    fn lay(&mut self, a: V2, b: V2, reach: f32, shape: Shape) {
        let cell = |v: f32| (v / CELL).floor().clamp(0.0, CELLS_PER_SIDE as f32 - 1.0) as u32;
        let range = |k: usize| cell(a[k].min(b[k]) - reach)..=cell(a[k].max(b[k]) + reach);
        for z in range(1) {
            for x in range(0) {
                let m = [x, z].map(|v| (v as f32 + 0.5) * CELL);
                if crosses(a, b, m, CELL * 0.5 + reach) {
                    self.out.entry((z, x)).or_default().push(shape);
                }
            }
        }
    }
}

/// Whether a line meets a square.
fn crosses(a: V2, b: V2, middle: V2, half: f32) -> bool {
    let (mut near, mut far) = (0.0_f32, 1.0_f32);
    for k in 0..2 {
        let (from, way) = (a[k] - middle[k], b[k] - a[k]);
        if way.abs() < 1e-5 {
            if from.abs() > half {
                return false;
            }
            continue;
        }
        let (t0, t1) = ((-half - from) / way, (half - from) / way);
        near = near.max(t0.min(t1));
        far = far.min(t0.max(t1));
    }
    near <= far
}

/// One road out of a junction.
struct Arm {
    way: Way,
    class: Class,
    /// From the junction outward.
    line: Vec<V2>,
    angle: f32,
    /// Room to share with the junction at its other end.
    room: f32,
}

impl Arm {
    /// The nearest point, how far out it is and how far away.
    fn foot(&self, p: V2) -> (V2, f32, f32) {
        let mut along = 0.0;
        let mut best = (self.line[0], 0.0, f32::INFINITY);
        for leg in self.line.windows(2) {
            let (at, t) = nearest(p, leg[0], leg[1]);
            let away = distance(p, at);
            let long = distance(leg[0], leg[1]);
            if away < best.2 {
                best = (at, along + t * long, away);
            }
            along += long;
        }
        best
    }
}

/// The nearest point of a line, and its share of the way from `a` to `b`.
pub fn nearest(p: V2, a: V2, b: V2) -> (V2, f32) {
    let way = [b[0] - a[0], b[1] - a[1]];
    let long = way[0] * way[0] + way[1] * way[1];
    let t = if long < 1e-9 {
        0.0
    } else {
        (((p[0] - a[0]) * way[0] + (p[1] - a[1]) * way[1]) / long).clamp(0.0, 1.0)
    };
    ([a[0] + way[0] * t, a[1] + way[1] * t], t)
}

/// The middle of a round kerb, its radius, and where it leaves each road: the
/// point of the middle line and how far out that is.
type Kerb = (V2, f32, [(V2, f32); 2]);

/// The kerb that touches two roads.
fn corner(a: &Arm, b: &Arm, hub: V2, open: f32) -> Option<Kerb> {
    if !(0.26..2.75).contains(&open) {
        return None;
    }
    CORNERS.into_iter().find_map(|radius| {
        let [ra, rb] = [a, b].map(|arm| arm.class.tar() + radius);
        // As if both roads were straight, and then corrected for their bends.
        let [ua, ub] = [a, b].map(|arm| [arm.angle.cos(), arm.angle.sin()]);
        let mut c = [0, 1].map(|k| hub[k] + (ua[k] * rb + ub[k] * ra) / open.sin());
        for _ in 0..6 {
            let ((fa, _, da), (fb, _, db)) = (a.foot(c), b.foot(c));
            let [na, nb] =
                [(fa, da), (fb, db)].map(|(f, d)| [0, 1].map(|k| (c[k] - f[k]) / d.max(0.01)));
            let det = na[0] * nb[1] - na[1] * nb[0];
            if det.abs() < 0.12 {
                return None;
            }
            let [ea, eb] = [ra - da, rb - db];
            c[0] += (ea * nb[1] - eb * na[1]) / det;
            c[1] += (eb * na[0] - ea * nb[0]) / det;
        }
        let ((fa, sa, da), (fb, sb, db)) = (a.foot(c), b.foot(c));
        let fits = (da - ra).abs() < 0.1
            && (db - rb).abs() < 0.1
            && sa > 0.1
            && sb > 0.1
            && sa < a.room.min(MOUTH)
            && sb < b.room.min(MOUTH);
        fits.then_some((c, radius, [(fa, sa), (fb, sb)]))
    })
}

/// How far along the first of two roads its edge meets that of the second, as if
/// both were straight. `open` is the angle between them.
fn parting(a: &Arm, b: &Arm, open: f32) -> f32 {
    if !(0.2..2.9).contains(&open) {
        return 0.0;
    }
    (b.class.tar() + a.class.tar() * open.cos()) / open.sin()
}

/// What painting the roads finds.
#[derive(Default)]
pub struct Painted {
    pub surface: Surface,
    pub bridges: Vec<Bridge>,
    pub reaches: Vec<Reach>,
    pub posts: Posts,
    /// How every strand meets the junctions at its ends.
    pub approaches: Vec<Approach>,
}

/// Paint all roads, and find those that hang.
pub fn paint(net: &Net) -> Painted {
    let mut out = Painted::default();
    let mut sheet = Sheet {
        out: &mut out.surface,
    };
    // Roads that a pier may not stand on.
    let mut ground: Vec<Shape> = Vec::new();
    // Metres from each end of a strand to the edge of its junction.
    let mut approaches = vec![Approach::default(); net.strands.len()];
    // The corners of junctions above the ground.
    let mut raised: Vec<bridges::Hub> = Vec::new();
    for node in net.nodes.iter().filter(|n| n.arms.len() > 2) {
        let hub = node.at;
        let mut arms: Vec<Arm> = node.arms.iter().map(|&way| arm(net, way)).collect();
        arms.sort_by(|a, b| a.angle.total_cmp(&b.angle));
        // A fast road goes on past the ramps that leave it.
        let goes_on = |w: Way| {
            let on = node.through.iter().flatten();
            net.road_of(w).0.class.is_fast()
                && on.into_iter().any(|&i| node.arms[usize::from(i)] == w)
        };
        let widest = arms.iter().map(|a| a.class.tar()).fold(0.0, f32::max);
        let mut out_to: Vec<f32> = vec![widest + 0.6; arms.len()];
        let mut corners = Vec::new();
        for i in 0..arms.len() {
            let j = (i + 1) % arms.len();
            let (a, b) = (&arms[i], &arms[j]);
            let open = (b.angle - a.angle).rem_euclid(std::f32::consts::TAU);
            for (k, far) in [(i, parting(a, b, open)), (j, parting(b, a, open))] {
                let most = (arms[k].room * 0.8).min(42.0);
                out_to[k] = out_to[k].max((far + 0.6).min(most));
            }
            let Some((c, radius, feet)) = corner(a, b, hub, open) else {
                continue;
            };
            for (k, (_, along)) in [i, j].into_iter().zip(feet) {
                out_to[k] = out_to[k].max(along + 0.2);
            }
            let [ua, ub] = feet.map(|(f, _)| {
                let d = distance(f, c).max(0.01);
                [(f[0] - c[0]) / d, (f[1] - c[1]) / d]
            });
            // In the order that makes the angle between them positive.
            let (ua, ub) = if ua[0] * ub[1] - ua[1] * ub[0] > 0.0 {
                (ua, ub)
            } else {
                (ub, ua)
            };
            let rank = |c: Class| (c.is_plan(), c.kind.carries_cars(), c.border());
            let own = if rank(a.class) > rank(b.class) { a } else { b };
            let class = Class {
                bridge: node.level > LIFTED,
                ..own.class
            };
            let shape = Shape {
                ends: [c[0], c[1], ua[0], ua[1]],
                more: [ub[0], ub[1], radius, a.class.tar().min(b.class.tar())],
                look: [CORNER, class.number(), 0.0, nation(net, own.way)],
                bed: [0.0, 0.0, class.border(), class.border()],
            };
            if class.bridge {
                corners.push(shape);
                continue;
            }
            // The corner lies between its middle and both feet.
            let [fa, fb] = feet.map(|(f, _)| f);
            let low = [0, 1].map(|k| c[k].min(fa[k]).min(fb[k]));
            let high = [0, 1].map(|k| c[k].max(fa[k]).max(fb[k]));
            let half = [(high[0] - low[0]) * 0.5, (high[1] - low[1]) * 0.5];
            let m = [low[0] + half[0], low[1] + half[1]];
            sheet.lay(m, m, half[0].max(half[1]), shape);
        }
        for (arm, far) in arms.iter().zip(out_to) {
            if !goes_on(arm.way) {
                let own = &mut approaches[arm.way.strand as usize];
                own.ends[usize::from(arm.way.back)].mouth = Some(far);
            }
        }
        if node.level > LIFTED {
            raised.push(bridges::Hub {
                at: hub,
                level: node.level,
                corners,
            });
        }
    }
    for (strand, own) in net.strands.iter().zip(&mut approaches) {
        let taken: f32 = own.ends.iter().filter_map(|e| e.mouth).sum();
        own.ring = is_round(net, strand);
        // Nobody walks across the ring of a roundabout.
        own.room = strand.length() - taken > ROOM && !own.ring;
    }
    lights::place(net, &mut approaches, &streams::yards(net));
    for (i, (strand, own)) in net.strands.iter().zip(&approaches).enumerate() {
        let long = strand.length();
        let (mouths, room) = (own.ends.map(|e| e.mouth), own.room);
        // Metres from the junction ahead or behind, whichever is nearer.
        let gap = |along: f32| {
            let start = mouths[0].map_or(NOWHERE, |m| along - m);
            let end = mouths[1].map_or(NOWHERE, |m| long - along - m);
            if start < end {
                (start, 1.0)
            } else {
                (end, -1.0)
            }
        };
        let beds = beds(net, strand);
        let (heart, way) = heading(strand);
        // How an end of the strand hangs, if it does.
        let end = |k: usize| {
            let node = &net.nodes[strand.ends[k] as usize];
            match node.arms.len() {
                1 => End::Open,
                _ => End::Joint,
            }
        };
        let mut over: Vec<Leg> = Vec::new();
        let mut first = if strand.ring { End::Joint } else { end(0) };
        let mut land = |sheet: &mut Sheet, over: &mut Vec<Leg>, ends: [End; 2]| {
            let (Some(from), Some(to)) = (over.first(), over.last()) else {
                return;
            };
            out.reaches.push(Reach {
                strand: i as u32,
                from: from.from.along,
                to: to.to.along,
            });
            let bridge = Bridge::over(over, ends);
            for shape in bridge.banks() {
                sheet.lay(shape.from(), shape.to(), shape.half() + SOFT, shape);
            }
            // The ground is cut where a bridge begins.
            for (leg, end) in [(from, ends[0]), (to, ends[1])] {
                if end == End::Shore {
                    let shape = leg.shape;
                    sheet.lay(shape.from(), shape.to(), shape.half() + SOFT, shape);
                }
            }
            out.bridges.push(bridge);
            over.clear();
        };
        let mut legs = Vec::new();
        for (leg, bed) in strand.line.windows(2).zip(&beds) {
            let (_, slope) = gap((leg[0].along + leg[1].along) * 0.5);
            let start = if slope > 0.0 {
                mouths[0].map_or(NOWHERE, |m| leg[0].along - m)
            } else {
                mouths[1].map_or(NOWHERE, |m| long - leg[0].along - m)
            };
            let slope = if start > 900.0 { 0.0 } else { slope };
            let (a, b) = (leg[0].at, leg[1].at);
            let own = &net.roads[leg[1].road as usize];
            let middle = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
            let wet = terrain::freeboard(middle[0], middle[1]) < 0.0;
            let hangs = wet || leg[0].level.max(leg[1].level) > LIFTED;
            let class = Class {
                bridge: hangs,
                ..bed.class
            };
            let shape = Shape {
                ends: [a[0], a[1], b[0], b[1]],
                more: [leg[0].along, start, slope, 0.0],
                look: [
                    LEG,
                    class.number(),
                    f32::from(u8::from(room && class.has_crossings())),
                    looks(own, heart, way) + 2.0 * f32::from(u8::from(leg[1].back)),
                ],
                bed: [bed.tar[0], bed.tar[1], bed.border[0], bed.border[1]],
            };
            legs.push((class, shape));
            if hangs {
                over.push(Leg {
                    from: leg[0],
                    to: leg[1],
                    class,
                    shape,
                });
            } else {
                sheet.lay(a, b, shape.half() + SOFT, shape);
                ground.push(shape);
                land(&mut sheet, &mut over, [first, End::Shore]);
                first = End::Shore;
            }
        }
        let last = if strand.ring { End::Joint } else { end(1) };
        land(&mut sheet, &mut over, [first, last]);
        out.posts
            .stand(net, strand, &legs, own, |along| gap(along).0);
    }
    for node in net.nodes.iter().filter(|n| n.arms.len() == 1) {
        let class = net.road_of(node.arms[0]).0.class;
        let nation = nation(net, node.arms[0]);
        let [x, z] = node.at;
        if node.level > LIFTED || terrain::freeboard(x, z) < 0.0 {
            continue;
        }
        let radius = bulb(class);
        let shape = Shape {
            ends: [x, z, x, z],
            more: [0.0, NOWHERE, 0.0, 0.0],
            look: [TURNING, class.number(), 0.0, nation],
            bed: [radius, radius, class.border(), class.border()],
        };
        sheet.lay([x, z], [x, z], radius + class.border() + SOFT, shape);
    }
    bridges::join(&mut out.bridges, &raised);
    for bridge in &mut out.bridges {
        bridge.step_aside(&ground);
    }
    out.approaches = approaches;
    out
}

/// The middle of a strand, and the way from its start to its end.
fn heading(strand: &Strand) -> (V2, V2) {
    let line = &strand.line;
    let (a, b) = (line[0].at, line[line.len() - 1].at);
    let middle = super::net::place(line, strand.length() * 0.5);
    (middle, [b[0] - a[0], b[1] - a[1]])
}

/// What the shader knows of the country that a road lies in and of its sidewalks.
fn looks(road: &Road, middle: V2, way: V2) -> f32 {
    let paving = Paving::street(road.class.kind, road.country, middle, way);
    road.nation() + 16.0 * f32::from(paving.code())
}

/// The same for the road that leaves a node by an arm.
fn nation(net: &Net, arm: Way) -> f32 {
    let (middle, way) = heading(&net.strands[arm.strand as usize]);
    looks(net.road_of(arm).0, middle, way)
}

/// The ring of a roundabout, or a part of it.
fn is_round(net: &Net, strand: &Strand) -> bool {
    let kind = net.class(strand.bits[0].road).kind;
    let turn: f32 = strand
        .bits
        .iter()
        .map(|b| {
            let [u, v] = [0.0, 1.0].map(|t| super::net::way(b.line, t));
            (u[0] * v[1] - u[1] * v[0]).atan2(u[0] * v[0] + u[1] * v[1])
        })
        .sum();
    // Tighter than any road that only bends.
    kind.is_one_way() && kind != RoadKind::Ramp && turn.abs() > strand.length() / 60.0
}

/// The width of a strand along its way, one for each leg.
fn beds(net: &Net, strand: &Strand) -> Vec<Bed> {
    let legs = &strand.line[1..];
    let classes: Vec<Class> = legs.iter().map(|s| net.class(s.road)).collect();
    let marks: Vec<f32> = strand.line.iter().map(|s| s.along).collect();
    Bed::along(&classes, &marks)
}

fn arm(net: &Net, way: Way) -> Arm {
    let strand = &net.strands[way.strand as usize];
    let long = strand.length();
    let mut line = Vec::new();
    let mut out = |at: V2, along: f32| {
        if along < 2.0 * MOUTH || line.len() < 2 {
            line.push(at);
        }
    };
    if way.back {
        let steps = strand.line.iter().rev();
        steps.for_each(|s| out(s.at, long - s.along));
    } else {
        strand.line.iter().for_each(|s| out(s.at, s.along));
    }
    // The way it takes some metres out, where the corner will be.
    let hub = line[0];
    let ahead = if way.back {
        super::net::place(&strand.line, (long - 8.0).max(0.0))
    } else {
        super::net::place(&strand.line, 8.0_f32.min(long))
    };
    let far = strand.ends[usize::from(!way.back)];
    let shared = strand.ring || net.nodes[far as usize].arms.len() > 2;
    let room = if shared { long * 0.5 } else { long };
    // Corners stay on the shore.
    let level = net.nodes[strand.ends[usize::from(way.back)] as usize].level;
    let hangs = |s: &&[super::net::Step]| {
        let [x, z] = [0, 1].map(|k| (s[0].at[k] + s[1].at[k]) * 0.5);
        level <= LIFTED && (terrain::freeboard(x, z) < 0.0 || s[0].level.max(s[1].level) > LIFTED)
    };
    let shore = if way.back {
        let last = strand.line.windows(2).rev().find(hangs);
        last.map(|s| long - s[1].along)
    } else {
        strand.line.windows(2).find(hangs).map(|s| s[0].along)
    };
    Arm {
        way,
        class: net.road_of(way).0.class,
        line,
        angle: (ahead[1] - hub[1]).atan2(ahead[0] - hub[0]),
        room: shore.map_or(room, |s| room.min(s)),
    }
}

impl Shape {
    pub fn from(&self) -> V2 {
        [self.ends[0], self.ends[1]]
    }

    pub fn to(&self) -> V2 {
        [self.ends[2], self.ends[3]]
    }

    /// Half of a leg with what lies beside the tar, where it is widest.
    pub fn half(&self) -> f32 {
        let [a, b, c, d] = self.bed;
        (a + c).max(b + d)
    }

    /// The same road of a bridge, painted on the ground.
    pub(super) fn ashore(&self, class: Class) -> Self {
        let class = Class {
            bridge: false,
            ..class
        };
        let mut look = self.look;
        look[1] = class.number();
        Self { look, ..*self }
    }

    /// A part of a leg, from one share of its way to another.
    pub(super) fn part(&self, [from, to]: [f32; 2]) -> Self {
        let [a, b, c, d] = self.ends;
        let long = distance([a, b], [c, d]);
        let at = |t: f32| super::lerp([a, b], [c, d], t);
        let ([a, b], [c, d]) = (at(from), at(to));
        let [along, out, slope, rest] = self.more;
        let past = long * from;
        // Its share of a road that grows wider.
        let [tar, tar_end, border, border_end] = self.bed;
        let wide = |t: f32| {
            [
                tar + (tar_end - tar) * t,
                border + (border_end - border) * t,
            ]
        };
        let ([tar, border], [tar_end, border_end]) = (wide(from), wide(to));
        Self {
            ends: [a, b, c, d],
            more: [along + past, out + slope * past, slope, rest],
            bed: [tar, tar_end, border, border_end],
            ..*self
        }
    }

    /// It belongs to a road that is only planned.
    pub fn is_plan(&self) -> bool {
        self.look[1] as u32 % KIND >= FIRST_PLAN
    }

    /// The width of what lies beside the tar.
    pub fn border(&self) -> f32 {
        self.bed[2].max(self.bed[3])
    }

    /// Metres from the edge of the tar at a point, negative on it. The shader
    /// finds the same.
    pub fn edge(&self, p: V2) -> f32 {
        let [a, b, c, d] = self.ends;
        if self.look[0] == CORNER {
            let v = [p[0] - a, p[1] - b];
            let inside =
                c * v[1] - d * v[0] >= 0.0 && v[0] * self.more[1] - v[1] * self.more[0] >= 0.0;
            let s = self.more[2] - v[0].hypot(v[1]);
            return if inside && s >= -1.5 * self.more[3] {
                s.max(-self.more[3])
            } else {
                f32::INFINITY
            };
        }
        let (at, t) = nearest(p, [a, b], [c, d]);
        distance(p, at) - (self.bed[0] + (self.bed[1] - self.bed[0]) * t)
    }
}
