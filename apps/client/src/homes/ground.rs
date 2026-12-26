//! What stands and lies around a house. The house is level, but its yard follows
//! the land: each length of wall, gate pier and carport stands on the ground by
//! itself, and drives and paths lie on it all the way from the door to the street.
use super::{
    kit::{DEEP, HomeKit, Ledge, Mat},
    style::{grade, mats_for},
};
use crate::{buildings::Shape, models::Country, paving::Garden, plants::Plant};
use std::f32::consts::{FRAC_PI_2, PI};

/// What the materials of a yard follow from.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Look {
    pub country: Country,
    /// Plain, good or fine, from 1 to 3.
    pub level: u8,
    /// One of four ways to fence it.
    pub variant: u8,
}

/// Something in a yard that is made once and stands in many.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Piece {
    pub look: Look,
    pub kind: Kind,
}

/// Lengths are in decimetres and heights in centimetres.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Kind {
    /// A length of garden wall with a post at its start.
    Wall {
        long: u8,
        high: u8,
    },
    /// The post that ends a wall.
    Post {
        high: u8,
    },
    /// Beside a gate, with a letter box or without.
    Pier {
        high: u8,
        letters: bool,
    },
    /// The leaf of a gate, shut.
    Gate {
        long: u8,
        high: u8,
    },
    Pond {
        pool: bool,
    },
    /// To sit at, with a sunshade or without.
    Table {
        shade: bool,
    },
    /// Where the washing dries: one of four days.
    Airer {
        day: u8,
    },
    /// A raised bed for vegetables.
    Patch,
}

impl Kind {
    /// Half of the ground that it takes, across and along. None for what stands at an
    /// edge of the garden.
    pub fn half(self) -> Option<[f32; 2]> {
        match self {
            Self::Pond { .. } => Some([2.1, 1.3]),
            // The parasol is wider than the benches.
            Self::Table { shade: true } => Some([1.25, 1.25]),
            Self::Table { .. } => Some([1.0, 1.1]),
            Self::Airer { .. } => Some([1.4, 0.5]),
            Self::Patch => Some([1.2, 0.6]),
            Self::Pier { .. } => Some([0.2, 0.2]),
            Self::Wall { .. } | Self::Post { .. } | Self::Gate { .. } => None,
        }
    }
}

/// Where a piece stands on the lot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    pub piece: Piece,
    pub at: [f32; 2],
    /// From the front toward the east, in radians.
    pub turn: f32,
}

/// The wall around a garden. It follows the edge of the lot, which may be wider or
/// narrower behind than at the road.
#[derive(Clone, Debug, PartialEq)]
pub struct Fence {
    look: Look,
    /// Centimetres.
    high: u8,
    /// The openings at the road, from west to east. None if it stands behind the
    /// garden only.
    gates: Option<Vec<[f32; 2]>>,
}

/// Metres from the edge of the lot to the middle of a wall: at the sides, behind and at
/// the road.
pub const ASIDE: f32 = 0.14;
pub const BEHIND: f32 = 0.28;
pub const AHEAD: f32 = 0.45;
/// Half as thick as such a wall with its cap.
const THICK: f32 = 0.10;

/// What a strip of paving is for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Way {
    Drive,
    Path,
    /// The whole yard before the house.
    Apron,
}

/// Paving that lies on the ground, between two distances from the middle of the lot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strip {
    pub way: Way,
    pub x: f32,
    pub width: f32,
    pub from: f32,
    /// None if it goes on to the street.
    pub to: Option<f32>,
}

/// Where the ground meets a door, or a garage if cars drive in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entry {
    pub at: [f32; 2],
    pub width: f32,
    /// Metres above the level of the house at which it ends.
    pub sill: f32,
    pub cars: bool,
}

/// All of it for one kind of house.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Grounds {
    pub stands: Vec<Stand>,
    pub fence: Option<Fence>,
    pub strips: Vec<Strip>,
    pub entries: Vec<Entry>,
    /// The rectangle around all walls: west, north, east and south.
    pub foot: Option<[f32; 4]>,
    /// The same of the house, its wing and its garage by themselves, the house first.
    pub feet: Vec<[f32; 4]>,
    /// The same of the wooden decks behind it.
    pub decks: Vec<[f32; 4]>,
    /// Metres from the level of the house to its floor.
    pub plinth: f32,
}

impl Grounds {
    pub fn stand_on(&mut self, [x0, z0, x1, z1]: [f32; 4]) {
        let [a, b, c, d] = self.foot.unwrap_or([x0, z0, x1, z1]);
        self.foot = Some([a.min(x0), b.min(z0), c.max(x1), d.max(z1)]);
        self.feet.push([x0, z0, x1, z1]);
    }
}

/// Metres of wall from one post to the next, at most.
const BAY: f32 = 2.0;

/// Who builds the wall along an edge of a lot. Two gardens beside each other have one
/// between them, on the border.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Border {
    /// No garden with a wall lies there. Ours stands within the lot.
    Free,
    /// We build it for both, so many centimetres high at least.
    Ours(u8),
    Theirs,
}

/// A corner or an end of a stretch of the edge, with what goes on from there.
#[derive(Clone, Copy)]
struct Mark {
    at: [f32; 2],
    from_here: Border,
}

impl Fence {
    /// Its lengths and posts on ground that ends so far ahead of the middle of the
    /// house and so far behind it. `sides` tells how far it goes to the east and to
    /// the west at some distance ahead, and `border` who builds along an edge, by a point
    /// just outside of it.
    pub fn stands(
        &self,
        ends: [f32; 2],
        sides: impl Fn(f32) -> [f32; 2],
        border: impl Fn([f32; 2]) -> Border,
    ) -> Vec<Stand> {
        let mut out = Vec::new();
        let (front, back) = (ends[0] - AHEAD, -ends[1]);
        let corner = |z: f32, east: bool| {
            let [e, w] = sides(z);
            [if east { e } else { -w }, z]
        };
        let west = [corner(front, false), corner(back, false)];
        let east = [corner(back, true), corner(front, true)];
        let behind = Self::edge([west[1], east[0]], BEHIND, &border);
        let Some(gates) = &self.gates else {
            // The next house in the row has a post at the same corner.
            let mut own = behind;
            if let [first, .., last] = &mut own[..] {
                first.at[0] += ASIDE;
                last.at[0] -= ASIDE;
            }
            self.build(&mut out, &[own]);
            return out;
        };
        let along = [west, east].map(|line| Self::edge(line, ASIDE, &border));
        // Where our wall and theirs meet at the road there is one post.
        let inset = |b: Border| if b == Border::Free { ASIDE } else { 0.0 };
        let [first, last] = [
            along[0].first().map_or(ASIDE, |m| inset(m.from_here)),
            along[1]
                .iter()
                .rev()
                .nth(1)
                .map_or(ASIDE, |m| inset(m.from_here)),
        ];
        let (start, end) = (west[0][0] + first, east[1][0] - last);
        let [west_line, east_line] = along;
        self.build(&mut out, &[west_line, behind, east_line]);
        let mut from = start;
        for &[low, high] in gates {
            if low > from + 0.55 {
                // The first post is that of the corner or beside the last gap.
                let open = from <= start;
                self.lay(&mut out, &[[low, front], [from, front]], self.high, open);
            }
            from = from.max(high);
        }
        if end > from + 0.55 {
            self.lay(&mut out, &[[from, front], [end, front]], self.high, true);
        }
        out
    }

    /// The stretches of an edge between two corners that have one builder each. Where
    /// the wall is ours alone it stands `inset` metres within the lot.
    fn edge([a, b]: [[f32; 2]; 2], inset: f32, border: impl Fn([f32; 2]) -> Border) -> Vec<Mark> {
        /// Metres from one question to the next, and how far outside they are asked.
        const STEP: f32 = 0.25;
        const OUT: f32 = 0.5;
        let way = [b[0] - a[0], b[1] - a[1]];
        let long = way[0].hypot(way[1]).max(0.01);
        let way = way.map(|w| w / long);
        // The lot lies to the left of who walks from the front in the west around to the
        // front in the east, seen from above with the front ahead.
        let outward = [way[1], -way[0]];
        let at = |t: f32, off: f32| [0, 1].map(|i| a[i] + way[i] * t + outward[i] * off);
        let count = (long / STEP).ceil().max(1.0) as u32;
        let mut out: Vec<Mark> = Vec::new();
        for i in 0..count {
            let t = long * i as f32 / count as f32;
            let own = border(at(t + 0.5 * long / count as f32, OUT));
            if out.last().is_none_or(|last| last.from_here != own) {
                out.push(Mark {
                    at: at(t, 0.0),
                    from_here: own,
                });
            }
        }
        out.push(Mark {
            at: at(long, 0.0),
            from_here: Border::Theirs,
        });
        for i in 0..out.len() {
            let own = if i + 1 == out.len() { i.max(1) - 1 } else { i };
            if out[own].from_here == Border::Free {
                out[i].at = [0, 1].map(|k| out[i].at[k] - outward[k] * inset);
            }
        }
        out
    }

    /// Builds our stretches of the edges, which follow each other around the lot.
    fn build(&self, out: &mut Vec<Stand>, edges: &[Vec<Mark>]) {
        // Edges that stand aside of the border by other distances meet in a corner.
        let mut marks: Vec<Mark> = Vec::new();
        for edge in edges {
            if let (Some(last), Some(first)) = (marks.pop(), edge.first()) {
                // The one before runs along the ground's depth, this one across, or the
                // other way round.
                let before = marks.last().map_or(last.at, |m| m.at);
                let across = (last.at[0] - before[0]).abs() > (last.at[1] - before[1]).abs();
                let at = if across {
                    [first.at[0], last.at[1]]
                } else {
                    [last.at[0], first.at[1]]
                };
                marks.push(Mark { at, ..*first });
                marks.extend(&edge[1..]);
            } else {
                marks.extend(edge);
            }
        }
        let high = |b: Border| match b {
            Border::Free => Some(self.high),
            Border::Ours(least) => Some(self.high.max(least)),
            Border::Theirs => None,
        };
        let mut i = 0;
        while i + 1 < marks.len() {
            let Some(own) = high(marks[i].from_here) else {
                i += 1;
                continue;
            };
            // Where theirs ends there is a post already.
            let theirs = |m: &Mark| m.from_here == Border::Theirs;
            let after = i > 0 && theirs(&marks[i - 1]);
            let mut line = vec![marks[i].at];
            while i + 1 < marks.len() && high(marks[i].from_here) == Some(own) {
                i += 1;
                line.push(marks[i].at);
            }
            let open = i + 1 < marks.len();
            if after {
                // From the middle, for a length has its post where it starts.
                let half = line.len() / 2;
                let middle = if line.len() == 2 {
                    [0, 1].map(|k| (line[0][k] + line[1][k]) * 0.5)
                } else {
                    line[half]
                };
                let mut first = line[..half.max(1)].to_vec();
                first.push(middle);
                first.reverse();
                self.lay(out, &first, own, true);
                let rest = line.len() - if line.len() == 2 { 1 } else { half + 1 };
                let mut second = vec![middle];
                second.extend(&line[line.len() - rest..]);
                self.lay(out, &second, own, open);
            } else {
                self.lay(out, &line, own, open);
            }
        }
    }

    /// A wall from corner to corner. It climbs with the ground from post to post.
    /// `open` leaves out the last post, where another wall has one.
    fn lay(&self, out: &mut Vec<Stand>, corners: &[[f32; 2]], high: u8, open: bool) {
        let mut stand = |kind, at, turn| {
            let look = self.look;
            let piece = Piece { look, kind };
            out.push(Stand { piece, at, turn });
        };
        for pair in corners.windows(2) {
            let [from, to] = [pair[0], pair[1]];
            let way = [to[0] - from[0], to[1] - from[1]];
            let long = way[0].hypot(way[1]);
            if long < 0.4 {
                continue;
            }
            let count = (long / BAY).ceil();
            // A little longer than the gap, and hidden in the next post.
            let bay = Kind::Wall {
                long: (long / count * 10.0).ceil() as u8,
                high,
            };
            // Turned so that the post of a length is where it starts.
            let turn = (-way[1]).atan2(way[0]);
            for i in 0..count as u32 {
                let t = (i as f32 + 0.5) / count;
                stand(bay, [from[0] + way[0] * t, from[1] + way[1] * t], turn);
            }
        }
        if let (Some(&end), false) = (corners.last(), open) {
            stand(Kind::Post { high }, end, 0.0);
        }
    }
}

impl HomeKit {
    fn stand(&mut self, kind: Kind, at: [f32; 2]) {
        let piece = Piece {
            look: self.look(),
            kind,
        };
        let turn = 0.0;
        self.grounds.stands.push(Stand { piece, at, turn });
    }

    /// A wall around the garden with openings at the road, or only one behind it.
    pub fn fence(&mut self, h: f32, gates: Option<Vec<[f32; 2]>>) {
        self.grounds.fence = Some(Fence {
            look: self.look(),
            high: (h * 100.0).round() as u8,
            gates,
        });
    }

    pub fn gate_pier(&mut self, at: [f32; 2], h: f32, letters: bool) {
        let high = (h * 100.0).round() as u8;
        self.stand(Kind::Pier { high, letters }, at);
    }

    /// A drive from the house to the street.
    pub fn driveway(&mut self, x: f32, from: f32, width: f32) {
        self.strip(Way::Drive, x, from, None, width);
    }

    /// The leaf of a gate between two points of the wall at the road.
    pub fn gate_leaf(&mut self, [from, to]: [f32; 2], z: f32, h: f32) {
        let kind = Kind::Gate {
            long: ((to - from) * 10.0).round() as u8,
            high: (h * 100.0).round() as u8,
        };
        self.stand(kind, [(from + to) * 0.5, z]);
    }

    /// The sill of a garage at the wall. The client adds a ramp down to the ground.
    pub fn garage(&mut self, at: [f32; 2], width: f32, sill: f32) {
        self.grounds.entries.push(Entry {
            at,
            width,
            sill,
            cars: true,
        });
    }

    /// A pool, or a pond where fish swim.
    pub fn water_feature(&mut self, at: [f32; 2], [w, d]: [f32; 2], pool: bool) {
        let kind = Kind::Pond { pool };
        let Some(own) = kind.half() else { return };
        let within = [0, 1].map(|a| [w, d][a] * 0.5 - 0.9 - own[a]);
        if let Some(at) = self.grounds.spot(own, at, within, 0.25) {
            self.stand(kind, at);
        }
    }

    fn strip(&mut self, way: Way, x: f32, from: f32, to: Option<f32>, width: f32) {
        let own = Strip {
            way,
            x,
            width,
            from,
            to,
        };
        self.grounds.strips.push(own);
    }

    /// A poured-concrete front apron or hardscaped courtyard strip. Recorded in
    /// `grounds.strips` so garden trees and shrubs stay strictly in soil/lawn areas.
    pub fn apron(&mut self, x: f32, from: f32, to: Option<f32>, width: f32) {
        if width > 0.3 {
            self.strip(Way::Apron, x, from, to, width);
        }
    }

    /// A path from the door out to the street, paved or of single stones as far as
    /// the gate.
    pub fn walkway(&mut self, x: f32, from: f32, gate: f32, width: f32, stones: bool) {
        if !stones {
            return self.strip(Way::Path, x, from, None, width);
        }
        let count = ((gate - from) / 0.72).round().max(2.0);
        for k in 0..count as u32 {
            let z = from + (gate - from) * (k as f32 + 0.5) / count;
            let aside = if k % 2 == 0 { 0.06 } else { -0.06 };
            self.strip(Way::Path, x + aside, z - 0.23, Some(z + 0.23), width * 0.78);
        }
        self.strip(Way::Path, x, gate - 0.2, None, width);
    }
}

impl Grounds {
    /// The walls, the ways in and what stands in the yard, each as a rectangle: west,
    /// north, east and south.
    fn taken(&self) -> impl Iterator<Item = [f32; 4]> {
        // Porches and steps stand before the walls.
        let feet = (self.feet.iter()).map(|&[a, b, c, d]| [a - 0.4, b - 0.4, c + 0.4, d + 0.4]);
        let strips = self.strips.iter().map(|s| {
            let half = s.width * 0.5;
            let to = s.to.unwrap_or(f32::INFINITY);
            [s.x - half, s.from, s.x + half, to]
        });
        let entries = self.entries.iter().map(|e| {
            let half = e.width * 0.5;
            [e.at[0] - half, e.at[1] - 3.0, e.at[0] + half, e.at[1] + 1.0]
        });
        let stands = self.stands.iter().filter_map(|s| {
            let ([x, z], [a, b]) = (s.at, s.piece.kind.half()?);
            Some([x - a, z - b, x + a, z + b])
        });
        let decks = self.decks.iter().copied();
        feet.chain(decks).chain(strips).chain(entries).chain(stands)
    }

    /// How far something that reaches `half` around a point is from all of that.
    fn clear(&self, [x, z]: [f32; 2], [a, b]: [f32; 2]) -> f32 {
        let gap =
            |v: f32, half: f32, low: f32, high: f32| (low - v - half).max(v - half - high).max(0.0);
        self.taken()
            .map(|[x0, z0, x1, z1]| gap(x, a, x0, x1).hypot(gap(z, b, z0, z1)))
            .fold(f32::INFINITY, f32::min)
    }

    /// The place nearest to `wanted` where something that reaches `half` around it has a
    /// `gap` to all of that, at most `within` from the middle of the lot.
    fn spot(
        &self,
        half: [f32; 2],
        wanted: [f32; 2],
        within: [f32; 2],
        gap: f32,
    ) -> Option<[f32; 2]> {
        const STEPS: i32 = 16;
        if within.iter().any(|&w| w < 0.0) {
            return None;
        }
        let mut best: Option<([f32; 2], f32)> = None;
        for i in -STEPS..=STEPS {
            for k in -STEPS..=STEPS {
                let part = [i, k].map(|n| n as f32 / STEPS as f32);
                let at = [part[0] * within[0], part[1] * within[1]];
                let far = (at[0] - wanted[0]).hypot(at[1] - wanted[1]);
                if best.is_none_or(|(_, least)| far < least) && self.clear(at, half) > gap {
                    best = Some((at, far));
                }
            }
        }
        best.map(|(at, _)| at)
    }

    fn room(&self, at: [f32; 2]) -> f32 {
        self.clear(at, [0.0; 2])
    }
}

impl HomeKit {
    /// What people do in their garden, trees where there is most room, beds along the walls
    /// and something green at the foot of the house.
    pub fn garden(&mut self, [w, d]: [f32; 2], seed: u32, level: u8, around: bool) {
        use Plant::*;
        let country = self.look().country;
        let care = grade(level);
        let shrubs = match country {
            Country::China => [Bush, Azalea, Boxwood, Bush],
            Country::Japan => [Azalea, Boxwood, Hydrangea, Fern],
            Country::Korea => [Bush, Azalea, Boxwood, SilverGrass],
            Country::Singapore => [Fern, Bougainvillea, Bush, Strelitzia],
        };
        let flowers = match country {
            Country::China => [Tulips, Daisies, Cabbage],
            Country::Japan => [Lavender, Cabbage, Daisies],
            Country::Korea => [Daisies, Lavender, Tulips],
            Country::Singapore => [Fern, Daisies, Fern],
        };
        let mut toss = seed;
        let mut next = move || {
            toss = toss.wrapping_mul(0x0019_660d).wrapping_add(0x3c6e_f35f);
            (toss >> 16) as f32 / 65536.0
        };
        let half = [w * 0.5, d * 0.5];
        let edge = [half[0] - 0.35, half[1] - 0.65];
        let mut grown: Vec<([f32; 2], f32)> = Vec::new();
        let apart = |grown: &[([f32; 2], f32)], [x, z]: [f32; 2], room: f32| {
            let gap = |&([a, b], r): &([f32; 2], f32)| (a - x).hypot(b - z) - r - room;
            grown.iter().all(|g| gap(g) > 0.0)
        };

        // Behind the house if there is room, else beside it.
        let bed = Garden::bed(care);
        let mut wanted = Vec::new();
        if around {
            let day = (seed >> 7) as u8 % 4;
            match level {
                1 | 2 if seed.is_multiple_of(3) => wanted.push(Kind::Patch),
                1 | 2 => wanted.push(Kind::Airer { day }),
                3 if seed.is_multiple_of(2) => {
                    wanted.extend([Kind::Table { shade: false }, Kind::Patch]);
                }
                3 => wanted.extend([Kind::Table { shade: true }, Kind::Airer { day }]),
                _ => wanted.push(Kind::Table { shade: true }),
            }
        }
        for kind in wanted {
            let Some(own) = kind.half() else { continue };
            let within = [0, 1].map(|a| half[a] - bed - own[a] - 0.25);
            // Nobody dries the washing at the road.
            let wanted = [(next() * 2.0 - 1.0) * within[0], -within[1]];
            let spot = self.grounds.spot(own, wanted, within, 0.35);
            let Some(at) = spot.filter(|at| at[1] < 0.0) else {
                continue;
            };
            self.stand(kind, at);
            if kind == Kind::Patch {
                for (i, x) in [-0.9, -0.45, 0.0, 0.45, 0.9].into_iter().enumerate() {
                    for z in [-0.28, 0.28] {
                        let plant = if i < 3 { Cabbage } else { Fern };
                        let high = 0.50 + 0.14 * next();
                        self.plant_mark(plant, at[0] + x, at[1] + z, high, 0.25);
                    }
                }
            }
        }

        // A trunk needs little room, and its crown reaches over the walls.
        let trees = 1 + usize::from(w * d > 300.0) + usize::from(w * d > 500.0);
        let mut places: Vec<([f32; 2], f32)> = (0..48)
            .map(|_| {
                let at = [0, 1].map(|a| (next() * 2.0 - 1.0) * (edge[a] - 0.5));
                (at, self.grounds.room(at))
            })
            .filter(|&(_, room)| room > 0.7)
            .collect();
        places.sort_by(|a, b| b.1.total_cmp(&a.1));
        for (at, room) in places {
            if grown.len() == trees {
                break;
            }
            if apart(&grown, at, 2.6) {
                let high = (3.6 + room * 0.9).min(6.8) * (0.85 + 0.3 * next());
                self.tree_mark(at[0], at[1], high, (room + 0.9).clamp(1.3, 2.7));
                grown.push((at, 0.5));
            }
        }

        // The beds: behind, at both sides and at the road. Each is planted from end to end
        // in groups, with flowers before the shrubs.
        // Which way a bed runs, where the wall behind it ends, which way the garden lies
        // from there, and how far a plant in it is turned.
        let rows: &[(usize, f32, f32, f32)] = &[
            (0, BEHIND + THICK - half[1], 1.0, 0.0),
            (1, half[0] - ASIDE - THICK, -1.0, -FRAC_PI_2),
            (1, ASIDE + THICK - half[0], 1.0, FRAC_PI_2),
            (0, half[1] - AHEAD - THICK, -1.0, PI),
        ];
        let sides = match (around, care) {
            (false, _) => 1,
            (_, 1) => 3,
            _ => 4,
        };
        // Whether shrubs are clipped is up to the gardener.
        let clipped = care == 3 && seed >> 5 & 1 == 0 || country == Country::Japan;
        for &(axis, wall, inward, turn) in &rows[..sides] {
            const STEP: f32 = 1.62;
            let ends = half[axis] - 0.75;
            let count = (ends * 2.0 / STEP).floor().max(1.0);
            for i in 0..count as u32 {
                let along = (i as f32 + 0.5) / count * ends * 2.0 - ends;
                // So far from the wall that something as deep as this stands before it.
                let put = |along: f32, deep: f32| {
                    let across = wall + inward * deep.max(bed * 0.5 - THICK);
                    if axis == 0 {
                        [along, across]
                    } else {
                        [across, along]
                    }
                };
                let what = next();
                let size = 0.8 + 0.4 * next();
                // Little money buys a shrub here and there.
                if care == 1 && what > 0.55 || !apart(&grown, put(along, 0.0), 0.35) {
                    continue;
                }
                if what < 0.16 * f32::from(care) && self.grounds.room(put(along, 0.0)) > 0.45 {
                    let plant = if clipped { Hedgerow } else { Border };
                    let high = if clipped { 0.62 } else { 0.80 } * size;
                    let long = 0.50 + 0.36 * bed;
                    let at = put(along, long * 0.42);
                    self.bed_mark(plant, at, [high, long], turn);
                    grown.push((at, 0.4));
                    continue;
                }
                let radius = (0.36 + 0.10 * f32::from(care)) * size * 0.85;
                let at = put(along, radius * 0.9);
                if what < 0.80 && self.grounds.room(at) > radius * 0.7 {
                    let plant = shrubs[(next() * 4.0) as usize % 4];
                    self.plant_mark(plant, at[0], at[1], radius * (1.4 + 0.5 * next()), radius);
                    grown.push((at, radius * 0.7));
                }
                if care == 1 {
                    continue;
                }
                let kind = flowers[(next() * 3.0) as usize % 3];
                for off in [-0.62, 0.62] {
                    let near = put(along + off, bed * 0.5 + 0.08);
                    let radius = 0.24 + 0.08 * next();
                    if self.grounds.room(near) > radius && apart(&grown, near, radius * 0.5) {
                        self.plant_mark(kind, near[0], near[1], radius * 1.25, radius);
                        grown.push((near, radius * 0.5));
                    }
                }
            }
        }

        let Some(&[x0, _, x1, z1]) = self.grounds.feet.first() else {
            return;
        };
        let most = grown.len() + 2 + usize::from(level);
        for _ in 0..30 {
            if grown.len() >= most {
                break;
            }
            let at = [x0 + (x1 - x0) * next(), z1 + 0.65 + 0.2 * next()];
            let radius = 0.30 + 0.22 * next();
            if self.grounds.room(at) > 0.05 && apart(&grown, at, radius * 0.8) {
                let plant = shrubs[(next() * 4.0) as usize % 4];
                let high = radius * (1.3 + 0.5 * next());
                self.plant_mark(plant, at[0], at[1], high, radius);
                grown.push((at, radius * 0.8));
            }
        }
    }
}

/// The mesh of a piece around the point where it stands. Height zero is the ground.
pub fn compose(piece: Piece) -> Shape {
    let Look {
        country,
        level,
        variant,
    } = piece.look;
    let m = mats_for(country, level, variant, Mat::TILES.roof());
    let mut k = HomeKit::new(0, piece.look);
    let metres = |cm: u8| f32::from(cm) * 0.01;
    match piece.kind {
        Kind::Wall { long, high } => {
            let (long, h) = (f32::from(long) * 0.1, metres(high));
            let solid = if m.fence_slat.is_some() {
                (h * 0.46).max(0.38)
            } else {
                h
            };
            let base = m.fence_base.under(Ledge::Cap, solid);
            k.box_part(0.0, 0.0, long, 0.14, -DEEP, solid, base, None);
            let cap = Some(m.fence_cap);
            k.box_part(0.0, 0.0, long, 0.20, solid, solid + 0.05, m.fence_cap, cap);
            if let Some(slat) = m.fence_slat {
                let rows = ((h - solid - 0.08) / 0.13).round().clamp(2.0, 8.0);
                for r in 0..rows as u32 {
                    let y = solid + 0.10 + (h - solid - 0.10) * r as f32 / rows;
                    k.box_part(0.0, 0.0, long, 0.035, y, y + 0.09, slat, Some(slat));
                }
            }
            if m.fence_slat.is_some() {
                post(&mut k, -long * 0.5, h, m.fence_base, m.fence_cap);
            } else {
                // A wall of one piece shows only a joint, which hides where lengths meet.
                let x = -long * 0.5;
                k.box_part(x, 0.0, 0.16, 0.146, -DEEP, solid, base, None);
            }
        }
        Kind::Post { high } => post(&mut k, 0.0, metres(high), m.fence_base, m.fence_cap),
        Kind::Pier { high, letters } => {
            k.pier(metres(high), m.pier, m.fence_cap, level >= 2, letters)
        }
        Kind::Gate { long, high } => k.gate(f32::from(long) * 0.1, metres(high), m.gate),
        Kind::Pond { pool } => k.basin(3.8, 2.2, m.trim, pool),
        Kind::Table { shade } => {
            let cloth = [0xB9B2A0, 0x6F8478, 0xA9655A, 0x8593A3][usize::from(variant % 4)];
            let cloth = shade.then_some(Mat::SMOOTH.rgb(cloth));
            k.table(Mat::SMOOTH.rgb(0x8A6A4C), Mat::METAL.rgb(0x3A3E40), cloth);
        }
        Kind::Airer { day } => k.airer(Mat::METAL.rgb(0x9DA2A4), u32::from(day)),
        Kind::Patch => k.patch(Mat::SMOOTH.rgb(0x7A6048)),
    }
    let (mesh, marks) = k.finish();
    Shape {
        mesh,
        marks,
        grounds: Grounds::default(),
        glass: 0,
    }
}

fn post(k: &mut HomeKit, x: f32, h: f32, body: Mat, cap: Mat) {
    k.box_part(
        x,
        0.0,
        0.24,
        0.24,
        -DEEP,
        h + 0.04,
        body.under(Ledge::Cap, h),
        None,
    );
    k.box_part(x, 0.0, 0.30, 0.30, h + 0.04, h + 0.10, cap, Some(cap));
}
