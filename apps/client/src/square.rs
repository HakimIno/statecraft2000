//! The middle of a town that its governor founded: the town hall, which gains
//! a storey with every goal, and the paved square around it with its trees and
//! benches. Presentation only.
use crate::{
    companies::{Look, Paint},
    grounds,
    models::{Catalog, Country, Model},
    roads::Plot,
    scene::{self, Aabb, ChunkView, Detail, Drawing, Layer, Pickable, VisualKey},
};
use game_core::grid::{CELL_METRES, Cell};
use simulation::Snapshot;
use std::f32::consts::FRAC_PI_2;

const LOT: f32 = CELL_METRES as f32;
/// How deep what stands on the square reaches into the ground.
const SUNK: f32 = 0.3;
/// Ground that rises more than this under something needs a plinth.
const UNEVEN: f32 = 0.5;
/// Lots around the hall.
const LOTS: [(i32, i32); 8] = [
    (0, -1),
    (-1, -1),
    (1, -1),
    (-1, 0),
    (1, 0),
    (-1, 1),
    (1, 1),
    (0, 1),
];

/// The state of one nation's square that its look depends on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Square {
    /// The town hall.
    at: Cell,
    country: Country,
    /// Goals reached, each a storey of the hall.
    goals: u8,
}

/// A cell and its middle, `dx` and `dz` cells away from the hall.
fn lot(at: Cell, (dx, dz): (i32, i32)) -> (Cell, [f32; 2]) {
    let (x, z) = at.coordinates();
    let to = |v: u32, d: i32| v.checked_add_signed(d).expect("the square is on the map");
    let cell = Cell::new(to(x, dx), to(z, dz)).expect("the square is on the map");
    let middle = |v: u32| (v as f32 + 0.5) * LOT;
    let (x, z) = cell.coordinates();
    (cell, [middle(x), middle(z)])
}

impl Square {
    /// The squares that reach into a chunk.
    pub fn of(snapshot: &Snapshot, chunk: usize) -> Vec<Self> {
        let own = snapshot.nations().iter().filter_map(|&id| {
            let n = snapshot.nation(id)?;
            let at = n.founded?.at;
            let near = scene::neighbours(at, 1).any(|c| c.chunk_address().0 == chunk);
            near.then(|| Self {
                at,
                country: Country::of(id),
                goals: n.milestones.len() as u8,
            })
        });
        own.collect()
    }

    /// What of it lies in the chunk.
    pub fn draw(&self, out: &mut Drawing, catalog: Option<&Catalog>, view: ChunkView) {
        let here = |cell: Cell| cell.chunk_address().0 == view.index;
        let (hall, at) = lot(self.at, (0, 0));
        if here(hall) {
            pave(out, at, [0; 2]);
            self.hall(out, catalog, at, view);
        }
        for step in LOTS {
            let (cell, at) = lot(self.at, step);
            if !here(cell) {
                continue;
            }
            pave(out, at, [step.0, step.1]);
            let Some(catalog) = catalog else { continue };
            let place = (self.country, view);
            // The lamps of a corner keep clear of the bend of the street, and
            // the way between the beds leads to the hall.
            let (model, turn) = match step {
                (dx, dz) if dx * dz > 0 => (Model::SquareCorner, 0.0),
                (dx, dz) if dx * dz < 0 => (Model::SquareCorner, FRAC_PI_2),
                (0, _) => (Model::SquareSide, 0.0),
                _ => (Model::SquareSide, FRAC_PI_2),
            };
            let plot = Plot::pad(at, turn);
            grounds::stand(out, catalog, model, plot, level(plot, 5.0, SUNK), place);
        }
    }

    fn hall(&self, out: &mut Drawing, catalog: Option<&Catalog>, at: [f32; 2], view: ChunkView) {
        let plot = Plot::pad(at, 0.0);
        let near = view.detail == Detail::Near;
        let start = out.instances.len();
        match catalog {
            Some(catalog) => {
                scene::building(
                    &mut out.instances,
                    catalog,
                    hall(self.country, self.goals),
                    at,
                    near,
                );
            }
            None => out.instances.push(scene::boxed(
                [at[0] - 6.0, 0.0, at[1] - 5.0],
                [at[0] + 6.0, 8.0 + 3.5 * f32::from(self.goals), at[1] + 5.0],
                VisualKey::Workplace,
                Layer::Opaque,
            )),
        }
        scene::settle(&mut out.instances[start..], plot);
        let bounds = out.instances[start..].iter().map(Aabb::of);
        out.pickables.push(Pickable {
            bounds: bounds.reduce(Aabb::union).expect("a hall has parts"),
            cell: self.at,
            lots: Vec::new(),
            parts: start..out.instances.len(),
        });
    }
}

/// The town hall of a country with so many goals reached.
pub fn hall(country: Country, goals: u8) -> Look {
    Look {
        model: match country {
            Country::China => Model::ChinaTownHall,
            Country::Japan => Model::JapanTownHall,
            Country::Korea => Model::KoreaTownHall,
            Country::Singapore => Model::SingaporeTownHall,
        },
        floors: goals,
        first: 0,
        paint: Paint::default(),
        company: "",
    }
}

/// Stone flags on one lot. The street is drawn over those that run on from
/// the sides up to its middle. It bends round the corners, so those keep to
/// their lots.
fn pave(out: &mut Drawing, [x, z]: [f32; 2], [dx, dz]: [i32; 2]) {
    /// How far a side runs on into the street, and along it.
    const OUT: f32 = 7.0;
    const ALONG: f32 = 9.0;
    let half = LOT / 2.0;
    let mut flags = |low: [f32; 2], high: [f32; 2]| {
        out.instances.push(scene::boxed(
            [x + low[0], 0.0, z + low[1]],
            [x + high[0], 0.02, z + high[1]],
            VisualKey::Paving,
            Layer::Overlay,
        ));
    };
    flags([-half; 2], [half; 2]);
    let (from, to) = (half, half + OUT);
    let long = half + ALONG;
    match [dx, dz] {
        [0, 1] => flags([-long, from], [long, to]),
        [0, -1] => flags([-long, -to], [long, -from]),
        [1, 0] => flags([from, -long], [to, long]),
        [-1, 0] => flags([-to, -long], [-from, long]),
        _ => {}
    }
}

/// The ground that something up to `half` metres around its middle stands on.
/// It reaches `sunk` metres into it, which hides what is left uneven.
fn level(plot: Plot, half: f32, sunk: f32) -> (f32, f32) {
    let (low, high) = scene::relief_within(plot, [half; 2]);
    if high - low > UNEVEN {
        return (low, high - sunk);
    }
    let middle = (low + high) / 2.0 - sunk;
    (middle, middle)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        camera::Camera,
        models::CATALOG,
        scene::{Instance, Trees, ViewParams},
        terrain,
    };
    use game_core::commands::{ActorId, Command, Request};
    use simulation::Simulation;

    /// Everything that is drawn of a square, chunk by chunk.
    fn drawn(square: Square) -> Drawing {
        let catalog = CATALOG.as_ref().expect("the models load");
        let mut chunks: Vec<usize> = scene::neighbours(square.at, 1)
            .map(|c| c.chunk_address().0)
            .collect();
        chunks.sort_unstable();
        chunks.dedup();
        let mut out = Drawing::default();
        for index in chunks {
            let view = ChunkView {
                index,
                detail: Detail::Near,
                trees: Trees::All,
            };
            square.draw(&mut out, Some(catalog), view);
        }
        out
    }

    fn square(country: Country, goals: u8) -> Square {
        // Its lots lie in more than one chunk.
        let at = Cell::new(100, 96).unwrap();
        Square { at, country, goals }
    }

    fn count(drawn: &Drawing, of: &[Model]) -> usize {
        let own = |i: &&Instance| matches!(i.key, VisualKey::Building { model, piece: 0, .. } if of.contains(&model));
        drawn.instances.iter().filter(own).count()
    }

    #[test]
    fn trees_and_benches_fill_the_square_and_keep_off_the_street() {
        for country in Country::ALL {
            let square = square(country, 0);
            let all = drawn(square);
            assert_eq!(count(&all, &[Model::SquareCorner]), 4);
            assert_eq!(count(&all, &[Model::SquareSide]), 4);
            let ([x, z], half) = (lot(square.at, (0, 0)).1, 1.5 * LOT);
            for i in &all.instances {
                if matches!(i.key, VisualKey::Paving) {
                    continue;
                }
                let away = (i.center[0] - x).abs().max((i.center[2] - z).abs());
                assert!(away < half, "{i:?}");
            }
        }
    }

    #[test]
    fn the_town_hall_gains_a_storey_with_every_goal() {
        for country in Country::ALL {
            let top = |goals| {
                let all = drawn(square(country, goals));
                let [hall] = &all.pickables[..] else {
                    panic!("one hall to click");
                };
                hall.bounds.max[1]
            };
            for goals in 1..=6 {
                let more = top(goals) - top(goals - 1);
                assert!((2.0..6.0).contains(&more), "{country:?} {goals}: {more} m");
            }
        }
    }

    #[test]
    fn a_square_belongs_to_a_town_that_was_founded() {
        let mut sim = Simulation::from_toml(simulation::NEW_CITY_SCENARIO, None).unwrap();
        let nation = sim.snapshot().nations()[0];
        let at = Cell::new(100, 96).unwrap();
        let chunk = at.chunk_address().0;
        assert_eq!(Square::of(&sim.snapshot(), chunk), []);
        let governor = sim.snapshot().nation(nation).unwrap().governor.unwrap();
        let request = Request {
            sequence: sim.next_sequence(ActorId(governor)).unwrap(),
            execute_at: sim.snapshot().tick().next().unwrap(),
            command: Command::FoundTown { nation, at },
        };
        sim.submit(ActorId(governor), request).unwrap();
        sim.step().unwrap();
        let snapshot = sim.snapshot();
        assert_eq!(Square::of(&snapshot, chunk), [square(Country::China, 0)]);
        // The hall is what a click on it selects.
        let [x, z] = lot(at, (0, 0)).1;
        let camera = Camera::new(terrain::point(x, z), 60.0, 1600, 900);
        let params = ViewParams::from_camera(&camera);
        let mut land = crate::land::LandCache::default();
        let scene = scene::build(&snapshot, &mut land, &params, None);
        assert!(scene.pickables.iter().any(|p| p.cell == at));
    }
}
