//! Green areas: squares that the player keeps free of buildings. They get a
//! lawn, trees, and here and there a garden, a playground or a court.
//! Presentation only; what they are worth to the homes nearby is up to the
//! simulation.
use crate::{
    flora, grounds,
    models::{Catalog, Country, Model},
    roads::Plot,
    scene::{self, ChunkView, Drawing, Trees, VisualKey, cell_at},
    terrain, zones,
};
use game_core::{commands::Zone, squares::DEEP};
use simulation::Snapshot;

/// The most metres that ground with something on it may rise.
const STEEPEST: f32 = 1.6;

/// What stands on sixteen metres of a green area. `None` leaves them to trees.
fn choose(country: Country, own: u32) -> Option<Model> {
    use Model::*;
    let garden = match country {
        Country::China => ChinaGarden,
        _ => CourtGarden,
    };
    let order = [
        Some(garden),
        None,
        Some(Playground),
        None,
        Some(garden),
        None,
        Some(BallCourt),
        None,
    ];
    order[own as usize % order.len()]
}

pub fn draw(snapshot: &Snapshot, catalog: Option<&Catalog>, view: ChunkView, out: &mut Drawing) {
    let land = snapshot.land_use();
    // Most chunks have none, and a look at the squares of one costs something.
    let green = |chunk: usize| land.painted(chunk).is_some_and(|p| p.has(Zone::Park));
    if !crate::land::around(view.index).any(green) {
        return;
    }
    let is_park = |at| land.zone_at(at) == Zone::Park;
    for block in zones::blocks_in(snapshot, view.index) {
        for column in (0..block.columns()).step_by(2) {
            for row in (0..DEEP).step_by(2) {
                let each = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(c, r)| (column + c, row + r));
                let own: Vec<Plot> = (each.iter())
                    .filter(|&&(c, r)| c < block.columns() && r < block.deep(c))
                    .filter(|&&(c, r)| is_park(block.middle(c, r)))
                    .map(|&(c, r)| Plot::from(&block.square(c, r)))
                    .collect();
                let Some(first) = own.first() else { continue };
                let sum = |a: usize| own.iter().map(|p| p.at[a]).sum::<f32>();
                let at = [0, 1].map(|a| sum(a) / own.len() as f32);
                if cell_at(at[0], at[1]).is_none_or(|c| c.chunk_address().0 != view.index) {
                    continue;
                }
                let seed = flora::hash([at[0], 0.0, at[1]]);
                let pad = Plot::pad(at, first.turn);
                let country = |at: [f32; 2]| {
                    let cell = cell_at(at[0], at[1]).expect("a square of the map");
                    Country::of(snapshot.map().land(cell).owner)
                };
                let country = country(at);
                let whole = own.len() == 4;
                let relief = scene::relief(pad);
                let level = relief.1 - relief.0 < STEEPEST;
                let model = choose(country, seed).filter(|_| whole && level);
                let lawn = |out: &mut Drawing, p: &Plot| {
                    let half = p.size.map(|s| s / 2.0);
                    let at = (*p, [0.0, 0.012]);
                    let low = half.map(|h| -h);
                    scene::drape(&mut out.instances, at, low, half, VisualKey::Lawn);
                };
                if whole {
                    lawn(out, &pad);
                } else {
                    own.iter().for_each(|p| lawn(out, p));
                }
                if let (Some(model), Some(catalog)) = (model, catalog) {
                    grounds::stand(out, catalog, model, pad, relief, (country, view));
                    continue;
                }
                for (k, p) in own.iter().enumerate() {
                    let own = flora::hash([p.at[0], 1.0, p.at[1]]);
                    // One tree for the four from afar.
                    if own % 100 > 72 || (view.trees != Trees::All && k > 0) {
                        continue;
                    }
                    let part = |n: u32| (own >> n & 255) as f32 / 255.0;
                    let [x, z] = p.place([4.0 * part(8) - 2.0, 4.0 * part(16) - 2.0]);
                    let height = 5.0 + 4.5 * part(3);
                    let tree = flora::garden_tree(country, terrain::point(x, z), height, 3.4);
                    out.instances.push(tree);
                }
            }
        }
    }
}
