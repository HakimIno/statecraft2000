//! Roads that a governor lays, widens and takes up. One plan answers both what
//! an order would do and what it does, so a preview cannot disagree with the
//! rules. See [ADR 0039](../../../docs/adr/0039-roads-of-any-course.md), and
//! [ADR 0040](../../../docs/adr/0040-bridges.md) for those over water.
use crate::{
    Simulation, Snapshot,
    economy::AdministrationPayment,
    public_works::{Bill, Crew, PublicWorksRules},
};
use game_core::{
    NationId, Tick,
    commands::{Fact, Rejection, RequestId, Work},
    grid::{CELL_METRES, Cell, CellUse},
    road::{RoadKind, RoadPath},
};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

/// Cells from the landing of the longest bridge to the one across the water.
const BRIDGE_REACH: u32 = 13;
/// Metres of water that the longest bridge crosses, from shore to shore.
pub const LONGEST_BRIDGE: u32 = (BRIDGE_REACH - 1) * CELL_METRES;
/// Cells of the longest bridge when it slants. One that bends reaches less far.
const BRIDGE_CELLS: usize = 17;

/// A setting for each width of road.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PerKind<T> {
    pub lane: T,
    pub street: T,
    pub avenue: T,
}

impl<T: Copy> PerKind<T> {
    pub fn of(&self, kind: RoadKind) -> T {
        match kind {
            RoadKind::Lane => self.lane,
            RoadKind::Street => self.street,
            RoadKind::Avenue => self.avenue,
        }
    }
}

/// What an order does to one cell of its path.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RoadStep {
    New,
    /// The road here is made wider, and stays open meanwhile.
    Widen,
    /// Nothing changes. For a new road, one at least as wide is here already.
    Keep,
    Remove,
    Refused(Rejection),
}

impl RoadStep {
    pub fn changes(self) -> bool {
        matches!(self, Self::New | Self::Widen | Self::Remove)
    }
}

/// What an order would do, cell by cell, and what it takes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RoadPlan {
    /// Every cell of the path once, from its start.
    pub steps: Vec<(Cell, RoadStep)>,
    /// Cells that change.
    pub changed: u32,
    /// Metres of bridge among them, from shore to shore.
    pub bridge_metres: u32,
    /// What the treasury pays now, at today's prices.
    pub cost_minor: u64,
    /// Ticks of work, without the orders before it.
    pub ticks: u64,
    /// Whether the order would be taken now, or the first reason why not.
    pub outcome: Result<(), Rejection>,
}

impl RoadPlan {
    fn new(steps: Vec<(Cell, RoadStep)>) -> Self {
        let refused = steps.iter().find_map(|&(_, s)| match s {
            RoadStep::Refused(reason) => Some(reason),
            _ => None,
        });
        let changed = steps.iter().filter(|(_, s)| s.changes()).count() as u32;
        Self {
            steps,
            changed,
            bridge_metres: 0,
            cost_minor: 0,
            ticks: 0,
            outcome: match refused {
                Some(reason) => Err(reason),
                None if changed == 0 => Err(Rejection::Unchanged),
                None => Ok(()),
            },
        }
    }

    fn refuse(mut self, reason: Rejection) -> Self {
        self.outcome = self.outcome.and(Err(reason));
        self
    }

    fn changing(&self) -> impl Iterator<Item = Cell> + '_ {
        let changes = self.steps.iter().filter(|(_, s)| s.changes());
        changes.map(|&(cell, _)| cell)
    }
}

/// Every cell of a path once.
fn once(path: &RoadPath) -> impl Iterator<Item = Cell> + '_ {
    let mut seen = BTreeSet::new();
    path.cells().filter(move |c| seen.insert(c.coordinates()))
}

impl Snapshot {
    /// What a road of this width along the path would do and cost now.
    pub fn plan_road(&self, nation: NationId, path: &RoadPath, kind: RoadKind) -> RoadPlan {
        let i = self.scenario.map.slot(nation);
        let mut steps: Vec<_> = once(path)
            .map(|cell| (cell, self.road_step(i, cell, kind)))
            .collect();
        // A new road only meets the roads at its ends. It does not widen them.
        if steps.iter().any(|(_, s)| *s == RoadStep::New) {
            for end in path.ends() {
                let own = steps.iter_mut().find(|(c, _)| *c == end);
                if let Some((_, step @ RoadStep::Widen)) = own {
                    *step = RoadStep::Keep;
                }
            }
        }
        // Roads side by side leave no lots between them, only a paved yard. One
        // cell may close a square: a slanting road is a staircase, and most
        // roads that leave it start in the corner of a step.
        let map = &self.scenario.map;
        let new: BTreeSet<_> = steps
            .iter()
            .filter(|(_, s)| *s == RoadStep::New)
            .map(|(c, _)| c.coordinates())
            .collect();
        // New cells among some paved ones, or none if one of them is not paved.
        let paved = |cells: [(Option<u32>, Option<u32>); 3]| {
            cells.into_iter().try_fold(0, |n, (x, z)| {
                let cell = Cell::new(x?, z?)?;
                let own = new.contains(&cell.coordinates());
                (own || self.land_use.at(cell).is_paved()).then_some(n + u32::from(own))
            })
        };
        for (cell, step) in steps.iter_mut().filter(|(_, s)| *s == RoadStep::New) {
            let (x, z) = cell.coordinates();
            let sides = |v: u32| [v.checked_sub(1), v.checked_add(1)];
            let squares = sides(x)
                .into_iter()
                .flat_map(|ax| sides(z).map(|az| paved([(ax, Some(z)), (Some(x), az), (ax, az)])))
                .flatten();
            let (yard, corner) = squares.fold((false, false), |(yard, corner), n| {
                (yard || n > 0, corner || n == 0)
            });
            // Nothing meets a bridge between its shores.
            let there = |c: Cell| self.land_use.at(c).is_paved();
            let ways = cell.neighbours();
            let ways = ways.filter(|&c| there(c) || new.contains(&c.coordinates()));
            let joins = map.is_water(*cell) && ways.count() > 2 + usize::from(corner);
            if yard || joins || cell.neighbours().any(|c| there(c) && map.is_water(c)) {
                *step = RoadStep::Refused(Rejection::TooClose);
            }
        }
        let bridge_metres = self.span(path, &mut steps);
        let connected = steps.iter().any(|&(cell, _)| {
            self.paved_by(nation, cell) || cell.neighbours().any(|c| self.paved_by(nation, c))
        });
        let mut plan = RoadPlan::new(steps);
        plan.bridge_metres = bridge_metres;
        let Some(zoning) = &self.scenario.zoning else {
            // No road is ordered here at all, whatever else is wrong with it.
            plan.outcome = Err(Rejection::Unauthorized);
            return plan;
        };
        if !connected {
            plan = plan.refuse(Rejection::NotConnected);
        }
        // With public works a road is a treasury project with a build time.
        let paid = match &self.scenario.public_works {
            Some(rules) => {
                let bill = self.road_bill(rules, &plan, kind);
                plan.cost_minor = self.works_cost(i, bill);
                plan.ticks = bill.ticks;
                let now = self.tick.next().unwrap_or(self.tick);
                self.plan_works(i, now, Crew::Roads, bill).map(|_| ())
            }
            None if kind != RoadKind::Street => Err(Rejection::Unauthorized),
            None => {
                plan.cost_minor = zoning.road_cell_minor * u64::from(plan.changed);
                AdministrationPayment::plan(&self.nations[i], plan.cost_minor).map(|_| ())
            }
        };
        plan.outcome = plan.outcome.and(paid);
        plan
    }

    /// What taking up the roads along the path would do and cost now.
    pub fn plan_removal(&self, nation: NationId, path: &RoadPath) -> RoadPlan {
        let i = self.scenario.map.slot(nation);
        let mut steps: Vec<_> = once(path)
            .map(|cell| {
                let step = match self.land_use.at(cell) {
                    CellUse::Road(_) if self.scenario.map.land(cell).owner != nation => {
                        RoadStep::Refused(Rejection::NoEligibleSite)
                    }
                    CellUse::Road(_) => RoadStep::Remove,
                    CellUse::RoadWorks(_) | CellUse::Widening { .. } => {
                        RoadStep::Refused(Rejection::AlreadyPending)
                    }
                    _ => RoadStep::Keep,
                };
                (cell, step)
            })
            .collect();
        let gone: BTreeSet<_> = steps
            .iter()
            .filter(|(_, s)| *s == RoadStep::Remove)
            .map(|(c, _)| c.coordinates())
            .collect();
        // A bridge without a shore, or without a part of it.
        let hangs = |c: Cell| {
            self.scenario.map.is_water(c)
                && self.land_use.at(c).is_paved()
                && !gone.contains(&c.coordinates())
        };
        for (cell, step) in &mut steps {
            if *step != RoadStep::Remove {
                continue;
            }
            if cell.neighbours().any(hangs) {
                *step = RoadStep::Refused(Rejection::NoLanding);
            } else if cell.neighbours().any(|c| self.strands(i, c, &gone)) {
                *step = RoadStep::Refused(Rejection::CutsOff);
            }
        }
        let mut plan = RoadPlan::new(steps);
        let Some(zoning) = &self.scenario.zoning else {
            plan.outcome = Err(Rejection::Unauthorized);
            return plan;
        };
        if self.splits(nation, &gone) {
            plan = plan.refuse(Rejection::CutsOff);
        }
        plan.cost_minor = zoning.zone_minor;
        let paid = AdministrationPayment::plan(&self.nations[i], plan.cost_minor);
        plan.outcome = plan.outcome.and(paid.map(|_| ()));
        plan
    }

    fn road_bill(&self, rules: &PublicWorksRules, plan: &RoadPlan, kind: RoadKind) -> Bill {
        let map = &self.scenario.map;
        let wet = plan.changing().filter(|&c| map.is_water(c)).count() as u32;
        let bridge = rules.bridges.unwrap_or(rules.roads);
        rules.roads.of(kind).of(plan.changed - wet) + bridge.of(kind).of(wet)
    }

    /// Check every stretch of the path over water, and add up their metres. One
    /// that nothing changes on is a bridge already.
    fn span(&self, path: &RoadPath, steps: &mut [(Cell, RoadStep)]) -> u32 {
        let map = &self.scenario.map;
        let places = (0..).zip(&*steps).map(|(i, s)| (s.0.coordinates(), i));
        let places: BTreeMap<_, usize> = places.collect();
        let place = |c: &Cell| places[&c.coordinates()];
        let way: Vec<Cell> = path.cells().collect();
        let mut metres = 0;
        let mut end = 0;
        for run in way.chunk_by(|a, b| map.is_water(*a) == map.is_water(*b)) {
            let start = end;
            end += run.len();
            if !map.is_water(run[0]) || !run.iter().any(|c| steps[place(c)].1.changes()) {
                continue;
            }
            // From the land before it to the land behind it, where there is any.
            let shores = [start.checked_sub(1), Some(end).filter(|&e| e < way.len())];
            let [a, b] = [(0, start), (1, end - 1)]
                .map(|(k, own)| way[shores[k].unwrap_or(own)].coordinates());
            let far = a.0.abs_diff(b.0).pow(2) + a.1.abs_diff(b.1).pow(2);
            let long = (far * CELL_METRES.pow(2)).isqrt();
            metres += long.saturating_sub(CELL_METRES);
            let reason = if far > BRIDGE_REACH.pow(2) || run.len() > BRIDGE_CELLS {
                Rejection::BridgeTooLong
            } else if shores.contains(&None) {
                Rejection::NoLanding
            } else {
                continue;
            };
            for cell in run {
                let step = &mut steps[place(cell)].1;
                if step.changes() {
                    *step = RoadStep::Refused(reason);
                }
            }
        }
        metres
    }

    fn road_step(&self, i: usize, cell: Cell, kind: RoadKind) -> RoadStep {
        let n = &self.nations[i];
        let land = self.scenario.map.land(cell);
        let works = self.scenario.public_works.as_ref();
        let bridge = works.is_some_and(|w| w.bridges.is_some()) && self.scenario.map.is_water(cell);
        if land.owner != n.id || !(land.buildable || bridge) {
            return RoadStep::Refused(Rejection::NoEligibleSite);
        }
        match self.land_use.at(cell).planned_road() {
            Some(here) if here >= kind => RoadStep::Keep,
            Some(_) => RoadStep::Widen,
            None if self.built(i, cell) || self.land_use.at(cell) == CellUse::Square => {
                RoadStep::Refused(Rejection::Occupied)
            }
            None => RoadStep::New,
        }
    }

    fn built(&self, i: usize, cell: Cell) -> bool {
        self.scenario.towns[i].at(cell).is_some() || !self.nations[i].vacant(cell)
    }

    /// A road of the nation, finished or not. The crew works in order, so a
    /// road that is ordered now finds the one before it finished.
    fn paved_by(&self, nation: NationId, cell: Cell) -> bool {
        self.land_use.at(cell).is_paved() && self.scenario.map.land(cell).owner == nation
    }

    /// Whether something stands on a lot whose only roads are `gone`.
    fn strands(&self, i: usize, lot: Cell, gone: &BTreeSet<(u32, u32)>) -> bool {
        let nation = self.nations[i].id;
        let left = |c: Cell| {
            self.land_use.at(c).road().is_some()
                && self.scenario.map.land(c).owner == nation
                && !self.scenario.map.is_water(c)
                && !gone.contains(&c.coordinates())
        };
        self.scenario.map.land(lot).owner == nation
            && (self.built(i, lot) || self.land_use.at(lot) == CellUse::Square)
            && !lot.neighbours().any(left)
    }

    /// Whether roads that met through the ones `gone` no longer reach each other.
    fn splits(&self, nation: NationId, gone: &BTreeSet<(u32, u32)>) -> bool {
        let cell = |(x, z)| Cell::new(x, z).expect("a cell of the path");
        let left = |c: &Cell| self.paved_by(nation, *c) && !gone.contains(&c.coordinates());
        let mut rest = gone.clone();
        while let Some(first) = rest.pop_first() {
            // The roads around one piece of what goes.
            let mut piece = vec![cell(first)];
            let mut around = BTreeSet::new();
            while let Some(at) = piece.pop() {
                for c in at.neighbours() {
                    if rest.remove(&c.coordinates()) {
                        piece.push(c);
                    } else if left(&c) {
                        around.insert(c.coordinates());
                    }
                }
            }
            let Some(start) = around.pop_first() else {
                continue;
            };
            let mut seen = BTreeSet::from([start]);
            let mut open = vec![cell(start)];
            while let (Some(at), false) = (open.pop(), around.is_empty()) {
                for c in at.neighbours().filter(left) {
                    if seen.insert(c.coordinates()) {
                        around.remove(&c.coordinates());
                        open.push(c);
                    }
                }
            }
            if !around.is_empty() {
                return true;
            }
        }
        false
    }
}

impl Simulation {
    pub(super) fn build_road(
        &mut self,
        tick: Tick,
        id: RequestId,
        nation: NationId,
        path: RoadPath,
        kind: RoadKind,
    ) -> Result<(), Rejection> {
        let i = self.governor_slot(id.actor, nation)?;
        let plan = self.snapshot().plan_road(nation, &path, kind);
        plan.outcome?;
        let cells = plan.changed;
        if let Some(rules) = &self.scenario.public_works {
            let bill = self.snapshot().road_bill(rules, &plan, kind);
            let works = self.snapshot().plan_works(i, tick, Crew::Roads, bill)?;
            for cell in plan.changing() {
                let next = match self.land_use.at(cell) {
                    CellUse::Road(from) | CellUse::Widening { from, .. } => {
                        CellUse::Widening { from, to: kind }
                    }
                    _ => CellUse::RoadWorks(kind),
                };
                self.land_use.set(cell, next);
                self.refresh_candidate(cell);
            }
            self.start_works(tick, i, id, Work::Road { path, kind, cells }, works);
            return Ok(());
        }
        let amount_minor = plan.cost_minor;
        let payment = AdministrationPayment::plan(&self.nations[i], amount_minor)?;
        payment.commit(&mut Arc::make_mut(&mut self.nations)[i]);
        self.open_road(i, plan.changing(), kind);
        self.emit(tick, id, nation, Fact::AdministrationPaid { amount_minor });
        self.emit(tick, id, nation, Fact::RoadBuilt { path, cells });
        Ok(())
    }

    /// Roads that are done open to traffic and to the lots beside them.
    pub(super) fn open_road(
        &mut self,
        i: usize,
        cells: impl IntoIterator<Item = Cell>,
        kind: RoadKind,
    ) {
        let cells: Vec<Cell> = cells.into_iter().collect();
        for &cell in &cells {
            if let Some(old) = self.land_use.at(cell).road() {
                *self.road_count(i, cell, old) -= 1;
            }
            self.land_use.set(cell, CellUse::Road(kind));
            *self.road_count(i, cell, kind) += 1;
        }
        self.refresh_around(&cells);
    }

    /// The cells of a finished road order that still wait for it. A wider road
    /// ordered later over the same cells keeps them until it is done.
    pub(super) fn finish_road(&mut self, i: usize, path: &RoadPath, kind: RoadKind) {
        let waits = |c: &Cell| match self.land_use.at(*c) {
            CellUse::RoadWorks(to) | CellUse::Widening { to, .. } => to == kind,
            _ => false,
        };
        let cells: Vec<Cell> = once(path).filter(waits).collect();
        self.open_road(i, cells, kind);
    }

    pub(super) fn remove_road(
        &mut self,
        tick: Tick,
        id: RequestId,
        nation: NationId,
        path: RoadPath,
    ) -> Result<(), Rejection> {
        let i = self.governor_slot(id.actor, nation)?;
        let plan = self.snapshot().plan_removal(nation, &path);
        plan.outcome?;
        let amount_minor = plan.cost_minor;
        let payment = AdministrationPayment::plan(&self.nations[i], amount_minor)?;
        payment.commit(&mut Arc::make_mut(&mut self.nations)[i]);
        let cells: Vec<Cell> = plan.changing().collect();
        for &cell in &cells {
            if let Some(kind) = self.land_use.at(cell).road() {
                *self.road_count(i, cell, kind) -= 1;
            }
            self.land_use.set(cell, CellUse::Unzoned);
        }
        self.refresh_around(&cells);
        if amount_minor > 0 {
            self.emit(tick, id, nation, Fact::AdministrationPaid { amount_minor });
        }
        let cells = plan.changed;
        self.emit(tick, id, nation, Fact::RoadRemoved { cells });
        Ok(())
    }

    /// How many finished cells like this one the nation keeps up.
    pub(super) fn road_count(&mut self, i: usize, cell: Cell, kind: RoadKind) -> &mut u32 {
        let bridge = self.scenario.map.is_water(cell);
        &mut self.road_cells[i][usize::from(bridge)][kind as usize]
    }

    /// Lots on and beside these cells may be reachable now, or no longer.
    fn refresh_around(&mut self, cells: &[Cell]) {
        for &cell in cells {
            self.refresh_candidate(cell);
            for lot in cell.neighbours() {
                self.refresh_candidate(lot);
            }
        }
    }
}
