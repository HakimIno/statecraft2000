//! Opening city. Homes and workplaces that exist at tick zero are generated
//! once from the scenario and never change, so they live beside the map.
use crate::{Land, LandUse, Nation, WorldMap};
use game_core::{
    NationId,
    curve::{Curve, Point},
    grid::{CELLS_PER_SIDE, Cell},
    net::{LOOK, RoadNet, SHORTEST, cell_of, middle},
    plot::Plot,
    road::{Course, RoadKind},
};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TownRules {
    /// A block grid: one size of home and workplace on square blocks.
    #[serde(default)]
    home_slots: u32,
    #[serde(default)]
    workplace_jobs: u32,
    #[serde(default)]
    block_cells: u32,
    #[serde(default)]
    districts: Vec<District>,
    /// Drawn streets with a town and villages. Instead of districts.
    #[serde(default)]
    plans: Vec<Plan>,
}

#[derive(Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Plan {
    nation_id: u32,
    /// Centre lines as corner cells. The corners are rounded.
    streets: Vec<Vec<[u32; 2]>>,
    /// Those that are avenues.
    #[serde(default)]
    avenues: Vec<Vec<[u32; 2]>>,
    /// The town first, then its villages. Each fills the lots along the
    /// streets nearest its centre.
    places: Vec<Place>,
}

#[derive(Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Place {
    centre: [u32; 2],
    /// `[households, buildings]`, largest first.
    homes: Vec<[u32; 2]>,
    /// `[jobs, buildings]`, largest first.
    works: Vec<[u32; 2]>,
}

#[derive(Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct District {
    nation_id: u32,
    min: [u32; 2],
    end: [u32; 2],
}

/// Scenario identity of an opening structure: its nation and placement order.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct OpeningId {
    pub nation: NationId,
    pub index: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Use {
    Housing { slots: u32 },
    Work { jobs: u32 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Opening {
    pub id: OpeningId,
    pub cell: Cell,
    pub use_: Use,
}

/// One nation's opening structures in placement order, indexed by chunk.
#[derive(Clone, Default, Debug, Eq, PartialEq)]
pub struct Town {
    structures: Vec<Opening>,
    chunks: BTreeMap<usize, BTreeMap<usize, usize>>,
    /// District bounds and block size, for the gaps kept open between blocks.
    layout: Option<([u32; 2], [u32; 2], u32)>,
    /// Cells under drawn streets as `(z, x)`, and the town's centre.
    streets: BTreeSet<(u32, u32)>,
    heart: Option<[u32; 2]>,
}

impl Town {
    pub fn len(&self) -> usize {
        self.structures.len()
    }

    pub fn is_empty(&self) -> bool {
        self.structures.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Opening> {
        self.structures.iter()
    }

    pub fn at(&self, cell: Cell) -> Option<&Opening> {
        let (chunk, offset) = cell.chunk_address();
        let index = *self.chunks.get(&chunk)?.get(&offset)?;
        Some(&self.structures[index])
    }

    /// Local row-major order.
    pub fn in_chunk(&self, chunk: usize) -> impl Iterator<Item = &Opening> {
        self.chunks
            .get(&chunk)
            .into_iter()
            .flat_map(|entries| entries.values())
            .map(|&index| &self.structures[index])
    }

    /// A drawn street or a one-cell gap between the district's blocks. Both
    /// stay open for roads, so development areas skip them.
    pub fn is_street(&self, cell: Cell) -> bool {
        let (x, z) = cell.coordinates();
        let Some(([x0, z0], [x1, z1], block)) = self.layout else {
            return self.streets.contains(&(z, x));
        };
        (x0..x1).contains(&x)
            && (z0..z1).contains(&z)
            && ((x - x0) % (block + 1) == block || (z - z0) % (block + 1) == block)
    }

    /// Every street cell, row-major.
    pub fn streets(&self) -> impl Iterator<Item = Cell> + '_ {
        let ([x0, z0], [x1, z1], _) = self.layout.unwrap_or_default();
        (z0..z1)
            .flat_map(move |z| (x0..x1).map(move |x| (x, z)))
            .chain(self.streets.iter().map(|&(z, x)| (x, z)))
            .filter_map(|(x, z)| Cell::new(x, z))
            .filter(|&c| self.is_street(c))
    }

    /// Every block of the district as inclusive corners, row-major.
    pub fn blocks(&self) -> impl Iterator<Item = (Cell, Cell)> + '_ {
        let ([x0, z0], [x1, z1], block) = self.layout.unwrap_or_default();
        let period = block + 1;
        (z0..z1)
            .step_by(period as usize)
            .flat_map(move |z| (x0..x1).step_by(period as usize).map(move |x| (x, z)))
            .filter(move |&(x, z)| x + block <= x1 && z + block <= z1)
            .filter_map(move |(x, z)| {
                Some((Cell::new(x, z)?, Cell::new(x + block - 1, z + block - 1)?))
            })
    }

    /// The drawn town centre, else the mean cell of the opening structures,
    /// rounded down. Zero for no town.
    pub fn centre(&self) -> (u64, u64) {
        if let Some([x, z]) = self.heart {
            return (x.into(), z.into());
        }
        let (sx, sz) = self.structures.iter().fold((0_u64, 0_u64), |(sx, sz), o| {
            let (x, z) = o.cell.coordinates();
            (sx + u64::from(x), sz + u64::from(z))
        });
        let n = self.structures.len().max(1) as u64;
        (sx / n, sz / n)
    }

    pub fn slots(&self) -> u64 {
        self.sum(|u| match u {
            Use::Housing { slots } => slots,
            Use::Work { .. } => 0,
        })
    }

    pub fn jobs(&self) -> u64 {
        self.sum(|u| match u {
            Use::Work { jobs } => jobs,
            Use::Housing { .. } => 0,
        })
    }

    fn sum(&self, f: impl Fn(Use) -> u32) -> u64 {
        self.structures.iter().map(|s| u64::from(f(s.use_))).sum()
    }

    fn push(&mut self, opening: Opening) {
        let (chunk, offset) = opening.cell.chunk_address();
        self.chunks
            .entry(chunk)
            .or_default()
            .insert(offset, self.structures.len());
        self.structures.push(opening);
    }
}

impl TownRules {
    /// The opening structures of every nation, and the roads they stand on.
    /// Without a `[town]` table, capacities stay as scenario totals with no
    /// structures.
    pub fn build(
        rules: Option<&mut Self>,
        nations: &[Nation],
        map: &WorldMap,
        zoned: impl Fn(NationId, Cell) -> bool,
    ) -> Result<(Vec<Town>, LandUse), String> {
        let Some(rules) = rules else {
            return Ok((vec![Town::default(); nations.len()], LandUse::default()));
        };
        if !rules.plans.is_empty() {
            return rules.draw(nations, map, zoned);
        }
        if rules.home_slots == 0 || rules.workplace_jobs == 0 || rules.block_cells == 0 {
            return Err("town: home_slots, workplace_jobs and block_cells must be positive".into());
        }
        rules.districts.sort_by_key(|d| d.nation_id);
        if rules.districts.len() != nations.len() {
            return Err("town: expected exactly one district per nation".into());
        }
        let mut towns = vec![Town::default(); nations.len()];
        for (i, (d, n)) in rules.districts.iter().zip(nations).enumerate() {
            if d.nation_id != n.id.get() {
                return Err("town: expected exactly one district per nation".into());
            }
            let [x0, z0] = d.min;
            let [x1, z1] = d.end;
            if x0 >= x1 || z0 >= z1 || x1 > CELLS_PER_SIDE || z1 > CELLS_PER_SIDE {
                return Err(format!("town.districts[{i}]: invalid min/end cell bounds"));
            }
            for (total, unit, name) in [
                (n.housing_slots, rules.home_slots, "housing_slots"),
                (n.jobs, rules.workplace_jobs, "jobs"),
            ] {
                if !total.is_multiple_of(unit) {
                    return Err(format!(
                        "nation {}: {name} {total} is not a multiple of {unit}",
                        n.id.get()
                    ));
                }
            }
            let homes = n.housing_slots / rules.home_slots;
            let workplaces = n.jobs / rules.workplace_jobs;
            let needed = homes + workplaces;
            // Every (block + 1)th row and column stays open between blocks.
            let period = rules.block_cells + 1;
            let lots = (z0..z1)
                .flat_map(|z| (x0..x1).map(move |x| (x, z)))
                .filter(|&(x, z)| {
                    (x - x0) % period != rules.block_cells && (z - z0) % period != rules.block_cells
                })
                .map(|(x, z)| Cell::new(x, z).expect("validated district"))
                .filter(|&cell| {
                    map.land(cell)
                        == crate::Land {
                            owner: n.id,
                            buildable: true,
                        }
                });
            let town = &mut towns[i];
            town.layout = Some((d.min, d.end, rules.block_cells));
            for (index, cell) in (0..needed).zip(lots) {
                let use_ = if index < homes {
                    Use::Housing {
                        slots: rules.home_slots,
                    }
                } else {
                    Use::Work {
                        jobs: rules.workplace_jobs,
                    }
                };
                town.push(Opening {
                    id: OpeningId {
                        nation: n.id,
                        index,
                    },
                    cell,
                    use_,
                });
            }
            if town.len() != needed as usize {
                return Err(format!(
                    "town.districts[{i}]: room for {} buildable lots, {needed} needed",
                    town.len()
                ));
            }
        }
        let mut net = RoadNet::default();
        for (d, n) in rules.districts.iter().zip(nations) {
            for (a, b) in d.gaps(rules.block_cells, |c| is_open(map, n.id, c)) {
                let course =
                    Course::straight(middle(a), middle(b)).ok_or("town: road off the map")?;
                lay(&mut net, n.id, &course, RoadKind::Street)?;
            }
        }
        let built = |c: Cell| towns.iter().any(|t| t.at(c).is_some());
        let mut land = LandUse::default();
        land.open(map, net, built);
        Ok((towns, land))
    }

    /// Streets, a town and villages per nation. Lots inside an opening zone are
    /// left for developers.
    fn draw(
        &mut self,
        nations: &[Nation],
        map: &WorldMap,
        zoned: impl Fn(NationId, Cell) -> bool,
    ) -> Result<(Vec<Town>, LandUse), String> {
        if !self.districts.is_empty()
            || self.home_slots + self.workplace_jobs + self.block_cells > 0
        {
            return Err("town: give either districts or plans".into());
        }
        self.plans.sort_by_key(|p| p.nation_id);
        if self.plans.len() != nations.len()
            || self
                .plans
                .iter()
                .zip(nations)
                .any(|(p, n)| p.nation_id != n.id.get())
        {
            return Err("town: expected exactly one plan per nation".into());
        }
        let mut net = RoadNet::default();
        for (i, (plan, n)) in self.plans.iter().zip(nations).enumerate() {
            plan.lay(&mut net, map, n.id)
                .map_err(|reason| format!("town.plans[{i}]: {reason}"))?;
        }
        let mut land = LandUse::default();
        land.open(map, net, |_| false);
        let mut towns = vec![Town::default(); nations.len()];
        for (i, ((plan, n), town)) in self.plans.iter().zip(nations).zip(&mut towns).enumerate() {
            let fail = |reason: String| format!("town.plans[{i}]: {reason}");
            town.streets = (land.paved())
                .filter(|&c| map.land(c).owner == n.id)
                .map(|c| (c.coordinates().1, c.coordinates().0))
                .collect();
            let total = |of: fn(&Place) -> &Vec<[u32; 2]>| -> u64 {
                let sizes = plan.places.iter().flat_map(of);
                sizes.map(|&[a, b]| u64::from(a) * u64::from(b)).sum()
            };
            for (name, listed, nation) in [
                ("housing_slots", total(|p| &p.homes), n.housing_slots),
                ("jobs", total(|p| &p.works), n.jobs),
            ] {
                if listed != u64::from(nation) {
                    return Err(fail(format!("places hold {listed} {name}, not {nation}")));
                }
            }
            town.heart = plan.places.first().map(|p| p.centre);
            let left = |plot: &Plot| cell_of(plot.door()).is_some_and(|c| zoned(n.id, c));
            let mut lots: BTreeSet<(u32, u32)> = (land.plots().iter())
                .filter(|&(c, plot)| map.land(c).owner == n.id && !left(plot))
                .map(|(c, _)| c)
                .map(|c| (c.coordinates().1, c.coordinates().0))
                .collect();
            for (k, place) in plan.places.iter().enumerate() {
                let fail = |reason: String| fail(format!("places[{k}]: {reason}"));
                let uses = place.uses().map_err(fail)?;
                let mut near: Vec<_> = lots
                    .iter()
                    // Some lots stay open, for parks and later building.
                    .filter(|&&(z, x)| !scatter(x, z).is_multiple_of(9))
                    .map(|&(z, x)| (place.distance(x, z), z, x))
                    .collect();
                near.sort_unstable();
                if near.len() < uses.len() {
                    let (have, need) = (near.len(), uses.len());
                    return Err(fail(format!("room for {have} lots, {need} needed")));
                }
                for ((_, z, x), use_) in near.into_iter().zip(uses) {
                    lots.remove(&(z, x));
                    town.push(Opening {
                        id: OpeningId {
                            nation: n.id,
                            index: town.structures.len() as u32,
                        },
                        cell: Cell::new(x, z).expect("lot on the map"),
                        use_,
                    });
                }
            }
        }
        Ok((towns, land))
    }
}

fn is_open(map: &WorldMap, owner: NationId, cell: Cell) -> bool {
    let buildable = true;
    map.land(cell) == Land { owner, buildable }
}

fn lay(net: &mut RoadNet, owner: NationId, course: &Course, kind: RoadKind) -> Result<(), String> {
    let trace = net.trace(course, kind);
    if let Some((reason, at)) = trace.refused {
        let (x, z) = cell_of(at).map_or((0, 0), Cell::coordinates);
        return Err(format!("street at ({x}, {z}): {reason:?}"));
    }
    net.lay(&trace, owner, kind);
    Ok(())
}

impl District {
    /// The first and the last cell of every road between the blocks, columns
    /// first. Land that nobody can build on breaks a road in two.
    fn gaps(&self, block: u32, open: impl Fn(Cell) -> bool) -> Vec<(Cell, Cell)> {
        let ([x0, z0], [x1, z1]) = (self.min, self.end);
        let period = (block + 1) as usize;
        let mut lines: Vec<Vec<Cell>> = Vec::new();
        let cell = |x, z| Cell::new(x, z).expect("validated district");
        lines.extend(
            ((x0 + block)..x1)
                .step_by(period)
                .map(|x| (z0..z1).map(|z| cell(x, z)).collect()),
        );
        lines.extend(
            ((z0 + block)..z1)
                .step_by(period)
                .map(|z| (x0..x1).map(|x| cell(x, z)).collect()),
        );
        let runs = lines
            .iter()
            .flat_map(|l| l.chunk_by(|&a, &b| open(a) == open(b)));
        let runs = runs.filter(|r| r.len() > 1 && open(r[0]));
        runs.map(|r| (r[0], r[r.len() - 1])).collect()
    }
}

/// Centimetres between the end of a drawn street and the street it means. Their
/// cells share a side.
const MEANT: i64 = 2_400;
/// The most that is cut off a corner on both sides, in centimetres.
const ROUNDED: i64 = 3_000;
/// Bounds the work of one plan, in centimetres.
const MOST_STREETS: i64 = 6_400_000;

impl Plan {
    /// Put the streets on the map. One that ends on another follows it.
    fn lay(&self, net: &mut RoadNet, map: &WorldMap, owner: NationId) -> Result<(), String> {
        let mut all: Vec<(Vec<Point>, RoadKind)> = Vec::new();
        for (list, kind) in [
            (&self.avenues, RoadKind::Avenue),
            (&self.streets, RoadKind::Street),
        ] {
            for street in list {
                let corners = street.iter().map(|&[x, z]| Cell::new(x, z).map(middle));
                let corners: Option<Vec<Point>> = corners.collect();
                let corners = corners.ok_or("a street is not on the nation's buildable land")?;
                if corners.len() < 2 || corners.windows(2).any(|c| c[0] == c[1]) {
                    return Err("a street needs two corners or more, all different".into());
                }
                all.push((corners, kind));
            }
        }
        let long = |c: &[Point]| c.windows(2).map(|p| p[0].distance(p[1])).sum::<i64>();
        if all.iter().map(|(c, _)| long(c)).sum::<i64>() > MOST_STREETS {
            return Err("more streets than 64 km".into());
        }
        let mut ends = Vec::new();
        while !all.is_empty() {
            let ends_on = |street: &[Point], other: &[Point]| {
                [street[0], street[street.len() - 1]].iter().any(|end| {
                    let ends = [other[0], other[other.len() - 1]];
                    let legs = other.windows(2);
                    let mut near = legs.map(|l| Curve::straight(l[0], l[1]).line().nearest(*end));
                    !ends.contains(end) && near.any(|f| f.square <= MEANT * MEANT)
                })
            };
            let waits = |k: usize| {
                let others = all.iter().enumerate().filter(|&(j, _)| j != k);
                others.into_iter().any(|(_, (o, _))| ends_on(&all[k].0, o))
            };
            let next = (0..all.len()).find(|&k| !waits(k)).unwrap_or(0);
            let (mut corners, kind) = all.remove(next);
            for end in [0, corners.len() - 1] {
                if let Some((_, foot)) = net.nearest(corners[end], MEANT) {
                    corners[end] = foot.at;
                } else {
                    ends.push(corners[end]);
                }
            }
            for legs in rounded(&corners).chunks(Course::MOST) {
                for (p, _) in legs
                    .iter()
                    .flat_map(|c| c.line().steps(LOOK).collect::<Vec<_>>())
                {
                    let cell = cell_of(p).expect("between corners on the map");
                    if !is_open(map, owner, cell) {
                        let (x, z) = cell.coordinates();
                        return Err(format!(
                            "street at ({x}, {z}) is not on the nation's buildable land"
                        ));
                    }
                }
                let course = Course::of(legs, [0, 0]).expect("legs on the map");
                lay(net, owner, &course, kind)?;
            }
        }
        // Streets that end on each other in a circle, or on one that came later.
        for end in ends {
            let &[own] = net.at_node(end) else { continue };
            let mut others = net.clone();
            others.remove(own);
            if let Some((_, foot)) = others.nearest(end, MEANT) {
                let course = Course::straight(end, foot.at).expect("on the map");
                lay(net, owner, &course, RoadKind::Street)?;
            }
        }
        Ok(())
    }
}

/// A line through corners as straight parts and bends between them.
fn rounded(corners: &[Point]) -> Vec<Curve> {
    let mut out = Vec::new();
    let mut from = corners[0];
    for c in corners.windows(3) {
        let half = |other: Point| c[1].distance(other) / 2;
        let cut = half(c[0]).min(half(c[2])).min(ROUNDED);
        let [mut a, b] = [c[0], c[2]].map(|other| c[1].along(c[1].to(other), cut));
        if from.distance(a) >= SHORTEST {
            out.push(Curve::straight(from, a));
        } else {
            a = from;
        }
        out.push(Curve { a, b: c[1], c: b });
        from = b;
    }
    let end = corners[corners.len() - 1];
    match out.last_mut() {
        Some(last) if from.distance(end) < SHORTEST => last.c = end,
        _ => out.push(Curve::straight(from, end)),
    }
    out
}

impl Place {
    /// What stands on the place's lots, from the centre outward. Workplaces
    /// crowd the centre and thin out toward four fifths of the way. Homes fill
    /// the other lots, the largest first.
    fn uses(&self) -> Result<Vec<Use>, String> {
        let sizes = |list: &[[u32; 2]], name: &str| -> Result<Vec<u32>, String> {
            if list.iter().flatten().any(|&n| n == 0) || !list.is_sorted_by(|a, b| a[0] > b[0]) {
                return Err(format!("{name}: expected positive sizes, largest first"));
            }
            Ok(list
                .iter()
                .flat_map(|&[size, count]| std::iter::repeat_n(size, count as usize))
                .collect())
        };
        let (homes, works) = (sizes(&self.homes, "homes")?, sizes(&self.works, "works")?);
        let lots = homes.len() + works.len();
        let mut out = Vec::with_capacity(lots);
        let mut homes = homes.into_iter().map(|slots| Use::Housing { slots });
        let shops = works.len();
        for (j, jobs) in works.into_iter().enumerate() {
            let at = lots * 4 * j * j / (5 * shops * shops);
            while out.len() < at {
                let Some(home) = homes.next() else { break };
                out.push(home);
            }
            out.push(Use::Work { jobs });
        }
        out.extend(homes);
        Ok(out)
    }

    /// Squared distance to the centre, blurred by up to a quarter so that
    /// sizes mix instead of forming rings.
    fn distance(&self, x: u32, z: u32) -> u64 {
        let [cx, cz] = self.centre;
        let d = u64::from(x.abs_diff(cx)).pow(2) + u64::from(z.abs_diff(cz)).pow(2);
        d * u64::from(96 + (scatter(x, z) >> 8) % 64)
    }
}

/// A fixed pattern over the map. It never depends on the session seed.
fn scatter(x: u32, z: u32) -> u32 {
    let a = x.wrapping_mul(0x9e37_79b1) ^ z.wrapping_mul(0x85eb_ca77);
    let b = (a ^ (a >> 15)).wrapping_mul(0x2c1b_3c6d);
    b ^ (b >> 13)
}

#[cfg(test)]
mod tests {
    use crate::{DEFAULT_SCENARIO, Simulation, TERM_SCENARIO, Use};
    use game_core::grid::Cell;

    #[test]
    fn fixture_town_realizes_every_opening_slot_and_job() {
        let snapshot = Simulation::new(42).snapshot();
        for &id in snapshot.nations() {
            let n = snapshot.nation(id).unwrap();
            let town = snapshot.town(id).unwrap();
            assert_eq!(town.slots(), u64::from(n.housing_slots));
            assert_eq!(town.jobs(), u64::from(n.jobs));
            let homes = town
                .iter()
                .filter(|o| matches!(o.use_, Use::Housing { .. }));
            assert_eq!(homes.count() as u32, n.housing_slots / 10);
            for (i, o) in town.iter().enumerate() {
                assert_eq!((o.id.nation, o.id.index), (id, i as u32));
                assert_eq!(snapshot.map().land(o.cell).owner, id);
                assert_eq!(town.at(o.cell), Some(o));
            }
        }
        let first = snapshot.town(snapshot.nations()[0]).unwrap();
        let cells: Vec<_> = first.iter().take(5).map(|o| o.cell.coordinates()).collect();
        assert_eq!(cells, [(60, 80), (61, 80), (62, 80), (63, 80), (65, 80)]);
        for gap in [(64, 80), (60, 84), (99, 119)] {
            let cell = Cell::new(gap.0, gap.1).unwrap();
            assert!(first.at(cell).is_none() && first.is_street(cell), "{gap:?}");
        }
        assert!(!first.is_street(Cell::new(60, 80).unwrap()));
        assert!(
            !first.is_street(Cell::new(104, 84).unwrap()),
            "outside the district"
        );
        assert!(
            first.at(Cell::new(98, 118).unwrap()).is_none(),
            "unused lot"
        );
        assert!(!first.is_street(Cell::new(98, 118).unwrap()));
    }

    #[test]
    fn chunk_index_matches_a_full_scan() {
        let snapshot = Simulation::new(42).snapshot();
        let town = snapshot.town(snapshot.nations()[0]).unwrap();
        let mut seen = 0;
        for chunk in 0..game_core::grid::CHUNK_COUNT {
            let local: Vec<_> = town.in_chunk(chunk).collect();
            let mut keys: Vec<_> = local.iter().map(|o| o.cell.chunk_address().1).collect();
            assert!(keys.is_sorted(), "row-major within chunk {chunk}");
            keys.dedup();
            assert_eq!(keys.len(), local.len());
            assert!(local.iter().all(|o| o.cell.chunk_address().0 == chunk));
            seen += local.len();
        }
        assert_eq!(seen, town.len());
    }

    fn load(edit: (&str, &str)) -> Result<Simulation, String> {
        assert!(DEFAULT_SCENARIO.contains(edit.0), "{}", edit.0);
        Simulation::from_toml(&DEFAULT_SCENARIO.replacen(edit.0, edit.1, 1), None)
    }

    #[test]
    fn invalid_towns_are_rejected_before_the_session_starts() {
        for (edit, reason) in [
            (("home_slots = 10", "home_slots = 0"), "must be positive"),
            (
                ("housing_slots = 3800", "housing_slots = 3805"),
                "not a multiple of 10",
            ),
            (("jobs = 6800", "jobs = 6810"), "not a multiple of 50"),
            (
                (
                    "min = [60, 80]\nend = [100, 120]",
                    "min = [60, 80]\nend = [100, 90]",
                ),
                "room for",
            ),
            (
                (
                    "min = [60, 80]\nend = [100, 120]",
                    "min = [60, 480]\nend = [100, 520]",
                ),
                "room for",
            ),
            (
                (
                    "min = [60, 80]\nend = [100, 120]",
                    "min = [60, 80]\nend = [60, 120]",
                ),
                "bounds",
            ),
            (
                ("nation_id = 1\nmin", "nation_id = 9\nmin"),
                "one district per nation",
            ),
            (
                ("sites = [{ cell = [110, 100]", "sites = [{ cell = [60, 80]"),
                "opening",
            ),
        ] {
            let err = load(edit).err().unwrap_or_default();
            assert!(err.contains(reason), "{edit:?}: {err}");
        }
    }

    /// Edits the first match after `from`, which names a part of the plan.
    fn edited(from: &str, old: &str, new: &str) -> Result<Simulation, String> {
        let at = TERM_SCENARIO.find(from).expect(from);
        let at = at + TERM_SCENARIO[at..].find(old).expect(old);
        let mut text = TERM_SCENARIO.to_string();
        text.replace_range(at..at + old.len(), new);
        Simulation::from_toml(&text, None)
    }

    #[test]
    fn invalid_plans_are_rejected_before_the_session_starts() {
        for (from, old, new, reason) in [
            (
                "[[town.plans]]",
                "nation_id = 1",
                "nation_id = 9",
                "one plan per nation",
            ),
            (
                "[[town.plans]]",
                "nation_id = 1",
                "nation_id = 2",
                "one plan per nation",
            ),
            (
                "streets = [",
                "    [[",
                "    [[80, 495], [81, 495]],\n    [[",
                "buildable land",
            ),
            (
                "streets = [",
                "    [[",
                "    [[80, 98], [580, 98]],\n    [[",
                "buildable land",
            ),
            (
                "streets = [",
                "    [[",
                "    [[80, 98], [1000, 98]],\n    [[",
                "buildable land",
            ),
            (
                "places = [",
                "homes = [[20, ",
                "homes = [[21, ",
                "housing_slots, not 3800",
            ),
            (
                "places = [",
                "works = [[100, ",
                "works = [[101, ",
                "jobs, not 6800",
            ),
            ("places = [", ", [1, ", ", [30, ", "housing_slots, not 3800"),
            (
                "[town]",
                "[town]",
                "[town]\nhome_slots = 10",
                "either districts or plans",
            ),
        ] {
            let err = edited(from, old, new).err().unwrap_or_default();
            assert!(err.contains(reason), "{new}: {err}");
        }
        // Sizes out of order, with the same total.
        let at = TERM_SCENARIO.find("works = [[15, 4]]").expect("a village");
        let mut text = TERM_SCENARIO.to_string();
        text.replace_range(at..at + 17, "works = [[15, 2], [15, 2]]");
        let err = Simulation::from_toml(&text, None).err().unwrap();
        assert!(err.contains("largest first"), "{err}");
    }

    #[test]
    fn scenarios_without_a_town_keep_capacity_totals_and_no_structures() {
        let start = DEFAULT_SCENARIO.find("[town]").unwrap();
        let end = DEFAULT_SCENARIO.find("# Stocks are whole units").unwrap();
        let mut legacy = DEFAULT_SCENARIO.to_string();
        legacy.replace_range(start..end, "");
        let snapshot = Simulation::from_toml(&legacy, None).unwrap().snapshot();
        let id = snapshot.nations()[0];
        assert!(snapshot.town(id).unwrap().is_empty());
        assert_eq!(snapshot.nation(id).unwrap().housing_slots, 3800);
    }
}
