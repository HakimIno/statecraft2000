//! Puts a house and its yard on the land. The house stands level, no higher than
//! its door and the slope below it ask for. All else lies on the ground as it is.
use super::{
    HomeBlueprint,
    ground::{Entry, Grounds, Piece},
    kit::{DEEP, RISER, TREAD},
    paint_of,
};
use crate::{
    bridgework,
    buildings::{self, Shape},
    camera::{Vec3, cross, normalize, sub},
    city, flora,
    models::{Country, Item, Mark, Part},
    roads::Plot,
    scene::{
        ChunkView, Detail, Drawing, Face, Instance, Layer, Pickable, Trees, VisualKey, around,
        boxed, relief_within, turn,
    },
    terrain, traffic,
};
use game_core::grid::Cell;
use std::{
    f32::consts::{FRAC_PI_2, PI, TAU},
    sync::Arc,
};

/// How far the ground may cover the plinth on the side of the hill, short of the
/// floor.
const CLEAR: f32 = 0.08;

fn ground(plot: Plot, at: [f32; 2]) -> f32 {
    let [x, z] = plot.place(at);
    terrain::height(x, z)
}

/// The height at which the house stands, and the lowest ground under it.
fn level(plot: Plot, grounds: &Grounds) -> (f32, f32) {
    let [w, d] = plot.size.map(|s| s * 0.5);
    let [x0, z0, x1, z1] = grounds.foot.unwrap_or([-w, -d, w, d]);
    let under = Plot {
        at: plot.place([(x0 + x1) * 0.5, (z0 + z1) * 0.5]),
        ..plot
    };
    let (low, high) = relief_within(under, [(x1 - x0) * 0.5, (z1 - z0) * 0.5]);
    let doors = grounds.entries.iter().map(|e| ground(plot, e.at));
    let up_hill = high - (grounds.plinth - CLEAR).max(0.0);
    (doors.fold(up_hill, f32::max), low)
}

/// Steps from an entry down to the ground before it, or a ramp for cars.
fn way_down(out: &mut Vec<Instance>, plot: Plot, high: f32, e: &Entry) {
    let [x, z] = e.at;
    let start = out.len();
    let [cx, cz] = plot.at;
    let half = e.width * 0.5;
    if e.cars {
        // As steep as a car climbs, but it ends on the lot.
        let long = (plot.size[1] * 0.5 - z).clamp(1.5, 3.2);
        let end = ground(plot, [x, z + long]);
        let top = high + e.sill;
        out.push(Instance {
            center: [cx + x, (top + end) * 0.5 - 0.17, cz + z + long * 0.5],
            half: [half, 0.2, long * 0.5],
            turn: 0.0,
            key: bridgework::part(false, (end - top) / long),
            layer: Layer::Opaque,
        });
    } else {
        // The ground may go on falling along the steps.
        let room = (plot.size[1] * 0.5 - z - 0.3).max(0.0);
        for i in 0..(room / TREAD) as u32 {
            let from = z + i as f32 * TREAD;
            let top = high - (i + 1) as f32 * RISER;
            let low = ground(plot, [x, from + TREAD]);
            if high - i as f32 * RISER - low < RISER * 1.2 {
                break;
            }
            let bottom = low.min(top) - 0.3;
            out.push(boxed(
                [cx + x - half, bottom, cz + from],
                [cx + x + half, top, cz + from + TREAD],
                VisualKey::Limestone,
                Layer::Opaque,
            ));
        }
    }
    turn(&mut out[start..], plot);
}

/// The ways of a car on sloping ground: ahead and up.
fn tilt([x, _, z]: Vec3, heading: f32) -> [Vec3; 2] {
    let (s, c) = heading.sin_cos();
    let at = |ahead: f32, aside: f32| {
        terrain::point(x + s * ahead + c * aside, z + c * ahead - s * aside)
    };
    let ahead = normalize(sub(at(1.4, 0.0), at(-1.4, 0.0)));
    let aside = normalize(sub(at(0.0, 0.8), at(0.0, -0.8)));
    [ahead, normalize(cross(ahead, aside))]
}

/// A house with its lot. Says how deep the ground is that it takes from the road.
pub fn draw(
    out: &mut Drawing,
    lot: Plot,
    cell: Cell,
    (country, tier, slots): (Country, u8, u32),
    view: ChunkView,
) -> f32 {
    let bp = HomeBlueprint::pick(country, tier, slots, lot.size, cell);
    let paint = paint_of(bp, cell);
    let number = buildings::home_shape(bp);
    let shape = buildings::shape(number);
    let size = bp.size.map(f32::from);
    let plot = Plot {
        at: lot.place([0.0, (lot.size[1] - size[1]) * 0.5]),
        size,
        ..lot
    };
    let [cx, cz] = plot.at;
    let grounds = &shape.grounds;
    let instances = &mut out.instances;
    if view.trees != Trees::None {
        city::lot(instances, lot, true);
        for s in &grounds.strips {
            city::paved(instances, plot, s.x, [Some(s.from), s.to], s.width);
        }
    }

    let (high, low) = level(plot, grounds);
    let start = instances.len();
    if view.detail == Detail::Far {
        for block in &shape.mesh.far {
            let face = match block.part {
                Part::Roof => Face::Roof,
                Part::Screen => Face::Screen,
                Part::Wall => Face::Homes,
            };
            // Down to the lowest ground.
            let top = high + block.center[1] + block.half[1];
            let foot = low.min(high + block.center[1] - block.half[1]);
            instances.push(Instance {
                center: [
                    cx + block.center[0],
                    (top + foot) * 0.5,
                    cz + block.center[2],
                ],
                half: [block.half[0], (top - foot) * 0.5, block.half[2]],
                turn: 0.0,
                key: VisualKey::Distant {
                    face,
                    colour: paint.of(block.coat),
                },
                layer: Layer::Opaque,
            });
        }
    } else {
        // Its own plinth reaches as far down as most slopes go.
        if let (Some([x0, z0, x1, z1]), true) = (grounds.foot, high - low > DEEP) {
            instances.push(boxed(
                [cx + x0, low - 0.1, cz + z0],
                [cx + x1, high - DEEP + 0.1, cz + z1],
                VisualKey::Foundation,
                Layer::Opaque,
            ));
        }
        instances.push(Instance {
            center: [cx, high + shape.mesh.rise, cz],
            half: shape.mesh.half,
            turn: 0.0,
            key: VisualKey::Made {
                shape: number,
                paint,
            },
            layer: Layer::Opaque,
        });
    }
    let own = around(&instances[start..]);
    turn(&mut instances[start..], plot);
    out.pickables.push(Pickable {
        bounds: around(&instances[start..]),
        cell,
        lots: Vec::new(),
        parts: start..instances.len(),
    });
    if view.detail == Detail::Far {
        return size[1];
    }

    let first = instances.len();
    instances.push(boxed(
        [own.min[0] - 1.5, 0.01, own.min[2] - 1.5],
        [own.max[0] + 1.5, 0.03, own.max[2] + 1.5],
        VisualKey::ContactShadow,
        Layer::Overlay,
    ));
    turn(&mut instances[first..], plot);
    for e in &grounds.entries {
        way_down(instances, plot, high, e);
    }
    // The lengths of a fence are mostly alike, and follow each other.
    let mut last: Option<(Piece, u16, Arc<Shape>)> = None;
    for s in &grounds.stands {
        if last.as_ref().is_none_or(|(piece, ..)| *piece != s.piece) {
            let number = buildings::piece_shape(s.piece);
            last = Some((s.piece, number, buildings::shape(number)));
        }
        let Some((_, number, ref shape)) = last else {
            continue;
        };
        let mesh = &shape.mesh;
        let [x, z] = plot.place(s.at);
        instances.push(Instance {
            center: [x, terrain::height(x, z) + mesh.rise, z],
            half: mesh.half,
            turn: plot.turn + f32::from(s.quarters) * FRAC_PI_2,
            key: VisualKey::Made {
                shape: number,
                paint,
            },
            layer: Layer::Opaque,
        });
    }
    for (i, mark) in shape.marks.iter().enumerate() {
        furnish(out, plot, (country, cell, i as u32), mark);
    }
    size[1]
}

/// What grows and stands in the yard.
fn furnish(out: &mut Drawing, plot: Plot, (country, cell, i): (Country, Cell, u32), mark: &Mark) {
    let [x, z] = plot.place([mark.at[0], mark.at[2]]);
    let at = [x, terrain::height(x, z) + mark.at[1], z];
    let heading = mark.turn + plot.turn;
    match mark.item {
        Item::Car { compact } => {
            let (cx, cz) = cell.coordinates();
            let own = cx.wrapping_mul(0x9e37_79b9)
                ^ cz.wrapping_mul(0x85eb_ca6b)
                ^ i.wrapping_mul(0xc2b2_ae35);
            // Somebody is out.
            if own % 11 < 2 {
                return;
            }
            let back = (own >> 8).is_multiple_of(3);
            let heading = heading + if back { PI } else { 0.0 };
            let park = if compact {
                traffic::parked_compact
            } else {
                traffic::parked
            };
            let [forward, up] = tilt(at, heading);
            out.parked.push(traffic::Driven {
                forward,
                up,
                ..park(country, own, at, heading)
            });
        }
        Item::Tree { height, radius } => {
            let tree = flora::garden_tree(country, at, height, radius);
            out.instances.push(tree);
        }
        Item::Plant(grown) => out.instances.push(grown.stand(at, heading)),
        Item::Person(pose) => out.instances.push(Instance {
            center: at,
            half: [0.4, 1.0, 0.4],
            turn: 0.0,
            key: VisualKey::Person {
                pose,
                turn: (heading / TAU * 256.0).round() as i32 as u8,
            },
            layer: Layer::Opaque,
        }),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::cell_at;

    /// Lots on flat land and on hills, by how far the ground falls across them.
    fn lots() -> Vec<(Plot, f32)> {
        let places = (0..4000_u32).map(|i| {
            let at = [i % 63, i / 63].map(|k| 900.0 + k as f32 * 225.0);
            let plot = Plot {
                at,
                turn: i as f32 * 0.7,
                size: [16.0, 24.0],
            };
            let (low, high) = relief_within(plot, [8.0, 12.0]);
            (plot, high - low)
        });
        let dry = |p: &Plot| terrain::freeboard(p.at[0], p.at[1]) > 1.0;
        places.filter(|(p, fall)| dry(p) && *fall < 4.5).collect()
    }

    #[test]
    fn a_yard_lies_on_the_ground_and_every_door_can_be_reached() {
        let lots = lots();
        assert!(lots.iter().filter(|l| l.1 > 2.0).count() > 100);
        for (i, &(plot, _)) in lots.iter().step_by(7).enumerate() {
            let country = Country::ALL[i % 4];
            let bp = HomeBlueprint {
                country,
                level: 1 + (i / 4 % 3) as u8,
                row: i % 5 == 0,
                size: [16, 24],
                variant: (i / 12 % 4) as u8,
            };
            let shape = buildings::shape(buildings::home_shape(bp));
            let (high, low) = level(plot, &shape.grounds);
            // No higher than the slope under the house asks for, and never buried.
            let [x0, z0, x1, z1] = shape.grounds.foot.unwrap();
            for at in [[x0, z0], [x1, z0], [x0, z1], [x1, z1]] {
                assert!(ground(plot, at) < high + shape.grounds.plinth, "{bp:?}");
            }
            assert!(high >= low - 0.5, "{bp:?} {high} {low}");
            for e in &shape.grounds.entries {
                let mut out = Vec::new();
                way_down(&mut out, plot, high, e);
                // Each step is one a person can take, down to the ground.
                let mut foot = high + e.sill;
                for step in &out {
                    if e.cars {
                        continue;
                    }
                    let top = step.center[1] + step.half[1];
                    assert!((foot - top - RISER).abs() < 1e-3, "{bp:?}");
                    assert!(step.center[1] - step.half[1] < top - 0.29);
                    foot = top;
                }
                let end = e.at[1] + out.len() as f32 * TREAD;
                let room = plot.size[1] * 0.5 - end - 0.3 > TREAD;
                if !e.cars && room {
                    let drop = foot - ground(plot, [e.at[0], end + TREAD]);
                    assert!(drop < RISER * 1.3, "{bp:?} ends {drop} m above the ground");
                }
            }
        }
    }

    #[test]
    fn pieces_and_cars_of_a_house_stand_on_the_ground() {
        let (plot, _) = *lots().iter().find(|l| l.1 > 2.5).unwrap();
        let cell = cell_at(plot.at[0], plot.at[1]).unwrap();
        let view = ChunkView {
            index: cell.chunk_address().0,
            detail: Detail::Near,
            trees: Trees::All,
            grass: false,
            beside: false,
        };
        for country in Country::ALL {
            let mut out = Drawing::default();
            draw(&mut out, plot, cell, (country, 2, 2), view);
            let house = out.pickables[0].parts.clone();
            let slab = |i: &&Instance| i.key == VisualKey::Foundation && i.half[0] > 7.5;
            assert_eq!(out.instances.iter().filter(slab).count(), 0);
            for (k, i) in out.instances.iter().enumerate() {
                let VisualKey::Made { shape, .. } = i.key else {
                    continue;
                };
                if house.contains(&k) {
                    continue;
                }
                let foot = i.center[1] - buildings::shape(shape).mesh.rise;
                let land = terrain::height(i.center[0], i.center[2]);
                assert!((foot - land).abs() < 1e-3);
            }
            for car in &out.parked {
                let [x, y, z] = car.position;
                assert!((y - terrain::height(x, z)).abs() < 0.1);
                assert!(car.up[1] > 0.8 && car.forward[1].abs() > 1e-4);
            }
        }
    }
}
