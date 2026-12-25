//! What a town does with its empty lots. Automatic court, playground, garden and
//! car-park filling is currently disabled pending custom replacement models;
//! zoned vacant lots beside streets may still show a building plot.
//! Presentation only. The lots stay free, and any filling goes as soon as one
//! is built on, zoned or selected.
use crate::{
    buildings::site::Ground,
    companies::Look,
    flora,
    land::chunk_origin,
    models::{Catalog, Country, Item, Model},
    roads::{Plot, Roads},
    scene::{self, ChunkView, Detail, Drawing, Inputs, Instance, Layer, Trees, VisualKey},
    traffic,
    woods::Lot,
};
use game_core::{
    commands::Zone,
    curve::Point,
    grid::{CELLS_PER_CHUNK, CHUNK_SIDE, Cell, CellUse},
};
use simulation::{Snapshot, Structure, StructureState};

/// The most metres that a filled lot may rise from side to side. Steeper ones
/// keep their trees, since level ground would stand on a wall there.
const STEEPEST: f32 = 1.6;

/// What a structure is to the lots around it: whether people live there, and
/// whether it stands tall.
pub fn part_in_town(s: &Structure) -> (bool, bool) {
    match s.state {
        StructureState::Completed { slots, .. } => (true, slots > 7),
        StructureState::Workplace { jobs } => (false, jobs > 20),
        _ => (false, false),
    }
}

/// Mark town lots of a chunk and place building-plot hoardings on vacant zoned
/// street lots (automatic courts, playgrounds, gardens and car parks are
/// disabled).
pub fn fill(
    snapshot: &Snapshot,
    catalog: Option<&Catalog>,
    roads: &Roads,
    selected: Option<Cell>,
    from: &Inputs,
    out: &mut Drawing,
) -> [Lot; CELLS_PER_CHUNK] {
    let view = from.view();
    let mut lots = [Lot::Open; CELLS_PER_CHUNK];
    for s in from.standing() {
        let (x, z) = place(s.cell.chunk_address().1);
        for (near_x, near_z) in square(x, z, 1) {
            let at = (near_z * CHUNK_SIDE + near_x) as usize;
            lots[at] = Lot::Town;
        }
    }
    for s in from.standing() {
        lots[s.cell.chunk_address().1] = Lot::Taken;
    }
    let Some(catalog) = catalog else {
        return lots;
    };
    let sites = from.sites();
    let (ox, oz) = chunk_origin(view.index);
    let (plan, map) = (snapshot.land_use(), snapshot.map());
    let zoned = |[x, z]: [f32; 2]| {
        let at = Point::new((x * 100.0) as i32, (z * 100.0) as i32);
        plan.zone_at(at) != Zone::Unzoned
    };
    let world = snapshot.world_view();
    for (i, lot) in lots.iter_mut().enumerate() {
        let (x, z) = place(i);
        let (x, z) = (ox + x, oz + z);
        let cell = Cell::new(x, z).expect("visible chunk");
        let land = map.land(cell);
        if *lot != Lot::Town || Some(cell) == selected || !land.buildable {
            continue;
        }
        let street = roads.plot(cell).is_some();
        let country = Country::of(land.owner);
        let model = match plan.at(cell) {
            CellUse::Unzoned => None,
            plan if plan.is_public() => None,
            // A zoned lot by a street waits for a builder. Most stay bare, so
            // the zone still shows.
            _ => (street && (x + 2 * z).is_multiple_of(5)).then_some(Model::BuildingPlot),
        };
        let Some(model) = model else { continue };
        let own = scene::plot(roads, cell);
        // Inside a bend one may be too narrow behind.
        if own.size[0] < Plot::PAD - 1.0 {
            continue;
        }
        let plot = own.front(1);
        // Lots along a bend may have stepped back into the one behind them, and
        // where there is little room a building comes first. Asking who stands
        // on a lot is slow, so only those that are near enough are asked for.
        let taken = roads
            .lots_near(plot.at, plot.reach())
            .filter(|(c, p)| *c != cell && p.meets(&plot))
            .any(|(c, _)| !street || world.parcel(c).occupant.is_some());
        // A large building covers more than its own lots.
        let ground = Ground::of(plot);
        // Behind the houses a road may cross a square of the map.
        let crossed = |[x, z]: [f32; 2]| !roads.free(x, z, 0.0);
        if !street && ground.points(5.0).any(|p| crossed(p) || zoned(p)) {
            continue;
        }
        if taken || sites.iter().any(|s| s.ground.meets(&ground, 0.5)) {
            continue;
        }
        let (low, high) = scene::relief(plot);
        if high - low > STEEPEST {
            continue;
        }
        *lot = Lot::Taken;
        lay(out, catalog, model, plot, (country, view));
    }
    lots
}

fn place(offset: usize) -> (u32, u32) {
    (offset as u32 % CHUNK_SIDE, offset as u32 / CHUNK_SIDE)
}

/// The lots of the chunk up to `reach` away.
fn square(x: u32, z: u32, reach: u32) -> impl Iterator<Item = (u32, u32)> {
    let side = move |a: u32| a.saturating_sub(reach)..=(a + reach).min(CHUNK_SIDE - 1);
    side(z).flat_map(move |z| side(x).map(move |x| (x, z)))
}

/// One filled lot: its ground, its model and what is marked there.
fn lay(
    part: &mut Drawing,
    catalog: &Catalog,
    model: Model,
    plot: Plot,
    place: (Country, ChunkView),
) {
    crate::city::lot(&mut part.instances, plot, model.has_lawn());
    stand(part, catalog, model, plot, scene::relief(plot), place);
}

/// A model on level ground of its own and what is marked on it. The ground is
/// filled up from `low` to `high`, if that is higher.
pub fn stand(
    part: &mut Drawing,
    catalog: &Catalog,
    model: Model,
    plot: Plot,
    (low, high): (f32, f32),
    (country, view): (Country, ChunkView),
) {
    let near = view.detail == Detail::Near;
    let out = &mut part.instances;
    // Its large parts cost little from afar. Farther still the bare ground
    // and two trees stand for it.
    let all = view.trees == Trees::All;
    if near || all {
        let start = out.len();
        scene::building(out, catalog, Look::plain(model), plot.at, true);
        if high <= low {
            let mut at = start..;
            let plinth = at.find(|&i| out[i].key == VisualKey::Foundation);
            out.remove(plinth.expect("a building has a plinth"));
        }
        scene::lift(&mut out[start..], low, high);
        scene::turn(&mut out[start..], plot);
    }
    let mut trees = 0;
    let site = if model.is_harbour() {
        flora::Site::Shore
    } else {
        flora::Site::Town
    };
    for mark in &catalog.design(model).marks {
        let [x, y, z] = mark.at;
        let [x, z] = plot.place([x, z]);
        let at = [x, high + y, z];
        let turn = mark.turn + plot.turn;
        match mark.item {
            Item::Tree { height, radius } => {
                trees += 1;
                if all || trees <= 2 {
                    out.push(flora::tree_for(country, site, at, height, radius));
                }
            }
            Item::Car { compact } if near => {
                let own = (at[0] * 8.0) as u32 ^ ((at[2] * 8.0) as u32) << 16;
                let car = if compact {
                    traffic::parked_compact(country, own, at, turn)
                } else {
                    traffic::parked(country, own, at, turn)
                };
                part.parked.push(car);
            }
            Item::Person(pose) if near => out.push(Instance {
                center: at,
                half: [0.4, 1.0, 0.4],
                turn: 0.0,
                key: VisualKey::Person {
                    pose,
                    turn: (turn / std::f32::consts::TAU * 256.0).round() as i32 as u8,
                },
                layer: Layer::Opaque,
            }),
            _ => {}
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
        scene::{Scene, ViewParams},
        terrain,
    };
    use game_core::NationId;
    use simulation::Simulation;
    use std::collections::BTreeMap;

    /// The filled lots of a scene, and where each lies.
    fn filled(scene: &Scene, roads: &Roads) -> BTreeMap<(u32, u32), (Plot, Model)> {
        let ground = |i: &Instance| match i.key {
            VisualKey::Building { model, .. } if model.is_ground() => {
                let at = [i.center[0], i.center[2]];
                let near = scene::neighbours(scene::cell_at(at[0], at[1])?, 1);
                // Lots step back from a bend, so its middle tells whose it is.
                let (plot, cell) = near
                    .map(|c| (scene::plot(roads, c), c))
                    .find(|(p, _)| p.at == at)
                    .expect("a lot lies where the roads put it");
                assert_eq!(i.turn, plot.turn);
                Some((cell.coordinates(), (plot, model)))
            }
            _ => None,
        };
        scene.instances.iter().filter_map(ground).collect()
    }

    #[test]
    fn empty_lots_do_not_auto_spawn_courts_playgrounds_gardens_or_car_parks() {
        let snapshot = Simulation::from_toml(simulation::TERM_SCENARIO, None)
            .unwrap()
            .snapshot();
        let centre = crate::menu::town(&snapshot, NationId::new(1).unwrap());
        let (x, z) = centre.coordinates();
        let focus = terrain::point(x as f32 * 16.0, z as f32 * 16.0);
        let camera = Camera::new(focus, 90.0, 1600, 900);
        let params = ViewParams::from_camera(&camera);
        let mut land = LandCache::default();
        let catalog = CATALOG.as_ref();
        let scene = scene::build_with(&snapshot, &mut land, &params, None, catalog);
        let lots = filled(&scene, &land.roads);
        for (&(x, z), (_, model)) in &lots {
            let cell = Cell::new(x, z).unwrap();
            let plan = snapshot.land_use().at(cell);
            assert!(!plan.is_paved());
            assert_eq!(
                *model,
                Model::BuildingPlot,
                "unexpected auto-spawned ground {model:?} at {cell:?}"
            );
            assert_ne!(plan, CellUse::Unzoned);
            assert!(scene.pickables.iter().all(|p| p.cell != cell), "{cell:?}");
        }
        // Parked cars remain strictly on built lots, never on auto-spawned car parks or roads.
        let built: Vec<Plot> = scene
            .pickables
            .iter()
            .map(|p| scene::plot(&land.roads, p.cell))
            .collect();
        for car in &scene.parked {
            let [x, _, z] = car.position;
            assert!(
                land.roads.free(x, z, 0.9),
                "parked car on a road at {x} {z}"
            );
            assert!(
                built.iter().any(|p| p.covers([x, z], 0.5)),
                "parked car outside a built lot at ({x}, {z})"
            );
        }
    }
}
