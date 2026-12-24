//! Roads that a governor lays, changes and takes up. One plan answers both what
//! an order would do and what it does, so a preview cannot disagree with the
//! rules. See [ADR 0050](../../../docs/adr/0050-free-roads.md). How roads lie
//! and meet is in `game_core::net`.
use crate::{
    LandUse, Razed, Simulation, Snapshot, WorldMap, economy::AdministrationPayment,
    land_use::boxes_along,
};
use game_core::{
    NationId, Tick,
    commands::{Fact, Rejection, RequestId},
    curve::{Line, Point, Way},
    grid::Cell,
    net::{LOOK, Piece, RoadNet, SHORTEST, Segment, cell_of, taken},
    plot::Loss,
    road::{Course, Picked, RoadKind, Tier},
};
use serde::Deserialize;
use std::{collections::BTreeSet, sync::Arc};

/// Metres of water that the longest bridge crosses, from shore to shore.
pub const LONGEST_BRIDGE: u32 = 192;
/// Metres of road in one order.
pub const LONGEST_ROAD: u32 = 4_096;
/// Stretches of 16 metres in the dearest order, at its kind's percentage.
pub(crate) const LONGEST_BILL: u64 = LONGEST_ROAD as u64 / 16 * 3;
/// What a price or an upkeep is quoted for: 16 metres, in centimetres, at 100%.
const QUOTED: u64 = 1_600 * 100;

/// A setting for each tier of road.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PerKind<T> {
    pub lane: T,
    pub street: T,
    pub avenue: T,
}

impl<T: Copy> PerKind<T> {
    pub fn of(&self, kind: RoadKind) -> T {
        match kind.spec().tier {
            Tier::Lane => self.lane,
            Tier::Street => self.street,
            Tier::Avenue => self.avenue,
        }
    }
}

/// What 16 metres of a road or a bridge cost, before its kind's percentage.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoadTerms {
    pub material_units: u32,
    pub wage_minor: u64,
}

impl RoadTerms {
    pub(crate) fn validate(&self, price: u64) -> Result<(), String> {
        if self.material_units == 0 || self.wage_minor == 0 {
            return Err("public_works.roads: units and wages must be positive".into());
        }
        let units = u64::from(self.material_units).checked_mul(LONGEST_BILL);
        let cost = price
            .checked_mul(u64::from(self.material_units))
            .and_then(|m| m.checked_add(self.wage_minor))
            .and_then(|c| c.checked_mul(LONGEST_BILL));
        if units.is_none_or(|u| u32::try_from(u).is_err()) || cost.is_none() {
            return Err("public_works: cost overflow".into());
        }
        Ok(())
    }
}

/// Centimetres of road, times the percentage of their kind, by tier.
type Lengths = [u64; 3];

/// Roads on the ground, then bridges and roads above it.
pub(crate) type RoadLengths = [Lengths; 2];

/// What an amount quoted for 16 metres comes to, rounded up.
pub(crate) fn quoted(each: u64, length: u64) -> u64 {
    let whole = u128::from(each) * u128::from(length);
    whole.div_ceil(QUOTED.into()).min(u64::MAX.into()) as u64
}

fn is_wet(map: &WorldMap, p: Point) -> bool {
    cell_of(p).is_some_and(|c| map.is_water(c))
}

/// Centimetres of a line on the ground, and over water. Raised, all of it hangs.
fn lengths(map: &WorldMap, line: &Line, raised: bool) -> [u64; 2] {
    let mut wet = 0;
    let mut last = (is_wet(map, line.points()[0]), 0);
    for (p, along) in line.steps(LOOK) {
        let own = is_wet(map, p);
        if own && last.0 {
            wet += along - last.1;
        } else if own != last.0 {
            wet += (along - last.1) / 2;
        }
        last = (own, along);
    }
    if raised {
        wet = line.length();
    }
    [line.length() - wet, wet].map(|v| v as u64)
}

/// What each nation keeps up.
pub(crate) fn kept_up(map: &WorldMap, net: &RoadNet, nation: NationId) -> RoadLengths {
    let mut out = RoadLengths::default();
    for (id, road) in net.iter().filter(|(_, r)| r.owner == nation) {
        let spec = road.kind.spec();
        let line = net.line(id).expect("listed");
        for (own, long) in out.iter_mut().zip(lengths(map, line, road.is_raised())) {
            own[spec.tier as usize] += long * spec.percent;
        }
    }
    out
}

/// What an order would do, and what it takes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RoadPlan {
    /// The pieces of a new road, from its start, with those that are there.
    pub pieces: Vec<Piece>,
    /// Roads that an order changes or takes up.
    pub roads: Vec<u32>,
    /// Metres of road that change, and how many of them hang over water or
    /// over the ground.
    pub metres: u32,
    pub bridge_metres: u32,
    /// What the treasury pays now, at today's prices, with what the owners get
    /// for what is pulled down.
    pub cost_minor: u64,
    pub razed: Vec<Razed>,
    /// Whether the order would be taken now, or the first reason why not.
    pub outcome: Result<(), Rejection>,
    /// Where on the map that is.
    pub refused_at: Option<Point>,
    /// The roads and the lots afterwards, unless the course itself is wrong.
    pub land: Option<LandUse>,
    works: Works,
}

/// How an order for roads is paid.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct Works {
    units: u32,
    wages: u64,
    administration: u64,
}

impl RoadPlan {
    fn new() -> Self {
        Self {
            pieces: Vec::new(),
            roads: Vec::new(),
            metres: 0,
            bridge_metres: 0,
            cost_minor: 0,
            razed: Vec::new(),
            outcome: Ok(()),
            refused_at: None,
            land: None,
            works: Works::default(),
        }
    }

    fn refuse(&mut self, reason: Rejection, at: Option<Point>) {
        if self.outcome.is_ok() {
            (self.outcome, self.refused_at) = (Err(reason), at);
        }
    }

    pub fn homes(&self) -> u32 {
        self.razed.iter().map(|r| r.homes).sum()
    }

    pub fn jobs(&self) -> u32 {
        self.razed.iter().map(|r| r.jobs).sum()
    }
}

impl Snapshot {
    /// What a new road would do and cost now.
    pub fn plan_road(&self, nation: NationId, course: &Course, kind: RoadKind) -> RoadPlan {
        let mut plan = RoadPlan::new();
        let long: i64 = course.curves().map(|c| c.line().length()).sum();
        if long > i64::from(LONGEST_ROAD) * 100 {
            plan.refuse(Rejection::TooLong, Some(course.ends()[1]));
            return plan;
        }
        let trace = self.land_use.net().trace(course, kind);
        plan.pieces = trace.pieces.clone();
        if self.has_founding() && self.town_centre(nation).is_none() {
            // The town comes first, and every road leads to it.
            plan.refuse(Rejection::NotConnected, Some(course.ends()[0]));
        }
        self.check_ground(nation, kind, &mut plan);
        if let Some((reason, at)) = trace.refused {
            plan.refuse(reason, Some(at));
        }
        if trace.fresh().next().is_none() {
            plan.refuse(Rejection::Unchanged, None);
        }
        let map = &self.scenario.map;
        let mut work = [0; 2];
        for piece in trace.fresh() {
            let own = lengths(map, &piece.curve.line(), piece.rise != [0, 0]);
            work = [work[0] + own[0], work[1] + own[1]];
        }
        self.bill(nation, kind, work, &mut plan);
        // The preview shows the price of a road that cannot lie there, but not
        // what it would do to the houses.
        if plan.outcome.is_ok() {
            let mut net = self.land_use.net().clone();
            let new = net.lay(&trace, nation, kind);
            self.check_shores(&net, &new, &mut plan);
            let boxes = boxes_along(&net, new);
            self.settle(nation, net, boxes, &mut plan);
        }
        self.pay(nation, &mut plan);
        plan
    }

    /// What several roads would do and cost, laid one after another now. Those
    /// that are there already are left out.
    pub fn plan_roads(&self, nation: NationId, courses: &[Course], kind: RoadKind) -> RoadPlan {
        if let [one] = courses {
            return self.plan_road(nation, one, kind);
        }
        let mut now = self.clone();
        let mut all = RoadPlan::new();
        for course in courses {
            let own = now.plan_road(nation, course, kind);
            match own.outcome {
                Err(Rejection::Unchanged) => continue,
                // What all of them cost is what counts.
                Ok(()) | Err(Rejection::InsufficientFunds) => {}
                Err(reason) => all.refuse(reason, own.refused_at),
            }
            all.metres += own.metres;
            all.bridge_metres += own.bridge_metres;
            all.cost_minor = all.cost_minor.saturating_add(own.cost_minor);
            all.pieces.extend(own.pieces);
            let known = |r: &Razed| all.razed.iter().any(|o| o.cell == r.cell);
            let more: Vec<Razed> = own.razed.into_iter().filter(|r| !known(r)).collect();
            all.razed.extend(more);
            if let Some(land) = own.land {
                now.land_use = land;
            }
        }
        if all.pieces.is_empty() {
            all.refuse(Rejection::Unchanged, None);
        }
        all.land = Some(now.land_use);
        self.pay(nation, &mut all);
        all
    }

    /// What it would do and cost now to give roads another kind, or to turn the
    /// way that their traffic runs.
    pub fn plan_change(
        &self,
        nation: NationId,
        roads: &Picked,
        kind: RoadKind,
        turn: bool,
    ) -> RoadPlan {
        let mut plan = RoadPlan::new();
        let mut net = self.land_use.net().clone();
        let map = &self.scenario.map;
        let mut work = [0; 2];
        for &id in roads.ids() {
            let Some(own) = self.own_road(nation, id, &mut plan) else {
                continue;
            };
            if own.kind == kind && !turn {
                continue;
            }
            plan.roads.push(id);
            let line = net.line(id).expect("its own").clone();
            if own.kind == kind {
                net.change(id, kind, turn);
                plan.metres += (line.length() / 100) as u32;
                continue;
            }
            let half = Some(own.curve.at(game_core::curve::ONE / 2));
            if line.tightest().is_some_and(|r| r < kind.spec().radius) {
                plan.refuse(Rejection::TooSharp, half);
            }
            if let Some(at) = self.off_ground(nation, kind, &line) {
                plan.refuse(Rejection::NoEligibleSite, Some(at));
            }
            if let Some(at) = self.on_harbour(kind, &line) {
                plan.refuse(Rejection::Occupied, Some(at));
            }
            if kind == RoadKind::Path && self.is_way_in(&own) {
                plan.refuse(Rejection::CutsOff, half);
            }
            let long = lengths(map, &line, own.is_raised());
            work = [work[0] + long[0], work[1] + long[1]];
            net.change(id, kind, turn);
        }
        if plan.roads.is_empty() {
            plan.refuse(Rejection::Unchanged, None);
        }
        if work[0] + work[1] > u64::from(LONGEST_ROAD) * 100 {
            plan.refuse(Rejection::TooLong, None);
            return plan;
        }
        self.bill(nation, kind, work, &mut plan);
        for &id in &plan.roads.clone() {
            if let Some(at) = crowded(&net, id) {
                plan.refuse(Rejection::TooClose, Some(at));
            }
        }
        let boxes = boxes_along(&net, plan.roads.iter().copied());
        self.settle(nation, net, boxes, &mut plan);
        self.pay(nation, &mut plan);
        plan
    }

    /// What taking up roads would do and cost now. Of a bridge all goes.
    pub fn plan_removal(&self, nation: NationId, roads: &Picked) -> RoadPlan {
        let mut plan = RoadPlan::new();
        let mut net = self.land_use.net().clone();
        let mut open = roads.ids().to_vec();
        let mut gone = BTreeSet::new();
        while let Some(id) = open.pop() {
            if gone.contains(&id) {
                continue;
            }
            let Some(own) = self.own_road(nation, id, &mut plan) else {
                continue;
            };
            gone.insert(id);
            if self.is_way_in(&own) {
                // Every road of the town leads to its harbour.
                plan.refuse(
                    Rejection::CutsOff,
                    Some(own.curve.at(game_core::curve::ONE / 2)),
                );
            }
            for end in [own.curve.a, own.curve.c] {
                if is_wet(&self.scenario.map, end) {
                    open.extend(net.at_node(end).iter().filter(|n| !gone.contains(n)));
                }
            }
        }
        plan.roads = gone.into_iter().collect();
        let boxes = boxes_along(&net, plan.roads.iter().copied());
        let mut long = 0;
        for &id in &plan.roads {
            long += net.line(id).map_or(0, Line::length);
            net.remove(id);
        }
        plan.metres = (long / 100) as u32;
        if let Some(zoning) = &self.scenario.zoning {
            plan.works.administration = zoning.zone_minor;
            plan.cost_minor = zoning.zone_minor;
        }
        self.settle(nation, net, boxes, &mut plan);
        self.pay(nation, &mut plan);
        plan
    }

    fn own_road(&self, nation: NationId, id: u32, plan: &mut RoadPlan) -> Option<Segment> {
        let own = self.land_use.net().get(id).filter(|r| r.owner == nation);
        if own.is_none() {
            // Another order was faster, or it was never there.
            plan.refuse(Rejection::NoEligibleSite, None);
        }
        own.copied()
    }

    /// The first place where the bed of a road leaves the nation's land, or
    /// where nothing can be built.
    fn off_ground(&self, nation: NationId, kind: RoadKind, line: &Line) -> Option<Point> {
        let map = &self.scenario.map;
        let works = self.scenario.public_works.as_ref();
        let bridges = works.is_some_and(|w| w.bridges.is_some());
        let wide = taken(kind).max(kind.half());
        let points: Vec<Point> = line.steps(LOOK).map(|(p, _)| p).collect();
        let fits = |p: Point, middle: bool| {
            cell_of(p).is_some_and(|c| {
                let land = map.land(c);
                let ground = !middle || land.buildable || (bridges && map.is_water(c));
                land.owner == nation && ground
            })
        };
        let ways = points.windows(2).map(|p| (p[1], p[0].to(p[1])));
        let first = points[0].to(points[1]);
        let mut ways = std::iter::once((points[0], first)).chain(ways);
        ways.find(|&(p, (x, z)): &(Point, Way)| {
            !fits(p, true)
                || !fits(p.along((-z, x), wide), false)
                || !fits(p.along((z, -x), wide), false)
        })
        .map(|(p, _)| p)
    }

    /// The land under a new road, and the water that it crosses.
    fn check_ground(&self, nation: NationId, kind: RoadKind, plan: &mut RoadPlan) {
        let map = &self.scenario.map;
        let works = self.scenario.public_works.as_ref();
        // Where the water began, and whether anything new lies over it.
        let mut wet: Option<(Point, i64, bool)> = None;
        let mut along = 0;
        for piece in plan.pieces.clone() {
            let line = piece.curve.line();
            if !piece.kept {
                if piece.rise != [0, 0] && works.is_none_or(|w| w.bridges.is_none()) {
                    plan.refuse(Rejection::Unauthorized, Some(piece.curve.a));
                }
                if let Some(at) = self.off_ground(nation, kind, &line) {
                    plan.refuse(Rejection::NoEligibleSite, Some(at));
                }
                if let Some(at) = self.on_harbour(kind, &line) {
                    plan.refuse(Rejection::Occupied, Some(at));
                }
            }
            for (p, own) in line.steps(LOOK) {
                if !is_wet(map, p) {
                    wet = None;
                    continue;
                }
                let (_, start, new) = wet.get_or_insert((p, along + own, false));
                *new |= !piece.kept;
                if *new && along + own - *start > i64::from(LONGEST_BRIDGE) * 100 {
                    plan.refuse(Rejection::BridgeTooLong, Some(p));
                }
            }
            along += line.length();
        }
    }

    /// Nothing ends over the water, and nothing meets a bridge there.
    fn check_shores(&self, net: &RoadNet, new: &[u32], plan: &mut RoadPlan) {
        let ends = new.iter().filter_map(|&id| net.get(id));
        for end in ends.flat_map(|r| [r.curve.a, r.curve.c]) {
            if is_wet(&self.scenario.map, end) && net.at_node(end).len() != 2 {
                plan.refuse(Rejection::NoLanding, Some(end));
            }
        }
    }

    /// Lay out the lots around other roads, and find out who has to go.
    fn settle(&self, nation: NationId, net: RoadNet, boxes: Vec<[Point; 2]>, plan: &mut RoadPlan) {
        let map = &self.scenario.map;
        let mut land = self.land_use.clone();
        let changes = land.set_net(map, net, boxes, |c| self.built(c));
        for (cell, why) in changes.lost {
            let at = Some(game_core::net::middle(cell));
            if map.land(cell).owner != nation {
                plan.refuse(Rejection::TooClose, at);
            } else if why == Loss::NoRoad {
                plan.refuse(Rejection::CutsOff, at);
            } else if let Some(own) = self.razed(nation, cell) {
                plan.cost_minor = plan.cost_minor.saturating_add(own.paid_minor);
                plan.razed.push(own);
            }
        }
        plan.land = Some(land);
    }

    fn built(&self, cell: Cell) -> bool {
        let i = self.scenario.map.slot(self.scenario.map.land(cell).owner);
        self.scenario.stands(i, &self.nations[i], cell)
    }

    /// The price of so much road on the ground and in the air.
    fn bill(&self, nation: NationId, kind: RoadKind, work: [u64; 2], plan: &mut RoadPlan) {
        let i = self.scenario.map.slot(nation);
        let percent = kind.spec().percent;
        plan.metres += ((work[0] + work[1]) / 100) as u32;
        plan.bridge_metres = (work[1] / 100) as u32;
        let Some(zoning) = &self.scenario.zoning else {
            // No road is ordered here at all, whatever else is wrong with it.
            (plan.outcome, plan.refused_at) = (Err(Rejection::Unauthorized), None);
            return;
        };
        let work = work.map(|cm| cm * percent);
        if work == [0, 0] {
            plan.works.administration = zoning.zone_minor;
            plan.cost_minor = zoning.zone_minor;
            return;
        }
        let Some(rules) = &self.scenario.public_works else {
            if kind != RoadKind::Street {
                plan.refuse(Rejection::Unauthorized, None);
            }
            plan.works.administration = quoted(zoning.road_cell_minor, work[0]);
            plan.cost_minor = plan.works.administration;
            return;
        };
        let terms = [rules.roads, rules.bridges.unwrap_or(rules.roads)].map(|t| t.of(kind));
        let sum = |each: fn(&RoadTerms) -> u64| -> u64 {
            let parts = terms.iter().zip(work);
            parts.map(|(t, long)| quoted(each(t), long)).sum()
        };
        // Bounded at load for the longest road.
        plan.works.units = sum(|t| t.material_units.into()) as u32;
        plan.works.wages = sum(|t| t.wage_minor);
        let price = crate::trade::material_price(&self.scenario, &self.nations, i);
        let quote = crate::trade::quote(&self.scenario, &self.nations, i, plan.works.units);
        // Material that nobody sells counts at the nation's own price.
        let material = quote.map_or(price * u64::from(plan.works.units), |q| q.total);
        plan.cost_minor = material + plan.works.wages;
        if let Err(reason) = quote {
            plan.refuse(reason, None);
        }
    }

    fn pay(&self, nation: NationId, plan: &mut RoadPlan) {
        let funds = self.nation(nation).map_or(0, |n| n.treasury_minor);
        if funds < plan.cost_minor {
            plan.refuse(Rejection::InsufficientFunds, None);
        }
    }
}

/// Where a road that became wider runs into one that it does not meet.
fn crowded(net: &RoadNet, id: u32) -> Option<Point> {
    let (own, line) = (net.get(id)?, net.line(id)?);
    let half = own.kind.half();
    let ends = [own.curve.a, own.curve.c];
    let next: BTreeSet<u32> = ends.iter().flat_map(|&e| net.at_node(e)).copied().collect();
    let others = net.near(own.curve.bounds(), half + game_core::net::REACH);
    let mut others = others.into_iter().filter(|o| !next.contains(o));
    others.find_map(|other| {
        let (road, far) = (net.get(other)?, net.line(other)?);
        let need = half + road.kind.half() - 60;
        // Beds may run into each other close to the crossing they share.
        let near = |p: Point| ends.iter().any(|e| e.distance(p) < need * 3 + SHORTEST);
        let mut steps = line.steps(LOOK).filter(|(p, _)| !near(*p));
        steps.find_map(|(p, _)| {
            let foot = far.nearest(p);
            let level = |s: &Segment, share| i64::from(s.level(share));
            let apart = level(own, line.nearest(p).share) - level(road, foot.share);
            let clear = apart.abs() >= i64::from(game_core::road::HEADROOM);
            (foot.square < need * need && !clear).then_some(p)
        })
    })
}

impl Simulation {
    /// Take a plan's money, pull down what is in the way and put its roads on
    /// the map. Roads are open at once.
    fn carry_out(&mut self, tick: Tick, id: RequestId, i: usize, plan: &RoadPlan) {
        let nation = self.nations[i].id;
        let works = plan.works;
        if works.administration > 0 {
            let amount_minor = works.administration;
            let payment = AdministrationPayment::plan(&self.nations[i], amount_minor);
            // The validated map total bounds every recipient.
            let payment = payment.expect("the plan can be paid");
            payment.commit(&mut Arc::make_mut(&mut self.nations)[i]);
            self.emit(tick, id, nation, Fact::AdministrationPaid { amount_minor });
        }
        if works.units > 0 {
            let quote = self.quote_material(i, works.units).expect("planned");
            let n = &mut Arc::make_mut(&mut self.nations)[i];
            n.treasury_minor -= quote.total + works.wages;
            n.households_minor += works.wages;
            self.commit_material(i, &quote);
            self.emit_imports(tick, id, nation, &quote);
        }
        let opening = std::mem::replace(
            &mut self.land_use,
            plan.land.clone().expect("a plan that can be carried out"),
        );
        let changed = self.land_use.changed_cells(&opening);
        self.raze(tick, id, i, &plan.razed);
        for cell in changed {
            self.refresh_candidate(cell);
        }
        self.measure_roads(i);
    }

    /// What a nation keeps up, after its roads changed.
    pub(super) fn measure_roads(&mut self, i: usize) {
        let map = &self.scenario.map;
        self.road_lengths[i] = kept_up(map, self.land_use.net(), self.nations[i].id);
    }

    pub(super) fn build_road(
        &mut self,
        tick: Tick,
        id: RequestId,
        nation: NationId,
        course: &Course,
        kind: RoadKind,
    ) -> Result<(), Rejection> {
        let i = self.governor_slot(id.actor, nation)?;
        let plan = self.snapshot().plan_road(nation, course, kind);
        plan.outcome?;
        self.carry_out(tick, id, i, &plan);
        let fact = Fact::RoadBuilt {
            kind,
            metres: plan.metres,
            cost_minor: plan.road_cost(),
        };
        self.emit(tick, id, nation, fact);
        Ok(())
    }

    pub(super) fn change_road(
        &mut self,
        tick: Tick,
        id: RequestId,
        nation: NationId,
        roads: &Picked,
        (kind, turn): (RoadKind, bool),
    ) -> Result<(), Rejection> {
        let i = self.governor_slot(id.actor, nation)?;
        let plan = self.snapshot().plan_change(nation, roads, kind, turn);
        plan.outcome?;
        self.carry_out(tick, id, i, &plan);
        let fact = Fact::RoadChanged {
            kind,
            metres: plan.metres,
            cost_minor: plan.road_cost(),
        };
        self.emit(tick, id, nation, fact);
        Ok(())
    }

    pub(super) fn remove_road(
        &mut self,
        tick: Tick,
        id: RequestId,
        nation: NationId,
        roads: &Picked,
    ) -> Result<(), Rejection> {
        let i = self.governor_slot(id.actor, nation)?;
        let plan = self.snapshot().plan_removal(nation, roads);
        plan.outcome?;
        self.carry_out(tick, id, i, &plan);
        let metres = plan.metres;
        self.emit(tick, id, nation, Fact::RoadRemoved { metres });
        Ok(())
    }
}

impl RoadPlan {
    /// Without what the owners of buildings get.
    fn road_cost(&self) -> u64 {
        self.cost_minor - self.razed.iter().map(|r| r.paid_minor).sum::<u64>()
    }
}
