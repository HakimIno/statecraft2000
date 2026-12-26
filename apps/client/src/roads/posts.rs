//! What stands beside the roads: lamps, signs, trees, benches and barriers.
use super::{
    Class, Setting, V2, distance, lerp,
    lights::Approach,
    net::{Net, Strand},
    surface::Shape,
};
use crate::models::Street;
use game_core::road::{RoadKind, Tier};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Furniture {
    /// Every country has its own.
    Street(Street),
    /// A high lamp beside a fast road, or between its two ways with an arm to each.
    Mast,
    Twin,
    Tree,
    /// A low plant between two ways.
    Shrub,
    /// A piece of the wall between the two ways of a fast road.
    Barrier,
    /// Carries wires, where a country has them over its streets.
    Pole,
    /// The wires from a pole to the next. They run along the turn of the post, as
    /// many centimetres as its own number says.
    Wires,
    /// Room on the sidewalk where some stop to talk, and where someone sweeps.
    Group,
    Sweeper,
}

/// Something that stands beside a road, or between its two ways.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Post {
    pub what: Furniture,
    pub at: V2,
    /// The way to the road, as [`super::Plot::turn`]. A barrier runs along it.
    pub turn: f32,
    /// A number of its own, and one that its whole road shares. That of traffic lights
    /// is the [moment](super::lights::Light) at which they turn green.
    pub own: u32,
    pub line: u32,
    /// Between the two ways of its road.
    pub middle: bool,
    /// The ground around it is paved.
    pub paved: bool,
}

/// What stands beside the roads.
#[derive(Default)]
pub struct Posts(pub Vec<Post>);

/// How a kind of road is planted and lit.
struct Style {
    /// Trees from the edge of the tar outward, in metres, and how many of six
    /// places in the row stay empty.
    trees: Option<(f32, u32)>,
    /// Which lamps, the metres between two of them and from the edge of the tar.
    lamps: Option<(Furniture, f32, f32)>,
    /// On which sides the lamps stand.
    sides: Sides,
    /// Trees and low plants between the two ways, or low plants alone.
    green: Option<bool>,
    barrier: bool,
    /// Benches, bins and places where buses stop fit on the sidewalk.
    roomy: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Sides {
    /// First one and then the other.
    Turns,
    Both,
    One,
    Middle,
}

/// Metres from the edge of the tar to the poles of lamps and signs.
const KERB: f32 = 0.36;
/// The same to the trees in the sidewalk. People walk between them and the kerb.
const TREES: f32 = 1.3;

impl Style {
    fn of(class: Class) -> Option<Self> {
        use Furniture::{Mast, Street as Own, Twin};
        let town = class.has_sidewalk();
        let own = |trees, lamps, sides| Self {
            trees,
            lamps,
            sides,
            green: None,
            barrier: false,
            roomy: town && class.border() > 1.6,
        };
        let lantern = |step, off| Some((Own(Street::Lantern), step, off));
        let lamp = town.then_some((Own(Street::Lamp), 27.0, KERB));
        let tall = town.then_some((Own(Street::LampTall), 34.0, KERB));
        let row = town.then_some((TREES, 1));
        Some(match class.kind {
            RoadKind::Path => own(Some((1.6, 4)), lantern(24.0, 0.25), Sides::Turns),
            RoadKind::Track => return None,
            RoadKind::Expressway => Self {
                barrier: true,
                ..own(None, Some((Twin, 38.0, 0.0)), Sides::Middle)
            },
            RoadKind::Carriageway | RoadKind::Ramp => {
                own(None, Some((Mast, 38.0, 0.6)), Sides::One)
            }
            RoadKind::Green => own(Some((0.75, 0)), lamp, Sides::Turns),
            RoadKind::ParkAvenue => Self {
                green: Some(true),
                ..own(row, tall, Sides::Both)
            },
            RoadKind::Boulevard => Self {
                green: town.then_some(false),
                ..own(row, tall, Sides::Both)
            },
            _ if !town => return None,
            // There is no room for trees beside a lane.
            RoadKind::Lane => own(None, lantern(26.0, class.border() - 0.16), Sides::Turns),
            RoadKind::Market => own(Some((-1.5, 3)), lantern(17.0, 0.3), Sides::Turns),
            kind if kind.spec().tier == Tier::Avenue => own(row, tall, Sides::Both),
            _ => own(row, lamp, Sides::Turns),
        })
    }
}

/// The sidewalks of one road while things find their places on it.
struct Kerbs(Vec<(f32, f32, f32)>);

impl Kerbs {
    /// Whether nothing stands within so many metres on a side of the road.
    fn free(&self, side: f32, along: f32, room: f32) -> bool {
        let meets = |&(s, at, own): &(f32, f32, f32)| s == side && (at - along).abs() < own + room;
        !self.0.iter().any(meets)
    }

    /// Take a place if it is free.
    fn take(&mut self, side: f32, along: f32, room: f32) -> bool {
        let free = self.free(side, along, room);
        if free {
            self.0.push((side, along, room));
        }
        free
    }
}

impl Posts {
    /// Metres between two places of a row of trees, one side after the other, and
    /// between two pieces of a barrier.
    const ROW: f32 = 4.25;
    pub const BARRIER: f32 = 4.0;
    /// Metres from one pole with wires to the next, at most.
    const POLES: f32 = 31.0;
    /// Metres to keep from a crossing, and from the place where a road ends.
    const CLEAR: f32 = 6.6;
    const END: f32 = 9.0;
    /// Metres from the edge of a junction to its lights and signs, just past the line
    /// where vehicles stop.
    const SIGNS: f32 = 4.25;

    /// Plant one road and put up its lamps and signs. `gap` tells how far it is to the
    /// nearest junction.
    pub fn stand(
        &mut self,
        net: &Net,
        strand: &Strand,
        legs: &[(Class, Shape)],
        approach: &Approach,
        gap: impl Fn(f32) -> f32,
    ) {
        let first = &net.roads[strand.bits[0].road as usize];
        let line = first.id.wrapping_mul(0x9e37_79b9);
        // For whoever goes along the strand: to the right of the middle.
        let near = if first.country.keeps_left() {
            -1.0
        } else {
            1.0
        };
        let long = strand.length();
        // The road at a place: its middle, the way it goes and its paint.
        let at = |along: f32| {
            let next = strand.line.partition_point(|s| s.along < along);
            let i = next.clamp(1, strand.line.len() - 1);
            let (a, b) = (strand.line[i - 1], strand.line[i]);
            let t = ((along - a.along) / (b.along - a.along).max(1e-6)).clamp(0.0, 1.0);
            let d = distance(a.at, b.at).max(1e-6);
            let way = [(b.at[0] - a.at[0]) / d, (b.at[1] - a.at[1]) / d];
            let (class, shape) = legs[i - 1];
            let tar = shape.bed[0] + (shape.bed[1] - shape.bed[0]) * t;
            (lerp(a.at, b.at, t), way, class, tar, b.back)
        };
        let clear = |along: f32, room: f32| {
            along > Self::END && long - along > Self::END && gap(along) > room
        };
        let mut put = |what, along: f32, off: f32, side: f32, own: u32| {
            let (p, way, class, tar, _) = at(along);
            let middle = off == 0.0;
            let off = if middle { 0.0 } else { tar + off };
            let out = [-way[1] * side, way[0] * side];
            let turn = match what {
                Furniture::Barrier => way[0].atan2(way[1]),
                _ => (-out[0]).atan2(-out[1]),
            };
            self.0.push(Post {
                what,
                at: [p[0] + out[0] * off, p[1] + out[1] * off],
                turn,
                own,
                line,
                middle,
                paved: !middle && class.has_sidewalk() && class.kind != RoadKind::Green,
            });
        };
        // A bridge brings its own.
        let style = |along: f32| {
            let class = at(along).2;
            Style::of(class).filter(|_| !class.bridge)
        };
        let mixed = |i: u32, side: f32| {
            let own = line ^ i.wrapping_mul(0x2c1b_3c6d) ^ u32::from(side > 0.0) << 30;
            (own ^ own >> 13).wrapping_mul(0x2c1b_3c6d) >> 12
        };
        let mut kerbs = Kerbs(Vec::new());
        let mut spans: Vec<(V2, V2)> = Vec::new();
        // Lights and signs for whoever comes to a junction.
        for (end, own) in approach.ends.iter().enumerate() {
            let Some(mouth) = own.mouth else { continue };
            // Metres from the junction as a place on the strand, and the side on which
            // those drive who come to it.
            let place = |out: f32| {
                if end == 0 {
                    mouth + out
                } else {
                    long - mouth - out
                }
            };
            let side = if end == 0 { -near } else { near };
            let here = place(Self::SIGNS);
            if !(0.5..long - 0.5).contains(&here) {
                continue;
            }
            let (_, _, class, _, back) = at(here);
            // Against the way of the strand, and of the road.
            let lanes = class.kind.spec().lanes;
            let comes = lanes[usize::from((end == 0) != back)] > 0;
            if class.bridge || class.is_fast() || class.is_plan() || !comes {
                continue;
            }
            let what = match own.light {
                Some(light) => Some((Street::Signal, u32::from(light.0))),
                None if own.yields => Some((Street::Stop, 0)),
                None if approach.room && class.has_crossings() => Some((Street::Crossing, 0)),
                None => None,
            };
            if let Some((what, own)) = what {
                kerbs.take(side, here, 1.2);
                put(Furniture::Street(what), here, KERB, side, own);
            }
            // Before a large junction a board tells where its ways lead.
            let (board, limit) = (place(38.0), place(17.0));
            let town = class.setting == Setting::Town;
            if town && class.tar() > 5.0 && own.light.is_some() && clear(board, 30.0) {
                kerbs.take(side, board, 1.2);
                put(Furniture::Street(Street::Board), board, KERB, side, 0);
            }
            // Behind it another tells those who leave how fast they may go.
            let leaves = lanes[usize::from((end == 0) == back)] > 0;
            if leaves && class.has_crossings() && long > 90.0 && kerbs.take(-side, limit, 0.8) {
                put(Furniture::Street(Street::Limit), limit, KERB, -side, 0);
            }
        }
        // Buses stop on both sides of a long road, not across from each other.
        let stops = if long > 84.0 {
            (long / 260.0).ceil() as u32
        } else {
            0
        };
        for i in 0..stops {
            let middle = long * (i as f32 + 0.5) / stops as f32;
            for side in [-1.0, 1.0] {
                let along = middle - side * near * 9.0;
                let own = mixed(i + 7_000, 1.0);
                let class = at(along).2;
                let served = class.kind == RoadKind::BusAvenue || own % 5 < 2;
                let roomy = style(along).is_some_and(|s| s.roomy) && class.kind != RoadKind::Green;
                if roomy && served && clear(along, 14.0) && kerbs.take(side, along, 3.4) {
                    let off = class.border() - 0.76;
                    put(Furniture::Street(Street::Shelter), along, off, side, own);
                }
            }
        }
        // Poles keep to one side of the smaller streets of a town.
        if first.country.pole().is_some() {
            let side = if line >> 9 & 1 == 0 { near } else { -near };
            let carries = |along: f32| {
                let class = at(along).2;
                let small = matches!(
                    class.kind,
                    RoadKind::Lane | RoadKind::Street | RoadKind::OneWay
                );
                small && class.has_sidewalk() && !class.bridge && !class.is_plan()
            };
            let whole = long - 2.0 * Self::END;
            // One alone has nothing to carry.
            let count = (whole / Self::POLES).ceil();
            let step = whole / count.max(1.0);
            let count = if whole < 14.0 { -1 } else { count as i32 };
            let mut last: Option<V2> = None;
            for k in 0..=count {
                let place = Self::END + 0.5 + k as f32 * step;
                let place = [0.0, 2.2, -2.2, 4.4, -4.4].into_iter().map(|by| place + by);
                let mut place = place.filter(|&a| clear(a, 3.4) && carries(a));
                let Some(along) = place.find(|&a| kerbs.take(side, a, 0.7)) else {
                    last = None;
                    continue;
                };
                put(Furniture::Pole, along, KERB - 0.06, side, k as u32);
                let (p, way, _, tar, _) = at(along);
                let off = tar + KERB - 0.06;
                let here = [p[0] - way[1] * side * off, p[1] + way[0] * side * off];
                if let Some(from) = last {
                    spans.push((from, here));
                }
                last = Some(here);
            }
        }
        let (mut along, mut count) = (Self::END + 3.0, 0_u32);
        while along < long {
            let own = style(along);
            let Some((lamp, step, off)) = own.as_ref().and_then(|s| s.lamps) else {
                along += 10.0;
                continue;
            };
            let sides: &[f32] = match own.map(|s| s.sides) {
                Some(Sides::Both) => &[-1.0, 1.0],
                Some(Sides::Turns) if count % 2 == 1 => &[1.0],
                _ => &[-1.0],
            };
            let middle = off == 0.0;
            for &side in sides {
                // It gives way by some metres to what stands there.
                let place = [0.0, 3.2, -3.2, 5.6, -5.6].into_iter().map(|by| along + by);
                let mut place = place.filter(|&at| clear(at, Self::CLEAR));
                if middle {
                    if let Some(at) = place.next() {
                        put(lamp, at, 0.0, side, count);
                    }
                } else if let Some(at) = place.find(|&at| kerbs.take(side, at, 1.3)) {
                    put(lamp, at, off, side, count);
                }
            }
            along += step;
            count += 1;
        }
        for i in 0..(long / Self::ROW) as u32 {
            let along = (i as f32 + 0.5) * Self::ROW;
            let Some(style) = style(along) else { continue };
            // Rows on both sides, with a gap here and there.
            if let Some((off, gaps)) = style.trees {
                let side = if i.is_multiple_of(2) { -1.0 } else { 1.0 };
                let own = mixed(i, side);
                let there = own % 6 >= gaps && clear(along, Self::CLEAR);
                if there && kerbs.take(side, along, 1.6) {
                    put(Furniture::Tree, along, off, side, own);
                }
                // Halfway between two trees people sit down.
                let side = -side;
                let own = mixed(i + 9_000, side);
                let what = match own % 24 {
                    0 | 1 => Street::Bench,
                    2 => Street::Bin,
                    _ => continue,
                };
                if style.roomy && clear(along, 9.0) && kerbs.take(side, along, 1.1) {
                    let off = at(along).2.border() - 0.34;
                    put(Furniture::Street(what), along, off, side, own);
                }
            }
        }
        // Where people stay for a while. They take what is left.
        const STAY: f32 = 7.0;
        for i in 0..(long / STAY) as u32 {
            let along = (i as f32 + 0.5) * STAY;
            for side in [-1.0, 1.0] {
                let own = mixed(i + 12_000, side);
                let what = match own % 16 {
                    0..3 => Furniture::Group,
                    3 => Furniture::Sweeper,
                    _ => continue,
                };
                let roomy = style(along).is_some_and(|s| s.roomy);
                if roomy && clear(along, 9.0) && kerbs.take(side, along, 1.3) {
                    put(what, along, at(along).2.border() - 0.28, side, own);
                }
            }
        }
        // What grows between the two ways.
        const LOW: f32 = 1.7;
        for i in 0..(long / LOW) as u32 {
            let along = (i as f32 + 0.5) * LOW;
            let Some(trees) = style(along).and_then(|s| s.green) else {
                continue;
            };
            if !clear(along, Self::CLEAR) {
                continue;
            }
            let own = mixed(i + 3_000, 1.0);
            if trees && i % 5 == 2 {
                put(Furniture::Tree, along, 0.0, 1.0, own);
            } else {
                put(Furniture::Shrub, along, 0.0, 1.0, own);
            }
        }
        for i in 0..(long / Self::BARRIER) as u32 {
            let along = (i as f32 + 0.5) * Self::BARRIER;
            if style(along).is_some_and(|s| s.barrier) {
                put(Furniture::Barrier, along, 0.0, 1.0, i);
            }
        }
        self.0.extend(spans.into_iter().map(|(a, b)| Post {
            what: Furniture::Wires,
            at: a,
            turn: (b[0] - a[0]).atan2(b[1] - a[1]),
            own: (distance(a, b) * 100.0) as u32,
            line,
            middle: false,
            paved: false,
        }));
    }
}
