//! What stands below and beside the road of a bridge: its slab, piers, rails,
//! lamps and, over wide water, two arches that carry it. Presentation only.
use crate::{
    city::street_light,
    roads::{Bridge, Setting, V2},
    scene::{Detail, Instance, Layer, VisualKey as K},
    terrain,
};

/// Metres between two piers, at most.
const BAY: f32 = 30.0;
/// Metres of water from which arches carry the road.
const ARCHED: f32 = 90.0;
/// The arches stand on piers this share of the way from both shores.
const FOOT: f32 = 0.2;
/// Metres between two rail posts, two joints of an arch and two lamps.
const POSTS: f32 = 2.0;
const JOINTS: f32 = 5.4;
const LAMPS: f32 = 32.0;
/// Metres below the water that piers are drawn to.
const DEEP: f32 = 5.0;
/// Half of the slab, and of the beam under it.
const SLAB: f32 = 0.27;
const BEAM: f32 = 0.42;
/// Metres above an arched road that stay free for lorries.
const HEADROOM: f32 = 6.5;

/// Concrete or steel that climbs so many metres for each one along.
fn part(steel: bool, slope: f32) -> K {
    let slope = (slope * K::SLOPE).round() as i16;
    K::Bridge { steel, slope }
}

struct Yard<'a, F> {
    out: &'a mut Vec<Instance>,
    bridge: &'a Bridge,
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

    /// Slab, beam and rails, which follow the road.
    fn deck(&mut self, near: bool, works: bool) {
        let half = self.bridge.half();
        let edge = half + 0.02;
        for i in 0..self.bridge.line.len() - 1 {
            let ([x, y, z], reach, turn, slope) = self.bridge.piece(i);
            let (s, c) = turn.sin_cos();
            let mut bar = |aside: f32, up: f32, wide: f32, deep: f32, steel: bool| {
                let center = [x + aside * c, y + up, z - aside * s];
                self.put(center, [wide, deep, reach], turn, part(steel, slope));
            };
            bar(0.0, -SLAB, half + 0.12, SLAB, false);
            bar(0.0, -2.0 * SLAB - BEAM, half * 0.62, BEAM, false);
            for side in [-edge, edge] {
                bar(side, 1.12, 0.055, 0.05, true);
                if !works {
                    bar(side, 0.2, 0.13, 0.2, false);
                }
                if near {
                    bar(side, 0.76, 0.025, 0.025, true);
                }
            }
        }
    }

    fn posts(&mut self) {
        let long = self.bridge.length();
        let edge = self.bridge.half() + 0.02;
        let count = (long / POSTS).round().max(1.0);
        for i in 0..=count as u32 {
            let along = long * i as f32 / count;
            for side in [-edge, edge] {
                let y = self.spot(along, side).1;
                self.upright(along, side, [y, y + 1.12], [0.04, 0.04], true);
            }
        }
    }

    /// Piers in the water and a block on each shore.
    fn piers(&mut self, arched: bool) {
        let (long, half) = (self.bridge.length(), self.bridge.half());
        let piers: Vec<f32> = if arched {
            vec![long * FOOT, long * (1.0 - FOOT)]
        } else {
            let bays = (long / BAY).ceil().max(1.0) as u32;
            (1..bays).map(|k| long * k as f32 / bays as f32).collect()
        };
        for along in piers {
            let (at, y, _) = self.spot(along, 0.0);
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
        for along in [0.7, long - 0.7] {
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
            let (at, y, turn) = self.spot(along, side * (self.bridge.half() - 0.3));
            if (self.here)(at) {
                let turn = turn - side * std::f32::consts::FRAC_PI_2;
                street_light(self.out, [at[0], y, at[1]], turn);
            }
        }
    }
}

/// Everything of a bridge that lies `here`.
pub fn build(out: &mut Vec<Instance>, bridge: &Bridge, detail: Detail, here: impl Fn(V2) -> bool) {
    let near = detail == Detail::Near;
    let works = bridge.class.setting == Setting::Works;
    let arched = bridge.length() >= ARCHED;
    let mut yard = Yard { out, bridge, here };
    yard.deck(near, works);
    yard.piers(arched);
    if near {
        yard.posts();
    }
    if arched && !works {
        yard.arches();
    }
    if near && !works {
        yard.lamps();
    }
}
