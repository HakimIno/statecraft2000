//! Who follows whom along the roads. Traffic keeps to the road it is on: it
//! goes on through a junction where its road does, and ends where it does not.
use super::{
    Bed, Bridge, Class, V2,
    bridges::Decks,
    net::{Net, curve},
};
use std::collections::HashMap;

/// One stream of traffic through one road cell. Its places are counted in
/// metres since the stream began, so a car that leaves one cell enters the
/// next at the same moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hop {
    /// Control points of the middle line, in the direction of travel.
    pub line: [V2; 3],
    /// Metres along the stream where it enters.
    pub start: f32,
    pub length: f32,
    /// Which stream it is. Stays the same when roads are built elsewhere.
    pub stream: u16,
    pub starts: bool,
    pub ends: bool,
    /// Half of the tar where it enters and where it leaves.
    pub tar: [f32; 2],
    /// On a bridge, the heights of the three points of the line.
    pub deck: Option<[f32; 3]>,
}

impl Hop {
    /// No road through one cell is longer than this, in metres.
    pub const LONGEST: f32 = 28.0;

    pub fn new(line: [V2; 3], start: f32, stream: u16) -> Self {
        let step = |i: usize| curve(line, i as f32 / 8.0);
        Self {
            line,
            start,
            length: (0..8).map(|i| super::distance(step(i), step(i + 1))).sum(),
            stream,
            starts: false,
            ends: false,
            tar: [Class::STREET.tar(); 2],
            deck: None,
        }
    }

    /// It runs along an avenue here, or into one.
    pub fn is_wide(&self) -> bool {
        self.tar.iter().any(|&t| t > 6.0)
    }

    /// How high the road of a bridge lies at `t`. Elsewhere it lies on the
    /// ground.
    pub fn height(&self, t: f32) -> Option<f32> {
        let [a, p, b] = self.deck?;
        let (u, v) = (a + (p - a) * t, p + (b - p) * t);
        Some(u + (v - u) * t)
    }

    /// The middle line at `t` in 0..1 and the unit direction of travel.
    /// Matches `course` in WGSL.
    pub fn course(&self, t: f32) -> (V2, V2) {
        let [a, p, b] = self.line;
        let way = [0, 1].map(|k| (p[k] - a[k]) * (1.0 - t) + (b[k] - p[k]) * t);
        let speed = way[0].hypot(way[1]).max(1e-6);
        (curve(self.line, t), way.map(|w| w / speed))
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

/// Every stream, by the cell it passes.
pub fn trace(net: &Net, bridges: &[Bridge]) -> HashMap<u32, Vec<Passage>> {
    let decks = Decks::new(bridges);
    let nodes = &net.nodes;
    // The side by which a stream came that leaves the cell before for `from`.
    let before = |node: u32, from: u8| -> Option<(u32, u8)> {
        let last = nodes[node as usize].next[usize::from(from)]?;
        let own = &nodes[last as usize];
        let toward = own.arms().find(|&(_, n)| n == node)?.0;
        Some((last, own.onward(toward)?))
    };
    let open = |node: u32| nodes[node as usize].class.carries_traffic();
    let mut out: HashMap<u32, Vec<Passage>> = HashMap::new();
    let mut done = vec![[false; 4]; nodes.len()];
    // First the streams with a beginning, then the rings that are left.
    for rings in [false, true] {
        for start in 0..nodes.len() as u32 {
            for from in 0..4_u8 {
                let own = &nodes[start as usize];
                if own.next[usize::from(from)].is_none()
                    || own.onward(from).is_none()
                    || !open(start)
                    || done[start as usize][usize::from(from)]
                    || (!rings && before(start, from).is_some_and(|(n, _)| open(n)))
                {
                    continue;
                }
                let (x, z) = own.cell.coordinates();
                let id = x.wrapping_mul(0x9e37_79b9) ^ z.wrapping_mul(0x85eb_ca6b);
                let id = (id ^ u32::from(from) << 11).wrapping_mul(0x2c1b_3c6d) >> 16;
                let mut hops: Vec<(u32, Hop)> = Vec::new();
                let mut classes = Vec::new();
                let (mut node, mut enter, mut along) = (start, from, 0.0);
                while let Some(leave) = nodes[node as usize].onward(enter)
                    && open(node)
                    && !std::mem::replace(&mut done[node as usize][usize::from(enter)], true)
                {
                    let mut hop = Hop::new(net.control(node, enter, leave), along, id as u16);
                    decks.lift(node, &mut hop);
                    along += hop.length;
                    hops.push((node, hop));
                    // Where it crosses a wider road it stays in its lane.
                    let own = &nodes[node as usize];
                    let beside = [enter, leave].map(|a| {
                        let next = own.next[usize::from(a)].expect("an arm");
                        nodes[next as usize].class.kind
                    });
                    classes.push(match own.degree() {
                        2 => own.class,
                        _ => Class {
                            kind: own.class.kind.min(beside[0].max(beside[1])),
                            ..own.class
                        },
                    });
                    let next = nodes[node as usize].next[usize::from(leave)].expect("an arm");
                    enter = nodes[next as usize]
                        .arms()
                        .find(|&(_, n)| n == node)
                        .expect("neighbours know each other")
                        .0;
                    node = next;
                }
                let marks: Vec<f32> = hops.iter().map(|h| h.1.start).chain([along]).collect();
                for ((_, hop), bed) in hops.iter_mut().zip(Bed::along(&classes, &marks)) {
                    hop.tar = bed.tar;
                }
                if let Some((_, first)) = hops.first_mut() {
                    first.starts = true;
                }
                if let Some((_, last)) = hops.last_mut() {
                    last.ends = true;
                }
                for (i, &(node, hop)) in hops.iter().enumerate() {
                    out.entry(node).or_default().push(Passage {
                        hop,
                        before: i.checked_sub(1).map(|i| hops[i].1),
                        after: hops.get(i + 1).map(|h| h.1),
                        sidewalk: nodes[node as usize].class.has_sidewalk(),
                    });
                }
            }
        }
    }
    out
}

#[cfg(test)]
impl Passage {
    /// A straight street of cells from west to east, for tests of the traffic.
    pub fn street(cells: usize) -> Vec<Self> {
        let hop = |i: usize| {
            let x = 1104.0 + 16.0 * i as f32;
            let line = [0.0, 8.0, 16.0].map(|d| [x + d, 1400.0]);
            Hop {
                starts: i == 0,
                ends: i + 1 == cells,
                ..Hop::new(line, 16.0 * i as f32, 0)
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
