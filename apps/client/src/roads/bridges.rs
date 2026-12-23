//! Roads over water. A bridge rises from one shore and comes down on the other.
//! Its road is flat across, so it does not follow the ground as other roads do.
use super::{Class, Hop, Shape, V2, distance, lerp, net::Step};
use crate::terrain;
use game_core::grid::Cell;
use std::collections::HashMap;

/// Metres between two points of the line. The rise looks round.
const STEP: f32 = 4.0;
/// The most that a bridge rises over its shores.
const HIGHEST: f32 = 6.0;
/// Metres from a shore within which the road leaves the slope of the ground.
pub const LEAVE: f32 = 8.0;

/// A point of a bridge's middle line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rib {
    pub at: V2,
    /// How high the ground below its road would lie.
    pub y: f32,
    /// Metres from the first shore.
    pub along: f32,
}

/// A piece of a road's line over one water cell, and how it is painted.
pub struct Leg {
    pub from: Step,
    pub to: Step,
    pub shape: Shape,
}

/// A road from one shore to the other.
#[derive(Clone, Debug, PartialEq)]
pub struct Bridge {
    pub class: Class,
    pub line: Vec<Rib>,
    /// The paint of each piece between two points of the line.
    shapes: Vec<Shape>,
    /// Which ends lie on land. Both, unless the player is still drawing.
    shores: [bool; 2],
    /// Where the line enters and leaves each of its cells.
    cells: Vec<(u32, [f32; 2])>,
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
    /// Three shapes: the piece before, its own and the one after.
    pub first: u32,
}

/// In place of a piece beyond the end of a bridge.
const NOTHING: Shape = Shape {
    ends: [-1e5; 4],
    more: [0.0; 4],
    look: [0.0; 4],
    bed: [0.0; 4],
};

impl Bridge {
    /// The first metres from each shore, as paint for the ground. The road of a
    /// bridge is flat across and a bank is not, so the higher side of the bank
    /// comes out of it there.
    pub fn banks(&self) -> impl Iterator<Item = Shape> + '_ {
        let long = self.length();
        let pieces = self.line.array_windows().zip(&self.shapes);
        pieces.filter_map(move |([a, b], shape)| {
            let near =
                (self.shores[0] && a.along < LEAVE) || (self.shores[1] && b.along > long - LEAVE);
            near.then(|| shape.ashore(self.class))
        })
    }

    /// Over the pieces of one road that cross water, one after another.
    pub fn over(class: Class, legs: &[Leg], shores: [bool; 2]) -> Self {
        let (first, last) = (legs[0].from, legs[legs.len() - 1].to);
        let long = last.along - first.along;
        let [y0, y1] = [first.at, last.at].map(|[x, z]| terrain::height(x, z));
        let rise = (0.5 + 0.028 * long).min(0.04 * long).min(HIGHEST);
        let half = class.tar() + class.border();
        let rib = |at: V2, along: f32, way: V2| {
            let t = along / long;
            let arch = (1.0 - (std::f32::consts::TAU * t).cos()) * 0.5;
            let y = y0 + (y1 - y0) * t + rise * arch;
            // No bank may stand out of the road.
            let bank = [-half, 0.0, half]
                .map(|s| terrain::height(at[0] - way[1] * s, at[1] + way[0] * s))
                .into_iter()
                .fold(f32::MIN, f32::max);
            let free = (along.min(long - along) / LEAVE).clamp(0.0, 1.0);
            let y = y + (bank + 0.05 - y).max(0.0) * free;
            Rib { at, y, along }
        };
        let mut line = Vec::new();
        let mut shapes = Vec::new();
        let mut cells: Vec<(u32, [f32; 2])> = Vec::new();
        for Leg { from, to, shape } in legs {
            let leg = to.along - from.along;
            let way = [0, 1].map(|k| (to.at[k] - from.at[k]) / leg);
            let start = from.along - first.along;
            if line.is_empty() {
                line.push(rib(from.at, 0.0, way));
            }
            let parts = (leg / STEP).ceil();
            for i in 1..=parts as u32 {
                let t = [(i - 1) as f32 / parts, i as f32 / parts];
                line.push(rib(lerp(from.at, to.at, t[1]), start + leg * t[1], way));
                shapes.push(shape.part(t));
            }
            match cells.last_mut() {
                Some((node, range)) if *node == to.node => range[1] = start + leg,
                _ => cells.push((to.node, [start, start + leg])),
            }
        }
        Self {
            class,
            line,
            shapes,
            shores,
            cells,
        }
    }

    pub fn length(&self) -> f32 {
        self.line[self.line.len() - 1].along
    }

    /// Half of its road with the footways.
    pub fn half(&self) -> f32 {
        self.class.tar() + self.class.border()
    }

    /// The middle of the road some metres from the first shore, and the way it
    /// goes there.
    pub fn place(&self, along: f32) -> (Rib, V2) {
        let next = self.line.partition_point(|r| r.along < along);
        let i = next.clamp(1, self.line.len() - 1);
        let (a, b) = (self.line[i - 1], self.line[i]);
        let long = b.along - a.along;
        let t = (along - a.along) / long;
        let way = [0, 1].map(|k| (b.at[k] - a.at[k]) / long);
        let rib = Rib {
            at: lerp(a.at, b.at, t),
            y: a.y + (b.y - a.y) * t,
            along,
        };
        (rib, way)
    }

    /// A straight piece between two points of the line: its middle, half of its
    /// length, its turn and its slope. It reaches a little into the next ones,
    /// so that no gap opens at the outside of a bend.
    pub fn piece(&self, i: usize) -> ([f32; 3], f32, f32, f32) {
        let (a, b) = (self.line[i], self.line[i + 1]);
        let turn = |i: usize| {
            let (a, b) = (self.line[i].at, self.line[i + 1].at);
            (b[0] - a[0]).atan2(b[1] - a[1])
        };
        let own = turn(i);
        let bend = |other: Option<usize>| {
            other.map_or(0.0, |o| {
                let turned = (turn(o) - own + std::f32::consts::PI)
                    .rem_euclid(std::f32::consts::TAU)
                    - std::f32::consts::PI;
                (turned.abs() * 0.5).min(0.6).tan() * (self.half() + 0.4)
            })
        };
        let after = Some(i + 1).filter(|&o| o + 1 < self.line.len());
        let over = bend(i.checked_sub(1)).max(bend(after)) + 0.03;
        let long = distance(a.at, b.at);
        let middle = lerp(a.at, b.at, 0.5);
        (
            [middle[0], (a.y + b.y) * 0.5, middle[1]],
            long * 0.5 + over,
            own,
            (b.y - a.y) / long,
        )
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
            // Without a shore the road ends round, where the pointer is.
            let open =
                (i == 0 && !self.shores[0]) || (i + 1 == self.shapes.len() && !self.shores[1]);
            let round = if open { self.half() } else { 0.0 };
            out.push(Span {
                middle,
                half: [self.half() + 0.6, half + round],
                turn,
                slope,
                first: shapes.len() as u32,
            });
            let near = |i: Option<usize>| i.and_then(|i| self.shapes.get(i)).unwrap_or(&NOTHING);
            shapes.extend([near(i.checked_sub(1)), own, near(Some(i + 1))]);
        }
        out
    }

    /// Give a way through one of its cells its height.
    fn lift(&self, [from, to]: [f32; 2], hop: &mut Hop) {
        let [a, m, b] = [from, (from + to) * 0.5, to].map(|s| self.place(s).0);
        let line = [a.y, 2.0 * m.y - (a.y + b.y) * 0.5, b.y];
        let ahead = distance(hop.line[0], a.at) < distance(hop.line[0], b.at);
        hop.deck = Some(if ahead {
            line
        } else {
            [line[2], line[1], line[0]]
        });
    }
}

/// The bridge over each cell, by its number in the net.
pub struct Decks<'a>(HashMap<u32, (&'a Bridge, [f32; 2])>);

impl<'a> Decks<'a> {
    pub fn new(bridges: &'a [Bridge]) -> Self {
        let cells = |b: &'a Bridge| b.cells.iter().map(move |&(node, s)| (node, (b, s)));
        Self(bridges.iter().flat_map(cells).collect())
    }

    pub fn lift(&self, node: u32, hop: &mut Hop) {
        if let Some((bridge, range)) = self.0.get(&node) {
            bridge.lift(*range, hop);
        }
    }
}

/// Every road over water is either one that people walk on or one between
/// places, from shore to shore, as the roads that it joins are.
pub fn settle(cells: &mut [(Cell, Class)], beside: impl Fn(usize) -> Vec<usize>) {
    use super::Setting;
    let mut done = vec![false; cells.len()];
    for start in 0..cells.len() {
        if done[start] || !cells[start].1.bridge {
            continue;
        }
        let (mut own, mut open, mut town) = (Vec::new(), vec![start], true);
        done[start] = true;
        while let Some(at) = open.pop() {
            own.push(at);
            for next in beside(at) {
                let class = cells[next].1;
                if !class.bridge {
                    town &= class.setting != Setting::Country;
                } else if !std::mem::replace(&mut done[next], true) {
                    open.push(next);
                }
            }
        }
        for i in own {
            let setting = &mut cells[i].1.setting;
            if matches!(setting, Setting::Town | Setting::Country) {
                *setting = if town {
                    Setting::Town
                } else {
                    Setting::Country
                };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Look, Roads, Setting};
    use super::*;
    use game_core::{grid::CHUNK_COUNT, road::RoadKind};
    use simulation::{FOUR_SEAS, Ground};

    /// A road due south over the lake below the first nation's town, and one
    /// that leaves it on the north shore.
    fn road(kind: RoadKind, setting: Setting, south: u32) -> Vec<(Cell, Class)> {
        let down = (136..=south).map(|z| (73, z));
        let mut cells: Vec<_> = down
            .chain((74..80).map(|x| (x, 145)))
            .map(|(x, z)| {
                let cell = Cell::new(x, z).unwrap();
                let bridge = FOUR_SEAS.ground(cell) == Ground::Water;
                let class = Class {
                    kind,
                    setting,
                    bridge,
                };
                (cell, class)
            })
            .collect();
        cells.sort_by_key(|c| (c.0.coordinates().1, c.0.coordinates().0));
        cells
    }

    fn all<T: Clone>(roads: &Roads, own: impl Fn(&super::super::Local) -> &Vec<T>) -> Vec<T> {
        let chunks = 0..CHUNK_COUNT;
        chunks.flat_map(|c| own(roads.local(c)).clone()).collect()
    }

    #[test]
    fn a_bridge_rises_out_of_the_water_and_lands_on_both_shores() {
        for kind in RoadKind::ALL {
            let roads = Roads::of(&road(kind, Setting::Town, 162));
            let bridges = all(&roads, |l| &l.bridges);
            let [bridge] = &bridges[..] else {
                panic!("one bridge, not {}", bridges.len());
            };
            assert!((124.0..134.0).contains(&bridge.length()));
            let ground = |r: &Rib| terrain::height(r.at[0], r.at[1]);
            for end in [&bridge.line[0], bridge.line.last().unwrap()] {
                assert!((end.y - ground(end)).abs() < 0.1, "{end:?}");
                assert!(terrain::freeboard(end.at[0], end.at[1]) > 0.0);
            }
            for [a, b] in bridge.line.array_windows() {
                assert!((b.y - a.y).abs() < 0.13 * (b.along - a.along), "too steep");
            }
            let (middle, _) = bridge.place(bridge.length() * 0.5);
            assert!(middle.y - ground(&middle) > 3.0);
            // Where the bank is higher than the road, the ground is paved too.
            let half = bridge.half();
            let banks: Vec<_> = bridge.banks().collect();
            assert!(banks.iter().all(|s| s.look[1] < 32.0), "not on a bridge");
            for step in 0..=(bridge.length() * 2.0) as u32 {
                let along = step as f32 * 0.5;
                let (rib, way) = bridge.place(along);
                for aside in [-half, half] {
                    let p = [rib.at[0] + way[1] * aside, rib.at[1] - way[0] * aside];
                    let paved = |s: &Shape| {
                        let [a, b, c, d] = s.ends;
                        let at = super::super::nearest(p, [a, b], [c, d]).0;
                        distance(p, at) < half + 0.1
                    };
                    let covered = terrain::height(p[0], p[1]) <= rib.y + 0.01;
                    assert!(covered || banks.iter().any(paved), "{along} {aside}");
                }
            }
            // The junction by the shore keeps its kerbs on land, and no house
            // turns to the bridge.
            for lot in (147..154).flat_map(|z| [(72, z), (74, z)]) {
                assert!(roads.plot(Cell::new(lot.0, lot.1).unwrap()).is_none());
            }
        }
    }

    #[test]
    fn cars_and_people_cross_on_the_road_of_the_bridge() {
        let roads = Roads::of(&road(RoadKind::Avenue, Setting::Town, 162));
        let bridge = &all(&roads, |l| &l.bridges)[0];
        let passages = all(&roads, |l| &l.passages);
        let mut decks = 0;
        for (cell, p) in &passages {
            assert_eq!(
                p.hop.deck.is_some(),
                FOUR_SEAS.ground(*cell) == Ground::Water
            );
            for t in [0.0, 0.3, 0.7, 1.0] {
                let (at, _) = p.hop.course(t);
                let Some(y) = p.hop.height(t) else { continue };
                let gap = |r: &&Rib| distance(r.at, at);
                let nearest = bridge.line.iter().min_by(|a, b| gap(a).total_cmp(&gap(b)));
                assert!((nearest.unwrap().y - y).abs() < 0.3);
                decks += 1;
            }
            // Nobody jumps from one cell to the next.
            let Some(next) = p.after else { continue };
            let [x, z] = next.line[0];
            let ground = terrain::height(x, z);
            let [out, on] = [p.hop.height(1.0), next.height(0.0)].map(|y| y.unwrap_or(ground));
            assert!((out - on).abs() < 0.1, "{cell:?} {out} {on}");
        }
        assert_eq!(decks, 2 * 8 * 4, "both ways over eight cells");
    }

    #[test]
    fn the_road_of_a_bridge_is_painted_once_and_as_wide_all_along() {
        let roads = Roads::of(&road(RoadKind::Street, Setting::Country, 162));
        let (spans, bridges) = (all(&roads, |l| &l.spans), all(&roads, |l| &l.bridges));
        let bridge = &bridges[0];
        assert_eq!(spans.len(), bridge.line.len() - 1);
        for shape in &bridge.shapes {
            let own = Class::STREET;
            assert_eq!(
                shape.bed,
                [own.tar(), own.tar(), own.border(), own.border()]
            );
        }
        // Each point belongs to one piece, also where two of them meet.
        let shapes = &roads.local(spans_chunk()).shapes;
        for step in 1..200 {
            let (rib, way) = bridge.place(bridge.length() * step as f32 / 200.0);
            for aside in [-5.0, -1.0, 0.0, 3.0] {
                let p = [rib.at[0] + way[1] * aside, rib.at[1] - way[0] * aside];
                let away = |s: &Shape| {
                    let [a, b, c, d] = s.ends;
                    distance(p, super::super::nearest(p, [a, b], [c, d]).0)
                };
                let own = spans.iter().filter(|s| {
                    let [before, own, after] =
                        [0, 1, 2].map(|k| away(&shapes[s.first as usize + k]));
                    before > own + 1e-3 && after + 1e-3 >= own && own < bridge.half()
                });
                assert_eq!(own.count(), 1, "{step} {aside}");
            }
        }
    }

    fn spans_chunk() -> usize {
        Cell::new(73, 150).unwrap().chunk_address().0
    }

    #[test]
    fn a_drawing_may_end_over_the_water() {
        let plan = Setting::Plan(Look::Refused);
        let marks = road(RoadKind::Street, plan, 149);
        let (patches, spans, shapes) = Roads::default().planned(&marks);
        assert!(!patches.is_empty());
        // Round where the pointer is.
        let long = |s: &Span| s.half[1];
        let last = spans.iter().map(long).fold(0.0, f32::max);
        assert!(spans.len() > 8 && last > 6.0, "{last}");
        assert!(spans.iter().all(|s| shapes.len() as u32 >= s.first + 3));
    }
}
