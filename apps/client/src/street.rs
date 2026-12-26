//! What stands beside the roads, as each country has it. Where it stands is up to the
//! [roads](crate::roads::Posts); this gives it a shape. Presentation only.
use crate::{
    bridgework,
    companies::Paint,
    flora,
    models::{Catalog, Country, Item, Model, Street},
    plants::Plant,
    roads::{self, Furniture, Post, V2},
    scene::{Instance, Layer, VisualKey as K},
    terrain,
    traffic::ROAD_TOP,
};

/// A design of the street on its pole at a point. Its front looks along `turn`. `show`
/// is the [moment](roads::lights::Light) at which its traffic lights turn green.
pub fn stand(
    out: &mut Vec<Instance>,
    catalog: Option<&Catalog>,
    model: Model,
    ([x, y, z], turn): ([f32; 3], f32),
    show: u8,
) {
    let Some(catalog) = catalog else {
        return plain(out, model, [x, y, z], turn);
    };
    let design = catalog.design(model);
    let mesh = &design.meshes[0];
    let (s, c) = turn.sin_cos();
    // From the pole to the middle of the mesh.
    let [mx, mz] = design.foot.map(|v| -v);
    let paint = Paint {
        show,
        ..Paint::default()
    };
    out.push(Instance {
        center: [x + mx * c + mz * s, y + mesh.rise, z - mx * s + mz * c],
        half: mesh.half,
        turn,
        key: K::Building {
            model,
            piece: 0,
            floor: 0,
            paint,
        },
        layer: Layer::Opaque,
    });
    for mark in &design.marks {
        if let Item::Plant(grown) = mark.item {
            let [px, py, pz] = [mark.at[0] + mx, mark.at[1], mark.at[2] + mz];
            let at = [x + px * c + pz * s, y + py, z - px * s + pz * c];
            out.push(grown.stand(at, mark.turn + turn));
        }
    }
}

/// Without the models a lamp is a plain pole, and the rest is left out.
fn plain(out: &mut Vec<Instance>, model: Model, [x, y, z]: [f32; 3], turn: f32) {
    let country = Country::ALL.into_iter();
    let mut lamps = country.flat_map(|c| [Street::Lamp, Street::LampTall].map(|s| c.street(s)));
    if !lamps.any(|l| l == model) {
        return;
    }
    let start = out.len();
    let mut block = |center, half, key| {
        out.push(Instance {
            center,
            half,
            turn: 0.0,
            key,
            layer: Layer::Opaque,
        });
    };
    block([x, y + 2.85, z], [0.073, 2.85, 0.073], K::Steel);
    block([x, y + 5.7, z + 0.74], [0.08, 0.07, 0.82], K::Steel);
    block([x, y + 5.62, z + 1.48], [0.17, 0.10, 0.42], K::Lamp);
    crate::scene::turn(&mut out[start..], roads::Plot::pad([x, z], turn));
}

/// The lamp of a street of two lanes, reaching over the road: `turn` is the way there.
pub fn lamp(
    out: &mut Vec<Instance>,
    catalog: Option<&Catalog>,
    country: Country,
    place: ([f32; 3], f32),
) {
    stand(out, catalog, country.street(Street::Lamp), place, 0);
}

/// Something beside a road, or between its two ways. Trees are up to the
/// [city](crate::city), which knows how much room they have.
pub fn furnish(out: &mut Vec<Instance>, catalog: Option<&Catalog>, country: Country, post: &Post) {
    let [x, z] = post.at;
    let mut at = terrain::point(x, z);
    at[1] += ROAD_TOP;
    let model = match post.what {
        Furniture::Street(what) => country.street(what),
        Furniture::Twin => Model::RoadMast,
        Furniture::Mast => Model::RoadMastSide,
        Furniture::Barrier => return barrier(out, post.at, post.turn),
        Furniture::Wires => return wires(out, country, post),
        Furniture::Pole => match country.pole() {
            Some(pole) => pole,
            None => return,
        },
        Furniture::Shrub => {
            let (plant, high, wide) = low(country, post);
            out.push(flora::stand(plant, at, high, wide));
            return;
        }
        Furniture::Tree if post.paved => Model::TreePit,
        Furniture::Tree | Furniture::Group | Furniture::Sweeper => return,
    };
    let show = if post.what == Furniture::Street(Street::Signal) {
        post.own as u8
    } else {
        0
    };
    stand(out, catalog, model, (at, post.turn), show);
}

/// What grows between the two ways of a road: one kind for a while, then another.
fn low(country: Country, post: &Post) -> (Plant, f32, f32) {
    let kinds: [(Plant, f32, f32); 3] = match country {
        Country::China => [
            (Plant::Boxwood, 0.72, 0.52),
            (Plant::Azalea, 0.62, 0.62),
            (Plant::Bush, 0.80, 0.66),
        ],
        Country::Japan => [
            (Plant::Azalea, 0.66, 0.66),
            (Plant::Boxwood, 0.62, 0.50),
            (Plant::Hydrangea, 0.74, 0.60),
        ],
        Country::Korea => [
            (Plant::Boxwood, 0.70, 0.52),
            (Plant::SilverGrass, 0.95, 0.50),
            (Plant::Azalea, 0.62, 0.60),
        ],
        Country::Singapore => [
            (Plant::Azalea, 0.70, 0.62),
            (Plant::Strelitzia, 1.05, 0.62),
            (Plant::Fern, 0.62, 0.62),
        ],
    };
    let (plant, high, wide) = kinds[(post.line >> 7) as usize % kinds.len()];
    let own = 0.88 + 0.03 * (post.own % 9) as f32;
    (plant, high * own, wide * own)
}

/// The wires from one pole to the next, which sag between them. `tools/buildings/
/// streets.py` has the poles: two arms with insulators, and cables for telephones
/// below them.
fn wires(out: &mut Vec<Instance>, country: Country, post: &Post) {
    /// Pieces of one wire.
    const PIECES: u32 = 6;
    // Metres to the side of the pole and above its foot, and half as thick.
    let all: [(f32, f32, f32); 6] = match country {
        Country::Korea => [
            (0.75, 11.03, 0.011),
            (0.19, 11.03, 0.011),
            (-0.99, 11.03, 0.011),
            (0.50, 10.03, 0.011),
            (0.16, 6.75, 0.026),
            (0.20, 6.10, 0.034),
        ],
        _ => [
            (0.65, 10.23, 0.011),
            (0.16, 10.23, 0.011),
            (-0.89, 10.23, 0.011),
            (0.42, 9.33, 0.011),
            (0.14, 6.70, 0.022),
            (0.18, 6.25, 0.030),
        ],
    };
    let long = post.own as f32 / 100.0;
    let (s, c) = post.turn.sin_cos();
    let [x, z] = post.at;
    let ends = [0.0, long].map(|d| terrain::height(x + s * d, z + c * d) + ROAD_TOP);
    for (k, (aside, high, half)) in all.into_iter().enumerate() {
        // No two hang alike.
        let sag = (0.016 + 0.004 * ((post.line >> k & 3) as f32)) * long;
        let at = |t: f32| ends[0] + (ends[1] - ends[0]) * t + high - 4.0 * sag * t * (1.0 - t);
        for piece in 0..PIECES {
            let [a, b] = [piece, piece + 1].map(|n| n as f32 / PIECES as f32);
            let (from, to) = (at(a), at(b));
            let middle = (a + b) * 0.5 * long;
            let reach = (b - a) * 0.5 * long;
            out.push(Instance {
                center: [
                    x + s * middle + c * aside,
                    (from + to) * 0.5,
                    z + c * middle - s * aside,
                ],
                half: [half, half, reach + 0.004],
                turn: post.turn,
                key: K::Wire {
                    slope: ((to - from) / (2.0 * reach) * K::SLOPE).round() as i16,
                },
                layer: Layer::Opaque,
            });
        }
    }
}

/// A piece of a wall of concrete, wide at its foot, with a rail on it.
fn barrier(out: &mut Vec<Instance>, [x, z]: V2, turn: f32) {
    let half = roads::Posts::BARRIER * 0.5;
    let (s, c) = turn.sin_cos();
    let [a, b] = [-half, half].map(|d| terrain::height(x + s * d, z + c * d));
    let slope = (b - a) / (2.0 * half);
    let mut layer = |[low, high]: [f32; 2], wide: f32, steel: bool| {
        out.push(Instance {
            center: [x, (a + b + low + high) * 0.5, z],
            half: [wide, (high - low) * 0.5, half + 0.02],
            turn,
            key: bridgework::part(steel, slope),
            layer: Layer::Opaque,
        });
    };
    for (span, wide) in [
        ([0.0, 0.09], 0.30),
        ([0.09, 0.22], 0.25),
        ([0.22, 0.34], 0.18),
    ] {
        layer(span, wide, false);
    }
    layer([0.34, 0.84], 0.115, false);
    layer([0.84, 0.88], 0.135, false);
    layer([1.02, 1.08], 0.05, true);
    let post = Instance {
        center: [x, (a + b) * 0.5 + 0.95, z],
        half: [0.035, 0.1, 0.035],
        turn,
        key: bridgework::part(true, 0.0),
        layer: Layer::Opaque,
    };
    out.push(post);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::CATALOG;

    #[test]
    fn a_lamp_stands_on_its_pole_and_reaches_over_the_road() {
        for country in Country::ALL {
            for turn in [0.0_f32, 1.1, -2.4] {
                let mut out = Vec::new();
                let place = ([100.0, 7.0, 200.0], turn);
                lamp(&mut out, CATALOG.as_ref(), country, place);
                let own = out[0];
                // The middle of the mesh lies toward the road.
                let (s, c) = turn.sin_cos();
                let toward = (own.center[0] - 100.0) * s + (own.center[2] - 200.0) * c;
                assert!((0.2..2.0).contains(&toward), "{country:?} {toward}");
                let foot = own.center[1] - own.half[1];
                assert!((foot - 7.0).abs() < 0.02, "{country:?} {foot}");
            }
        }
    }
}
