//! What stands beside the roads: lights, trees and barriers.
use super::{
    Class, V2, distance, lerp,
    net::{Net, Strand},
    surface::Shape,
};
use game_core::road::RoadKind;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Furniture {
    Light,
    Tree,
    /// A piece of the wall between the two ways of a fast road.
    Barrier,
}

/// Something that stands beside a road, or between its two ways.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Post {
    pub what: Furniture,
    pub at: V2,
    /// The way to the road, as [`super::Plot::turn`]. A barrier runs along it.
    pub turn: f32,
    /// A number of its own, and one that its whole road shares.
    pub own: u32,
    pub line: u32,
}

/// What stands beside the roads.
#[derive(Default)]
pub struct Posts(pub Vec<Post>);

/// How a kind of road is planted and lit.
struct Style {
    /// Trees from the edge of the tar outward, in metres, and how many of six
    /// places in the row stay empty.
    trees: Option<(f32, u32)>,
    /// Trees between the two ways.
    middle: bool,
    /// Metres between two lights, and from the edge of the tar to them.
    lights: Option<(f32, f32)>,
    /// Lights and a barrier between the two ways.
    barrier: bool,
}

impl Style {
    fn of(class: Class) -> Option<Self> {
        let walk = class.border().min(1.8) * 0.53;
        let own = |trees, lights| Self {
            trees,
            middle: false,
            lights,
            barrier: false,
        };
        let town = class.has_sidewalk();
        Some(match class.kind {
            RoadKind::Path => own(Some((1.6, 4)), Some((26.0, 0.25))),
            RoadKind::Track => return None,
            RoadKind::Expressway => Self {
                barrier: true,
                ..own(None, Some((38.0, 0.0)))
            },
            RoadKind::Carriageway | RoadKind::Ramp => own(None, Some((38.0, 0.6))),
            RoadKind::Green => own(Some((0.75, 0)), town.then_some((34.0, 0.7))),
            RoadKind::ParkAvenue => Self {
                middle: true,
                ..own(town.then_some((1.45, 1)), town.then_some((34.0, walk)))
            },
            _ if !town => return None,
            // There is no room for trees beside a lane.
            RoadKind::Lane => own(None, Some((34.0, walk))),
            RoadKind::Market => own(Some((-1.5, 3)), Some((17.0, 0.3))),
            _ => own(Some((1.45, 1)), Some((34.0, walk))),
        })
    }
}

impl Posts {
    /// Metres between two trees of a row, and between two pieces of a barrier.
    const TREES: f32 = 8.5;
    pub const BARRIER: f32 = 4.0;
    /// Metres to keep from a crossing, and from the place where a road ends.
    const CLEAR: f32 = 4.0;
    const END: f32 = 9.0;

    /// Plant one road. `gap` tells how far it is to the nearest junction.
    pub fn stand(
        &mut self,
        net: &Net,
        strand: &Strand,
        legs: &[(Class, Shape)],
        gap: impl Fn(f32) -> f32,
    ) {
        let line = net.roads[strand.bits[0].road as usize].id;
        let line = line.wrapping_mul(0x9e37_79b9);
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
            (lerp(a.at, b.at, t), way, class, tar)
        };
        let clear =
            |along: f32| along > Self::END && long - along > Self::END && gap(along) > Self::CLEAR;
        let mut put = |what, along: f32, off: f32, side: f32, own: u32| {
            let (p, way, ..) = at(along);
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
            });
        };
        // A bridge brings its own.
        let style = |along: f32| {
            let (_, _, class, tar) = at(along);
            Some((Style::of(class).filter(|_| !class.bridge)?, tar))
        };
        for i in 0..(long / (Self::TREES * 0.5)) as u32 {
            let along = (i as f32 + 0.5) * Self::TREES * 0.5;
            if !clear(along) {
                continue;
            }
            let Some((style, tar)) = style(along) else {
                continue;
            };
            for side in [0, 1_u32] {
                let own = line ^ i.wrapping_mul(0x2c1b_3c6d) ^ side << 30;
                let own = (own ^ own >> 13).wrapping_mul(0x2c1b_3c6d) >> 12;
                // Rows on both sides, with a gap here and there.
                let Some((off, gaps)) = style.trees else {
                    continue;
                };
                if (i + side).is_multiple_of(2) && own % 6 >= gaps {
                    let side = if side == 0 { -1.0 } else { 1.0 };
                    put(Furniture::Tree, along, tar + off, side, own);
                }
            }
            if style.middle && i.is_multiple_of(2) {
                put(Furniture::Tree, along, 0.0, 1.0, line ^ i);
            }
        }
        let every = |along: f32| style(along).and_then(|(s, _)| s.lights).map(|l| l.0);
        let (mut along, mut count) = (Self::END + 4.0, 0);
        while along < long {
            let step = every(along).unwrap_or(34.0);
            if let Some((style, tar)) = style(along).filter(|_| clear(along))
                && let Some((_, off)) = style.lights
            {
                if style.barrier {
                    put(Furniture::Light, along, 0.0, 1.0, count);
                    put(Furniture::Light, along, 0.0, -1.0, count);
                } else {
                    let side = if step < 20.0 && count % 2 == 1 {
                        1.0
                    } else {
                        -1.0
                    };
                    put(Furniture::Light, along, tar + off, side, count);
                }
            }
            along += step;
            count += 1;
        }
        for i in 0..(long / Self::BARRIER) as u32 {
            let along = (i as f32 + 0.5) * Self::BARRIER;
            if style(along).is_some_and(|(s, _)| s.barrier) {
                put(Furniture::Barrier, along, 0.0, 1.0, i);
            }
        }
    }
}
