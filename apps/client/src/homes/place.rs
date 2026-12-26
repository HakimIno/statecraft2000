//! Puts a house and its yard on the land. The house stands level, no higher than
//! its door and the slope below it ask for. All else lies on the ground as it is.
use super::{
    HomeBlueprint,
    ground::{AHEAD, Border, Entry, Grounds, Piece, Stand, Way},
    kit::{DEEP, INSIDE, RISER, TREAD},
    paint_of,
    style::grade,
};
use crate::{
    bridgework,
    buildings::{self, Shape},
    camera::{Vec3, cross, normalize, sub},
    city, flora,
    models::{Country, Item, Mark, Part},
    paving::{Garden, Paving, Wear},
    roads::Plot,
    scene::{
        ChunkView, Detail, Drawing, Face, Instance, Layer, Pickable, Trees, VisualKey, around,
        boxed, contact, drape, flat, pieces, relief_within, turn,
    },
    terrain, traffic,
};
use game_core::grid::Cell;
use std::{
    f32::consts::{PI, TAU},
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

/// The ground of its lot: a lawn that its people keep as far as the garden goes, with beds
/// along its walls, and before it the verge as everywhere.
fn turf(out: &mut Vec<Instance>, home: &Home) {
    let (lot, bp) = (&home.lot, &home.blueprint);
    let d = lot.size[1] * 0.5;
    let front = d - AHEAD;
    let verge = lot.part([0.0, 1.0], [front, d + 7.0]);
    drape(out, &verge, [0.0, 0.012], VisualKey::Lawn);
    let garden = lot.part([0.0, 1.0], [-d, front]);
    let care = grade(bp.level);
    let (_, around) = bp.wall();
    let own = Garden {
        care,
        along: bp.style.yard.is_multiple_of(2),
        beds: 0,
    };
    for (open, piece) in pieces(&garden) {
        // Only the last pieces reach the wall at the road.
        let [_, ahead] = garden.within(piece.place([0.0, piece.size[1] * 0.5]));
        let last = ahead > garden.size[1] * 0.5 - 0.1;
        let beds = if around {
            open | if last && care > 1 { Garden::FRONT } else { 0 }
        } else {
            open & Paving::BEHIND
        };
        let key = VisualKey::Garden(Garden { beds, ..own });
        out.push(flat(&piece, [0.0, 0.012], key));
    }
}

/// Metres that the strip along the walls of a house is wide.
const FOOTING: f32 = 0.55;

/// The strips of stones or concrete along the walls of a house, its wing and its garage.
/// They stay within the garden, and do not lie on each other.
fn footing(out: &mut Vec<Instance>, plot: Plot, feet: &[[f32; 4]], own: Paving) {
    let [w, d] = plot.size.map(|s| s * 0.5 - 0.3);
    let mut laid: Vec<[f32; 4]> = Vec::new();
    for &[x0, z0, x1, z1] in feet {
        let mut strip = [
            (x0 - FOOTING).max(-w),
            (z0 - FOOTING).max(-d),
            (x1 + FOOTING).min(w),
            (z1 + FOOTING).min(d),
        ];
        for &[a, b, c, e] in &laid {
            // How far each side has to move to be clear of the other.
            let moves = [c - strip[0], e - strip[1], strip[2] - a, strip[3] - b];
            if moves.iter().all(|&m| m > 0.0) {
                let least = (0..4).min_by(|&i, &k| moves[i].total_cmp(&moves[k]));
                let side = least.unwrap_or(0);
                strip[side] = [c, e, a, b][side];
            }
        }
        let [x0, z0, x1, z1] = strip;
        if x1 > x0 && z1 > z0 {
            let ground = plot.between([x0, z0], [x1, z1]);
            drape(out, &ground, [0.0, 0.02], VisualKey::Paving(own));
            laid.push(strip);
        }
    }
}

/// Steps from an entry down to the ground before it, or a ramp for cars.
fn way_down(out: &mut Vec<Instance>, plot: Plot, high: f32, e: &Entry) {
    let [x, z] = e.at;
    let start = out.len();
    let [cx, cz] = plot.at;
    let half = e.width * 0.5;
    if e.cars {
        // As steep as a car climbs, but it ends on the lot.
        let top = high + e.sill;
        let climb = top - ground(plot, [x, z + 1.0]);
        // A floor that is hardly higher than the drive needs none.
        if climb < 0.09 {
            return;
        }
        let room = (plot.size[1] * 0.5 - z).max(0.6);
        let long = (climb / 0.15).clamp(0.6, room.min(3.2));
        let end = ground(plot, [x, z + long]);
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

/// The rectangle at the road that a house is made for: how far aside its middle lies,
/// and its size. Where a lot narrows behind, the house is one for a shallower lot and
/// has a garden behind it.
fn room(lot: &Plot) -> (f32, [f32; 2]) {
    /// Metres that two squares have at the back of a house at least.
    const WIDE: f32 = 14.0;
    let mut deep = lot.size[1];
    loop {
        // No wall of a house stands farther from the road.
        let [aside, wide] = lot.room((deep * 0.875).min(deep * 0.5 + 10.0));
        if wide >= WIDE || deep <= Plot::PAD {
            return (aside, [wide, deep]);
        }
        deep -= 8.0;
    }
}

/// A house on its lot, as its neighbours have to know it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Home {
    pub cell: Cell,
    pub lot: Plot,
    pub blueprint: HomeBlueprint,
    /// How far aside of the middle of its lot it stands.
    aside: f32,
}

impl Home {
    pub fn new(lot: Plot, cell: Cell, (country, level, slots): (Country, u8, u32)) -> Self {
        let (aside, size) = room(&lot);
        Self {
            cell,
            lot,
            blueprint: HomeBlueprint::pick(country, level, slots, size, cell),
            aside,
        }
    }

    /// The rectangle at the road that the house is made for.
    fn plot(&self) -> Plot {
        let size = self.blueprint.size.map(f32::from);
        let behind = self.lot.size[1] - size[1];
        let at = self.lot.place([self.aside, behind * 0.5]);
        Plot {
            size,
            ..Plot::pad(at, self.lot.turn)
        }
    }

    /// The ground of its drives and paths, from the house to the road and on to the tar.
    pub fn ways(&self) -> Vec<Plot> {
        let plot = self.plot();
        let shape = buildings::shape(buildings::home_shape(self.blueprint));
        let strips = shape.grounds.strips.iter().filter(|s| s.to.is_none());
        let end = plot.size[1] * 0.5 + 7.0;
        strips
            .map(|s| {
                let half = s.width * 0.5;
                plot.between([s.x - half, s.from], [s.x + half, end])
            })
            .collect()
    }

    /// Whether its garden has a wall where another lot touches it at this point.
    fn has_wall_at(&self, p: [f32; 2]) -> bool {
        if !self.lot.covers(p, 0.0) {
            return false;
        }
        let (_, around) = self.blueprint.wall();
        let [x, z] = self.lot.within(p);
        let [east, west] = self.lot.sides(z);
        around || z + self.lot.size[1] * 0.5 < (east - x).min(west + x)
    }

    /// Who builds the wall at a point just outside of its lot: of two neighbours the one
    /// whose cell comes first.
    fn border(&self, next: &[Self], p: [f32; 2]) -> Border {
        let Some(other) = next.iter().find(|n| n.has_wall_at(p)) else {
            return Border::Free;
        };
        if other.cell.coordinates() < self.cell.coordinates() {
            return Border::Theirs;
        }
        Border::Ours((other.blueprint.wall().0 * 100.0).round() as u8)
    }

    /// The lengths and posts of its garden wall, those of its neighbours left out.
    pub fn walls(&self, all: &[Self]) -> Vec<Stand> {
        let shape = buildings::shape(buildings::home_shape(self.blueprint));
        let Some(fence) = &shape.grounds.fence else {
            return Vec::new();
        };
        let plot = self.plot();
        let front = plot.size[1] * 0.5;
        let next: Vec<Self> = all.iter().filter(|n| self.is_near(n)).copied().collect();
        fence.stands(
            [front, self.lot.size[1] - front],
            |z| self.sides(z),
            |p| self.border(&next, plot.place(p)),
        )
    }

    /// How far the lot goes on beside the middle of the house, to the east and west, so
    /// far ahead of it.
    fn sides(&self, z: f32) -> [f32; 2] {
        let behind = self.lot.size[1] - f32::from(self.blueprint.size[1]);
        let [east, west] = self.lot.sides(z + behind * 0.5);
        [east - self.aside, west + self.aside]
    }

    /// Whether two lots may touch.
    fn is_near(&self, other: &Self) -> bool {
        let [x, z] = [0, 1].map(|a| self.lot.at[a] - other.lot.at[a]);
        self.cell != other.cell && x.hypot(z) < self.lot.reach() + other.lot.reach() + 1.0
    }
}

/// A house with its lot, among all others of the quarter. Says how deep the ground is that
/// it takes from the road.
pub fn draw(out: &mut Drawing, home: &Home, all: &[Home], view: ChunkView) -> f32 {
    let &Home {
        cell,
        lot,
        blueprint: bp,
        ..
    } = home;
    let country = bp.country;
    let paint = paint_of(bp, cell);
    let number = buildings::home_shape(bp);
    let shape = buildings::shape(number);
    let plot = home.plot();
    let size = plot.size;
    let [cx, cz] = plot.at;
    let grounds = &shape.grounds;
    let instances = &mut out.instances;
    if view.trees != Trees::None {
        turf(instances, home);
        let (drive, path) = (Paving::drive(country, lot.at), Paving::path(lot.at));
        let yard = grounds.strips.iter().any(|s| s.way == Way::Apron);
        let foot = Paving::foot(country, lot.at);
        footing(instances, plot, &grounds.feet, foot);
        // The yard covers the path, and wheels run over both.
        for way in [Way::Path, Way::Apron, Way::Drive] {
            let own = match way {
                Way::Path => path,
                Way::Apron => drive.worn(Wear::Strip),
                Way::Drive if yard => drive.worn(Wear::Tracks),
                Way::Drive => drive.worn(Wear::Drive),
            };
            for s in grounds.strips.iter().filter(|s| s.way == way) {
                city::paved(instances, plot, s.x, [Some(s.from), s.to], s.width, own);
            }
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
    if grounds.feet.is_empty() {
        let ([x0, _, z0], [x1, _, z1]) = (own.min, own.max);
        instances.push(contact(plot.at, [x0 - cx, z0 - cz, x1 - cx, z1 - cz]));
    }
    for &walls in &grounds.feet {
        instances.push(contact(plot.at, walls));
    }
    turn(&mut instances[first..], plot);
    for e in &grounds.entries {
        way_down(instances, plot, high, e);
    }
    let fence = home.walls(all);
    // The lengths of a fence are mostly alike, and follow each other.
    let mut last: Option<(Piece, u16, Arc<Shape>)> = None;
    for s in grounds.stands.iter().copied().chain(fence) {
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
            turn: plot.turn + s.turn,
            key: VisualKey::Made {
                shape: number,
                paint,
            },
            layer: Layer::Opaque,
        });
    }
    for (i, mark) in shape.marks.iter().enumerate() {
        let mut mark = *mark;
        if let Item::Tree { .. } | Item::Plant(_) = mark.item {
            // The bed at the back lies along the wall of the lot, which may be deeper.
            if mark.at[2] < BED - size[1] * 0.5 {
                mark.at[2] -= lot.size[1] - size[1];
            }
            mark.at[0] = beside(mark.at[0], size[0] * 0.5, home.sides(mark.at[2]));
        }
        furnish(out, (plot, high), (country, cell, i as u32), &mark);
    }
    size[1]
}

/// Metres from the edge of a garden within which plants belong to the bed along it.
const BED: f32 = 1.2;

/// What grows along a side of the garden is as near to it where the lot is wider or
/// narrower than the ground that the house is made for.
fn beside(x: f32, half: f32, [east, west]: [f32; 2]) -> f32 {
    if x > half - BED {
        x + east - half
    } else if x < BED - half {
        x - west + half
    } else {
        x
    }
}

/// What grows and stands in the yard, or in the garage of a house whose level is `high`.
fn furnish(
    out: &mut Drawing,
    (plot, high): (Plot, f32),
    (country, cell, i): (Country, Cell, u32),
    mark: &Mark,
) {
    let [x, z] = plot.place([mark.at[0], mark.at[2]]);
    let inside = mark.piece == INSIDE;
    let floor = if inside { high } else { terrain::height(x, z) };
    let at = [x, floor + mark.at[1], z];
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
            let level = park(country, own, at, heading);
            out.parked.push(if inside {
                level
            } else {
                let [forward, up] = tilt(at, heading);
                traffic::Driven {
                    forward,
                    up,
                    ..level
                }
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
    use crate::{
        homes::{
            ground::{Kind, Look},
            kit::HomeKit,
            style::Style,
        },
        roads,
        scene::cell_at,
    };

    /// Lots on flat land and on hills, by how far the ground falls across them.
    fn lots() -> Vec<(Plot, f32)> {
        let places = (0..4000_u32).map(|i| {
            let at = [i % 63, i / 63].map(|k| 900.0 + k as f32 * 225.0);
            let plot = Plot {
                size: [16.0, 24.0],
                ..Plot::pad(at, i as f32 * 0.7)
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
                level: 1 + (i / 4 % 5) as u8,
                row: i % 7 == 0,
                size: [16, 24],
                style: Style::of(cell_at(plot.at[0], plot.at[1]).unwrap()),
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
    fn a_garden_wall_follows_the_edge_of_a_lot_along_a_bend() {
        let look = |level| Look {
            country: Country::Japan,
            level,
            variant: 0,
        };
        for lot in roads::leaning().iter().map(Plot::from) {
            let d = lot.size[1] * 0.5;
            let mut kit = HomeKit::new(0, look(2));
            kit.fence(1.4, Some(vec![[-2.0, -0.6], [2.0, 5.0]]));
            let fence = kit.grounds.fence.unwrap();
            let walls = fence.stands([d, d], |z| lot.sides(z), |_| Border::Free);
            let mut sides = [0; 4];
            for wall in &walls {
                let Kind::Wall { long, .. } = wall.piece.kind else {
                    continue;
                };
                let half = f32::from(long) * 0.05 - 0.05;
                let (s, c) = wall.turn.sin_cos();
                for end in [-half, half] {
                    let at = [wall.at[0] + end * c, wall.at[1] - end * s];
                    let p = lot.place(at);
                    // As near to the edge as it stands at the road, and never outside.
                    assert!(
                        lot.covers(p, -0.08) && !lot.covers(p, -0.5),
                        "{lot:?} {at:?}"
                    );
                    let gate = at[1] > d - 0.5 && (2.05..4.95).contains(&at[0]);
                    assert!(!gate, "{at:?} is in the way");
                }
                let [east, west] = lot.sides(wall.at[1]);
                let gaps = [
                    east - wall.at[0],
                    west + wall.at[0],
                    d - wall.at[1],
                    d + wall.at[1],
                ];
                let near = (0..4).min_by(|&a, &b| gaps[a].total_cmp(&gaps[b])).unwrap();
                sides[near] += 1;
            }
            assert!(sides.iter().all(|&n| n > 0), "open on a side: {sides:?}");
        }
    }

    /// Two rows of lots back to back, as along two streets, with all kinds of houses.
    fn quarter() -> Vec<Home> {
        let mut out = Vec::new();
        for i in 0..24_u32 {
            let (column, row) = (i % 12, i / 12);
            let cell = Cell::new(300 + column, 300 + row).unwrap();
            let lot = Plot {
                size: [16.0, 24.0],
                ..Plot::pad(
                    [2000.0 + column as f32 * 16.0, 2000.0 + row as f32 * 24.0],
                    if row == 0 { PI } else { 0.0 },
                )
            };
            let level = 1 + (i * 7 % 5) as u8;
            let own = (Country::ALL[(i % 4) as usize], level, 1 + i % 5);
            out.push(Home::new(lot, cell, own));
        }
        out
    }

    #[test]
    fn gardens_beside_each_other_have_one_wall_between_them() {
        let homes = quarter();
        // Every length of wall as a line on the ground.
        let mut lines: Vec<(Cell, [[f32; 2]; 2])> = Vec::new();
        for home in &homes {
            for s in home.walls(&homes) {
                let Kind::Wall { long, .. } = s.piece.kind else {
                    continue;
                };
                let half = f32::from(long) * 0.05;
                let (sin, cos) = s.turn.sin_cos();
                let end = |by: f32| home.plot().place([s.at[0] + by * cos, s.at[1] - by * sin]);
                lines.push((home.cell, [end(-half), end(half)]));
            }
        }
        let far = |p: [f32; 2], [a, b]: [[f32; 2]; 2]| {
            let way = [b[0] - a[0], b[1] - a[1]];
            let long = way[0] * way[0] + way[1] * way[1];
            let t = ((p[0] - a[0]) * way[0] + (p[1] - a[1]) * way[1]) / long;
            let t = t.clamp(0.0, 1.0);
            (p[0] - a[0] - way[0] * t).hypot(p[1] - a[1] - way[1] * t)
        };
        let mut shared = 0;
        for home in &homes {
            for other in homes.iter().filter(|o| home.is_near(o)) {
                // Points along all edges of a lot, short of its corners.
                for step in 0..200 {
                    let t = step as f32 / 200.0 * 80.0;
                    let edge = match t {
                        t if t < 24.0 => [8.0, t - 12.0],
                        t if t < 48.0 => [-8.0, t - 36.0],
                        t => [(t - 64.0).clamp(-8.0, 8.0), -12.0],
                    };
                    let [x, z] = edge;
                    let corner = x.abs().min(z.abs() - 4.0) > 7.0 || z > 10.5;
                    let out = [
                        x + if x.abs() == 8.0 {
                            x.signum() * 0.4
                        } else {
                            0.0
                        },
                        z - if z == -12.0 { 0.4 } else { 0.0 },
                    ];
                    let (p, out) = (home.lot.place(edge), home.lot.place(out));
                    let inside = home.lot.place([x * 0.95, z * 0.967]);
                    if corner || !other.has_wall_at(out) || !home.has_wall_at(inside) {
                        continue;
                    }
                    shared += 1;
                    let near: std::collections::BTreeSet<_> = lines
                        .iter()
                        .filter(|(_, line)| far(p, *line) < 0.6)
                        .map(|(cell, _)| cell.coordinates())
                        .collect();
                    assert_eq!(near.len(), 1, "{edge:?} of {home:?} beside {other:?}");
                }
            }
        }
        assert!(shared > 1000, "{shared}");
    }

    #[test]
    fn a_kept_lawn_fills_the_garden_and_beds_lie_along_its_walls() {
        for (i, &(lot, _)) in lots().iter().step_by(11).enumerate() {
            let level = 1 + (i / 4 % 5) as u8;
            let (row, size) = match i % 3 {
                0 => (true, [16, 24]),
                1 => (false, [8, 24]),
                _ => (false, [16, 24]),
            };
            let cell = cell_at(lot.at[0], lot.at[1]).unwrap();
            let blueprint = HomeBlueprint {
                country: Country::ALL[i % 4],
                level,
                row,
                size,
                style: Style::of(cell),
            };
            let lot = Plot {
                size: size.map(f32::from),
                ..lot
            };
            let home = Home {
                cell,
                lot,
                blueprint,
                aside: 0.0,
            };
            let mut out = Vec::new();
            turf(&mut out, &home);
            let (mut area, mut beds) = (0.0, 0);
            for piece in &out {
                let [_, z] = lot.within([piece.center[0], piece.center[2]]);
                let inside = z < lot.size[1] * 0.5 - AHEAD;
                match piece.key.upright() {
                    VisualKey::Garden(own) => {
                        assert!(inside, "{blueprint:?} kept outside of the wall");
                        assert_eq!(own.care, grade(level));
                        area += piece.half[0] * piece.half[2] * 4.0;
                        beds |= own.beds;
                    }
                    key => assert!(key == VisualKey::Lawn && !inside, "{key:?}"),
                }
            }
            let whole = lot.size[0] * (lot.size[1] - AHEAD);
            assert!((area - whole).abs() < whole * 0.01, "{area} of {whole}");
            // Without a wall around it there is one bed, at the back.
            let sides = Paving::EAST | Paving::WEST | Paving::BEHIND;
            let around = match (blueprint.wall().1, level) {
                (false, _) => Paving::BEHIND,
                (true, 1 | 2) if grade(level) == 1 => sides,
                _ => sides | Garden::FRONT,
            };
            assert_eq!(beds, around, "{blueprint:?}");
        }
    }

    #[test]
    fn a_house_stands_between_the_sides_of_its_lot() {
        for (i, lot) in roads::leaning().iter().map(Plot::from).enumerate() {
            for (tier, slots) in [(1, 1), (2, 2), (3, 2), (2, 5)] {
                let cell = Cell::new(300 + i as u32, 300).unwrap();
                let (aside, size) = room(&lot);
                let bp = HomeBlueprint::pick(Country::ALL[i % 4], tier, slots, size, cell);
                let shape = buildings::shape(buildings::home_shape(bp));
                let ahead = (lot.size[1] - f32::from(bp.size[1])) * 0.5;
                for block in shape.mesh.far.iter().filter(|b| b.part == Part::Wall) {
                    for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                        let x = aside + block.center[0] + a * block.half[0];
                        let z = ahead + block.center[2] + b * block.half[2];
                        assert!(lot.covers(lot.place([x, z]), 0.0), "{lot:?} {bp:?}");
                    }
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
            let home = Home::new(plot, cell, (country, 2, 2));
            draw(&mut out, &home, &[], view);
            let own = buildings::shape(buildings::home_shape(home.blueprint));
            let (high, _) = level(home.plot(), &own.grounds);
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
                // Level on the floor of the garage, or on the ground before it.
                let inside = car.up[1] > 0.99999;
                let floor = if inside { high } else { terrain::height(x, z) };
                assert!((y - floor).abs() < 0.1, "{country:?} {y} {floor}");
                assert!(inside || (car.up[1] > 0.8 && car.forward[1].abs() > 1e-4));
            }
        }
    }
}
