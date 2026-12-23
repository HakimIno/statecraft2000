//! What the shader needs to paint the roads: legs of middle lines, rounded
//! corners and turning places, listed for every cell that one of them touches.
use super::{
    Bed, Bridge, Class, Posts, V2,
    bridges::Leg,
    distance,
    net::{CELL, Net, Strand, middle},
};
use bytemuck::{Pod, Zeroable};
use game_core::grid::{CELLS_PER_SIDE, Cell};
use std::collections::BTreeMap;

/// Radii of a kerb at a corner, widest first. The first that fits is taken.
const CORNERS: [f32; 5] = [5.0, 3.8, 2.6, 1.6, 0.9];
/// Metres out of a junction that a corner may reach.
const MOUTH: f32 = 17.0;
/// Blurred edges reach a little beyond the road.
const SOFT: f32 = 0.8;
/// Metres from the middle of a place to turn round to the edge of its tar.
const BULB: f32 = 6.0;
/// Metres between two junctions that leave room for crossings.
const ROOM: f32 = 17.0;
/// Far from any junction.
const NOWHERE: f32 = 1000.0;

/// The lowest number of a planned setting. See [`Class`].
pub const FIRST_PLAN: u32 = 4;

const LEG: f32 = 0.0;
const CORNER: f32 = 1.0;
const TURNING: f32 = 2.0;

/// Metres from where a road ends to the edge of its tar.
pub fn bulb(class: Class) -> f32 {
    if class.has_sidewalk() {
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
    /// crossing, and whether traffic keeps to the left.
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
                let m = middle(Cell::new(x, z).expect("clamped to the map"));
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

/// The width of a strand along its way, one for each leg. The road that goes on
/// through a junction may be wider than the others that end there.
fn beds(net: &Net, strand: &Strand) -> Vec<Bed> {
    let mut classes: Vec<Class> = Vec::with_capacity(strand.line.len());
    for leg in strand.line.windows(2) {
        let node = &net.nodes[leg[1].node as usize];
        let mut class = node.class;
        for (end, arm) in strand.ends {
            if !strand.ring && end == leg[1].node && node.degree() > 2 {
                class.kind = class.kind.min(
                    net.nodes[node.next[usize::from(arm)].expect("an arm") as usize]
                        .class
                        .kind,
                );
            }
        }
        classes.push(class);
    }
    let marks: Vec<f32> = strand.line.iter().map(|s| s.along).collect();
    Bed::along(&classes, &marks)
}

/// One road out of a junction.
struct Arm {
    strand: usize,
    /// The junction is at the end of the strand, not at its start.
    back: bool,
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

/// Paint all roads, and find those over water. `left` tells where traffic keeps
/// to the left.
pub fn paint(net: &Net, left: impl Fn(Cell) -> bool, posts: &mut Posts) -> (Surface, Vec<Bridge>) {
    let mut out = Surface::new();
    let mut bridges = Vec::new();
    let mut sheet = Sheet { out: &mut out };
    // Metres from each end of a strand to the edge of its junction.
    let mut mouths = vec![[None::<f32>; 2]; net.strands.len()];
    let mut arms: BTreeMap<u32, Vec<Arm>> = BTreeMap::new();
    for (i, strand) in net.strands.iter().enumerate().filter(|(_, s)| !s.ring) {
        for back in [false, true] {
            let (node, _) = strand.ends[usize::from(back)];
            if net.nodes[node as usize].degree() > 2 {
                arms.entry(node)
                    .or_default()
                    .push(arm(net, strand, i, back));
            }
        }
    }
    for (&node, arms) in &mut arms {
        arms.sort_by(|a, b| a.angle.total_cmp(&b.angle));
        let hub = net.nodes[node as usize].hub;
        for arm in arms.iter() {
            // At least past the edge of the road it meets.
            let widest = arms.iter().map(|a| a.class.tar()).fold(0.0, f32::max);
            mouths[arm.strand][usize::from(arm.back)] = Some(widest + 0.6);
        }
        for i in 0..arms.len() {
            let (a, b) = (&arms[i], &arms[(i + 1) % arms.len()]);
            let open = (b.angle - a.angle).rem_euclid(std::f32::consts::TAU);
            let Some((c, radius, feet)) = corner(a, b, hub, open) else {
                continue;
            };
            for (arm, (_, along)) in [a, b].into_iter().zip(feet) {
                let mouth = &mut mouths[arm.strand][usize::from(arm.back)];
                *mouth = mouth.map(|m| m.max(along + 0.2));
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
            let rank = |c: Class| (c.is_plan(), c.border());
            let class = if rank(a.class) > rank(b.class) {
                a.class
            } else {
                b.class
            };
            let shape = Shape {
                ends: [c[0], c[1], ua[0], ua[1]],
                more: [ub[0], ub[1], radius, a.class.tar().min(b.class.tar())],
                look: [CORNER, class.number(), 0.0, 0.0],
                bed: [0.0, 0.0, class.border(), class.border()],
            };
            // The corner lies between its middle and both feet.
            let [fa, fb] = feet.map(|(f, _)| f);
            let low = [0, 1].map(|k| c[k].min(fa[k]).min(fb[k]));
            let high = [0, 1].map(|k| c[k].max(fa[k]).max(fb[k]));
            let half = [(high[0] - low[0]) * 0.5, (high[1] - low[1]) * 0.5];
            let m = [low[0] + half[0], low[1] + half[1]];
            sheet.lay(m, m, half[0].max(half[1]), shape);
        }
    }
    for (strand, mouths) in net.strands.iter().zip(&mouths) {
        let long = strand.length();
        let room = long - mouths[0].unwrap_or(0.0) - mouths[1].unwrap_or(0.0) > ROOM;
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
        // The bridge that the road is on, and whether it began on a shore.
        let mut over: Vec<Leg> = Vec::new();
        let mut shore = false;
        let mut land = |sheet: &mut Sheet, over: &mut Vec<Leg>, shores| {
            if let Some(first) = over.first() {
                let class = net.nodes[first.to.node as usize].class;
                let bridge = Bridge::over(class, over, shores);
                for shape in bridge.banks() {
                    let [a, b, c, d] = shape.ends;
                    sheet.lay([a, b], [c, d], bridge.half() + SOFT, shape);
                }
                bridges.push(bridge);
                over.clear();
            }
        };
        for (leg, bed) in strand.line.windows(2).zip(&beds) {
            let node = &net.nodes[leg[1].node as usize];
            let half = (bed.tar[0] + bed.border[0]).max(bed.tar[1] + bed.border[1]);
            let (_, slope) = gap((leg[0].along + leg[1].along) * 0.5);
            let start = if slope > 0.0 {
                mouths[0].map_or(NOWHERE, |m| leg[0].along - m)
            } else {
                mouths[1].map_or(NOWHERE, |m| long - leg[0].along - m)
            };
            let slope = if start > 900.0 { 0.0 } else { slope };
            let (a, b) = (leg[0].at, leg[1].at);
            let shape = Shape {
                ends: [a[0], a[1], b[0], b[1]],
                more: [leg[0].along, start, slope, 0.0],
                look: [
                    LEG,
                    bed.class.number(),
                    f32::from(u8::from(room)),
                    f32::from(u8::from(left(node.cell))),
                ],
                bed: [bed.tar[0], bed.tar[1], bed.border[0], bed.border[1]],
            };
            sheet.lay(a, b, half + SOFT, shape);
            if bed.class.bridge {
                over.push(Leg {
                    from: leg[0],
                    to: leg[1],
                    shape,
                });
            } else {
                land(&mut sheet, &mut over, [shore, true]);
                shore = true;
            }
        }
        land(&mut sheet, &mut over, [shore, false]);
        posts.stand(net, strand, &beds, |along| gap(along).0);
    }
    for node in net.nodes.iter().filter(|n| n.degree() < 2) {
        let radius = bulb(node.class);
        let at = node.hub;
        let shape = Shape {
            ends: [at[0], at[1], at[0], at[1]],
            more: [0.0, NOWHERE, 0.0, 0.0],
            look: [TURNING, node.class.number(), 0.0, 0.0],
            bed: [radius, radius, node.class.border(), node.class.border()],
        };
        sheet.lay(at, at, radius + node.class.border() + SOFT, shape);
    }
    (out, bridges)
}

fn arm(net: &Net, strand: &Strand, index: usize, back: bool) -> Arm {
    let long = strand.length();
    let (node, _) = strand.ends[usize::from(back)];
    let far = strand.ends[usize::from(!back)].0;
    let mut line = Vec::new();
    let mut out = |at: V2, along: f32| {
        if along < 2.0 * MOUTH {
            line.push(at);
        }
    };
    if back {
        let steps = strand.line.iter().rev();
        steps.for_each(|s| out(s.at, long - s.along));
    } else {
        strand.line.iter().for_each(|s| out(s.at, s.along));
    }
    // The way it takes some metres out, where the corner will be.
    let hub = line[0];
    let ahead = line
        .iter()
        .copied()
        .find(|&p| distance(p, hub) > 8.0)
        .unwrap_or(line[line.len() - 1]);
    let mut class = net.nodes[node as usize].class;
    let arm = strand.ends[usize::from(back)].1;
    let next = net.nodes[node as usize].next[usize::from(arm)].expect("an arm");
    class.kind = class.kind.min(net.nodes[next as usize].class.kind);
    let shared = net.nodes[far as usize].degree() > 2;
    let room = if shared { long * 0.5 } else { long };
    // Corners stay on the shore.
    let wet = |s: &&[super::net::Step]| net.nodes[s[1].node as usize].class.bridge;
    let shore = if back {
        let last = strand.line.windows(2).rev().find(wet);
        last.map(|s| long - s[1].along)
    } else {
        strand.line.windows(2).find(wet).map(|s| s[0].along)
    };
    Arm {
        strand: index,
        back,
        class,
        line,
        angle: (ahead[1] - hub[1]).atan2(ahead[0] - hub[0]),
        room: shore.map_or(room, |s| room.min(s)),
    }
}

impl Shape {
    /// What a walker on a bridge needs besides its own line: the heights of
    /// that line's points and half of the tar where it leaves.
    pub fn deck(hop: &super::Hop) -> Option<Self> {
        let [a, p, b] = hop.deck?;
        Some(Self {
            ends: [a, p, b, hop.tar[1]],
            more: [0.0; 4],
            look: [0.0; 4],
            bed: [0.0; 4],
        })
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
        Self {
            ends: [a, b, c, d],
            more: [along + past, out + slope * past, slope, rest],
            ..*self
        }
    }

    /// It belongs to a road that is only planned.
    pub fn is_plan(&self) -> bool {
        self.look[1] as u32 % 8 >= FIRST_PLAN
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
            return if inside && s >= -self.more[3] {
                s
            } else {
                f32::INFINITY
            };
        }
        let (at, t) = nearest(p, [a, b], [c, d]);
        distance(p, at) - (self.bed[0] + (self.bed[1] - self.bed[0]) * t)
    }
}
