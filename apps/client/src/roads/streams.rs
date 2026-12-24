//! Who follows whom along the roads. Traffic keeps to the road it is on: it
//! goes on through a junction where its road does, and ends where it does not.
use super::{
    Bed, Class, Setting, V2,
    bridges::Decks,
    net::{self, Arc3, Arm, Bit, Net, point},
};
use crate::calls::{Gate, Port};
use game_core::road::RoadKind;

/// Where vehicles run and people walk on one side of a road, in metres to the
/// right of its middle for whoever travels along it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rows {
    /// Lanes, from the middle of the road outward.
    pub at: [f32; 4],
    /// Bicycles keep to the edge.
    pub cycle: f32,
    /// The middle of the way for people, and how far they stray from it.
    pub walk: [f32; 2],
}

/// Metres from the edge of the tar that bicycles keep.
const EDGE: f32 = 1.05;

/// How many lanes a road has for whoever goes along it, or against the way it
/// was drawn.
fn lanes(kind: RoadKind, back: bool) -> u8 {
    kind.spec().lanes[usize::from(back)]
}

impl Rows {
    pub fn new(class: Class) -> Self {
        let spec = class.kind.spec();
        let tar = class.tar();
        let median = spec.median as f32 / 100.0;
        let count = f32::from(spec.lanes[0].max(1));
        let at = |i: usize| {
            let i = (i as f32).min(count - 1.0) + 0.5;
            if class.kind.is_one_way() {
                return -tar + 2.0 * tar * i / count;
            }
            match class.kind {
                // Outside it lies a lane for bicycles.
                RoadKind::Green => 1.7,
                _ => median + (tar - median) * i / count,
            }
        };
        // In the middle of the sidewalk, which is narrow beside a lane.
        let roomy = (tar * 0.22).clamp(0.5, 0.95);
        Self {
            at: std::array::from_fn(at),
            cycle: tar - EDGE,
            walk: match class.kind {
                RoadKind::Path => [0.7, 0.9],
                RoadKind::Market => [tar * 0.55, tar * 0.7],
                RoadKind::Green => [tar + 1.95, 0.5],
                _ => [tar + roomy, 0.6 * roomy],
            },
        }
    }

    fn mix(&self, other: &Self, t: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        Self {
            at: std::array::from_fn(|i| mix(self.at[i], other.at[i])),
            cycle: mix(self.cycle, other.cycle),
            walk: [0, 1].map(|i| mix(self.walk[i], other.walk[i])),
        }
    }
}

/// One stream of traffic along a short piece of road. Its places are counted in
/// metres since the stream began, so a car that leaves one piece enters the
/// next at the same moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hop {
    /// Control points of the middle line, in the direction of travel.
    pub line: Arc3,
    /// Metres along the stream where it enters.
    pub start: f32,
    pub length: f32,
    /// Which stream it is. Stays the same when roads are built elsewhere.
    pub stream: u16,
    pub starts: bool,
    pub ends: bool,
    /// Lanes this way, and one that only buses use.
    pub lanes: u8,
    pub bus: Option<u8>,
    /// Traffic goes faster on a road without houses.
    pub fast: bool,
    /// Where it enters and where it leaves.
    pub rows: [Rows; 2],
    /// On a bridge, the heights of the three points of the line.
    pub deck: Option<[f32; 3]>,
    /// The harbour where the stream begins or ends.
    pub port: Option<Port>,
}

impl Hop {
    /// No hop is longer than this, in metres.
    pub const LONGEST: f32 = 28.0;
    /// Longer pieces of road make several.
    const USUAL: f32 = 24.0;

    pub fn new(line: Arc3, start: f32, stream: u16, class: Class) -> Self {
        Self {
            line,
            start,
            length: net::long(line),
            stream,
            starts: false,
            ends: false,
            lanes: lanes(class.kind, false),
            bus: (class.kind == RoadKind::BusAvenue).then_some(1),
            fast: false,
            rows: [Rows::new(class); 2],
            deck: None,
            port: None,
        }
    }

    /// How high the road of a bridge lies at `t`. Elsewhere it lies on the
    /// ground.
    pub fn height(&self, t: f32) -> Option<f32> {
        let [a, p, b] = self.deck?;
        let (u, v) = (a + (p - a) * t, p + (b - p) * t);
        Some(u + (v - u) * t)
    }

    /// The middle line at `t` in 0..1 and the unit direction of travel.
    pub fn course(&self, t: f32) -> (V2, V2) {
        (point(self.line, t), net::way(self.line, t))
    }

    /// Where the lanes lie at `t`.
    pub fn row(&self, t: f32) -> Rows {
        self.rows[0].mix(&self.rows[1], t)
    }
}

/// A hop with those before and after it in its stream.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Passage {
    pub hop: Hop,
    pub before: Option<Hop>,
    pub after: Option<Hop>,
    /// People walk beside it.
    pub sidewalk: bool,
}

/// A piece of a stream before its places are known.
struct Leg {
    line: Arc3,
    class: Class,
    lanes: u8,
    /// The strand below it and the metres along that, or a junction.
    place: Place,
}

enum Place {
    On(u32, [f32; 2]),
    /// From one strand to another, where they lie and how high.
    Across([(u32, f32); 2], V2, f32),
}

/// Every stream, piece by piece.
pub fn trace(net: &Net, decks: &Decks) -> Vec<Passage> {
    let mut out = Vec::new();
    let mut done = vec![[false; 2]; net.strands.len()];
    // First the streams with a beginning, then the rings that are left.
    for rings in [false, true] {
        for start in 0..net.strands.len() as u32 {
            for back in [false, true] {
                let strand = &net.strands[start as usize];
                let own = Arm {
                    strand: start,
                    back,
                };
                let begins = !strand.ring && before(net, own).is_none();
                if done[start as usize][usize::from(back)] || (!rings && !begins) {
                    continue;
                }
                stream(net, decks, own, &mut done, &mut out);
            }
        }
    }
    out
}

/// The arm by which a stream goes on that comes to the far end of a strand.
fn after(net: &Net, own: Arm) -> Option<Arm> {
    let strand = &net.strands[own.strand as usize];
    let node = &net.nodes[strand.ends[usize::from(!own.back)] as usize];
    let come = Arm {
        strand: own.strand,
        back: !own.back,
    };
    let from = node.arms.iter().position(|&a| a == come)? as u8;
    let pair = node.through.iter().find(|p| p.contains(&from))?;
    let to = if pair[0] == from { pair[1] } else { pair[0] };
    Some(node.arms[usize::from(to)])
}

fn before(net: &Net, own: Arm) -> Option<Arm> {
    let turned = |a: Arm| Arm { back: !a.back, ..a };
    after(net, turned(own)).map(turned)
}

/// The harbour at whose gate an arm begins, if no other road does.
fn gate(net: &Net, own: Arm) -> Option<Gate> {
    let strand = &net.strands[own.strand as usize];
    let node = &net.nodes[*strand.ends.get(usize::from(own.back))? as usize];
    let (road, back) = net.road_of(own);
    let alone = !strand.ring && node.arms.len() == 1;
    road.gates[usize::from(back)].filter(|_| alone)
}

/// Follow one stream from the strand where it begins.
fn stream(net: &Net, decks: &Decks, first: Arm, done: &mut [[bool; 2]], out: &mut Vec<Passage>) {
    let mut legs: Vec<Leg> = Vec::new();
    let leaves = gate(net, first);
    let mut comes = None;
    let mut own = first;
    let mut from = 0.0;
    loop {
        done[own.strand as usize][usize::from(own.back)] = true;
        let strand = &net.strands[own.strand as usize];
        let long = strand.length();
        let next = (!strand.ring).then(|| after(net, own)).flatten();
        // Metres that the way through the junction ahead takes from both.
        let turn = next.map(|n| {
            let other = net.strands[n.strand as usize].length();
            7.0_f32.min(long * 0.4).min(other * 0.4)
        });
        along(
            net,
            decks,
            own,
            [from, long - turn.unwrap_or(0.0)],
            &mut legs,
        );
        let Some((next, turn)) = next.zip(turn) else {
            let back = !own.back;
            comes = gate(net, Arm { back, ..own });
            break;
        };
        legs.push(across(net, own, next, turn));
        from = turn;
        if done[next.strand as usize][usize::from(next.back)] {
            break;
        }
        own = next;
    }
    // A ring that was cut open closes behind the last piece.
    let (road, back) = net.road_of(first);
    let id = road.id.wrapping_mul(0x9e37_79b9) ^ u32::from(back) << 11;
    let id = (id ^ id >> 15).wrapping_mul(0x2c1b_3c6d) >> 16;
    let mut start = 0.0;
    let mut hops: Vec<(Hop, Class)> = Vec::new();
    for leg in &legs {
        let mut hop = Hop::new(leg.line, start, id as u16, leg.class);
        if hop.length < 0.05 {
            continue;
        }
        hop.lanes = leg.lanes;
        match leg.place {
            Place::On(strand, reach) => decks.lift(strand, reach, &mut hop),
            Place::Across([a, b], hub, level) => {
                let height = |(strand, along): (u32, f32)| decks.height(strand, along);
                let ground = |[x, z]: V2| crate::terrain::height(x, z);
                let (ya, yb) = (height(a), height(b));
                if ya.is_some() || yb.is_some() {
                    let ya = ya.unwrap_or_else(|| ground(leg.line[0]));
                    let yb = yb.unwrap_or_else(|| ground(leg.line[2]));
                    let middle = ground(hub) + level;
                    hop.deck = Some([ya, 2.0 * middle - (ya + yb) * 0.5, yb]);
                }
            }
        }
        start += hop.length;
        hops.push((hop, leg.class));
    }
    let marks: Vec<f32> = hops.iter().map(|h| h.0.start).chain([start]).collect();
    let classes: Vec<Class> = hops.iter().map(|h| h.1).collect();
    let fast = classes.iter().all(|c| c.is_fast());
    for (i, (hop, _)) in hops.iter_mut().enumerate() {
        hop.rows = [i, i + 1].map(|mark| {
            let (a, b, t) = Bed::between(&classes, &marks, i, mark);
            Rows::new(a).mix(&Rows::new(b), t)
        });
        hop.fast = fast;
        let port = |gate, leaves, far| Port { gate, leaves, far };
        hop.port = match (leaves, comes) {
            _ if fast => None,
            (Some(gate), _) => Some(port(gate, true, hop.start)),
            (_, Some(gate)) => Some(port(gate, false, start - hop.start)),
            _ => None,
        };
    }
    if let Some((first, _)) = hops.first_mut() {
        first.starts = true;
    }
    if let Some((last, _)) = hops.last_mut() {
        last.ends = true;
    }
    for (i, &(hop, class)) in hops.iter().enumerate() {
        out.push(Passage {
            hop,
            before: i.checked_sub(1).map(|i| hops[i].0),
            after: hops.get(i + 1).map(|h| h.0),
            sidewalk: class.is_walked(),
        });
    }
}

/// The pieces of a stream along one strand, between two places in metres from
/// where the stream enters it.
fn along(net: &Net, decks: &Decks, own: Arm, [from, to]: [f32; 2], legs: &mut Vec<Leg>) {
    let strand = &net.strands[own.strand as usize];
    let long = strand.length();
    let (from, to) = if own.back {
        (long - to, long - from)
    } else {
        (from, to)
    };
    // Cut where the road leaves the ground, and into short pieces.
    let mut marks: Vec<f32> = decks.marks(own.strand).collect();
    marks.retain(|&m| m > from + 0.5 && m < to - 0.5);
    marks.extend([from, to]);
    marks.sort_by(f32::total_cmp);
    let mut cuts: Vec<Bit> = Vec::new();
    for pair in marks.windows(2) {
        for bit in strand.cut(pair[0], pair[1]) {
            let parts = (bit.length / Hop::USUAL).ceil().max(1.0);
            let place = |k: f32| bit.along + bit.length * k / parts;
            cuts.extend((0..parts as u32).map(|k| bit.cut(place(k as f32), place(k as f32 + 1.0))));
        }
    }
    if own.back {
        cuts.reverse();
    }
    legs.extend(cuts.into_iter().map(|bit| {
        let class = net.class(bit.road);
        let [a, b, c] = bit.line;
        let reach = [bit.along, bit.along + bit.length];
        Leg {
            line: if own.back { [c, b, a] } else { [a, b, c] },
            class,
            lanes: lanes(class.kind, bit.back != own.back),
            place: Place::On(
                own.strand,
                if own.back {
                    [reach[1], reach[0]]
                } else {
                    reach
                },
            ),
        }
    }));
}

/// The way through a junction from the end of one strand to another.
fn across(net: &Net, own: Arm, next: Arm, turn: f32) -> Leg {
    let end = |arm: Arm, along: f32| {
        let strand = &net.strands[arm.strand as usize];
        let along = if arm.back {
            strand.length() - along
        } else {
            along
        };
        let near = strand.bits.iter();
        let bit = near
            .rev()
            .find(|b| b.along <= along)
            .unwrap_or(&strand.bits[0]);
        let t = net::share(bit.line, along - bit.along);
        let way = net::way(bit.line, t);
        let way = if arm.back { way.map(|v| -v) } else { way };
        (point(bit.line, t), way, along)
    };
    let long = net.strands[own.strand as usize].length();
    let (a, u, from) = end(own, long - turn);
    let (b, v, to) = end(next, turn);
    let node = &net.nodes[net.strands[next.strand as usize].ends[usize::from(next.back)] as usize];
    // Drawn toward the point where both ways meet, it turns without a jerk.
    let turned = u[0] * v[1] - u[1] * v[0];
    let gap = [b[0] - a[0], b[1] - a[1]];
    let ahead = (gap[0] * v[1] - gap[1] * v[0]) / turned;
    let bend = if turned.abs() > 0.02 && ahead > 0.0 && ahead < 3.0 * turn {
        [a[0] + u[0] * ahead, a[1] + u[1] * ahead]
    } else {
        super::lerp(a, b, 0.5)
    };
    let ((one, against), (two, back)) = (
        net.road_of(Arm {
            back: !own.back,
            ..own
        }),
        net.road_of(next),
    );
    let ways = [lanes(one.class.kind, !against), lanes(two.class.kind, back)];
    // It stays in the lanes of the narrower road.
    let class = if ways[0] <= ways[1] {
        one.class
    } else {
        two.class
    };
    Leg {
        line: [a, bend, b],
        class: Class {
            setting: match (one.class.setting, two.class.setting) {
                (Setting::Country, _) | (_, Setting::Country) => Setting::Country,
                (own, _) => own,
            },
            ..class
        },
        lanes: ways[0].min(ways[1]),
        place: Place::Across([(own.strand, from), (next.strand, to)], node.at, node.level),
    }
}

#[cfg(test)]
impl Passage {
    /// A straight street of pieces from west to east, for tests of the traffic.
    pub fn street(cells: usize) -> Vec<Self> {
        let hop = |i: usize| {
            let x = 1104.0 + 16.0 * i as f32;
            let line = [0.0, 8.0, 16.0].map(|d| [x + d, 1400.0]);
            Hop {
                starts: i == 0,
                ends: i + 1 == cells,
                ..Hop::new(line, 16.0 * i as f32, 0, Class::STREET)
            }
        };
        (0..cells)
            .map(|i| Self {
                hop: hop(i),
                before: i.checked_sub(1).map(hop),
                after: (i + 1 < cells).then(|| hop(i + 1)),
                sidewalk: true,
            })
            .collect()
    }
}
