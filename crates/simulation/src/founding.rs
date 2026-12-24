//! Where a nation begins. Its governor founds the town once, on level ground by
//! the sea: a harbour, and one road that leaves its gate for the land. Lorries
//! have a gate and a road of their own, which joins the first. Every later road
//! joins one of them. See
//! [ADR 0053](../../../docs/adr/0053-a-town-begins-at-its-harbour.md) and
//! [ADR 0058](../../../docs/adr/0058-lorries-have-a-gate-of-their-own.md).
use crate::{LandUse, Simulation, Snapshot, land_use::boxes_along, relief::Coast};
use game_core::{
    NationId, Tick,
    commands::{Fact, Rejection, RequestId},
    curve::Point,
    grid::{Area, CELL_METRES, CELLS_PER_SIDE, Cell, CellUse},
    net::{Segment, cell_of, middle},
    road::{Course, RoadKind},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    sync::{Arc, LazyLock},
};

// Centimetres from the middle of the cell before the gate.
/// To where the harbour begins, toward the sea. Whichever way the harbour lies,
/// it leaves that cell to the road.
pub const QUAY: i64 = 1_200;
/// To the end of the road, inside the gate.
const GATE: i64 = QUAY + 200;
/// To both ends of the harbour, along the shore.
pub const HALF_QUAY: i64 = 10_400;
/// To the gate for lorries, along the shore. Their yard lies on that side.
pub const YARD_GATE: i64 = 6_400;
/// Into the land, to where their road has turned and joins the first one.
const YARD_ROAD: i64 = 8_000;
/// And to where it begins to turn.
const YARD_BEND: i64 = 1_600;
/// Water before the quay where ships lie.
pub const BERTH: i64 = 4_000;
/// How far the harbour may reach from its gate to its quay. The least that ends
/// in deep water is taken.
const DEPTHS: [i64; 4] = [8_000, 8_800, 9_600, 10_400];

/// From the middle of the first road to each edge of the ground it needs.
const VERGE: i64 = 600;
/// A road this close to the middle of a gate goes through it.
const PASS: i64 = 100;
/// What a road needs to pass the harbour: more than its tar.
const KERB: i64 = 60;
/// Cells from the gate within which the survey looks for open land: 640 m.
const SURVEY: u32 = 40;
/// Cells from the gate to the nearest water, at most: the harbour is no deeper
/// than this.
const SHORE: u32 = 8;
/// Cells within which a harbour is found for a place beside it.
const NEARBY: u32 = 24;

const PPM: u64 = 1_000_000;

/// Which way a harbour looks out to sea: sixteenths of a turn from the south
/// toward the east.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct Facing(u8);

impl Facing {
    const COUNT: u8 = 16;

    fn all() -> impl Iterator<Item = Self> {
        (0..Self::COUNT).map(Self)
    }

    /// From the south toward the east.
    pub fn radians(self) -> f32 {
        f32::from(self.0) * std::f32::consts::TAU / f32::from(Self::COUNT)
    }

    /// Sine and cosine in units of 65536, the same on every machine.
    fn sin_cos(self) -> (i64, i64) {
        const QUARTER: [i64; 5] = [0, 25_080, 46_341, 60_547, 65_536];
        let sin = |k: u8| {
            let (half, k) = (k % 16 / 8, usize::from(k % 8));
            let size = QUARTER[k.min(8 - k)];
            if half == 0 { size } else { -size }
        };
        (sin(self.0), sin(self.0 + Self::COUNT / 4))
    }

    /// The point so far along the shore and out to sea from another.
    fn place(self, from: Point, (along, out): (i64, i64)) -> Point {
        let (sin, cos) = self.sin_cos();
        let round = |v: i64| ((v + 32_768) >> 16) as i32;
        Point::new(
            from.x + round(along * cos + out * sin),
            from.z + round(out * cos - along * sin),
        )
    }

    /// The way back: how far along the shore and out to sea `to` lies.
    fn measure(self, from: Point, to: Point) -> (i64, i64) {
        let (sin, cos) = self.sin_cos();
        let (x, z) = from.to(to);
        let round = |v: i64| (v + 32_768) >> 16;
        (round(x * cos - z * sin), round(x * sin + z * cos))
    }
}

impl TryFrom<u8> for Facing {
    type Error = String;
    fn try_from(v: u8) -> Result<Self, String> {
        let own = (v < Self::COUNT).then_some(Self(v));
        own.ok_or_else(|| format!("no facing {v}"))
    }
}

impl From<Facing> for u8 {
    fn from(f: Facing) -> Self {
        f.0
    }
}

/// How a harbour lies on its shore. It follows from the place and the map.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Harbour {
    pub facing: Facing,
    /// Metres from the gate to the quay.
    pub depth: u8,
}

impl Harbour {
    /// Centimetres from the middle of the cell before the gate to the quay.
    fn edge(self) -> i64 {
        QUAY + i64::from(self.depth) * 100
    }

    /// The cells that it takes, with its gate before `at`.
    pub fn cells(self, at: Cell) -> impl Iterator<Item = Cell> {
        let own = &FOOTPRINTS[usize::from(self.facing.0)].quays;
        let deep = DEPTHS.iter().position(|&d| QUAY + d == self.edge());
        let steps = deep.map_or(&[][..], |k| &own[k].0);
        steps.iter().filter_map(move |&s| moved(at, s))
    }

    /// With its gate before `at`: the first place where a road of this kind would lie
    /// on it or where its ships lie. Through the gates it may go.
    pub fn stops(self, at: Cell, kind: RoadKind, line: &game_core::curve::Line) -> Option<Point> {
        let need = kind.spec().tar + KERB;
        let beyond = |v: i64, low: i64, high: i64| (low - v).max(v - high).max(0);
        let on = |p: Point| {
            let (u, v) = self.facing.measure(middle(at), p);
            let a = beyond(u, -HALF_QUAY, HALF_QUAY);
            let b = beyond(v, QUAY, self.edge() + BERTH);
            let through = |gate: i64| (u - gate).abs() <= PASS;
            let passes = (through(0) || through(YARD_GATE)) && v <= GATE + PASS;
            !passes && a * a + b * b < need * need
        };
        let mut steps = line.steps(i64::from(CELL_METRES) * 25);
        steps.find(|&(p, _)| on(p)).map(|(p, _)| p)
    }
}

type Step = (i32, i32);
/// Along the shore and out to sea, from and to.
type Box2 = [i64; 4];

/// The cells of a rectangle that is turned, as steps from the middle one. Those
/// that it only touches with a corner may be missing.
fn cells_in(facing: Facing, [a, b, low, high]: Box2) -> Vec<Step> {
    const STEP: i64 = 400;
    /// Edges of cells belong to neither side.
    const IN: i64 = 50;
    let line = |from: i64, to: i64| {
        let count = (to - from) / STEP;
        (0..=count).map(move |k| from + IN + (to - from - 2 * IN) * k / count)
    };
    let half = (CELL_METRES * 50) as i32;
    let size = 2 * half;
    let mut out = BTreeSet::new();
    for v in line(low, high) {
        for u in line(a, b) {
            let p = facing.place(Point::new(half, half), (u, v));
            out.insert((p.z.div_euclid(size), p.x.div_euclid(size)));
        }
    }
    out.into_iter().map(|(z, x)| (x, z)).collect()
}

/// The ground that a harbour needs in one direction.
struct Footprint {
    facing: Facing,
    /// For each of the `DEPTHS`: the harbour, and the water before its quay.
    quays: Vec<(Vec<Step>, Vec<Step>)>,
}

static FOOTPRINTS: LazyLock<Vec<Footprint>> = LazyLock::new(|| {
    let one = |facing| {
        let cells = |b| cells_in(facing, b);
        let quay = |deep: i64| {
            let edge = QUAY + deep;
            (
                cells([-HALF_QUAY, HALF_QUAY, QUAY, edge]),
                cells([-HALF_QUAY, HALF_QUAY, edge, edge + BERTH]),
            )
        };
        Footprint {
            facing,
            quays: DEPTHS.map(quay).into(),
        }
    };
    Facing::all().map(one).collect()
});

#[derive(Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FoundingRules {
    /// How far the road from the harbour reaches into the land.
    exit_cells: u32,
}

impl FoundingRules {
    pub(crate) fn validate(&self) -> Result<(), String> {
        // The road for lorries joins the other one before that ends.
        if !(6..=32).contains(&self.exit_cells) {
            return Err("founding: exit_cells must be 6 to 32".into());
        }
        Ok(())
    }
}

/// Where and when a nation founded its town.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Founding {
    /// The cell before the gate of the harbour, where its road begins.
    pub at: Cell,
    pub harbour: Harbour,
    pub tick: Tick,
}

impl Founding {
    /// How far along the shore and out to sea a point lies.
    fn measure(&self, p: Point) -> (i64, i64) {
        self.harbour.facing.measure(middle(self.at), p)
    }
}

/// What a town would be at one place, and what lies around it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Survey {
    /// How the harbour would lie. `None` where no shore takes one with its road.
    pub harbour: Option<Harbour>,
    /// The cells of the harbour.
    pub quay: Vec<Cell>,
    /// The road from its gate into the land, and the one for lorries, which joins
    /// it. None where there is no harbour.
    pub roads: Vec<Course>,
    /// Land to build on within 640 m, in millionths of all the ground there.
    pub open_ppm: u32,
    /// Whether the town could be founded here now.
    pub outcome: Result<(), Rejection>,
}

/// `at` moved by whole cells, while that stays on the map.
fn moved(at: Cell, (dx, dz): Step) -> Option<Cell> {
    let (x, z) = at.coordinates();
    Cell::new(x.checked_add_signed(dx)?, z.checked_add_signed(dz)?)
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

/// Steps to every cell up to `NEARBY` away, the nearest first.
static STEPS: LazyLock<Vec<Step>> = LazyLock::new(|| {
    let far = NEARBY as i32;
    let all = (-far..=far).flat_map(|z| (-far..=far).map(move |x| (x, z)));
    let mut out: Vec<Step> = all.filter(|(x, z)| x * x + z * z <= far * far).collect();
    out.sort_by_key(|&(x, z)| (x * x + z * z, z, x));
    out
});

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

    /// Whether the nation can build on a cell.
    fn is_open(&self, nation: NationId, cell: Cell) -> bool {
        let land = self.scenario.map.land(cell);
        land.owner == nation && land.buildable
    }

    /// The harbour that a town here would have, of those with room for their road:
    /// the shortest way out to deep water, and where several are as short, the one
    /// most square to the shore.
    pub fn harbour(&self, nation: NationId, at: Cell) -> Option<Harbour> {
        let map = &self.scenario.map;
        if !map.water_within(at, SHORE) {
            return None;
        }
        let all = |steps: &[Step], good: fn(Coast) -> bool| {
            let mut cells = steps.iter().map(|&s| moved(at, s));
            cells.all(|c| c.is_some_and(|c| map.land(c).owner == nation && good(map.coast(c))))
        };
        let ways = FOOTPRINTS.iter().filter_map(|own| {
            // What fails in most places comes first.
            let fits = |(quay, berth): &(Vec<Step>, Vec<Step>)| {
                all(berth, |c| c == Coast::Deep) && all(quay, |c| c != Coast::Inland)
            };
            let k = own.quays.iter().position(fits)?;
            self.ways_in(nation, at, own.facing)?;
            // How much more land one half of it covers than the other.
            let slant: i64 = (own.quays[k].0.iter())
                .filter_map(|&s| moved(at, s))
                .filter(|&c| !map.is_water(c))
                .map(|c| own.facing.measure(middle(at), middle(c)).0.signum())
                .sum();
            let harbour = Harbour {
                facing: own.facing,
                depth: (DEPTHS[k] / 100) as u8,
            };
            Some((k, slant.abs(), harbour))
        });
        let best = ways.min_by_key(|&(k, slant, h)| (k, slant, h.facing));
        best.map(|(_, _, harbour)| harbour)
    }

    /// The roads from both gates of a harbour into the land, if the ground takes
    /// them and goes on behind the first.
    fn ways_in(&self, nation: NationId, at: Cell, facing: Facing) -> Option<[Course; 2]> {
        const STEP: i64 = 400;
        let cell = i64::from(CELL_METRES) * 100;
        let long = i64::from(self.scenario.founding.as_ref()?.exit_cells) * cell;
        let place = |u, v| facing.place(middle(at), (u, v));
        let open = |u, v| cell_of(place(u, v)).is_some_and(|c| self.is_open(nation, c));
        let wide = |u, v| [0, -VERGE, VERGE].into_iter().all(|by| open(u + by, v));
        let mut steps = (0..=(QUAY + long + cell) / STEP).map(|k| QUAY - k * STEP);
        if !steps.all(|v| wide(0, v)) {
            return None;
        }
        let [gate, bend] = [GATE, -YARD_BEND].map(|v| place(YARD_GATE, v));
        let legs = [
            [gate.middle(bend), bend],
            [place(YARD_GATE, -YARD_ROAD), place(0, -YARD_ROAD)],
        ];
        // Where it turns, both edges are looked for along the shore and across it.
        let yard = Course::new(gate, &legs, [0, 0])?;
        let mut all = yard.curves().flat_map(|c| {
            let line = c.line();
            line.steps(STEP).map(|(p, _)| p).collect::<Vec<_>>()
        });
        let fits = all.all(|p| {
            let (u, v) = facing.measure(middle(at), p);
            v > QUAY || (wide(u, v) && open(u, v - VERGE) && open(u, (v + VERGE).min(QUAY)))
        });
        // The first road is in two parts, so that the other joins it where they meet.
        let [a, b, c] = [GATE, -YARD_ROAD, -long].map(|v| place(0, v));
        let main = Course::new(a, &[[a.middle(b), b], [b.middle(c), c]], [0, 0])?;
        fits.then_some([main, yard])
    }

    /// What founding the town here would do now.
    pub fn survey(&self, nation: NationId, at: Cell) -> Option<Survey> {
        self.scenario.founding.as_ref()?;
        let map = &self.scenario.map;
        let harbour = self.harbour(nation, at);
        let near = around(at, SURVEY);
        let open = near.cells().filter(|&c| self.is_open(nation, c)).count() as u64;
        let by_the_sea = || {
            around(at, SHORE)
                .cells()
                .any(|c| map.coast(c) == Coast::Deep)
        };
        Some(Survey {
            harbour,
            quay: harbour.map_or(Vec::new(), |h| h.cells(at).collect()),
            roads: harbour
                .and_then(|h| self.ways_in(nation, at, h.facing))
                .map_or(Vec::new(), Vec::from),
            open_ppm: (open * PPM / near.cells_len()) as u32,
            outcome: if self.nation(nation)?.founded.is_some() {
                Err(Rejection::Unchanged)
            } else if map.land(at).owner != nation {
                Err(Rejection::NoEligibleSite)
            } else if harbour.is_some() {
                Ok(())
            } else if by_the_sea() {
                Err(Rejection::Cramped)
            } else {
                Err(Rejection::NoCoast)
            },
        })
    }

    /// The place nearest to a cell where the nation could found its town, no more
    /// than 384 m away. For a player who points at a shore.
    pub fn harbour_near(&self, nation: NationId, cell: Cell) -> Option<Cell> {
        self.scenario.founding.as_ref()?;
        let mut near = STEPS.iter().filter_map(|&s| moved(cell, s));
        near.find(|&at| self.harbour(nation, at).is_some())
    }

    /// Open cells around a harbour that a town reaches without a bridge.
    fn room(&self, nation: NationId, at: Cell, facing: Facing) -> u32 {
        let near = around(at, SURVEY);
        let [low, high] = [near.min(), near.max()].map(Cell::coordinates);
        let wide = (high.0 - low.0 + 1) as usize;
        let mut seen = vec![false; wide * (high.1 - low.1 + 1) as usize];
        // Its road leads straight into the land from the gate.
        let mut next: Vec<Cell> = (0..SHORE + 4)
            .filter_map(|k| {
                let inland = QUAY - i64::from(k * CELL_METRES) * 100;
                cell_of(facing.place(middle(at), (0, inland)))
            })
            .collect();
        let mut room = 0;
        while let Some(cell) = next.pop() {
            let (x, z) = cell.coordinates();
            if !(low.0..=high.0).contains(&x) || !(low.1..=high.1).contains(&z) {
                continue;
            }
            let i = (z - low.1) as usize * wide + (x - low.0) as usize;
            if seen[i] || !self.is_open(nation, cell) {
                continue;
            }
            seen[i] = true;
            room += 1;
            let beside = [(1, 0), (-1, 0), (0, 1), (0, -1)];
            next.extend(beside.iter().filter_map(|&s| moved(cell, s)));
        }
        room
    }

    /// A good place for the nation's town: a harbour with much open land around
    /// it, most of it on its own side of any river. The same for the same map.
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
                let own = self.is_open(nation, Cell::new(x, z).expect("within the map"));
                open[(z / BLOCK) as usize * row + row + (x / BLOCK) as usize + 1] += u32::from(own);
            }
        }
        for i in row..row * row {
            if i % row > 0 {
                open[i] = open[i] + open[i - 1] + open[i - row] - open[i - row - 1];
            }
        }
        let sum = |x: u32, z: u32| open[z as usize * row + x as usize];
        let cell = |x: u32, z: u32| Cell::new(x, z).expect("within the map");
        let mut places: Vec<(u32, u32, u32)> = Vec::new();
        for z in REACH..SIDE - REACH {
            for x in REACH..SIDE - REACH {
                let (x0, z0, x1, z1) = (x - REACH, z - REACH, x + REACH + 1, z + REACH + 1);
                let near = sum(x1, z1) + sum(x0, z0) - sum(x0, z1) - sum(x1, z0);
                let middle = cell(x * BLOCK + BLOCK / 2, z * BLOCK + BLOCK / 2);
                if near > 0 && map.water_within(middle, SHORE + BLOCK) {
                    places.push((near, z, x));
                }
            }
        }
        places.sort_by_key(|p| (std::cmp::Reverse(p.0), p.1, p.2));
        // Of the first square that takes a harbour, the place with the shortest.
        let mut sites = places.iter().filter_map(|&(near, z, x)| {
            let from = cell(x * BLOCK, z * BLOCK);
            let own = Area::spanning(from, cell(x * BLOCK + BLOCK - 1, z * BLOCK + BLOCK - 1));
            let ways = (own.cells()).filter_map(|at| Some((self.harbour(nation, at)?, at)));
            let (harbour, at) = ways.min_by_key(|&(harbour, _)| harbour.depth)?;
            Some((near, self.room(nation, at, harbour.facing), at))
        });
        // Rivers may cut off what lies around it. Failing all, the most room.
        let mut best: Option<(u32, Cell)> = None;
        sites
            .find_map(|(near, room, at)| {
                if best.is_none_or(|b| b.0 < room) {
                    best = Some((room, at));
                }
                (room * 5 >= near * 3).then_some(at)
            })
            .or(best.map(|b| b.1))
    }
}

impl Snapshot {
    /// Whether a road leads into the harbour of its nation, through either gate.
    pub(crate) fn is_way_in(&self, road: &Segment) -> bool {
        let founded = self.nation(road.owner).and_then(|n| n.founded);
        let ends = [road.curve.a, road.curve.c];
        founded.is_some_and(|f| ends.iter().any(|&p| f.measure(p).1 > QUAY))
    }

    /// The first place where a road of this kind would lie on a town's harbour or
    /// where its ships lie. Through the gates it may go.
    pub(crate) fn on_harbour(
        &self,
        kind: RoadKind,
        line: &game_core::curve::Line,
    ) -> Option<Point> {
        let mut towns = self.nations.iter().filter_map(|n| n.founded);
        towns.find_map(|t| t.harbour.stops(t.at, kind, line))
    }
}

impl LandUse {
    /// Lay a town's harbour and its roads on open land.
    pub fn found(&mut self, map: &crate::WorldMap, nation: NationId, survey: &Survey) {
        for &cell in &survey.quay {
            self.set(cell, CellUse::Square);
        }
        let mut net = self.net().clone();
        let mut new = Vec::new();
        for course in &survey.roads {
            let trace = net.trace(course, RoadKind::Street);
            new.extend(net.lay(&trace, nation, RoadKind::Street));
        }
        let boxes = boxes_along(&net, new);
        self.set_net(map, net, boxes, |_| false);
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
        let harbour = survey.harbour.ok_or(Rejection::Cramped)?;
        Arc::make_mut(&mut self.nations)[i].founded = Some(Founding { at, harbour, tick });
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
