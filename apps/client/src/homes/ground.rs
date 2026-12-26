//! What stands and lies around a house. The house is level, but its yard follows
//! the land: each length of wall, gate pier and carport stands on the ground by
//! itself, and drives and paths lie on it all the way from the door to the street.
use super::{
    kit::{DEEP, HomeKit, Ledge, Mat},
    style::mats_for,
};
use crate::{buildings::Shape, models::Country, plants::Plant};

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
    Carport {
        size: [u8; 2],
        posts_right: bool,
    },
    Pond {
        pool: bool,
    },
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
    /// The rectangle under the walls: west, north, east and south.
    pub foot: Option<[f32; 4]>,
    /// Metres from the level of the house to its floor.
    pub plinth: f32,
}

impl Grounds {
    pub fn stand_on(&mut self, [x0, z0, x1, z1]: [f32; 4]) {
        let [a, b, c, d] = self.foot.unwrap_or([x0, z0, x1, z1]);
        self.foot = Some([a.min(x0), b.min(z0), c.max(x1), d.max(z1)]);
    }
}

/// Metres of wall from one post to the next, at most.
const BAY: f32 = 2.0;

impl Fence {
    /// Its lengths and posts on ground that ends so far ahead of the middle of the
    /// house and so far behind it. `sides` tells how far it goes to the east and to
    /// the west at some distance ahead.
    pub fn stands(&self, ends: [f32; 2], sides: impl Fn(f32) -> [f32; 2]) -> Vec<Stand> {
        let mut out = Vec::new();
        let (front, back) = (ends[0] - AHEAD, BEHIND - ends[1]);
        let corners = |z: f32| {
            let [east, west] = sides(z).map(|side| side - ASIDE);
            [[-west, z], [east, z]]
        };
        let behind = corners(back);
        let Some(gates) = &self.gates else {
            self.lay(&mut out, &behind, false);
            return out;
        };
        let [west, east] = corners(front);
        self.lay(&mut out, &[west, behind[0], behind[1], east], false);
        let mut from = west[0];
        for &[low, high] in gates {
            if low > from + 0.55 {
                // The first post is that of the corner or beside the last gap.
                self.lay(&mut out, &[[low, front], [from, front]], from <= west[0]);
            }
            from = from.max(high);
        }
        if east[0] > from + 0.55 {
            self.lay(&mut out, &[[from, front], east], true);
        }
        out
    }

    /// A wall from corner to corner. It climbs with the ground from post to post.
    /// `open` leaves out the last post, where another wall has one.
    fn lay(&self, out: &mut Vec<Stand>, corners: &[[f32; 2]], open: bool) {
        let high = self.high;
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

    /// A drive from the house to the street, with a car on it.
    pub fn driveway(&mut self, x: f32, from: f32, width: f32, car: ([f32; 2], bool)) {
        self.strip(Way::Drive, x, from, None, width);
        let ([x, z], compact) = car;
        self.car_mark(x, z, 0.0, compact, 0.0);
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

    pub fn carport(&mut self, at: [f32; 2], size: [f32; 2], posts_right: bool) {
        let size = size.map(|m| (m * 10.0).round() as u8);
        self.stand(Kind::Carport { size, posts_right }, at);
    }

    /// A pool, or a pond where fish swim.
    pub fn water_feature(&mut self, at: [f32; 2], pool: bool) {
        self.stand(Kind::Pond { pool }, at);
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
    /// How far a point is from the walls, the ways in and what stands in the yard.
    fn room(&self, [x, z]: [f32; 2]) -> f32 {
        let from = |[x0, z0, x1, z1]: [f32; 4]| {
            let gap = |v: f32, low: f32, high: f32| (low - v).max(v - high).max(0.0);
            gap(x, x0, x1).hypot(gap(z, z0, z1))
        };
        // Porches and decks stand before the walls.
        let foot = self.foot.map(|f| from(f) - 0.4);
        let strips = self.strips.iter().map(|s| {
            let half = s.width * 0.5;
            from([
                s.x - half,
                s.from,
                s.x + half,
                s.to.unwrap_or(f32::INFINITY),
            ])
        });
        let entries = self.entries.iter().map(|e| {
            let half = e.width * 0.5;
            from([e.at[0] - half, e.at[1] - 3.0, e.at[0] + half, e.at[1] + 1.0])
        });
        let stands = self.stands.iter().map(|s| {
            let half = match s.piece.kind {
                Kind::Carport { size, .. } => size.map(|dm| f32::from(dm) * 0.05),
                Kind::Pond { .. } => [2.1, 1.3],
                Kind::Pier { .. } => [0.2, 0.2],
                Kind::Wall { .. } | Kind::Post { .. } => return f32::INFINITY,
            };
            let [a, b] = s.at;
            from([a - half[0], b - half[1], a + half[0], b + half[1]])
        });
        let all = foot.into_iter().chain(strips).chain(entries).chain(stands);
        all.fold(f32::INFINITY, f32::min)
    }
}

impl HomeKit {
    /// Trees where there is most room, and shrubs along the walls of the garden and
    /// of the house. The better the house, the fuller its garden.
    pub fn garden(&mut self, [w, d]: [f32; 2], seed: u32, level: u8) {
        use Plant::*;
        let country = self.look().country;
        let shrubs = match country {
            Country::China => [Bush, Azalea, Boxwood, Bush],
            Country::Japan => [Azalea, Boxwood, Hydrangea, Fern],
            Country::Korea => [Bush, Azalea, Boxwood, SilverGrass],
            Country::Singapore => [Fern, Bougainvillea, Bush, Strelitzia],
        };
        let mut toss = seed;
        let mut next = move || {
            toss = toss.wrapping_mul(0x0019_660d).wrapping_add(0x3c6e_f35f);
            (toss >> 16) as f32 / 65536.0
        };
        let edge = [w * 0.5 - 0.35, d * 0.5 - 0.65];
        let mut grown: Vec<([f32; 2], f32)> = Vec::new();
        let apart = |grown: &[([f32; 2], f32)], [x, z]: [f32; 2], room: f32| {
            let gap = |&([a, b], r): &([f32; 2], f32)| (a - x).hypot(b - z) - r - room;
            grown.iter().all(|g| gap(g) > 0.0)
        };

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

        let most = grown.len() + 4 + 3 * usize::from(level);
        for _ in 0..90 {
            if grown.len() >= most {
                break;
            }
            // Beds run along the walls and leave the middle to the lawn.
            let side = (next() * 4.0) as u32;
            let along = next() * 2.0 - 1.0;
            let off = 0.25 + 0.5 * next();
            let at = match (side, self.grounds.foot) {
                (0, _) => [along * edge[0], off - edge[1]],
                (1, _) => [edge[0] - off, along * edge[1]],
                (2, _) => [off - edge[0], along * edge[1]],
                (_, Some([x0, _, x1, z1])) => {
                    let half = (x1 - x0) * 0.5;
                    [x0 + half + along * half, z1 + 0.55 + 0.3 * off]
                }
                _ => continue,
            };
            let radius = 0.32 + 0.28 * next();
            let clear = self.grounds.room(at) - if side == 3 { 0.0 } else { radius };
            if clear > 0.05 && apart(&grown, at, radius * 0.8) {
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
                k.box_part(x, 0.0, 0.16, 0.17, -DEEP, solid, base, None);
            }
        }
        Kind::Post { high } => post(&mut k, 0.0, metres(high), m.fence_base, m.fence_cap),
        Kind::Pier { high, letters } => {
            k.pier(metres(high), m.pier, m.fence_cap, level >= 2, letters)
        }
        Kind::Carport { size, posts_right } => {
            let size = size.map(|dm| f32::from(dm) * 0.1);
            k.shelter(size, 2.48, m.frame, Mat::SEAM.rgb(0x47525A), posts_right);
        }
        Kind::Pond { pool } => k.basin(3.8, 2.2, m.trim, pool),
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
