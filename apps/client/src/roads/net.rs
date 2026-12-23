//! The middle lines of the roads. The simulation knows only which cells are
//! road, so a slanting road is a staircase of cells. Here every cell may move
//! its middle until the line through many of them runs smoothly.
use super::{Class, V2, distance, lerp};
use game_core::grid::{CELL_METRES, CELLS_PER_SIDE, Cell};

pub const CELL: f32 = CELL_METRES as f32;
/// Metres that the line may leave the middle of its cell.
const REACH: f32 = 11.0;
/// The same where a lot has roads on both sides.
const NARROW: f32 = 5.0;
const PASSES: usize = 40;
/// Two arms that turn by less than this go on through a junction as one road.
/// The cosine between the ways out of it.
const THROUGH: f32 = -0.64;
/// Metres that a curve may differ from the straight legs drawn for it.
const FLAT: f32 = 0.035;

pub const WEST: u8 = 0;
// East is 1, between them.
pub const NORTH: u8 = 2;
pub const SOUTH: u8 = 3;

pub fn neighbour(cell: Cell, arm: u8) -> Option<Cell> {
    let (x, z) = cell.coordinates();
    match arm {
        WEST => Cell::new(x.checked_sub(1)?, z),
        NORTH => Cell::new(x, z.checked_sub(1)?),
        SOUTH => Cell::new(x, z + 1),
        _ => Cell::new(x + 1, z),
    }
}

pub fn middle(cell: Cell) -> V2 {
    let (x, z) = cell.coordinates();
    [(x as f32 + 0.5) * CELL, (z as f32 + 0.5) * CELL]
}

/// Numbers by cell, for the whole map. Memory that no cell uses is never
/// touched, and finding one is much faster than in a hash map.
pub struct Index(Vec<u32>);

impl Index {
    pub fn new(cells: impl Iterator<Item = Cell>) -> Self {
        let side = CELLS_PER_SIDE as usize;
        let mut own = Self(vec![0; side * side]);
        for (i, cell) in (1..).zip(cells) {
            own.0[Self::place(cell)] = i;
        }
        own
    }

    fn place(cell: Cell) -> usize {
        let (x, z) = cell.coordinates();
        z as usize * CELLS_PER_SIDE as usize + x as usize
    }

    pub fn get(&self, cell: Cell) -> Option<u32> {
        self.0[Self::place(cell)].checked_sub(1)
    }
}

/// One road cell.
#[derive(Clone, Debug)]
pub struct Node {
    pub cell: Cell,
    pub class: Class,
    /// Where the line passes, or close to it on a bend.
    pub at: V2,
    /// Metres that `at` may lie from the middle of the cell.
    reach: f32,
    /// The road cells beside it: west, east, north, south.
    pub next: [Option<u32>; 4],
    /// Pairs of arms that are one road. At most two at a crossing.
    pub through: [Option<[u8; 2]>; 2],
    /// Where the other arms end.
    pub hub: V2,
}

impl Node {
    pub fn degree(&self) -> usize {
        self.next.iter().flatten().count()
    }

    pub fn arms(&self) -> impl Iterator<Item = (u8, u32)> + '_ {
        (0..4_u8).filter_map(|a| Some((a, self.next[usize::from(a)]?)))
    }

    /// The arm by which a road goes on that came in by `from`.
    pub fn onward(&self, from: u8) -> Option<u8> {
        let pair = self.through.iter().flatten().find(|p| p.contains(&from))?;
        Some(if pair[0] == from { pair[1] } else { pair[0] })
    }

    fn arm_to(&self, other: u32) -> u8 {
        let arm = self.arms().find(|&(_, n)| n == other);
        arm.expect("neighbours know each other").0
    }
}

/// A point of a road's line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    pub at: V2,
    /// Metres from the start of the strand.
    pub along: f32,
    /// The cell that the leg up to this point crosses.
    pub node: u32,
}

/// A road between two junctions or ends.
#[derive(Clone, Debug)]
pub struct Strand {
    /// The cells it ends in, and the arms by which it leaves them.
    pub ends: [(u32, u8); 2],
    /// It has no end.
    pub ring: bool,
    pub line: Vec<Step>,
}

impl Strand {
    pub fn length(&self) -> f32 {
        self.line.last().map_or(0.0, |s| s.along)
    }
}

/// Every road on the map.
#[derive(Default)]
pub struct Net {
    pub nodes: Vec<Node>,
    pub strands: Vec<Strand>,
}

impl Net {
    pub fn new(cells: &[(Cell, Class)]) -> Self {
        let index = Index::new(cells.iter().map(|c| c.0));
        let mut nodes: Vec<Node> = cells
            .iter()
            .map(|&(cell, class)| Node {
                cell,
                class,
                at: middle(cell),
                reach: reach(&index, cell),
                next: std::array::from_fn(|a| index.get(neighbour(cell, a as u8)?)),
                through: [None; 2],
                hub: middle(cell),
            })
            .collect();
        open_squares(&mut nodes);
        smooth(&mut nodes);
        let ways: Vec<_> = (0..nodes.len()).map(|i| through(&nodes, i)).collect();
        for (node, way) in nodes.iter_mut().zip(ways) {
            node.through = way;
        }
        let hubs: Vec<V2> = (0..nodes.len())
            .map(|i| match nodes[i].through[0] {
                Some([a, b]) => curve(control(&nodes, i as u32, a, b), 0.5),
                None => nodes[i].at,
            })
            .collect();
        for (node, hub) in nodes.iter_mut().zip(hubs) {
            node.hub = hub;
        }
        let strands = strands(&nodes);
        Self { nodes, strands }
    }

    /// Control points of the line from one side of a cell to another.
    pub fn control(&self, node: u32, from: u8, to: u8) -> [V2; 3] {
        control(&self.nodes, node, from, to)
    }
}

/// Four road cells in a square are where a road starts in the corner of a
/// slanting one, a step of its staircase. It leaves by one side of the step, or
/// there would be a ring round nothing.
fn open_squares(nodes: &mut [Node]) {
    let link = |nodes: &[Node], a: u32, b: u32| nodes[a as usize].next.contains(&Some(b));
    for a in 0..nodes.len() as u32 {
        let [_, Some(b), _, Some(d)] = nodes[a as usize].next else {
            continue;
        };
        let Some(c) = nodes[b as usize].next[usize::from(SOUTH)] else {
            continue;
        };
        let ring = [a, b, c, d];
        if !link(nodes, c, d) {
            continue;
        }
        // Opposite the step's outer corner, where only the staircase passes.
        let quiet = (0..4).find(|&i| nodes[ring[i] as usize].degree() == 2);
        let at = quiet.map_or(0, |i| i + 2);
        let [own, one, other] = [0, 1, 3].map(|k| ring[(at + k) % 4]);
        // Straight on where it can.
        let straight = {
            let node = &nodes[own as usize];
            node.next[usize::from(node.arm_to(one) ^ 1)].is_some()
        };
        let cut = if straight { other } else { one };
        for (from, to) in [(own, cut), (cut, own)] {
            let arm = nodes[from as usize].arm_to(to);
            nodes[from as usize].next[usize::from(arm)] = None;
        }
    }
}

/// Less where only one lot lies between two roads, or they would close in on
/// the house that stands there.
fn reach(index: &Index, cell: Cell) -> f32 {
    let narrow = (0..4).any(|arm| {
        let next = neighbour(cell, arm);
        let other = next.and_then(|n| neighbour(n, arm));
        next.is_some_and(|n| index.get(n).is_none())
            && other.is_some_and(|o| index.get(o).is_some())
    });
    if narrow { NARROW } else { REACH }
}

/// Pull each cell toward the middle of the cells before and after it, within
/// its reach. Ends stay where they are.
fn smooth(nodes: &mut [Node]) {
    let mut at: Vec<V2> = nodes.iter().map(|n| n.at).collect();
    let mut moved = at.clone();
    for _ in 0..PASSES {
        for (i, node) in nodes.iter().enumerate() {
            let toward = match node.degree() {
                0 | 1 => continue,
                4 => {
                    let sum = node.arms().fold([0.0; 2], |s, (_, n)| {
                        let p = at[n as usize];
                        [s[0] + p[0], s[1] + p[1]]
                    });
                    sum.map(|v| v / 4.0)
                }
                _ => {
                    let (_, [a, b]) = straightest(node, |n| at[n as usize], at[i], |_| true)
                        .expect("two arms or more");
                    let [a, b] = [a, b].map(|k| at[node.next[usize::from(k)].unwrap() as usize]);
                    lerp(a, b, 0.5)
                }
            };
            let to = lerp(at[i], toward, 0.5);
            // The middle of its cell.
            let home = node.at;
            let far = distance(to, home);
            moved[i] = if far > node.reach {
                lerp(home, to, node.reach / far)
            } else {
                to
            };
        }
        at.clone_from(&moved);
    }
    for (node, at) in nodes.iter_mut().zip(at) {
        // Roads far away do not stir when one is built.
        node.at = at.map(|v| (v * 64.0).round() / 64.0);
    }
}

/// The pair of arms that turns least, and the cosine between its ways out.
fn straightest(
    node: &Node,
    at: impl Fn(u32) -> V2,
    middle: V2,
    free: impl Fn(u8) -> bool,
) -> Option<(f32, [u8; 2])> {
    let ways: Vec<(u8, V2)> = node
        .arms()
        .filter(|&(a, _)| free(a))
        .map(|(a, n)| {
            let p = at(n);
            let d = distance(p, middle).max(1e-3);
            (a, [(p[0] - middle[0]) / d, (p[1] - middle[1]) / d])
        })
        .collect();
    let pairs = ways.iter().enumerate().flat_map(|(i, &(a, u))| {
        ways[..i]
            .iter()
            .map(move |&(b, v)| (u[0] * v[0] + u[1] * v[1], [b, a]))
    });
    pairs.min_by(|a, b| a.0.total_cmp(&b.0))
}

fn through(nodes: &[Node], i: usize) -> [Option<[u8; 2]>; 2] {
    let node = &nodes[i];
    let pair = |taken: Option<[u8; 2]>| {
        let free = |a: u8| taken.is_none_or(|t| !t.contains(&a));
        let (turn, pair) = straightest(node, |n| nodes[n as usize].at, node.at, free)?;
        (node.degree() == 2 || turn < THROUGH).then_some(pair)
    };
    let first = pair(None);
    [first, first.and_then(|_| pair(first))]
}

fn control(nodes: &[Node], node: u32, from: u8, to: u8) -> [V2; 3] {
    let own = &nodes[node as usize];
    let side = |arm: u8| {
        let next = own.next[usize::from(arm)].expect("an arm leads to a road");
        lerp(own.at, nodes[next as usize].at, 0.5)
    };
    [side(from), own.at, side(to)]
}

/// A point on the curve through a cell.
pub fn curve([a, p, b]: [V2; 3], t: f32) -> V2 {
    lerp(lerp(a, p, t), lerp(p, b, t), t)
}

fn flatten(line: &mut Vec<Step>, node: u32, c: [V2; 3], t0: f32, t1: f32) {
    let [a, p, b] = c;
    let bend = (a[0] - 2.0 * p[0] + b[0]).hypot(a[1] - 2.0 * p[1] + b[1]);
    let share = (t1 - t0).abs();
    let legs = (bend * 0.25 / FLAT).sqrt() * share;
    let legs = (legs.ceil() as usize).clamp(1, 8);
    for i in 1..=legs {
        walk_to(
            line,
            node,
            curve(c, t0 + (t1 - t0) * i as f32 / legs as f32),
        );
    }
}

fn walk_to(line: &mut Vec<Step>, node: u32, at: V2) {
    let last = *line.last().expect("a strand starts somewhere");
    let leg = distance(last.at, at);
    if leg > 0.01 {
        line.push(Step {
            at,
            along: last.along + leg,
            node,
        });
    }
}

fn strands(nodes: &[Node]) -> Vec<Strand> {
    // From the middle of a junction out by one of its arms, or in by it.
    let half = |line: &mut Vec<Step>, node: u32, arm: u8, out: bool| {
        let own = &nodes[node as usize];
        match own.onward(arm) {
            Some(other) => {
                let c = control(nodes, node, other, arm);
                if out {
                    line.push(Step {
                        at: curve(c, 0.5),
                        along: 0.0,
                        node,
                    });
                    flatten(line, node, c, 0.5, 1.0);
                } else {
                    flatten(line, node, c, 1.0, 0.5);
                }
            }
            None => {
                let side = control(nodes, node, arm, arm)[0];
                if out {
                    line.push(Step {
                        at: own.hub,
                        along: 0.0,
                        node,
                    });
                    walk_to(line, node, side);
                } else {
                    walk_to(line, node, own.hub);
                }
            }
        }
    };
    let mut done = vec![[false; 4]; nodes.len()];
    let mut out = Vec::new();
    let starts = (0..nodes.len()).filter(|&i| nodes[i].degree() != 2);
    for start in starts {
        for (arm, _) in nodes[start].arms() {
            if done[start][usize::from(arm)] {
                continue;
            }
            done[start][usize::from(arm)] = true;
            let mut line = Vec::new();
            half(&mut line, start as u32, arm, true);
            let (mut node, mut leave) = (start as u32, arm);
            loop {
                let next = nodes[node as usize].next[usize::from(leave)].expect("an arm");
                let enter = nodes[next as usize].arm_to(node);
                done[next as usize][usize::from(enter)] = true;
                if nodes[next as usize].degree() != 2 {
                    half(&mut line, next, enter, false);
                    (node, leave) = (next, enter);
                    break;
                }
                let onward = nodes[next as usize].onward(enter).expect("a bend");
                done[next as usize][usize::from(onward)] = true;
                flatten(
                    &mut line,
                    next,
                    control(nodes, next, enter, onward),
                    0.0,
                    1.0,
                );
                (node, leave) = (next, onward);
            }
            out.push(Strand {
                ends: [(start as u32, arm), (node, leave)],
                ring: false,
                line,
            });
        }
    }
    // Rings without a junction are left.
    for start in 0..nodes.len() {
        let Some([from, to]) = nodes[start].through[0].filter(|_| nodes[start].degree() == 2)
        else {
            continue;
        };
        if done[start][usize::from(from)] {
            continue;
        }
        let first = control(nodes, start as u32, from, to);
        let mut line = vec![Step {
            at: first[0],
            along: 0.0,
            node: start as u32,
        }];
        let (mut node, mut enter, mut leave) = (start as u32, from, to);
        loop {
            done[node as usize][usize::from(enter)] = true;
            done[node as usize][usize::from(leave)] = true;
            flatten(
                &mut line,
                node,
                control(nodes, node, enter, leave),
                0.0,
                1.0,
            );
            let next = nodes[node as usize].next[usize::from(leave)].expect("an arm");
            if next == start as u32 {
                break;
            }
            enter = nodes[next as usize].arm_to(node);
            leave = nodes[next as usize].onward(enter).expect("a bend");
            node = next;
        }
        out.push(Strand {
            ends: [(start as u32, from), (start as u32, from)],
            ring: true,
            line,
        });
    }
    out
}
