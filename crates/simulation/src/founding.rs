//! Where a nation begins. Its governor founds the town once, on any level and
//! dry ground of its own: a square with the town hall, a street around it and
//! one that leaves on each side. Every later road joins those. See
//! [ADR 0051](../../../docs/adr/0051-the-player-founds-the-town.md).
use crate::{LandValueRules, Simulation, Snapshot};
use game_core::{
    NationId, Tick,
    commands::{Fact, Rejection, RequestId},
    grid::{Area, CELLS_PER_SIDE, Cell, CellUse},
    road::RoadKind,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Cells from the town hall to the edge of the square, and to the street
/// around it.
const SQUARE: u32 = 1;
const RING: u32 = SQUARE + 1;
/// Streets that must reach their full length for a town to have a way to grow.
const FEWEST_EXITS: usize = 2;
/// Cells from the town hall within which the survey looks for open land: 640 m.
const SURVEY: u32 = 40;

const PPM: u64 = 1_000_000;

#[derive(Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FoundingRules {
    /// Length of the street that leaves the square on each side, where the
    /// ground allows it.
    exit_cells: u32,
}

impl FoundingRules {
    pub(crate) fn validate(&self) -> Result<(), String> {
        if !(1..=32).contains(&self.exit_cells) {
            return Err("founding: exit_cells must be 1 to 32".into());
        }
        Ok(())
    }
}

/// Where and when a nation founded its town.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Founding {
    /// The town hall, in the middle of the square.
    pub at: Cell,
    pub tick: Tick,
}

/// What a town would be at one place, and what lies around it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Survey {
    /// The square and its streets, as far as the ground allows them.
    pub cells: Vec<(Cell, CellUse)>,
    /// Land to build on within 640 m, in millionths of all the ground there.
    pub open_ppm: u32,
    /// Homes by the square would be worth more for the water nearby.
    pub water: bool,
    /// Whether the town could be founded here now.
    pub outcome: Result<(), Rejection>,
}

/// `at` moved by whole cells, while that stays on the map.
fn moved(at: Cell, dx: i64, dz: i64) -> Option<Cell> {
    let (x, z) = at.coordinates();
    let to = |v: u32, d: i64| u32::try_from(i64::from(v) + d).ok();
    Cell::new(to(x, dx)?, to(z, dz)?)
}

/// The cells up to `reach` away on both axes, as far as the map goes.
fn around(at: Cell, reach: u32) -> Area {
    let (x, z) = at.coordinates();
    let last = CELLS_PER_SIDE - 1;
    let corner = |x: u32, z: u32| Cell::new(x.min(last), z.min(last)).expect("within the map");
    Area::spanning(
        corner(x.saturating_sub(reach), z.saturating_sub(reach)),
        corner(x + reach, z + reach),
    )
}

impl Snapshot {
    /// Whether towns are founded in this scenario, not given.
    pub fn has_founding(&self) -> bool {
        self.scenario.founding.is_some()
    }

    /// Families that begin without a home, where towns are founded.
    pub fn settlers(&self, id: NationId) -> Option<u32> {
        let i = self.nations.iter().position(|n| n.id == id)?;
        let opening = self.scenario.opening.get(i)?;
        self.has_founding().then_some(opening.unhoused())
    }

    /// The middle of the nation's town: where it was founded, or where the
    /// scenario put it. `None` before there is one.
    pub fn town_centre(&self, id: NationId) -> Option<Cell> {
        if let Some(founded) = self.nation(id)?.founded {
            return Some(founded.at);
        }
        let town = self.town(id).filter(|t| !t.is_empty())?;
        let (x, z) = town.centre();
        Cell::new(x as u32, z as u32)
    }

    /// What founding the town here would do now.
    pub fn survey(&self, nation: NationId, at: Cell) -> Option<Survey> {
        let rules = self.scenario.founding.as_ref()?;
        let map = &self.scenario.map;
        let open = |c: Cell| map.land(c).owner == nation && map.land(c).buildable;
        let street = CellUse::Road(RoadKind::Street);
        let core = around(at, RING).cells().map(|c| {
            let ((x, z), (ax, az)) = (c.coordinates(), at.coordinates());
            let square = x.abs_diff(ax).max(z.abs_diff(az)) <= SQUARE;
            (c, if square { CellUse::Square } else { street })
        });
        let mut cells: Vec<_> = core.collect();
        let whole = cells.len() == (2 * RING as usize + 1).pow(2);
        let level = whole && cells.iter().all(|&(c, _)| open(c));
        let mut exits = 0;
        for (dx, dz) in [(0, -1), (-1, 0), (1, 0), (0, 1)] {
            let way = (1..=rules.exit_cells).map_while(|i| {
                let far = i64::from(RING + i);
                moved(at, dx * far, dz * far).filter(|&c| open(c))
            });
            let before = cells.len();
            cells.extend(way.map(|c| (c, street)));
            exits += usize::from(cells.len() - before == rules.exit_cells as usize);
        }
        let near = around(at, SURVEY);
        let own = near.cells().filter(|&c| open(c)).count() as u64;
        let value = self.scenario.land_value.as_ref();
        Some(Survey {
            cells,
            open_ppm: (own * PPM / near.cells_len()) as u32,
            water: value.is_some_and(|v| v.by_water(map, at, RING)),
            outcome: if self.nation(nation)?.founded.is_some() {
                Err(Rejection::Unchanged)
            } else if map.land(at).owner != nation {
                Err(Rejection::NoEligibleSite)
            } else if !level || exits < FEWEST_EXITS {
                Err(Rejection::Cramped)
            } else {
                Ok(())
            },
        })
    }

    /// A good place for the nation's town: much open land around it, by the
    /// water if there is as much. The same for the same map.
    pub fn promising_site(&self, nation: NationId) -> Option<Cell> {
        /// Cells along a side of the squares that are compared, and squares
        /// from the middle one to the edge of what counts as around it.
        const BLOCK: u32 = 8;
        const REACH: u32 = SURVEY / BLOCK;
        const SIDE: u32 = CELLS_PER_SIDE / BLOCK;
        self.scenario.founding.as_ref()?;
        let map = &self.scenario.map;
        // Open cells of all the squares above and to the left of each.
        let row = SIDE as usize + 1;
        let mut open = vec![0_u32; row * row];
        for z in 0..SIDE * BLOCK {
            for x in 0..SIDE * BLOCK {
                let land = map.land(Cell::new(x, z).expect("within the map"));
                let own = land.owner == nation && land.buildable;
                open[(z / BLOCK) as usize * row + row + (x / BLOCK) as usize + 1] += u32::from(own);
            }
        }
        for i in row..row * row {
            if i % row > 0 {
                open[i] = open[i] + open[i - 1] + open[i - row] - open[i - row - 1];
            }
        }
        let sum = |x: u32, z: u32| open[z as usize * row + x as usize];
        let mut places: Vec<(u32, u32, u32)> = Vec::new();
        for z in REACH..SIDE - REACH {
            for x in REACH..SIDE - REACH {
                let (x0, z0, x1, z1) = (x - REACH, z - REACH, x + REACH + 1, z + REACH + 1);
                let near = sum(x1, z1) + sum(x0, z0) - sum(x0, z1) - sum(x1, z0);
                if near > 0 {
                    places.push((near, z, x));
                }
            }
        }
        // By the water, a tenth less land is as good.
        let value = self.scenario.land_value.as_ref();
        let middle = |x: u32, z: u32| {
            Cell::new(x * BLOCK + BLOCK / 2, z * BLOCK + BLOCK / 2).expect("within the map")
        };
        let worth = |&(near, z, x): &(u32, u32, u32)| {
            let water = value.is_some_and(|v| v.by_water(map, middle(x, z), RING));
            near + if water { near / 10 } else { 0 }
        };
        places.sort_by_cached_key(|p| (std::cmp::Reverse(worth(p)), p.1, p.2));
        let mut sites = places.iter().map(|&(_, z, x)| middle(x, z));
        sites.find(|&at| self.survey(nation, at).is_some_and(|s| s.outcome.is_ok()))
    }
}

impl LandValueRules {
    /// Whether water adds to homes this far from a place.
    fn by_water(&self, map: &crate::WorldMap, at: Cell, away: u32) -> bool {
        self.water_ppm > 0 && map.water_within(at, self.water_radius_cells + away)
    }
}

impl Simulation {
    pub(super) fn found_town(
        &mut self,
        tick: Tick,
        id: RequestId,
        nation: NationId,
        at: Cell,
    ) -> Result<(), Rejection> {
        let i = self.governor_slot(id.actor, nation)?;
        let survey = self.snapshot().survey(nation, at);
        let survey = survey.ok_or(Rejection::Unauthorized)?;
        survey.outcome?;
        Arc::make_mut(&mut self.nations)[i].founded = Some(Founding { at, tick });
        let (square, streets): (Vec<_>, Vec<_>) = survey
            .cells
            .into_iter()
            .partition(|&(_, planned)| planned == CellUse::Square);
        for &(cell, planned) in &square {
            self.land_use.set(cell, planned);
            self.refresh_candidate(cell);
        }
        self.open_road(i, streets.into_iter().map(|(c, _)| c), RoadKind::Street);
        self.emit(tick, id, nation, Fact::TownFounded { at });
        Ok(())
    }
}
