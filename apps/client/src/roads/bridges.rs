//! Roads over water and above the ground. A bridge rises from one shore and
//! comes down on the other, and a raised road lies as high as its two ends say.
//! Such a road is flat across, so it does not follow the ground as others do.
use super::{Class, Hop, Shape, V2, distance, lerp, net::Step, surface};
use crate::terrain;

/// Metres between two points of the line. The rise looks round.
const STEP: f32 = 4.0;
/// The most that a bridge rises over its shores.
const HIGHEST: f32 = 6.0;
/// Metres from a shore within which the road leaves the slope of the ground.
pub const LEAVE: f32 = 8.0;
/// A raised road lies on the ground until it is this many metres up.
pub const LIFTED: f32 = 0.02;
/// Metres between two looks at the ground below a raised road, which follows
/// hills but not every bump.
const GROUND: f32 = 24.0;
/// Metres on both sides of a place over which the slope of a raised road changes, so
/// that it has no edge where a ramp ends.
const EASE: f32 = 10.0;

/// A point of a bridge's middle line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rib {
    pub at: V2,
    /// How high the ground below its road would lie.
    pub y: f32,
    /// Metres from the first shore.
    pub along: f32,
    /// Half of the road with its footways.
    pub half: f32,
}

/// A piece of a road's line that hangs, and how it is painted.
#[derive(Clone, Copy)]
pub struct Leg {
    pub from: Step,
    pub to: Step,
    pub class: Class,
    pub shape: Shape,
}

/// How a bridge ends.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum End {
    /// On land.
    Shore,
    /// Where other raised roads meet it.
    Joint,
    /// In the air, while the player is still drawing.
    Open,
}

/// A road that hangs from one end to the other.
#[derive(Clone, Debug, PartialEq)]
pub struct Bridge {
    pub class: Class,
    pub line: Vec<Rib>,
    /// It is a raised road, and not only a bridge over water.
    pub raised: bool,
    /// The paint of each piece between two points of the line.
    shapes: Vec<Shape>,
    pub ends: [End; 2],
    /// What else is painted on a piece, by its number: roads that meet this
    /// one, and whether they come before it.
    beside: Vec<(u32, bool, Shape)>,
    /// Roads that meet this one, which has no rail there: their lines and half
    /// of their width.
    pub mouths: Vec<([V2; 2], f32)>,
    /// Metres from the first end where piers stand.
    pub piers: Vec<f32>,
}

/// The road on one straight piece of a bridge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub middle: [f32; 3],
    /// Half of its size across the road and along it.
    pub half: V2,
    /// As [`super::Plot::turn`], toward the far shore.
    pub turn: f32,
    /// Metres up for each one along.
    pub slope: f32,
    /// Its shapes: its own, and those of the pieces around it.
    pub first: u32,
    pub count: u32,
    /// The place of its own among them.
    pub own: u32,
}

/// Metres that a piece reaches into the next one. A millimetre decides which of two is
/// nearer, and beside the widest road that is this far along it.
const REACH: f32 = 0.2;
/// Metres between two piers, at most, and metres of water from which arches
/// carry the road instead.
const BAY: f32 = 30.0;
pub const ARCHED: f32 = 90.0;
/// The arches stand on piers this share of the way from both shores.
pub const FOOT: f32 = 0.2;

impl Bridge {
    /// The first metres from each shore, as paint for the ground. The road of a
    /// bridge is flat across and a bank is not, so the higher side of the bank
    /// comes out of it there.
    pub fn banks(&self) -> impl Iterator<Item = Shape> + '_ {
        let long = self.length();
        let shore = self.ends.map(|e| e == End::Shore);
        let pieces = self.line.array_windows().zip(&self.shapes);
        pieces.filter_map(move |([a, b], shape)| {
            let near = (shore[0] && a.along < LEAVE) || (shore[1] && b.along > long - LEAVE);
            near.then(|| shape.ashore(self.class))
        })
    }

    /// Over the pieces of one road that hang, one after another.
    pub fn over(legs: &[Leg], ends: [End; 2]) -> Self {
        let class = legs[0].class;
        let (first, last) = (legs[0].from, legs[legs.len() - 1].to);
        let long = (last.along - first.along).max(1e-3);
        let raised = legs.iter().any(|l| l.from.level.max(l.to.level) > LIFTED);
        let ground = |[x, z]: V2| terrain::height(x, z);
        let [y0, y1] = [first.at, last.at].map(ground);
        let rise = (0.5 + 0.028 * long).min(0.04 * long).min(HIGHEST);
        let below = if raised { base(legs) } else { Vec::new() };
        let height = |along: f32, level: f32| {
            let t = along / long;
            if raised {
                return on(&below, along) + level;
            }
            let arch = (1.0 - (std::f32::consts::TAU * t).cos()) * 0.5;
            y0 + (y1 - y0) * t + rise * arch
        };
        let rib = |at: V2, along: f32, level: f32, way: V2, half: f32| {
            let y = height(along, level);
            // No bank may stand out of the road.
            let bank = [-half, 0.0, half]
                .map(|s| ground([at[0] - way[1] * s, at[1] + way[0] * s]))
                .into_iter()
                .fold(f32::MIN, f32::max);
            let off = |end: usize, along: f32| match ends[end] {
                End::Joint => 1.0,
                _ => (along / LEAVE).clamp(0.0, 1.0),
            };
            let free = off(0, along).min(off(1, long - along));
            let y = y + (bank + 0.05 - y).max(0.0) * free;
            Rib { at, y, along, half }
        };
        let asked: Vec<V2> = std::iter::once(first)
            .chain(legs.iter().map(|l| l.to))
            .map(|s| [s.along - first.along, s.level])
            .collect();
        let mut line: Vec<Rib> = Vec::new();
        let mut shapes = Vec::new();
        for Leg {
            from, to, shape, ..
        } in legs
        {
            let leg = to.along - from.along;
            if leg < 1e-3 {
                continue;
            }
            let way = [0, 1].map(|k| (to.at[k] - from.at[k]) / leg);
            let start = from.along - first.along;
            let half = |t: f32| {
                let [a, b, c, d] = shape.bed;
                a + (b - a) * t + c + (d - c) * t
            };
            if line.is_empty() {
                line.push(rib(from.at, 0.0, eased(&asked, 0.0), way, half(0.0)));
            }
            let parts = (leg / STEP).ceil().max(1.0);
            for i in 1..=parts as u32 {
                let t = [(i - 1) as f32 / parts, i as f32 / parts];
                let along = start + leg * t[1];
                let at = lerp(from.at, to.at, t[1]);
                line.push(rib(at, along, eased(&asked, along), way, half(t[1])));
                shapes.push(shape.part(t));
            }
        }
        let mut own = Self {
            class,
            line,
            raised,
            shapes,
            ends,
            beside: Vec::new(),
            mouths: Vec::new(),
            piers: Vec::new(),
        };
        own.piers = own.stand();
        own
    }

    /// Keep the piers off the roads below. One that finds no room goes.
    pub fn step_aside(&mut self, ground: &[Shape]) {
        /// Metres from a pier to the edge of a road, and from one try to the
        /// next.
        const CLEAR: f32 = 1.6;
        const STEP: f32 = 2.0;
        const TRIES: u32 = 6;
        let long = self.line[self.line.len() - 1].along;
        let free = |along: f32| {
            let at = self.place(along).0.at;
            let meets = |s: &Shape| {
                let foot = super::nearest(at, s.from(), s.to()).0;
                distance(at, foot) < s.half() + CLEAR
            };
            (STEP..long - STEP).contains(&along) && !ground.iter().any(meets)
        };
        let find = |&along: &f32| {
            let tries = (0..=TRIES).flat_map(|k| [1.0, -1.0].map(|s| s * k as f32 * STEP));
            tries.map(|off| along + off).find(|&p| free(p))
        };
        self.piers = self.piers.iter().filter_map(find).collect();
    }

    /// Where piers would stand, if nothing were below.
    fn stand(&self) -> Vec<f32> {
        let long = self.length();
        if self.is_arched() {
            return vec![long * FOOT, long * (1.0 - FOOT)];
        }
        let bays = (long / BAY).ceil().max(1.0) as u32;
        (1..bays).map(|k| long * k as f32 / bays as f32).collect()
    }

    /// Arches carry it over wide water.
    pub fn is_arched(&self) -> bool {
        !self.raised && self.length() >= ARCHED
    }

    pub fn length(&self) -> f32 {
        self.line[self.line.len() - 1].along
    }

    /// Half of its road with the footways, where it is widest.
    pub fn half(&self) -> f32 {
        self.line.iter().map(|r| r.half).fold(0.0, f32::max)
    }

    /// Whether the piece nearest to a place is only planned.
    pub fn is_plan(&self, at: V2) -> bool {
        let off = |i: usize| {
            let [a, b] = [self.line[i].at, self.line[i + 1].at];
            distance(lerp(a, b, 0.5), at)
        };
        let near = (0..self.shapes.len()).min_by(|&i, &k| off(i).total_cmp(&off(k)));
        near.is_some_and(|i| self.shapes[i].is_plan())
    }

    /// The middle of the road some metres from the first shore, and the way it
    /// goes there.
    pub fn place(&self, along: f32) -> (Rib, V2) {
        let next = self.line.partition_point(|r| r.along < along);
        let i = next.clamp(1, self.line.len() - 1);
        let (a, b) = (self.line[i - 1], self.line[i]);
        let long = (b.along - a.along).max(1e-4);
        let t = (along - a.along) / long;
        let way = [0, 1].map(|k| (b.at[k] - a.at[k]) / long);
        let rib = Rib {
            at: lerp(a.at, b.at, t),
            y: a.y + (b.y - a.y) * t,
            along,
            half: a.half + (b.half - a.half) * t,
        };
        (rib, way)
    }

    /// A straight piece between two points of the line: its middle, half of its
    /// length, its turn and its slope. It reaches a little into the next ones,
    /// so that no gap opens at the outside of a bend. Beside the line a piece paints
    /// some of the next one too, as far as `others` in the shader calls both as near.
    pub fn piece(&self, i: usize) -> ([f32; 3], f32, f32, f32) {
        let (a, b) = (self.line[i], self.line[i + 1]);
        let turn = |i: usize| {
            let (a, b) = (self.line[i].at, self.line[i + 1].at);
            (b[0] - a[0]).atan2(b[1] - a[1])
        };
        let own = turn(i);
        let half = a.half.max(b.half);
        let bend = |other: Option<usize>| {
            other.map_or(0.0, |o| {
                let turned = (turn(o) - own + std::f32::consts::PI)
                    .rem_euclid(std::f32::consts::TAU)
                    - std::f32::consts::PI;
                (turned.abs() * 0.5).min(0.6).tan() * (half + 0.4)
            })
        };
        let after = Some(i + 1).filter(|&o| o + 1 < self.line.len());
        let over = bend(i.checked_sub(1)).max(bend(after)) + REACH;
        let long = distance(a.at, b.at).max(1e-4);
        let middle = lerp(a.at, b.at, 0.5);
        (
            [middle[0], (a.y + b.y) * 0.5, middle[1]],
            long * 0.5 + over,
            own,
            (b.y - a.y) / long,
        )
    }

    /// The pieces of its road: their number, their paint and their height.
    pub fn pieces(&self) -> impl Iterator<Item = (usize, &Shape, f32)> + '_ {
        let ribs = self.line.array_windows::<2>();
        let own = self.shapes.iter().zip(ribs).enumerate();
        own.map(|(i, (shape, [a, b]))| (i, shape, (a.y + b.y) * 0.5))
    }

    /// Paint this shape too on a piece, or leave it out where that is the
    /// nearer one.
    pub fn meet(&mut self, piece: usize, before: bool, shape: Shape) {
        self.beside.push((piece as u32, before, shape));
    }

    /// The road on every piece, with the shapes that it needs. They follow the
    /// ones that are there. `wanted` picks pieces.
    pub fn spans(&self, shapes: &mut Vec<Shape>, wanted: impl Fn(&Shape, V2) -> bool) -> Vec<Span> {
        let mut out = Vec::new();
        for (i, own) in self.shapes.iter().enumerate() {
            let (middle, half, turn, slope) = self.piece(i);
            if !wanted(own, [middle[0], middle[2]]) {
                continue;
            }
            let wide = self.line[i].half.max(self.line[i + 1].half);
            // Without a shore the road ends round, where the pointer is.
            let open = (i == 0 && self.ends[0] != End::Shore)
                || (i + 1 == self.shapes.len() && self.ends[1] != End::Shore);
            let round = if open { wide } else { 0.0 };
            let first = shapes.len() as u32;
            let others = |before: bool| {
                let near = self.beside.iter();
                near.filter(move |&&(p, b, _)| p as usize == i && b == before)
                    .map(|b| b.2)
            };
            shapes.extend(others(true));
            shapes.extend(i.checked_sub(1).map(|i| self.shapes[i]));
            let place = shapes.len() as u32 - first;
            shapes.push(*own);
            shapes.extend(self.shapes.get(i + 1));
            shapes.extend(others(false));
            out.push(Span {
                middle,
                half: [wide + 0.6, half + round],
                turn,
                slope,
                first,
                count: shapes.len() as u32 - first,
                own: place,
            });
        }
        out
    }

    /// Heights for a curve between two places on it.
    pub fn lift(&self, from: f32, to: f32) -> [f32; 3] {
        let [a, m, b] = [from, (from + to) * 0.5, to].map(|s| self.place(s).0.y);
        [a, 2.0 * m - (a + b) * 0.5, b]
    }
}

/// The height of the ground below a raised road, by metres along it. Where it
/// crosses water the line goes straight on from shore to shore.
fn base(legs: &[Leg]) -> Vec<(f32, f32)> {
    let first = legs[0].from;
    let line: Vec<Step> = std::iter::once(first)
        .chain(legs.iter().map(|l| l.to))
        .map(|s| Step {
            along: s.along - first.along,
            ..s
        })
        .collect();
    let long = line[line.len() - 1].along;
    let looks = (long / GROUND).ceil().max(1.0) as u32;
    let mut out = Vec::new();
    for i in 0..=looks {
        let along = long * i as f32 / looks as f32;
        let ends = i == 0 || i == looks;
        let near = if ends { &[0.0][..] } else { &[-8.0, 0.0, 8.0] };
        let at = |off: &f32| super::net::place(&line, (along + off).clamp(0.0, long));
        let dry = |&[x, z]: &V2| terrain::freeboard(x, z) > 0.0;
        let seen: Vec<f32> = (near.iter().map(at))
            .filter(|p| ends || dry(p))
            .map(|[x, z]| terrain::height(x, z))
            .collect();
        if !seen.is_empty() {
            out.push((along, seen.iter().sum::<f32>() / seen.len() as f32));
        }
    }
    out
}

/// The mean of a line of (metres along, height) around a place. Both of its ends keep
/// their height.
fn eased(line: &[V2], along: f32) -> f32 {
    let long = line[line.len() - 1][0];
    let reach = EASE.min(along).min(long - along);
    let at = |along: f32| {
        let i = line.partition_point(|p| p[0] < along);
        let ([a, ya], [b, yb]) = (
            line[i.clamp(1, line.len() - 1) - 1],
            line[i.clamp(1, line.len() - 1)],
        );
        ya + (yb - ya) * ((along - a) / (b - a).max(1e-4)).clamp(0.0, 1.0)
    };
    if reach < 0.1 {
        return at(along);
    }
    // Straight pieces between the corners that lie within reach.
    let (from, to) = (along - reach, along + reach);
    let corners = line.iter().map(|p| p[0]).filter(|&p| p > from && p < to);
    let mut sum = 0.0;
    let mut last = from;
    for next in corners.chain([to]) {
        sum += (at(last) + at(next)) * 0.5 * (next - last);
        last = next;
    }
    sum / (to - from)
}

/// The height of such a line at a place.
fn on(line: &[(f32, f32)], along: f32) -> f32 {
    let i = line
        .partition_point(|p| p.0 < along)
        .clamp(1, line.len() - 1);
    let ((a, ya), (b, yb)) = (line[i - 1], line[i]);
    ya + (yb - ya) * ((along - a) / (b - a).max(1e-4)).clamp(0.0, 1.0)
}

/// A place where raised roads meet.
pub struct Hub {
    pub at: V2,
    /// Metres above the ground.
    pub level: f32,
    /// Between its roads.
    pub corners: Vec<Shape>,
}

/// Every road follows the ground by itself, so those that meet would differ by a hand
/// or two there, and the girder of one would stand out of the tar of another. A
/// junction lies level, and its roads run out of that.
fn even_out(bridges: &mut [Bridge], hub: &Hub) {
    /// Metres beyond the widest road that lie level, and over which each road finds
    /// back to its own height.
    const PAST: f32 = 2.0;
    const BACK: f32 = 30.0;
    /// Roads farther from the height of the junction only pass by.
    const OFF: f32 = 3.0;
    let high = terrain::height(hub.at[0], hub.at[1]) + hub.level;
    let mut met: Vec<(usize, f32, Rib)> = Vec::new();
    for (i, own) in bridges.iter().enumerate() {
        let feet = own.line.windows(2).map(|pair| {
            let (foot, t) = surface::nearest(hub.at, pair[0].at, pair[1].at);
            let along = pair[0].along + (pair[1].along - pair[0].along) * t;
            (distance(foot, hub.at), along)
        });
        let Some((far, along)) = feet.min_by(|a, b| a.0.total_cmp(&b.0)) else {
            continue;
        };
        let rib = own.place(along).0;
        if far < 1.0 && (rib.y - high).abs() < OFF {
            met.push((i, along, rib));
        }
    }
    if met.len() < 2 {
        return;
    }
    let y = met.iter().map(|m| m.2.y).sum::<f32>() / met.len() as f32;
    let flat = met.iter().map(|m| m.2.half).fold(0.0, f32::max) + PAST;
    for (i, along, _) in met {
        for rib in &mut bridges[i].line {
            let t = 1.0 - (((rib.along - along).abs() - flat) / BACK).clamp(0.0, 1.0);
            rib.y += (y - rib.y) * t * t * (3.0 - 2.0 * t);
        }
    }
}

/// Where raised roads meet, the pieces of one are painted with those of the
/// others, and none has a rail across the way of another.
pub fn join(bridges: &mut [Bridge], places: &[Hub]) {
    /// Metres around a junction in which roads still run into each other.
    const NEAR: f32 = 60.0;
    /// Roads that differ by more in height only cross.
    const LEVEL: f32 = 1.2;
    /// Enough for four of the widest roads that run through one place.
    const MOST: usize = 10;
    struct Part {
        bridge: usize,
        piece: usize,
        y: f32,
        shape: Shape,
    }
    for hub in places {
        even_out(bridges, hub);
    }
    for Hub {
        at: hub, corners, ..
    } in places
    {
        let mut all = Vec::new();
        for (bridge, own) in bridges.iter().enumerate() {
            let near = |s: &Shape| surface::nearest(*hub, s.from(), s.to()).0;
            for (piece, shape, y) in own.pieces() {
                if distance(near(shape), *hub) < NEAR {
                    let shape = *shape;
                    all.push(Part {
                        bridge,
                        piece,
                        y,
                        shape,
                    });
                }
            }
        }
        for (i, own) in all.iter().enumerate() {
            let mut met = 0;
            for (j, other) in all.iter().enumerate() {
                let same = own.bridge == other.bridge;
                if same || (own.y - other.y).abs() > LEVEL || met == MOST {
                    continue;
                }
                let reach = own.shape.half() + other.shape.half();
                if gap(&own.shape, &other.shape) < reach + 0.6 {
                    met += 1;
                    let line = [other.shape.from(), other.shape.to()];
                    let bridge = &mut bridges[own.bridge];
                    bridge.meet(own.piece, j < i, other.shape);
                    bridge.mouths.push((line, other.shape.half()));
                }
            }
            for corner in corners {
                let [x, z, ..] = corner.ends;
                let foot = surface::nearest([x, z], own.shape.from(), own.shape.to()).0;
                if distance(foot, [x, z]) < own.shape.half() + corner.more[2] + 2.0 {
                    bridges[own.bridge].meet(own.piece, false, *corner);
                }
            }
        }
    }
}

/// Metres between two straight pieces.
fn gap(a: &Shape, b: &Shape) -> f32 {
    let (a0, a1, b0, b1) = (a.from(), a.to(), b.from(), b.to());
    let far = |p: V2, u: V2, v: V2| distance(p, surface::nearest(p, u, v).0);
    let ends = [
        far(a0, b0, b1),
        far(a1, b0, b1),
        far(b0, a0, a1),
        far(b1, a0, a1),
    ];
    ends.into_iter().fold(f32::INFINITY, f32::min)
}

/// Where along its strand each bridge lies.
#[derive(Clone, Copy, Debug)]
pub struct Reach {
    pub strand: u32,
    pub from: f32,
    pub to: f32,
}

/// The bridges of every strand.
pub struct Decks<'a> {
    bridges: &'a [Bridge],
    reaches: &'a [Reach],
}

impl<'a> Decks<'a> {
    pub fn new(bridges: &'a [Bridge], reaches: &'a [Reach]) -> Self {
        Self { bridges, reaches }
    }

    /// Where a strand changes between the ground and the air.
    pub fn marks(&self, strand: u32) -> impl Iterator<Item = f32> + '_ {
        let own = self.reaches.iter().filter(move |r| r.strand == strand);
        own.flat_map(|r| [r.from, r.to])
    }

    fn at(&self, strand: u32, along: f32) -> Option<(&'a Bridge, f32)> {
        let on = |r: &Reach| r.strand == strand && (r.from..=r.to).contains(&along);
        let i = self.reaches.iter().position(on)?;
        Some((&self.bridges[i], self.reaches[i].from))
    }

    /// The height of a road at a place, where it hangs.
    pub fn height(&self, strand: u32, along: f32) -> Option<f32> {
        let (bridge, from) = self.at(strand, along)?;
        Some(bridge.place(along - from).0.y)
    }

    /// Give a way along a strand its height.
    pub fn lift(&self, strand: u32, [from, to]: [f32; 2], hop: &mut Hop) {
        if let Some((bridge, start)) = self.at(strand, (from + to) * 0.5) {
            hop.deck = Some(bridge.lift(from - start, to - start));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Local, Look, Planned, Road, Roads, Setting, metres};
    use super::*;
    use game_core::{
        NationId,
        curve::Curve,
        grid::{CHUNK_COUNT, Cell},
        net::{Piece, Segment, middle},
        road::RoadKind,
    };
    use std::sync::Arc;

    fn road(id: u32, class: Class, a: (u32, u32), b: (u32, u32), rise: [u8; 2]) -> Road {
        let at = |(x, z): (u32, u32)| middle(Cell::new(x, z).unwrap());
        let own = Segment {
            owner: NationId::new(1).unwrap(),
            kind: class.kind,
            curve: Curve::straight(at(a), at(b)),
            rise,
            laid: 0,
        };
        Road::new(id, &own, class, crate::models::Country::China)
    }

    /// A road due south over the lake below the first nation's town, and one
    /// that leaves it on the north shore.
    fn over_the_lake(kind: RoadKind, setting: Setting) -> Roads {
        let class = Class {
            kind,
            setting,
            bridge: false,
        };
        Roads::of(vec![
            road(0, class, (73, 136), (73, 144), [0; 2]),
            road(1, class, (73, 144), (73, 162), [0; 2]),
            road(2, class, (73, 144), (80, 144), [0; 2]),
        ])
    }

    fn all<T: Clone>(roads: &Roads, own: impl Fn(&Local) -> &Vec<T>) -> Vec<T> {
        let chunks = 0..CHUNK_COUNT;
        chunks.flat_map(|c| own(roads.local(c)).clone()).collect()
    }

    /// Every chunk that a bridge passes lists it.
    fn bridges(roads: &Roads) -> Vec<Arc<Bridge>> {
        let mut out = all(roads, |l| &l.bridges);
        out.dedup_by(|a, b| Arc::ptr_eq(a, b));
        out
    }

    fn ground(r: &Rib) -> f32 {
        terrain::height(r.at[0], r.at[1])
    }

    #[test]
    fn a_bridge_rises_out_of_the_water_and_lands_on_both_shores() {
        for kind in RoadKind::ALL {
            let roads = over_the_lake(kind, Setting::Town);
            let bridges = bridges(&roads);
            let [bridge] = &bridges[..] else {
                panic!("one bridge, not {}", bridges.len());
            };
            let long = bridge.length();
            assert!((85.0..150.0).contains(&long), "{kind:?} {long}");
            for end in [&bridge.line[0], bridge.line.last().unwrap()] {
                assert!((end.y - ground(end)).abs() < 0.1, "{kind:?} {end:?}");
            }
            for [a, b] in bridge.line.array_windows() {
                assert!((b.y - a.y).abs() < 0.13 * (b.along - a.along), "too steep");
            }
            let (middle, _) = bridge.place(long * 0.5);
            assert!(middle.y - ground(&middle) > 3.0);
            let banks: Vec<_> = bridge.banks().collect();
            let hangs = |s: &Shape| s.look[1] >= surface::BRIDGE as f32;
            assert!(!banks.is_empty() && !banks.iter().any(hangs));
        }
    }

    #[test]
    fn cars_cross_on_the_road_of_the_bridge() {
        let roads = over_the_lake(RoadKind::Avenue, Setting::Town);
        let bridge = &bridges(&roads)[0];
        let mut decks = 0;
        for (cell, p) in all(&roads, |l| &l.passages) {
            for t in [0.0, 0.3, 0.7, 1.0] {
                let (at, _) = p.hop.course(t);
                let Some(y) = p.hop.height(t) else { continue };
                let gap = |r: &&Rib| distance(r.at, at);
                let nearest = bridge.line.iter().min_by(|a, b| gap(a).total_cmp(&gap(b)));
                assert!((nearest.unwrap().y - y).abs() < 0.4, "{cell:?} {t}");
                decks += 1;
            }
            // Nobody jumps from one piece to the next.
            let Some(next) = p.after else { continue };
            let [x, z] = next.line[0];
            let ground = terrain::height(x, z);
            let [out, on] = [p.hop.height(1.0), next.height(0.0)].map(|y| y.unwrap_or(ground));
            assert!((out - on).abs() < 0.15, "{cell:?} {out} {on}");
        }
        assert!(decks >= 2 * 4 * 4, "both ways: {decks}");
    }

    #[test]
    fn a_flyover_keeps_its_piers_off_the_road_below() {
        let class = Class::town(RoadKind::Street);
        let below = Class::town(RoadKind::Avenue);
        let roads = Roads::of(vec![
            road(0, class, (90, 86), (100, 86), [0, 9]),
            road(1, class, (100, 86), (110, 86), [9, 9]),
            road(2, class, (110, 86), (120, 86), [9, 0]),
            road(3, below, (103, 76), (103, 96), [0; 2]),
            road(4, below, (107, 76), (107, 96), [0; 2]),
        ]);
        let bridges = bridges(&roads);
        let [flyover] = &bridges[..] else {
            panic!("one flyover, not {}", bridges.len());
        };
        assert!(flyover.raised && flyover.piers.len() > 8);
        let half = below.tar() + below.border();
        for &along in &flyover.piers {
            let [x, _] = flyover.place(along).0.at;
            for road in [103.5 * 16.0, 107.5 * 16.0] {
                assert!((x - road).abs() > half + 1.0, "a pier at {x}");
            }
        }
        // It follows the ground at the height that was asked for.
        let (top, _) = flyover.place(flyover.length() * 0.5);
        assert!((top.y - ground(&top) - 9.0).abs() < 1.5, "{top:?}");
        for end in [&flyover.line[0], flyover.line.last().unwrap()] {
            assert!((end.y - ground(end)).abs() < 0.2, "{end:?}");
        }
        for [a, b] in flyover.line.array_windows() {
            assert!((b.y - a.y).abs() < 0.13 * (b.along - a.along), "too steep");
        }
    }

    /// Each piece paints what is nearest to it, and no other does.
    #[test]
    fn the_road_of_a_bridge_is_painted_once() {
        let roads = over_the_lake(RoadKind::Street, Setting::Country);
        let (spans, bridges) = (all(&roads, |l| &l.spans), bridges(&roads));
        let shapes: Vec<Vec<Shape>> = (0..CHUNK_COUNT)
            .flat_map(|c| {
                let local = roads.local(c);
                let own = local.spans.iter();
                own.map(|s| local.shapes[s.first as usize..(s.first + s.count) as usize].to_vec())
            })
            .collect();
        assert_eq!(spans.len(), bridges[0].line.len() - 1);
        let away = |p: V2, s: &Shape| distance(p, super::super::nearest(p, s.from(), s.to()).0);
        for step in 1..(bridges[0].length() * 20.0) as u32 {
            let (rib, way) = bridges[0].place(step as f32 * 0.05);
            for aside in [-5.0, 0.4, 5.0] {
                let p = [rib.at[0] + way[1] * aside, rib.at[1] - way[0] * aside];
                // As the shader asks: `others`.
                let paints = spans.iter().zip(&shapes).filter(|(s, own)| {
                    let mine = away(p, &own[s.own as usize]);
                    let mut others = own.iter().enumerate();
                    let other = others.any(|(i, o)| {
                        let (i, d) = (i as u32, away(p, o));
                        i != s.own && ((i < s.own && d <= mine + 1e-3) || d + 1e-3 < mine)
                    });
                    let off = [p[0] - s.middle[0], p[1] - s.middle[2]];
                    let (sin, cos) = s.turn.sin_cos();
                    let on = (off[0] * sin + off[1] * cos).abs() < s.half[1];
                    mine < 5.6 && !other && on
                });
                assert_eq!(paints.count(), 1, "{p:?}");
            }
        }
    }

    /// Where four raised roads meet no point of them stays bare.
    #[test]
    fn a_crossing_in_the_air_is_painted_all_over() {
        for kind in [RoadKind::Lane, RoadKind::Avenue, RoadKind::Boulevard] {
            let class = Class::town(kind);
            let roads = Roads::of(vec![
                road(0, class, (90, 86), (100, 86), [9; 2]),
                road(1, class, (100, 86), (108, 86), [9; 2]),
                road(2, class, (100, 77), (100, 86), [9; 2]),
                road(3, class, (100, 86), (100, 95), [9; 2]),
            ]);
            let mut spans: Vec<(Span, Vec<Shape>)> = Vec::new();
            for local in (0..CHUNK_COUNT).map(|c| roads.local(c)) {
                spans.extend(local.spans.iter().map(|s| {
                    let own = s.first as usize..(s.first + s.count) as usize;
                    (*s, local.shapes[own].to_vec())
                }));
            }
            let away = |p: V2, s: &Shape| distance(p, super::super::nearest(p, s.from(), s.to()).0);
            let hub = metres(middle(Cell::new(100, 86).unwrap()));
            let half = class.tar();
            let mut bare = Vec::new();
            for (i, k) in (-60..=60).flat_map(|i| (-60..=60).map(move |k| (i, k))) {
                let off = [i, k].map(|v| v as f32 * 0.5 + 0.03);
                if off.iter().all(|v| v.abs() > half) {
                    continue;
                }
                let p = [hub[0] + off[0], hub[1] + off[1]];
                let painted = spans.iter().any(|(s, own)| {
                    let mine = away(p, &own[s.own as usize]);
                    // As the shader asks: `others`.
                    let other = own.iter().enumerate().any(|(i, o)| {
                        let (i, d) = (i as u32, away(p, o));
                        let leg = o.look[0] == own[s.own as usize].look[0];
                        leg && i != s.own && ((i < s.own && d <= mine + 1e-3) || d + 1e-3 < mine)
                    });
                    let off = [p[0] - s.middle[0], p[1] - s.middle[2]];
                    let (sin, cos) = s.turn.sin_cos();
                    let along = (off[0] * sin + off[1] * cos).abs() < s.half[1];
                    let across = (off[0] * cos - off[1] * sin).abs() < s.half[0];
                    along && across && !other
                });
                if !painted {
                    bare.push(off);
                }
            }
            let decks = bridges(&roads);
            let mut near = Vec::new();
            for rib in decks.iter().flat_map(|b| &b.line) {
                if distance(rib.at, hub) < class.tar() + class.border() {
                    near.push(rib.y);
                }
            }
            assert!(near.len() > 4 && near.iter().all(|y| (y - near[0]).abs() < 0.01));
            assert!(
                bare.is_empty(),
                "{kind:?}: {} at {:?}",
                bare.len(),
                &bare[..bare.len().min(12)]
            );
        }
    }

    #[test]
    fn a_drawing_may_end_over_the_water() {
        let at = |z| middle(Cell::new(73, z).unwrap());
        let piece = Piece {
            curve: Curve::straight(at(140), at(149)),
            rise: [0; 2],
            kept: false,
        };
        let roads = Roads::default();
        let refused = (piece, RoadKind::Street, Look::Refused);
        let Planned {
            spans,
            shapes,
            bridges,
            ..
        } = roads.planned(&[refused]);
        assert!(!spans.is_empty());
        assert!(bridges.iter().all(|b| b.is_plan(b.line[0].at)));
        for s in &spans {
            let own = &shapes[s.first as usize..(s.first + s.count) as usize];
            assert!(own.iter().all(Shape::is_plan));
        }
    }
}
