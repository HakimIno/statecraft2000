//! Where the lots beside the roads lie. A lot is a cell to the simulation. On
//! the map it turns to face its road and steps back until it is clear of every
//! road and of the lots around it.
use super::{
    Plot, V2,
    net::{Index, Net, SOUTH, WEST, middle, neighbour},
    surface::bulb,
};
use game_core::grid::Cell;

/// Metres from the middle of a road to the middle of the lots beside it.
const FRONT: f32 = 16.0;
/// Half of the ground that no other lot may take.
const HALF: f32 = 7.6;
/// Half of the ground that buildings stand on.
const WALLS: f32 = 7.5;
/// Metres from there to the tar of any road.
const PAVEMENT: f32 = 0.6;
const PASSES: usize = 30;
/// Passes that bring every lot to its place before the road. In those that
/// follow, neighbours may push it a little nearer to make room.
const CLOSING: usize = 7;
/// Metres from the middle of a lot's cell within which a road may matter to it.
const SIGHT: f32 = 30.0;
/// Passes at the end in which only the roads move a lot, if it needs them all.
const LAST: usize = 12;

/// A straight piece of a road's middle line.
#[derive(Clone, Copy)]
struct Leg {
    from: V2,
    way: V2,
    /// One over its squared length.
    share: f32,
    /// Metres from it to the edge of the tar.
    tar: f32,
    /// Nobody's front door is on a bridge.
    bridge: bool,
}

impl Leg {
    fn new(a: V2, b: V2, tar: f32, bridge: bool) -> Self {
        let way = [b[0] - a[0], b[1] - a[1]];
        Self {
            from: a,
            way,
            share: 1.0 / (way[0] * way[0] + way[1] * way[1]).max(1e-9),
            tar,
            bridge,
        }
    }

    /// The way from a point to the nearest one of the leg, and its square.
    fn reach(&self, p: V2) -> (V2, f32) {
        let own = [p[0] - self.from[0], p[1] - self.from[1]];
        let t = ((own[0] * self.way[0] + own[1] * self.way[1]) * self.share).clamp(0.0, 1.0);
        let way = [0, 1].map(|k| self.way[k] * t - own[k]);
        (way, way[0] * way[0] + way[1] * way[1])
    }
}

struct Lot {
    cell: Cell,
    at: V2,
    /// The way that its front faces, one metre long.
    front: V2,
    /// The roads around it.
    legs: Vec<Leg>,
    /// Lots with a higher number that may touch it.
    near: Vec<usize>,
}

impl Lot {
    /// Turn the front to the nearest road. Returns the way there and how far
    /// it is.
    fn face(&mut self) -> (V2, f32) {
        let mut best = ([0.0; 2], f32::INFINITY);
        for leg in self.legs.iter().filter(|l| !l.bridge) {
            let now = leg.reach(self.at);
            if now.1 < best.1 {
                best = now;
            }
        }
        let away = best.1.sqrt();
        let way = best.0.map(|v| v / away.max(0.01));
        self.front = way;
        (way, away)
    }

    /// Step off every road that comes near the walls. Beside a second road that
    /// is a corner of the lot and not its front. Returns how much was missing.
    fn step_back(&mut self) -> f32 {
        let [s, c] = self.front;
        let mut worst = 0.0_f32;
        for leg in &self.legs {
            let (way, square) = leg.reach(self.at);
            let room = PAVEMENT + leg.tar;
            let corner = WALLS * std::f32::consts::SQRT_2 + room;
            if square > corner * corner {
                continue;
            }
            let away = square.sqrt().max(0.01);
            let way = way.map(|v| v / away);
            let across = (way[0] * c - way[1] * s).abs() + (way[0] * s + way[1] * c).abs();
            let short = WALLS * across + room - away;
            if short > 0.0 {
                worst = worst.max(short);
                // Between two roads it comes to rest halfway.
                self.at = [0, 1].map(|k| self.at[k] - way[k] * short * 0.6);
            }
        }
        worst
    }
}

/// How deep two squares lie in each other, and the way out for the second. Each
/// is given by its middle and the way that its front faces.
pub fn overlap([a, front_a]: [V2; 2], [b, front_b]: [V2; 2], half: f32) -> Option<(f32, V2)> {
    let gap = [b[0] - a[0], b[1] - a[1]];
    if gap[0] * gap[0] + gap[1] * gap[1] > 8.0 * half * half {
        return None;
    }
    let ways = [front_a, front_b];
    let mut least = (f32::INFINITY, [0.0; 2]);
    for way in ways {
        for axis in [way, [way[1], -way[0]]] {
            let reach: f32 = ways
                .iter()
                .map(|w| {
                    half * ((w[0] * axis[0] + w[1] * axis[1]).abs()
                        + (w[1] * axis[0] - w[0] * axis[1]).abs())
                })
                .sum();
            let apart = gap[0] * axis[0] + gap[1] * axis[1];
            let deep = reach - apart.abs();
            if deep <= 0.0 {
                return None;
            }
            if deep < least.0 {
                least = (deep, axis.map(|v| if apart < 0.0 { -v } else { v }));
            }
        }
    }
    Some(least)
}

/// The numbers of cells that come after `first`.
fn after(index: &Index, cells: impl Iterator<Item = Cell>, first: usize) -> Vec<usize> {
    let numbers = cells.filter_map(|c| index.get(c).map(|i| i as usize));
    numbers.filter(|&i| i > first).collect()
}

pub fn lay_out(net: &Net) -> Vec<(Cell, Plot)> {
    let roads = Index::new(net.nodes.iter().map(|n| n.cell));
    let mut legs: Vec<Vec<Leg>> = vec![Vec::new(); net.nodes.len()];
    for strand in &net.strands {
        for leg in strand.line.windows(2) {
            let node = leg[1].node as usize;
            let class = net.nodes[node].class;
            legs[node].push(Leg::new(leg[0].at, leg[1].at, class.tar(), class.bridge));
        }
    }
    // Where a road ends it widens.
    for (node, legs) in net.nodes.iter().zip(&mut legs) {
        if node.degree() == 1 {
            legs.push(Leg::new(node.hub, node.hub, bulb(node.class), false));
        }
    }
    let mut cells: Vec<Cell> = net
        .nodes
        .iter()
        .filter(|n| !n.class.bridge)
        .flat_map(|n| (WEST..=SOUTH).filter_map(|a| neighbour(n.cell, a)))
        .filter(|&c| roads.get(c).is_none())
        .collect();
    let key = |c: &Cell| {
        let (x, z) = c.coordinates();
        (z, x)
    };
    cells.sort_unstable_by_key(key);
    cells.dedup();
    let index = Index::new(cells.iter().copied());
    let around = |cell: Cell| {
        let (x, z) = cell.coordinates();
        let side = |v: u32| v.saturating_sub(2)..=v + 2;
        side(z).flat_map(move |z| side(x).filter_map(move |x| Cell::new(x, z)))
    };
    let mut lots: Vec<Lot> = cells
        .iter()
        .enumerate()
        .map(|(i, &cell)| Lot {
            cell,
            at: middle(cell),
            front: [0.0, 1.0],
            legs: around(cell)
                .filter_map(|c| legs.get(roads.get(c)? as usize))
                .flatten()
                .filter(|l| l.reach(middle(cell)).1 < SIGHT * SIGHT)
                .copied()
                .collect(),
            near: after(&index, around(cell), i),
        })
        // A road of one cell has no line to face.
        .filter(|l| l.legs.iter().any(|leg| !leg.bridge))
        .collect();
    if lots.len() < cells.len() {
        // Rare enough to number the neighbours again from the cells.
        let index = Index::new(lots.iter().map(|l| l.cell));
        for (i, lot) in lots.iter_mut().enumerate() {
            lot.near = after(&index, around(lot.cell), i);
        }
    }
    for pass in 0..PASSES {
        for lot in &mut lots {
            let (way, away) = lot.face();
            if pass < CLOSING {
                lot.at = [0, 1].map(|k| lot.at[k] - way[k] * (FRONT - away));
            }
            lot.step_back();
        }
        let mut push = vec![[0.0_f32; 2]; lots.len()];
        for (i, lot) in lots.iter().enumerate() {
            for &j in &lot.near {
                let other = &lots[j];
                let both = overlap([lot.at, lot.front], [other.at, other.front], HALF);
                if let Some((deep, way)) = both {
                    for k in 0..2 {
                        push[i][k] -= way[k] * deep * 0.5;
                        push[j][k] += way[k] * deep * 0.5;
                    }
                }
            }
        }
        for (lot, push) in lots.iter_mut().zip(push) {
            // Several at once must not throw it across the street.
            let far = push[0].hypot(push[1]);
            let share = if far > 5.0 { 5.0 / far } else { 1.0 };
            lot.at = [0, 1].map(|k| lot.at[k] + push[k] * share);
        }
    }
    // Whatever the neighbours want, a house does not stand on a road.
    lots.iter_mut()
        .map(|lot| {
            for _ in 0..LAST {
                lot.face();
                if lot.step_back() < 0.02 {
                    break;
                }
            }
            lot.at = lot.at.map(|v| (v * 64.0).round() / 64.0);
            lot.face();
            let plot = Plot {
                at: lot.at,
                turn: lot.front[0].atan2(lot.front[1]),
            };
            (lot.cell, plot)
        })
        .collect()
}
