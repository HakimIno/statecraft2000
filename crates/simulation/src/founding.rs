//! Where a nation begins. Its governor founds the town once, on any level and
//! dry ground of its own: a square with the town hall, a street around it and
//! one that leaves on each side. Every later road joins those. See
//! [ADR 0051](../../../docs/adr/0051-the-player-founds-the-town.md).
use crate::{LandUse, LandValueRules, Simulation, Snapshot, land_use::boxes_along};
use game_core::{
    NationId, Tick,
    commands::{Fact, Rejection, RequestId},
    curve::Point,
    grid::{Area, CELL_METRES, CELLS_PER_SIDE, Cell, CellUse},
    net::{Segment, middle},
    road::{Course, RoadKind},
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Cells from the town hall to the edge of the square, and to the street
/// around it.
const SQUARE: u32 = 1;
const RING: u32 = SQUARE + 1;
/// Streets that must reach their full length for a town to have a way to grow.
const FEWEST_EXITS: usize = 2;
/// What a road needs to pass the square: more than its tar, in centimetres.
const KERB: i64 = 60;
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
    /// The cells of the square.
    pub square: Vec<Cell>,
    /// The street around it on four sides, and then those that leave it, as far
    /// as the ground allows them.
    pub streets: Vec<Course>,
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
        let core = around(at, RING);
        let whole = core.cells_len() == u64::from(2 * RING + 1).pow(2);
        let level = whole && core.cells().all(open);
        let far = i64::from(RING);
        let corner = |(dx, dz): (i64, i64)| moved(at, dx * far, dz * far).map(middle);
        let corners = [(-1, -1), (1, -1), (1, 1), (-1, 1)].map(corner);
        let sides = (0..4).filter_map(|i| Course::straight(corners[i]?, corners[(i + 1) % 4]?));
        let mut streets: Vec<Course> = sides.collect();
        let mut exits = 0;
        for (dx, dz) in [(0, -1), (-1, 0), (1, 0), (0, 1)] {
            let way = (1..=rules.exit_cells).map_while(|i| {
                let far = i64::from(RING + i);
                moved(at, dx * far, dz * far).filter(|&c| open(c))
            });
            let way: Vec<Cell> = way.collect();
            let from = moved(at, dx * far, dz * far).map(middle);
            let street = from.zip(way.last()).map(|(a, &b)| (a, middle(b)));
            streets.extend(street.and_then(|(a, b)| Course::straight(a, b)));
            exits += usize::from(way.len() == rules.exit_cells as usize);
        }
        let near = around(at, SURVEY);
        let own = near.cells().filter(|&c| open(c)).count() as u64;
        let value = self.scenario.land_value.as_ref();
        Some(Survey {
            square: around(at, SQUARE).cells().collect(),
            streets,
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

impl Snapshot {
    /// Whether a road is a part of the street around the nation's square.
    pub(crate) fn is_ring(&self, road: &Segment) -> bool {
        let founded = self.nation(road.owner).and_then(|n| n.founded);
        let reach = i64::from((RING * CELL_METRES + CELL_METRES / 2) * 100);
        founded.is_some_and(|f| {
            let hall = middle(f.at);
            let near = |p: Point| {
                let (x, z) = hall.to(p);
                x.abs().max(z.abs()) < reach
            };
            near(road.curve.a) && near(road.curve.c)
        })
    }

    /// The first place where a road of this kind would lie on a town's square.
    pub(crate) fn on_square(&self, kind: RoadKind, line: &game_core::curve::Line) -> Option<Point> {
        let halls = self.nations.iter().filter_map(|n| n.founded);
        let half = i64::from((SQUARE * CELL_METRES + CELL_METRES / 2) * 100);
        let need = kind.spec().tar + KERB;
        let halls: Vec<Point> = halls.map(|f| middle(f.at)).collect();
        let mut steps = line.steps(CELL_METRES as i64 * 25);
        let on = |p: Point| {
            halls.iter().any(|&hall| {
                let (x, z) = hall.to(p);
                let out = [x, z].map(|v| (v.abs() - half).max(0));
                out[0].pow(2) + out[1].pow(2) < need.pow(2)
            })
        };
        steps.find(|&(p, _)| on(p)).map(|(p, _)| p)
    }
}

impl LandUse {
    /// Lay a town's square and its streets on open land.
    pub fn found(&mut self, map: &crate::WorldMap, nation: NationId, survey: &Survey) {
        for &cell in &survey.square {
            self.set(cell, CellUse::Square);
        }
        let mut net = self.net().clone();
        let mut new = Vec::new();
        for course in &survey.streets {
            let trace = net.trace(course, RoadKind::Street);
            new.extend(net.lay(&trace, nation, RoadKind::Street));
        }
        let boxes = boxes_along(&net, new.into_iter().filter(|&id| net.get(id).is_some()));
        self.set_net(map, net, boxes, |_| false);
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
        let before = self.land_use.clone();
        self.land_use.found(&self.scenario.map, nation, &survey);
        for cell in self.land_use.changed_cells(&before) {
            self.refresh_candidate(cell);
        }
        self.measure_roads(i);
        self.emit(tick, id, nation, Fact::TownFounded { at });
        Ok(())
    }
}
