//! What the ground is besides how it looks: whose it is and how far the border
//! runs, where woods grow, and how much of what the player asks for lies in it.
//! The ground shader draws all of it from one number for each cell.
//!
//! Borders and nature stay as they are for a whole game, so this is worked out
//! once, when a picture first needs it.
use crate::terrain;
use game_core::{
    NationId,
    grid::{CELL_METRES, CELLS_PER_SIDE, Cell},
};
use simulation::{RESOURCES, Snapshot, Wealth, distances};
use std::sync::{Arc, OnceLock};

const SIDE: usize = CELLS_PER_SIDE as usize;

/// What the player looks at the map for.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum MapLayer {
    /// What homes would be worth.
    LandValue,
    /// Whose land it is.
    #[default]
    Countries,
    /// How high it lies.
    Height,
    /// What the ground holds.
    Wealth(Wealth),
}

impl MapLayer {
    /// As captures ask for it. Minerals go by their key in the registry.
    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "land_value" => Self::LandValue,
            "countries" => Self::Countries,
            "height" => Self::Height,
            "forest" => Self::Wealth(Wealth::Forest),
            "soil" => Self::Wealth(Wealth::Soil),
            "fresh_water" => Self::Wealth(Wealth::FreshWater),
            "fish" => Self::Wealth(Wealth::Fish),
            key => Self::Wealth(Wealth::Deposit(RESOURCES.named(key)?.id)),
        })
    }
}

/// What the map tells about one country.
#[derive(Clone, Debug, PartialEq)]
pub struct Country {
    pub nation: NationId,
    /// Dry land in hundredths of a square kilometre.
    pub land: u32,
    /// A place far from its borders and shores, in metres.
    pub middle: [f32; 2],
    /// What it has more of than its size would give it, the most first.
    pub rich: Vec<Wealth>,
    /// What it has nothing of worth the name.
    pub lacks: Vec<Wealth>,
}

pub struct Atlas {
    view: Snapshot,
    base: OnceLock<Base>,
}

struct Base {
    /// The numbers of the cells without a layer.
    facts: Vec<u32>,
    countries: Vec<Country>,
}

/// The atlas that a scene is drawn with, and what it shows of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Chart {
    pub atlas: Arc<Atlas>,
    pub layer: Option<MapLayer>,
    /// Lines join places of one height, while the player looks where to build.
    pub lines: bool,
}

impl PartialEq for Atlas {
    /// Everything follows from the land.
    fn eq(&self, other: &Self) -> bool {
        self.view.same_land(&other.view)
    }
}

impl std::fmt::Debug for Atlas {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Atlas")
    }
}

impl Atlas {
    pub fn new(view: &Snapshot) -> Arc<Self> {
        Arc::new(Self {
            view: view.clone(),
            base: OnceLock::new(),
        })
    }

    fn base(&self) -> &Base {
        self.base.get_or_init(|| Base::of(&self.view))
    }

    pub fn countries(&self) -> &[Country] {
        &self.base().countries
    }

    /// Everything that the map holds, in the order in which it is offered.
    pub fn wealth(&self) -> impl Iterator<Item = Wealth> {
        self.view.nature().wealth()
    }

    /// What part of all that there is lies in each country, in millionths.
    pub fn shares(&self, wealth: Wealth) -> Vec<u32> {
        self.view.nature().shares(wealth)
    }

    /// A number for every cell, row by row, as `fact_at` in `boxes.wgsl` reads
    /// it: from the lowest bit eight for woods, eight for the layer, twelve for the
    /// way to the border in quarters of a metre and four for the owner.
    pub fn facts(&self, layer: Option<MapLayer>) -> Vec<u32> {
        let mut facts = self.base().facts.clone();
        if let Some(MapLayer::Wealth(wealth)) = layer {
            // A click waits for this, so several rows are worked out at a time.
            const AT_ONCE: usize = 8;
            let nature = self.view.nature();
            let part = SIDE.div_ceil(AT_ONCE) * SIDE;
            std::thread::scope(|scope| {
                for (k, rows) in facts.chunks_mut(part).enumerate() {
                    scope.spawn(move || {
                        for (i, fact) in rows.iter_mut().enumerate() {
                            let much = nature.smooth(wealth, middle(k * part + i));
                            *fact |= byte(much) << 8;
                        }
                    });
                }
            });
        }
        facts
    }
}

/// The middle of a cell, counted in cells.
fn middle(i: usize) -> [f32; 2] {
    [i % SIDE, i / SIDE].map(|v| v as f32 + 0.5)
}

fn byte(share: f32) -> u32 {
    (share.clamp(0.0, 1.0) * 255.0).round() as u32
}

/// The cells beside one, without those off the map.
fn beside(i: usize) -> impl Iterator<Item = usize> {
    let (x, z) = (i % SIDE, i / SIDE);
    [
        (x > 0).then(|| i - 1),
        (x + 1 < SIDE).then(|| i + 1),
        (z > 0).then(|| i - SIDE),
        (z + 1 < SIDE).then(|| i + SIDE),
    ]
    .into_iter()
    .flatten()
}

impl Base {
    fn of(view: &Snapshot) -> Self {
        let (map, ids) = (view.map(), view.nations());
        let cell = |i: usize| Cell::new((i % SIDE) as u32, (i / SIDE) as u32).expect("on the map");
        let owners: Vec<u8> = (0..SIDE * SIDE)
            .map(|i| {
                let own = map.land(cell(i)).owner;
                ids.iter().position(|&id| id == own).unwrap_or(0) as u8
            })
            .collect();
        let countries = countries(view, &owners);
        let (owners, far) = smooth_borders(owners);
        let nature = view.nature();
        let facts = (0..SIDE * SIDE)
            .map(|i| {
                let metres = far[i] * CELL_METRES as f32;
                let steps = (metres * 4.0).round().min(4095.0) as u32;
                byte(nature.smooth(Wealth::Forest, middle(i)))
                    | steps << 16
                    | u32::from(owners[i]) << 28
            })
            .collect();
        Self { facts, countries }
    }
}

/// How many cells it is from the middle of each cell to the border. The border
/// follows the edges of cells. Here it is evened out to a line that a map would
/// show, so a few cells beside it change hands. The rules keep the edges.
fn smooth_borders(mut owners: Vec<u8>) -> (Vec<u8>, Vec<f32>) {
    /// Cells from the border within which it is evened out, how far each looks
    /// around itself, and how often.
    const NEAR: f32 = 7.0;
    const REACH: i32 = 2;
    const ROUNDS: u32 = 5;
    let edge = |i: usize| beside(i).any(|k| owners[k] != owners[i]);
    let far = distances((0..owners.len()).map(edge), SIDE);
    let mut far: Vec<f32> = far.iter().map(|&d| f32::from(d) / 3.0 + 0.5).collect();
    let near: Vec<usize> = (0..far.len()).filter(|&i| far[i] < NEAR).collect();
    for _ in 0..ROUNDS {
        let even = |&i: &usize| {
            let (x, z) = ((i % SIDE) as i32, (i / SIDE) as i32);
            let (mut sum, mut count, mut other) = (0.0, 0.0, (f32::MAX, owners[i]));
            for dz in -REACH..=REACH {
                for dx in -REACH..=REACH {
                    let (a, b) = (x + dx, z + dz);
                    let inside = 0..SIDE as i32;
                    if !inside.contains(&a) || !inside.contains(&b) {
                        continue;
                    }
                    let k = b as usize * SIDE + a as usize;
                    let own = owners[k] == owners[i];
                    sum += if own { far[k] } else { -far[k] };
                    count += 1.0;
                    let away = (dx * dx + dz * dz) as f32;
                    if !own && away < other.0 {
                        other = (away, owners[k]);
                    }
                }
            }
            let mean = sum / count;
            (mean.abs(), if mean < 0.0 { other.1 } else { owners[i] })
        };
        let next: Vec<(f32, u8)> = near.iter().map(even).collect();
        for (&i, (d, owner)) in near.iter().zip(next) {
            (far[i], owners[i]) = (d, owner);
        }
    }
    (owners, far)
}

/// So many cells in hundredths of a square kilometre.
pub fn hundredths(cells: u32) -> u32 {
    (u64::from(cells) * u64::from(CELL_METRES * CELL_METRES) / 10_000) as u32
}

/// Of each country what it has more of than its size would give it, the most
/// first, and what it has nothing of worth the name. The map need not be in play.
pub fn known(view: &Snapshot) -> Vec<[Vec<Wealth>; 2]> {
    let (map, nature) = (view.map(), view.nature());
    let cells: Vec<f32> = (view.nations().iter())
        .map(|&id| map.counts(id).map_or(0, |c| c.total) as f32)
        .collect();
    let all = cells.iter().sum::<f32>().max(1.0);
    (cells.iter().enumerate())
        .map(|(n, cells)| {
            // What it has of something for each part of the land that it has.
            let size = (cells / all).max(1e-6);
            let mut kinds: Vec<(f32, Wealth)> = (nature.wealth())
                .map(|w| (nature.shares(w)[n] as f32 / 1e6 / size, w))
                .collect();
            let lacks = kinds.iter().filter(|(much, _)| *much < 0.12);
            let lacks = lacks.map(|&(_, w)| w).collect();
            kinds.retain(|(much, _)| *much > 1.1);
            kinds.sort_by(|a, b| b.0.total_cmp(&a.0));
            [kinds.into_iter().map(|(_, w)| w).collect(), lacks]
        })
        .collect()
}

fn countries(view: &Snapshot, owners: &[u8]) -> Vec<Country> {
    let map = view.map();
    let unit = CELL_METRES as f32;
    // Its name goes where the land is widest.
    let shore = |i: usize| {
        let [x, z] = middle(i).map(|v| v * unit);
        terrain::freeboard(x, z) < 0.0 || beside(i).any(|k| owners[k] != owners[i])
    };
    let inland = distances((0..owners.len()).map(shore), SIDE);
    let mut best = [(0, 0); 4];
    for (i, &d) in inland.iter().enumerate() {
        let own = &mut best[usize::from(owners[i])];
        if d > own.0 {
            *own = (d, i);
        }
    }
    (view.nations().iter().zip(known(view)).enumerate())
        .map(|(n, (&nation, [rich, lacks]))| Country {
            nation,
            land: map.counts(nation).map_or(0, |c| hundredths(c.total)),
            middle: middle(best[n].1).map(|v| v * unit),
            rich,
            lacks,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use simulation::Simulation;

    fn atlas() -> Arc<Atlas> {
        let sim = Simulation::from_toml(simulation::NEW_CITY_SCENARIO, None).unwrap();
        Atlas::new(&sim.snapshot())
    }

    #[test]
    fn borders_are_even_lines_that_stay_with_the_rules() {
        let atlas = atlas();
        let map = atlas.view.map();
        let facts = atlas.facts(None);
        let owner = |i: usize| facts[i] >> 28;
        let metres = |i: usize| (facts[i] >> 16 & 0xfff) as f32 / 4.0;
        let mut moved = 0;
        for (i, _) in facts.iter().enumerate() {
            let cell = Cell::new((i % SIDE) as u32, (i / SIDE) as u32).unwrap();
            if map.land(cell).owner.get() != owner(i) + 1 {
                moved += 1;
                // Only cells right at the border change hands in the picture.
                assert!(metres(i) < 40.0, "{cell:?} lies {} m away", metres(i));
            }
            // It is near a border exactly where a neighbour is.
            if beside(i).any(|k| owner(k) != owner(i)) {
                assert!(metres(i) < 24.0, "{cell:?} {}", metres(i));
            }
        }
        assert!(moved < 2_500, "{moved} cells changed hands");
        // The north-west corner is far from everyone else.
        assert_eq!((owner(0), facts[0] >> 16 & 0xfff), (0, 4095));
    }

    #[test]
    fn a_layer_adds_what_it_shows_and_nothing_else() {
        let atlas = atlas();
        let plain = atlas.facts(None);
        assert_eq!(atlas.facts(Some(MapLayer::Countries)), plain);
        let fish = atlas.facts(Some(MapLayer::Wealth(Wealth::Fish)));
        assert!(plain.iter().all(|f| f >> 8 & 0xff == 0));
        assert!(fish.iter().any(|f| f >> 8 & 0xff > 200));
        assert!(fish.iter().zip(&plain).all(|(a, b)| a & !0xff00 == *b));
    }

    #[test]
    fn countries_differ_in_size_and_in_what_they_have() {
        let atlas = atlas();
        let own = atlas.countries();
        let land: Vec<u32> = own.iter().map(|c| c.land).collect();
        assert_eq!(land, [4_384, 2_684, 2_165, 463], "as ADR 0064 has them");
        for c in own {
            let [x, z] = c.middle;
            let cell = crate::scene::cell_at(x, z).unwrap();
            assert_eq!(atlas.view.map().land(cell).owner, c.nation);
            assert!(terrain::freeboard(x, z) > 0.0, "its name lies on land");
            assert!(c.rich.iter().all(|w| !c.lacks.contains(w)));
        }
        // The city island has no hills, so it has no mines, but it has the sea
        // and good soil.
        assert_eq!(own[3].lacks.len(), 3);
        assert!(own[3].rich.contains(&Wealth::Fish), "{:?}", own[3].rich);
        assert!(own[0].lacks.is_empty(), "the mainland has something of all");
    }
}
