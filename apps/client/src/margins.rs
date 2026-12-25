//! What stands close around large buildings and on the paved ground between them:
//! hedges along the walls, trees in gratings, rows of bicycles, places to buy a drink
//! and cars that found a gap. Presentation only: all of it goes when something is
//! built there.
use crate::{
    buildings::Placed,
    flora::{self, Grown, Site},
    models::{Catalog, Country, Model, Street},
    plants::Plant,
    roads::{Plot, Roads},
    scene::{Detail, Drawing, Inputs, Trees},
    street, terrain,
    town::Town,
    traffic,
    woods::{Lot, waves},
};
use game_core::grid::{CELL_METRES, CELLS_PER_CHUNK, CHUNK_SIDE, Cell};

/// Metres of a wall that one thing or one row of things has to itself.
const PIECE: f32 = 5.2;

/// The ground that is taken.
struct Ground<'a> {
    roads: &'a Roads,
    sites: &'a [Placed],
    /// Lots with something on them that is no large building, from west to east.
    built: Vec<Plot>,
    /// Metres from the middle of the largest of them to its corner.
    largest: f32,
    taken: Taken,
}

/// What was put down here already, and how much room it has, by squares of the
/// ground. A place asks only its own square and those around it, since no two things
/// need more than the side of one between them.
struct Taken {
    corner: [f32; 2],
    squares: Vec<Vec<([f32; 2], f32)>>,
}

impl Taken {
    const SQUARE: f32 = 5.0;
    /// Squares to a side: a chunk, and the ground around it that its buildings reach.
    const SIDE: usize = 160;

    fn new(chunk: usize) -> Self {
        let unit = CELL_METRES as f32;
        let (x, z) = Cell::from_address(chunk, 0).coordinates();
        let spare = (Self::SIDE as f32 * Self::SQUARE - CHUNK_SIDE as f32 * unit) * 0.5;
        Self {
            corner: [x, z].map(|v| v as f32 * unit - spare),
            squares: vec![Vec::new(); Self::SIDE * Self::SIDE],
        }
    }

    /// The square of a point. Those beyond the edge share the last ones.
    fn square(&self, p: [f32; 2]) -> [usize; 2] {
        [0, 1].map(|a| {
            let own = (p[a] - self.corner[a]) / Self::SQUARE;
            (own.max(0.0) as usize).min(Self::SIDE - 1)
        })
    }

    fn is_free(&self, p: [f32; 2], room: f32) -> bool {
        debug_assert!(room * 2.0 <= Self::SQUARE);
        let [x, z] = self.square(p);
        let near = |v: usize| v.saturating_sub(1)..=(v + 1).min(Self::SIDE - 1);
        let apart = |&(q, own): &([f32; 2], f32)| (q[0] - p[0]).hypot(q[1] - p[1]) > own + room;
        near(z).all(|z| near(x).all(|x| self.squares[z * Self::SIDE + x].iter().all(apart)))
    }

    fn put(&mut self, p: [f32; 2], room: f32) {
        let [x, z] = self.square(p);
        self.squares[z * Self::SIDE + x].push((p, room));
    }
}

impl Ground<'_> {
    /// Whether nothing stands within some metres of a point.
    fn is_free(&self, p: [f32; 2], room: f32) -> bool {
        let reach = self.largest + room;
        let start = self.built.partition_point(|b| b.at[0] < p[0] - reach);
        let mut near = self.built[start..]
            .iter()
            .take_while(|b| b.at[0] <= p[0] + reach);
        self.taken.is_free(p, room)
            && !near.any(|b| b.covers(p, room))
            && !self.sites.iter().any(|s| s.ground.covers(p, room - 0.35))
            && self.roads.free(p[0], p[1], room)
            && terrain::freeboard(p[0], p[1]) > 1.0
    }

    fn take(&mut self, p: [f32; 2], room: f32) -> bool {
        let free = self.is_free(p, room);
        if free {
            self.taken.put(p, room);
        }
        free
    }
}

fn level([x, z]: [f32; 2]) -> [f32; 3] {
    terrain::point(x, z)
}

/// Dress the free ground of a chunk. `lots` tells what uses each of its cells.
pub fn draw(
    from: &Inputs,
    catalog: &Catalog,
    roads: &Roads,
    town: &Town,
    lots: &[Lot; CELLS_PER_CHUNK],
    out: &mut Drawing,
) {
    let view = from.view();
    let sites = from.sites();
    let held = |cell: Cell| sites.iter().any(|s| s.lots.iter().any(|l| l.0 == cell));
    let taken = (0..CELLS_PER_CHUNK).filter(|&i| lots[i] == Lot::Taken);
    let taken = taken.map(|i| Cell::from_address(view.index, i));
    let mut built: Vec<Plot> = taken
        .filter(|&c| !held(c))
        .chain(from.beside().iter().copied())
        .filter_map(|c| roads.plot(c))
        .collect();
    built.sort_unstable_by(|a, b| a.at[0].total_cmp(&b.at[0]));
    let mut ground = Ground {
        roads,
        sites,
        largest: built.iter().map(Plot::reach).fold(0.0, f32::max),
        built,
        taken: Taken::new(view.index),
    };
    for site in sites {
        around(
            site,
            (catalog, view.detail == Detail::Near),
            &mut ground,
            out,
        );
    }
    if view.trees == Trees::All {
        court(view.index, catalog, town, lots, &mut ground, (from, out));
    }
}

/// Along the four walls of a large building.
fn around(
    site: &Placed,
    (catalog, near): (&Catalog, bool),
    ground: &mut Ground,
    out: &mut Drawing,
) {
    let plot = site.ground.plot();
    let [w, d] = plot.size.map(|s| s * 0.5);
    let country = site.blueprint.country;
    let homes = site.blueprint.form.homes();
    // Where each wall begins, the way along it, the way out of it, and its length.
    let walls = [
        ([-w, d], [1.0, 0.0], [0.0, 1.0], 2.0 * w),
        ([w, d], [0.0, -1.0], [1.0, 0.0], 2.0 * d),
        ([w, -d], [-1.0, 0.0], [0.0, -1.0], 2.0 * w),
        ([-w, -d], [0.0, 1.0], [-1.0, 0.0], 2.0 * d),
    ];
    for (k, (from, along, outward, long)) in walls.into_iter().enumerate() {
        let count = (long / PIECE).floor().max(1.0);
        // What faces out of the wall, as the map has it.
        let turn = plot.turn + f32::atan2(outward[0], outward[1]);
        for i in 0..count as u32 {
            let middle = (i as f32 + 0.5) * long / count;
            let at = |aside: f32, away: f32| {
                let own = |a: usize| from[a] + along[a] * (middle + aside) + outward[a] * away;
                plot.place([own(0), own(1)])
            };
            let own = flora::hash([at(0.0, 0.0)[0], (k * 8) as f32, at(0.0, 0.0)[1]]);
            let pick = own >> 5 & 63;
            let street = k == 0;
            if near && !street && pick < 15 && ground.take(at(0.0, 2.3), 2.35) {
                // Parked along the wall, whichever way it came.
                let flip = if own >> 12 & 1 == 0 { 0.5 } else { -0.5 };
                let turn = turn + flip * std::f32::consts::PI;
                let car = traffic::parked(country, own, level(at(0.0, 2.1)), turn);
                out.parked.push(car);
                continue;
            }
            let what = match (street, homes, pick) {
                (true, false, 15..24) | (true, true, 15..20) => Some(Street::Kiosk),
                (true, _, 24..36) | (false, _, 15..21) => Some(Street::Rack),
                _ => None,
            };
            if let (true, Some(what)) = (near, what) {
                let (away, room) = match what {
                    Street::Rack => (1.3, 1.0),
                    _ => (1.2, 0.9),
                };
                let ends = [-1.3, 1.3].map(|a| at(a, away));
                if ends.iter().all(|&p| ground.is_free(p, room)) {
                    for p in ends {
                        ground.taken.put(p, room);
                    }
                    let model = country.street(what);
                    let place = (level(at(0.0, away)), turn);
                    street::stand(&mut out.instances, Some(catalog), model, place, 0);
                    continue;
                }
            }
            // Doors stay open: before shops only a plant here and there.
            let plants = match (street, homes) {
                (true, false) => pick.is_multiple_of(4),
                (true, true) => !pick.is_multiple_of(3),
                _ => !pick.is_multiple_of(5),
            };
            if !plants {
                continue;
            }
            if street && !homes {
                if ground.take(at(0.0, 1.3), 0.55) {
                    let ball = flora::stand(Plant::Boxwood, level(at(0.0, 1.3)), 0.95, 0.52);
                    out.instances.push(ball);
                }
                continue;
            }
            let mut whole = true;
            for aside in [-1.7, 0.0, 1.7] {
                if !ground.is_free(at(aside, 0.95), 0.5) {
                    whole = false;
                    continue;
                }
                let hedge = Grown {
                    plant: Plant::Hedge,
                    height: 0.86,
                    radius: 0.98,
                    petal: None,
                    leaf: None,
                };
                // Its long side runs along the wall.
                out.instances
                    .push(hedge.stand(level(at(aside, 0.95)), turn));
            }
            if whole && own >> 14 & 3 != 0 && ground.take(at(0.0, 2.7), 1.15) {
                let high = 4.6 + (own >> 16 & 15) as f32 * 0.16;
                let tree = flora::garden_tree(country, level(at(0.0, 2.7)), high, 1.9);
                out.instances.push(tree);
            }
        }
    }
}

/// Trees in gratings where the paved ground between towers is wide.
fn court(
    chunk: usize,
    catalog: &Catalog,
    town: &Town,
    lots: &[Lot; CELLS_PER_CHUNK],
    ground: &mut Ground,
    (from, out): (&Inputs, &mut Drawing),
) {
    let Some(country) = from.standing().next().map(|s| Country::of(s.owner)) else {
        return;
    };
    let unit = CELL_METRES as f32;
    for (i, &lot) in lots.iter().enumerate() {
        let cell = Cell::from_address(chunk, i);
        if lot == Lot::Taken || !town.is_paved(cell) {
            continue;
        }
        let (x, z) = cell.coordinates();
        for k in 0..4_u32 {
            let [a, b] = [(x, k & 1), (z, k >> 1)]
                .map(|(v, half)| (v as f32 + 0.25 + 0.5 * half as f32) * unit);
            let own = flora::hash([a, 0.0, b]);
            if own % 5 < 2 || !ground.take([a, b], 1.7) {
                continue;
            }
            let at = level([a, b]);
            let grove = waves(x + 300, z + 700, 14);
            let plant = flora::tree(country, Site::Street, grove, own);
            let high = 5.4 + (own >> 8 & 15) as f32 * 0.12;
            let wide = flora::radius(plant, high).min(high * 0.33);
            out.instances.push(flora::stand(plant, at, high, wide));
            street::stand(
                &mut out.instances,
                Some(catalog),
                Model::TreePit,
                (at, 0.0),
                0,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        camera::Camera,
        land::LandCache,
        models::CATALOG,
        scene::{self, ViewParams, VisualKey},
    };
    use game_core::NationId;
    use simulation::Simulation;

    /// What stands around the towers of each country keeps off the roads and out of
    /// the houses.
    #[test]
    fn free_ground_fills_up_and_nothing_stands_in_the_way() {
        let snapshot = Simulation::from_toml(simulation::TERM_SCENARIO, None)
            .unwrap()
            .snapshot();
        let mut land = LandCache::default();
        for nation in 1..=4 {
            let centre = crate::menu::town(&snapshot, NationId::new(nation).unwrap());
            let (x, z) = centre.coordinates();
            let focus = terrain::point(x as f32 * 16.0, z as f32 * 16.0);
            let camera = Camera::new(focus, 90.0, 1600, 900);
            let params = ViewParams::from_camera(&camera);
            let catalog = CATALOG.as_ref();
            let scene = scene::build_with(&snapshot, &mut land, &params, None, catalog);
            let country = Country::of(NationId::new(nation).unwrap());
            let count = |model| {
                let is = |k: &VisualKey| matches!(k, VisualKey::Building { model: m, .. } if *m == model);
                let own = scene.instances.iter().filter(|i| is(&i.key));
                own.map(|i| [i.center[0], i.center[2]]).collect::<Vec<_>>()
            };
            let pits = count(Model::TreePit);
            let racks = count(country.street(Street::Rack));
            let kiosks = count(country.street(Street::Kiosk));
            assert!(
                pits.len() > 40 && racks.len() > 4 && kiosks.len() > 2,
                "{country:?} {} {} {}",
                pits.len(),
                racks.len(),
                kiosks.len()
            );
            let hedges = scene.instances.iter().filter(|i| {
                matches!(
                    i.key,
                    VisualKey::Plant {
                        plant: Plant::Hedge,
                        ..
                    }
                )
            });
            assert!(hedges.count() > 60, "{country:?}");
            for p in racks.iter().chain(&kiosks) {
                assert!(land.roads.free(p[0], p[1], 0.3), "{country:?} {p:?}");
            }
        }
    }
}
