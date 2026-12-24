//! What lies on a lot beside its building: a garden behind a house, a court
//! between flats, cars behind a shop. Presentation only.
use crate::{
    buildings, flora, grounds,
    models::{Catalog, Country, Model},
    roads::{Plot, Roads},
    scene::{self, ChunkView, Drawing, Trees},
    terrain,
};
use simulation::{Structure, StructureState};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Kind {
    House,
    Flats,
    /// Offices, shops and works.
    Work,
}

pub struct Yard {
    lot: Plot,
    /// Metres from the front of the lot that the building takes.
    used: f32,
    kind: Kind,
    /// The building fills the width of the lot.
    wide: bool,
    country: Country,
}

/// Steeper ground keeps its trees.
const STEEPEST: f32 = 1.6;

impl Yard {
    /// Behind a building at the road which is `used` metres deep.
    pub fn of(s: &Structure, lot: Plot, used: f32, lawn: bool) -> Self {
        let work = matches!(
            s.state,
            StructureState::Firm { .. } | StructureState::Workplace { .. }
        );
        Self {
            lot,
            used,
            kind: match (work, lawn) {
                (true, _) => Kind::Work,
                (_, true) => Kind::House,
                _ => Kind::Flats,
            },
            wide: work,
            country: Country::of(s.owner),
        }
    }

    /// Behind a large building that has a lot of its own.
    pub fn behind(site: &buildings::Placed) -> Option<Self> {
        let lot = site.lot?;
        Some(Self {
            lot,
            used: site.ground.size[1] + 1.4,
            kind: if site.blueprint.form.homes() {
                Kind::Flats
            } else {
                Kind::Work
            },
            wide: true,
            country: site.blueprint.country,
        })
    }

    /// What may fill sixteen metres of it. `None` leaves them to the trees.
    fn models(&self) -> &'static [Option<Model>] {
        use Model::*;
        match self.kind {
            Kind::House => &[Some(CourtGarden), None, Some(Allotments), None],
            Kind::Flats => &[Some(CourtGarden), Some(Playground), None, Some(CarPark)],
            Kind::Work => &[Some(CarPark), Some(CarPark), None],
        }
    }

    pub fn draw(&self, catalog: &Catalog, view: ChunkView, roads: &Roads, out: &mut Drawing) {
        let [w, d] = self.lot.size;
        let left = d - self.used;
        let all = view.trees == Trees::All;
        let mut tree = |x: f32, z: f32, seed: u32| {
            let [x, z] = self.lot.place([x, z]);
            let height = 4.2 + (seed >> 8 & 255) as f32 / 90.0;
            if roads.free(x, z, 1.0) {
                let at = terrain::point(x, z);
                let own = flora::garden_tree(self.country, at, height, 2.6);
                out.instances.push(own);
            }
        };
        // Whole numbers of metres tell the places of a lot apart.
        let seed = |k: u32| flora::hash([self.lot.at[0], k as f32, self.lot.at[1]]) ^ (k * 0x9e37);
        if !self.wide && w > 20.0 && all {
            for (k, side) in [-1.0, 1.0].into_iter().enumerate() {
                let own = seed(k as u32);
                let z = d / 2.0 - 3.0 - (own & 7) as f32;
                tree(side * (w / 2.0 - 2.2), z, own);
            }
        }
        if left < 13.0 {
            let count = if left < 4.0 { 0.0 } else { (w / 7.5).floor() };
            for k in (0..count as u32).filter(|k| all || k % 2 == 0) {
                let own = seed(10 + k);
                if own % 5 > 0 {
                    let x = (k as f32 + 0.5) / count * w - w / 2.0 + (own >> 4 & 3) as f32 * 0.5;
                    tree(x, left / 2.0 - d / 2.0, own);
                }
            }
            return;
        }
        let (columns, rows) = (
            (w / Plot::PAD).floor() as u32,
            (left / Plot::PAD + 0.2).floor() as u32,
        );
        let mut courts = Vec::new();
        for row in 0..rows {
            for column in 0..columns {
                let x = (column as f32 + 0.5) / columns as f32 * w - w / 2.0;
                let z = (row as f32 + 0.5) / rows as f32 * left - d / 2.0;
                let own = seed(30 + 8 * row + column);
                let pad = Plot::pad(self.lot.place([x, z]), self.lot.turn);
                let models = self.models();
                let model = models[own as usize % models.len()];
                let relief = scene::relief(pad);
                match model {
                    Some(model) if relief.1 - relief.0 < STEEPEST => {
                        courts.push((model, pad, relief));
                    }
                    _ => {
                        for (k, dx) in [-4.0, 4.0].into_iter().enumerate() {
                            if all || k == 0 {
                                tree(x + dx, z - 3.0 * dx.signum(), own.rotate_left(9 * k as u32));
                            }
                        }
                    }
                }
            }
        }
        for (model, pad, relief) in courts {
            grounds::stand(out, catalog, model, pad, relief, (self.country, view));
        }
    }
}
