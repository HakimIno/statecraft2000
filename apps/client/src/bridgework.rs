//! What stands below and beside a road that hangs: its girder, piers, parapets, lamps
//! and, over wide water, two arches that carry it. Presentation only.
//!
//! Girders, parapets and the walls of ramps are designs of one short piece each. The
//! shader [bends](Bend) them along the road, so no bridge needs a mesh of its own.
//! Without a catalog plain boxes stand for them.
use crate::{
    models::{Catalog, Country, Item, Model},
    roads::{Bridge, End, FOOT, Rib, V2, nearest},
    scene::{Bend, Detail, Instance, Layer, VisualKey as K},
    terrain,
};
use game_core::road::RoadKind;

/// Metres of road that one piece carries. Matches `tools/buildings/viaduct.py`.
const PIECE: f32 = 4.0;

/// Metres between two rail posts, two joints of an arch and two lamps.
const POSTS: f32 = 2.0;
const JOINTS: f32 = 5.4;
const LAMPS: f32 = 32.0;
/// Metres below the water that piers are drawn to.
const DEEP: f32 = 5.0;
/// Half of the slab, and of the beam under it.
const SLAB: f32 = 0.27;
const BEAM: f32 = 0.42;
/// Metres up to which a raised road stands on a wall and not on piers.
const WALLED: f32 = 3.2;
/// Metres above an arched road that stay free for lorries.
const HEADROOM: f32 = 6.5;

/// Concrete or steel that climbs so many metres for each one along.
pub fn part(steel: bool, slope: f32) -> K {
    let slope = (slope * K::SLOPE).round() as i16;
    K::Bridge { steel, slope }
}

/// What carries a road of some width.
#[derive(Clone, Copy)]
struct Frame {
    deck: Model,
    pier: Model,
    /// Half of the road that both are drawn for.
    drawn: f32,
    /// Metres from the road to the bottom of the girder.
    deep: f32,
    /// Half of the pier at its foot, as wide as it is drawn.
    stem: f32,
}

impl Frame {
    /// `half` is half of the road with its footways.
    fn of(half: f32) -> Self {
        let (deck, pier, drawn, deep, stem) = match half {
            ..4.8 => (Model::DeckSlim, Model::PierSlim, 3.4, 1.2, 0.62),
            ..9.2 => (Model::DeckBox, Model::PierBox, 7.0, 1.72, 1.15),
            _ => (Model::DeckTwin, Model::PierTwin, 11.4, 1.84, 1.62),
        };
        Self {
            deck,
            pier,
            drawn,
            deep,
            stem,
        }
    }
}

/// The parapet of a road.
fn rail(kind: RoadKind) -> Model {
    match kind {
        RoadKind::Path => Model::RailPath,
        RoadKind::Expressway | RoadKind::Carriageway | RoadKind::Ramp => Model::RailFast,
        _ => Model::RailTown,
    }
}

/// A straight piece between two points of a road, for designs that bend.
#[derive(Clone, Copy)]
struct Stretch {
    from: Rib,
    to: Rib,
    /// As [`crate::roads::Plot::turn`], toward `to`.
    turn: f32,
    /// Half of the way from one to the other.
    reach: f32,
    slope: f32,
    /// How far each end leads on for each metre to the side. It lies on the line that
    /// halves the bend to the next piece.
    ends: [f32; 2],
}

/// A road as pieces of about [`PIECE`] metres.
fn stretches(bridge: &Bridge) -> Vec<Stretch> {
    let long = bridge.length();
    let count = (long / PIECE).round().max(1.0);
    let ribs: Vec<Rib> = (0..=count as u32)
        .map(|i| bridge.place(long * i as f32 / count).0)
        .collect();
    let turns: Vec<f32> = ribs
        .array_windows()
        .map(|[a, b]| (b.at[0] - a.at[0]).atan2(b.at[1] - a.at[1]))
        .collect();
    let bend = |i: usize, j: usize| {
        let by = (turns[j] - turns[i] + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU);
        ((by - std::f32::consts::PI) * 0.5).clamp(-0.6, 0.6).tan()
    };
    ribs.array_windows()
        .enumerate()
        .map(|(i, &[from, to])| {
            let reach = 0.5 * (to.at[0] - from.at[0]).hypot(to.at[1] - from.at[1]);
            Stretch {
                from,
                to,
                turn: turns[i],
                reach,
                slope: (to.y - from.y) / (2.0 * reach).max(1e-3),
                ends: [
                    i.checked_sub(1).map_or(0.0, |before| bend(before, i)),
                    if i + 1 < turns.len() {
                        -bend(i, i + 1)
                    } else {
                        0.0
                    },
                ],
            }
        })
        .collect()
}

/// Where a design of a bridge goes.
#[derive(Clone, Copy, Eq, PartialEq)]
enum Side {
    Left,
    Right,
    /// From one edge of the road to the other.
    Both,
}

struct Yard<'a, F> {
    out: &'a mut Vec<Instance>,
    bridge: &'a Bridge,
    /// Whose lamps stand on it.
    catalog: Option<&'a Catalog>,
    country: Country,
    /// Tells one chunk from another.
    here: F,
}

impl<F: Fn(V2) -> bool> Yard<'_, F> {
    fn put(&mut self, center: [f32; 3], half: [f32; 3], turn: f32, key: K) {
        if (self.here)([center[0], center[2]]) {
            self.out.push(Instance {
                center,
                half,
                turn,
                key,
                layer: Layer::Opaque,
            });
        }
    }

    /// A place some metres from the first shore and to the side of the middle,
    /// the height of the road there and the turn along it.
    fn spot(&self, along: f32, aside: f32) -> (V2, f32, f32) {
        let (rib, way) = self.bridge.place(along);
        let at = [rib.at[0] + way[1] * aside, rib.at[1] - way[0] * aside];
        (at, rib.y, way[0].atan2(way[1]))
    }

    fn upright(&mut self, along: f32, aside: f32, [low, high]: V2, size: V2, steel: bool) {
        let (at, _, turn) = self.spot(along, aside);
        let center = [at[0], (low + high) * 0.5, at[1]];
        let half = [size[0], (high - low) * 0.5, size[1]];
        self.put(center, half, turn, part(steel, 0.0));
    }

    /// Other roads meet it here, so it has no rail.
    fn is_open(&self, along: f32, aside: f32) -> bool {
        let (at, ..) = self.spot(along, aside);
        let mut mouths = self.bridge.mouths.iter();
        mouths.any(|&([a, b], half)| {
            let foot = nearest(at, a, b).0;
            (foot[0] - at[0]).hypot(foot[1] - at[1]) < half - 0.05
        })
    }

    /// A design that bends along a piece of the road. It is stretched to `aside` on both
    /// sides, or stands that far to the right of the middle, or to the left with its
    /// back to the front.
    fn bent(&mut self, model: Model, s: &Stretch, aside: V2, side: Side, down: f32) {
        let Some(catalog) = self.catalog else { return };
        let design = catalog.design(model);
        let mesh = &design.meshes[0];
        let (mut turn, mut slope, mut ends, mut aside) = (s.turn, s.slope, s.ends, aside);
        if side == Side::Left {
            turn += std::f32::consts::PI;
            slope = -slope;
            ends.reverse();
            aside.reverse();
        }
        let stretch = side == Side::Both;
        if !stretch {
            aside = aside.map(|a| a - design.foot[0]);
        }
        let middle = |a: f32, b: f32| (a + b) * 0.5;
        let y = middle(s.from.y, s.to.y) - down - design.sunk + mesh.rise;
        let center = [
            middle(s.from.at[0], s.to.at[0]),
            y,
            middle(s.from.at[1], s.to.at[1]),
        ];
        let bend = Bend {
            slope: (slope * K::SLOPE).round() as i16,
            ends: ends.map(|e| (e * K::SLOPE).round() as i16),
            aside: aside.map(|a| (a * 1000.0).round() as i16),
            stretch,
        };
        let half = [mesh.half[0], mesh.half[1], s.reach];
        self.put(center, half, turn, K::Bent { model, bend });
        // What grows in a trough.
        let (sin, cos) = turn.sin_cos();
        for mark in &design.marks {
            let Item::Plant(grown) = mark.item else {
                continue;
            };
            let t = mark.at[2] / PIECE + 0.5;
            let x = aside[0] + (aside[1] - aside[0]) * t + mark.at[0];
            let z = (t - 0.5) * 2.0 * s.reach + x * (ends[0] + (ends[1] - ends[0]) * t);
            let at = [center[0] + x * cos + z * sin, center[2] - x * sin + z * cos];
            if (self.here)(at) {
                let y = y - mesh.rise + mark.at[1] + slope * (t - 0.5) * 2.0 * s.reach;
                let at = [at[0], y, at[1]];
                self.out.push(grown.stand(at, mark.turn + turn));
            }
        }
    }

    /// A design that stands across the road: a pier or an abutment. It is stretched to
    /// `wide` metres on both sides, and its height zero lies `down` metres below the road.
    fn across(&mut self, model: Model, along: f32, wide: f32, down: f32, back: bool) {
        let (rib, way) = self.bridge.place(along);
        let turn = way[0].atan2(way[1]) + if back { std::f32::consts::PI } else { 0.0 };
        let still = Stretch {
            from: rib,
            to: rib,
            turn,
            reach: PIECE * 0.5,
            slope: 0.0,
            ends: [0.0; 2],
        };
        self.bent(model, &still, [wide; 2], Side::Both, down);
    }

    /// Girders, parapets and the walls of ramps.
    fn girders(&mut self, near: bool) {
        let frame = Frame::of(self.bridge.half());
        let rail = rail(self.bridge.class.kind);
        let flowers = near
            && rail == Model::RailTown
            && matches!(self.country, Country::China | Country::Singapore);
        // Girders that meet at one height would flicker below.
        let at = self.bridge.line[0].at;
        let low = (at[0] * 7.0 + at[1] * 13.0).rem_euclid(5.0) * 0.008;
        let all = stretches(self.bridge);
        let walled: Vec<bool> = all
            .iter()
            .map(|s| self.bridge.raised && self.above(s) < WALLED)
            .collect();
        for (s, &walled) in all.iter().zip(&walled) {
            let edges = [s.from.half, s.to.half];
            self.bent(frame.deck, s, edges.map(|e| e + 0.2), Side::Both, low);
            let along = (s.from.along + s.to.along) * 0.5;
            let half = (edges[0] + edges[1]) * 0.5;
            for (side, aside) in [(Side::Right, half), (Side::Left, -half)] {
                if self.is_open(along, aside) {
                    continue;
                }
                self.bent(rail, s, edges, side, 0.0);
                if walled {
                    self.bent(Model::RampWall, s, edges, side, 0.0);
                } else if flowers {
                    self.bent(Model::RailFlowers, s, edges, side, 0.0);
                }
            }
        }
        // Where a wall ends the girder rests on it.
        for (i, pair) in walled.array_windows().enumerate() {
            if let [a, b] = *pair
                && a != b
            {
                let end = all[i].to;
                self.across(Model::Abutment, end.along, end.half + 0.08, 0.0, b);
            }
        }
    }

    /// How high the road lies above the ground in the middle of a piece.
    fn above(&self, s: &Stretch) -> f32 {
        let middle = [0, 1].map(|k| (s.from.at[k] + s.to.at[k]) * 0.5);
        (s.from.y + s.to.y) * 0.5 - terrain::height(middle[0], middle[1])
    }

    /// Piers below the girder, each on a foot, and a wall on each shore.
    fn columns(&mut self) {
        let Some(catalog) = self.catalog else { return };
        let frame = Frame::of(self.bridge.half());
        for &along in &self.bridge.piers {
            let rib = self.bridge.place(along).0;
            let ground = terrain::height(rib.at[0], rib.at[1]);
            if self.bridge.raised && rib.y - ground < WALLED {
                continue;
            }
            let scale = rib.half / frame.drawn;
            let head = catalog.design(frame.pier).meshes[0].half[0];
            self.across(frame.pier, along, head * scale, frame.deep, false);
            let stem = frame.stem * scale;
            // Water hides its bed.
            let free = terrain::freeboard(rib.at[0], rib.at[1]);
            if free > 0.0 {
                let down = rib.y - ground;
                self.across(Model::PierFoot, along, stem + 0.65, down, false);
            } else {
                let down = rib.y - (ground - free);
                self.across(Model::PierPile, along, stem + 1.4, down, false);
            }
        }
        let long = self.bridge.length();
        let shores = [(0.4, false), (long - 0.4, true)];
        for ((along, back), end) in shores.into_iter().zip(self.bridge.ends) {
            if end == End::Shore && !self.bridge.raised {
                let half = self.bridge.place(along).0.half;
                self.across(Model::Abutment, along, half + 0.08, 0.0, back);
            }
        }
    }

    /// Slab, beam and rails, which follow the road. A road that hardly leaves
    /// the ground stands on a wall.
    fn deck(&mut self, near: bool) {
        for i in 0..self.bridge.line.len() - 1 {
            let (a, b) = (self.bridge.line[i], self.bridge.line[i + 1]);
            let (half, middle) = (a.half.max(b.half), (a.along + b.along) * 0.5);
            let edge = half + 0.02;
            let open = [-edge, edge].map(|side| self.is_open(middle, side));
            let ([x, y, z], reach, turn, slope) = self.bridge.piece(i);
            let (s, c) = turn.sin_cos();
            let raised = self.bridge.raised;
            let mut bar = |aside: f32, up: f32, wide: f32, deep: f32, steel: bool| {
                let center = [x + aside * c, y + up, z - aside * s];
                self.put(center, [wide, deep, reach], turn, part(steel, slope));
            };
            bar(0.0, -SLAB, half + 0.12, SLAB, false);
            let above = y - terrain::height(x, z);
            if raised && above < WALLED {
                let deep = (above + 0.6) * 0.5;
                bar(0.0, -SLAB - deep, half - 0.05, deep, false);
            } else {
                bar(0.0, -2.0 * SLAB - BEAM, half * 0.62, BEAM, false);
            }
            for (side, _) in [-edge, edge].into_iter().zip(open).filter(|(_, o)| !o) {
                bar(side, 1.12, 0.055, 0.05, true);
                bar(side, 0.2, 0.13, 0.2, false);
                if near {
                    bar(side, 0.76, 0.025, 0.025, true);
                }
            }
        }
    }

    fn posts(&mut self) {
        let long = self.bridge.length();
        let count = (long / POSTS).round().max(1.0);
        for i in 0..=count as u32 {
            let along = long * i as f32 / count;
            let edge = self.bridge.place(along).0.half + 0.02;
            for side in [-edge, edge] {
                if self.is_open(along, side) {
                    continue;
                }
                let y = self.spot(along, side).1;
                self.upright(along, side, [y, y + 1.12], [0.04, 0.04], true);
            }
        }
    }

    /// Piers below it and a block on each shore.
    fn piers(&mut self) {
        let long = self.bridge.length();
        for &along in &self.bridge.piers {
            let (at, y, _) = self.spot(along, 0.0);
            let half = self.bridge.place(along).0.half;
            if self.bridge.raised && y - terrain::height(at[0], at[1]) < WALLED {
                continue;
            }
            let top = y - 2.0 * SLAB;
            let foot = terrain::height(at[0], at[1]) - DEEP;
            self.upright(
                along,
                0.0,
                [top - 1.5, top - 0.02],
                [half * 0.9, 1.0],
                false,
            );
            for side in [-0.5 * half, 0.5 * half] {
                let size = [half * 0.2, 0.62];
                self.upright(along, side, [foot, top - 1.5], size, false);
            }
        }
        for (along, end) in [0.7, long - 0.7].into_iter().zip(self.bridge.ends) {
            if end != End::Shore || self.bridge.raised {
                continue;
            }
            let half = self.bridge.place(along).0.half;
            let (at, y, _) = self.spot(along, 0.0);
            let foot = terrain::height(at[0], at[1]) - DEEP;
            self.upright(along, 0.0, [foot, y - SLAB], [half + 0.4, 1.1], false);
        }
    }

    /// Two arches over the middle of the bridge, with the rods that hold the
    /// road.
    fn arches(&mut self) {
        let long = self.bridge.length();
        let (from, to) = (long * FOOT, long * (1.0 - FOOT));
        let rise = ((to - from) * 0.18).min(19.0);
        let joints = ((to - from) / JOINTS).round() as u32;
        let aside = self.bridge.half() + 0.55;
        let joint = |i: f32| {
            let t = i / joints as f32;
            (from + (to - from) * t, 4.0 * rise * t * (1.0 - t))
        };
        // Two straight pieces from joint to joint.
        for i in 0..2 * joints {
            for side in [-aside, aside] {
                let [(a, ya), (b, yb)] = [i, i + 1].map(|i| {
                    let (along, up) = joint(i as f32 * 0.5);
                    let (at, y, _) = self.spot(along, side);
                    (at, y + up)
                });
                let way = [b[0] - a[0], b[1] - a[1]];
                let gap = way[0].hypot(way[1]);
                let center = [(a[0] + b[0]) * 0.5, (ya + yb) * 0.5, (a[1] + b[1]) * 0.5];
                let slope = part(true, (yb - ya) / gap);
                let half = [0.34, 0.5, gap * 0.5 + 0.12];
                self.put(center, half, way[0].atan2(way[1]), slope);
            }
        }
        for i in 1..joints {
            let (along, up) = joint(i as f32);
            let y = self.spot(along, 0.0).1;
            for side in [-aside, aside] {
                self.upright(along, side, [y - 0.3, y + up], [0.06, 0.06], true);
            }
            if up > HEADROOM {
                self.upright(
                    along,
                    0.0,
                    [y + up - 0.2, y + up + 0.2],
                    [aside, 0.22],
                    true,
                );
            }
        }
    }

    fn lamps(&mut self) {
        let long = self.bridge.length();
        let count = (long / LAMPS).round().max(1.0);
        for i in 0..count as u32 {
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            let along = long * (i as f32 + 0.5) / count;
            let aside = side * (self.bridge.place(along).0.half - 0.3);
            let (at, y, turn) = self.spot(along, aside);
            if self.is_open(along, aside) {
                continue;
            }
            if (self.here)(at) {
                let turn = turn - side * std::f32::consts::FRAC_PI_2;
                let place = ([at[0], y, at[1]], turn);
                crate::street::lamp(self.out, self.catalog, self.country, place);
            }
        }
    }
}

/// Everything of a bridge that lies `here`.
pub fn build(
    out: &mut Vec<Instance>,
    bridge: &Bridge,
    (catalog, country): (Option<&Catalog>, Country),
    detail: Detail,
    here: impl Fn(V2) -> bool,
) {
    let near = detail == Detail::Near;
    let mut yard = Yard {
        out,
        bridge,
        catalog,
        country,
        here,
    };
    if catalog.is_some() {
        yard.girders(near);
        yard.columns();
    } else {
        yard.deck(near);
        yard.piers();
        if near {
            yard.posts();
        }
    }
    if bridge.is_arched() {
        yard.arches();
    }
    if near {
        yard.lamps();
    }
}
