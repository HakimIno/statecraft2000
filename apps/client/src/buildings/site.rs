//! The ground that a large building takes: one lot, or several in a row that
//! the same kind of building fills, and the open land behind them.
//!
//! Sites are worked out chunk by chunk from the opening towns and the roads.
//! They never leave their chunk, so chunks do not depend on each other.
use crate::{
    roads::{Plot, Roads},
    scene::{self, cell_at},
    terrain,
};
use game_core::{
    NationId,
    commands::{Sector, Store},
    grid::Cell,
};
use simulation::{Snapshot, Structure, StructureId, StructureState};

/// A turned rectangle on the map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ground {
    pub at: [f32; 2],
    pub turn: f32,
    /// Metres along the street and away from it.
    pub size: [f32; 2],
}

impl Ground {
    /// What a building may take of a lot.
    pub fn of(plot: Plot) -> Self {
        Self {
            at: plot.at,
            turn: plot.turn,
            size: plot.size.map(|s| s - RIM),
        }
    }

    /// The same if it goes no farther than some metres behind the front. That may be
    /// wider where a lot narrows behind.
    fn first(lot: Plot, deep: f32) -> Self {
        let [aside, wide] = lot.room(deep);
        Self::of(Plot {
            size: [wide, deep],
            ..Plot::pad(lot.place([aside, (lot.size[1] - deep) * 0.5]), lot.turn)
        })
    }

    /// All that a lot takes, and a little more where its sides lean.
    pub fn around(plot: Plot) -> Self {
        let own = Self::of(plot);
        let [wide, deep] = own.size;
        let aside = plot.lean[0].abs().max(plot.lean[1].abs());
        Self {
            size: [wide + 2.0 * aside, deep],
            ..own
        }
    }

    pub fn plot(&self) -> Plot {
        Plot {
            size: self.size,
            ..Plot::pad(self.at, self.turn)
        }
    }

    /// What a tall building takes of a lot that is its own: the most that fits.
    pub fn standing(lot: Plot) -> Self {
        Self::most(lot, &WIDTHS, &DEPTHS)
    }

    /// The same for shops, which fill their lots from side to side.
    pub fn trading(lot: Plot) -> Self {
        Self::most(lot, &FRONTS, &FRONTS)
    }

    fn most(lot: Plot, widths: &[f32], depths: &[f32]) -> Self {
        let shallow = depths.iter().map(|deep| deep + RIM + 0.01);
        let shallow = shallow.filter(|&deep| deep < lot.size[1]);
        let all = shallow.chain([lot.size[1]]);
        let fits = all.map(|deep| Self::first(lot, deep));
        let fits = fits.filter(|own| own.size[0] >= widths[widths.len() - 1]);
        let area = |own: &Self| own.size[0] * own.size[1];
        let step = |own| in_steps(own, widths, depths);
        let best = fits.map(step).max_by(|a, b| area(a).total_cmp(&area(b)));
        best.unwrap_or_else(|| step(Self::first(lot, Plot::PAD)))
    }

    /// Whether a point lies on it or within some metres of it.
    pub fn covers(&self, [x, z]: [f32; 2], room: f32) -> bool {
        let [x, z] = [x - self.at[0], z - self.at[1]];
        let half = self.size.map(|s| s * 0.5 + room);
        // Most points are far away, and turning costs more than this.
        if x * x + z * z > 1.01 * (half[0] * half[0] + half[1] * half[1]) {
            return false;
        }
        let (s, c) = self.turn.sin_cos();
        (x * c - z * s).abs() < half[0] && (x * s + z * c).abs() < half[1]
    }

    /// Whether both come closer to each other than some metres.
    pub fn meets(&self, other: &Self, room: f32) -> bool {
        let away = [0, 1].map(|a| other.at[a] - self.at[a]);
        let reach = |g: &Self| g.size[0].hypot(g.size[1]) * 0.5;
        if away[0].hypot(away[1]) > reach(self) + reach(other) + room {
            return false;
        }
        let axes = |g: &Self| {
            let (s, c) = g.turn.sin_cos();
            [[c, -s], [s, c]]
        };
        let along = |g: &Self, way: [f32; 2]| {
            let own = axes(g);
            let part = |i: usize| (own[i][0] * way[0] + own[i][1] * way[1]).abs();
            (part(0) * g.size[0] + part(1) * g.size[1]) * 0.5
        };
        axes(self).into_iter().chain(axes(other)).all(|way| {
            let gap = (away[0] * way[0] + away[1] * way[1]).abs();
            gap < along(self, way) + along(other, way) + room
        })
    }

    /// The lowest and highest ground under it.
    pub fn relief(&self) -> (f32, f32) {
        let heights = self.points(4.0).map(|[x, z]| terrain::height(x, z));
        heights.fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), h| {
            (low.min(h), high.max(h))
        })
    }

    /// Points along its edge and inside, no farther apart than some metres.
    pub fn points(&self, step: f32) -> impl Iterator<Item = [f32; 2]> {
        let count = self.size.map(|s| (s / step).ceil().max(1.0) as u32);
        let plot = self.plot();
        let size = self.size;
        let at = move |i: u32, a: usize| (i as f32 / count[a] as f32 - 0.5) * size[a];
        (0..=count[1])
            .flat_map(move |z| (0..=count[0]).map(move |x| plot.place([at(x, 0), at(z, 1)])))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Purpose {
    Work,
    Homes,
    /// Shops and stores that were built during the game.
    Shops,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Site {
    /// The lots under it. The first one draws the building.
    pub cells: Vec<Cell>,
    pub owner: NationId,
    pub purpose: Purpose,
    /// Jobs or homes on all of its lots.
    pub people: u32,
    /// Jobs and homes on the lots around it.
    pub around: [u32; 2],
    pub ground: Ground,
    /// What is left if others build on the open land behind and beside it.
    pub lots: Ground,
    /// The building that a governor chose.
    pub store: Option<Store>,
}

/// Metres along each side of a lot of the opening town that a building may
/// cover.
const LOT: f32 = Plot::PAD - RIM;
/// Metres of a lot that stay free around a building, both sides together.
const RIM: f32 = 1.4;
/// Metres between a building and its neighbours.
const GAP: f32 = 1.2;
/// How far neighbours may reach into each other, as rows along a bend do.
const TOUCH: f32 = 0.9;
/// Steeper sites would need a wall of earth under them.
const STEEPEST: f32 = 4.0;
/// Sizes come in steps, so that buildings can share their meshes.
const WIDTHS: [f32; 5] = [45.0, 30.0, 21.0, 17.0, 14.0];
const DEPTHS: [f32; 3] = [28.0, 21.0, 14.0];
/// The same for shops, a step for every square of a lot.
const FRONTS: [f32; 7] = [62.0, 54.0, 46.0, 38.0, 30.0, 22.0, 14.0];

/// How a kind of building likes to stand.
struct Wish {
    purpose: Purpose,
    people: u32,
    /// The most lots in a row, and the most metres of width and depth.
    lots: usize,
    most: [f32; 2],
}

/// What stands on a site of its own. Smaller houses keep to their lot.
fn wish(s: &Structure) -> Option<Wish> {
    if !matches!(s.id, StructureId::Opening(_)) {
        return None;
    }
    let (purpose, people, lots, most) = match s.state {
        StructureState::Workplace { jobs } if jobs >= 100 => (Purpose::Work, jobs, 3, [48.0, 30.0]),
        StructureState::Workplace { jobs } if jobs > 20 => (Purpose::Work, jobs, 2, [36.0, 26.0]),
        StructureState::Completed { slots, .. } if slots > 14 => {
            (Purpose::Homes, slots, 2, [32.0, 22.0])
        }
        StructureState::Completed { slots, .. } if slots > 7 => {
            (Purpose::Homes, slots, 3, [48.0, 18.0])
        }
        _ => return None,
    };
    Some(Wish {
        purpose,
        people,
        lots,
        most,
    })
}

/// The lot of a block of flats or offices that was built during the game. It
/// keeps to the lot, so nothing that comes later can change it.
pub fn single(s: &Structure, roads: &Roads) -> Option<Site> {
    if matches!(s.id, StructureId::Opening(_)) {
        return None;
    }
    let lot = scene::plot(roads, s.cell);
    let (purpose, people) = match s.state {
        StructureState::Completed { slots, .. } if slots > 7 => (Purpose::Homes, slots),
        StructureState::Firm {
            sector: Sector::Commerce,
            jobs,
            offices: false,
            ..
        } => (Purpose::Shops, jobs),
        // On a small lot a model of our own does better.
        StructureState::Firm {
            sector: Sector::Commerce,
            jobs,
            ..
        } if lot.size[0] > Plot::PAD => (Purpose::Work, jobs),
        _ => return None,
    };
    let ground = match purpose {
        Purpose::Shops => Ground::trading(lot),
        _ => Ground::standing(lot),
    };
    Some(Site {
        cells: vec![s.cell],
        owner: s.owner,
        purpose,
        people,
        around: [0; 2],
        ground,
        lots: ground,
        store: match s.state {
            StructureState::Firm { store, .. } => store,
            _ => None,
        },
    })
}

/// Where a store would stand that a governor is about to place.
pub fn planned(owner: NationId, store: Store, cell: Cell, lot: Plot) -> Site {
    let ground = Ground::trading(lot);
    Site {
        cells: vec![cell],
        owner,
        purpose: Purpose::Shops,
        people: 0,
        around: [0; 2],
        ground,
        lots: ground,
        store: Some(store),
    }
}

struct Lot {
    s: Structure,
    wish: Wish,
    plot: Plot,
}

/// The sites of the opening town in a chunk. `beside` are the built lots of
/// other chunks that may reach into it.
pub fn of(snapshot: &Snapshot, roads: &Roads, chunk: usize, beside: &[Cell]) -> Vec<Site> {
    let world = snapshot.world_view();
    let opening = |s: &Structure| matches!(s.id, StructureId::Opening(_));
    let standing: Vec<Structure> = world.structures_in_chunk(chunk).filter(opening).collect();
    let mut lots: Vec<Lot> = standing
        .iter()
        .filter_map(|&s| {
            let plot = scene::plot(roads, s.cell);
            wish(&s).map(|wish| Lot { s, wish, plot })
        })
        .collect();
    if lots.is_empty() {
        return Vec::new();
    }
    // The largest choose first, from the middle of the town outward.
    let order = |l: &Lot| {
        let (x, z) = l.s.cell.coordinates();
        (
            std::cmp::Reverse((l.wish.purpose == Purpose::Work, l.wish.people)),
            z,
            x,
        )
    };
    lots.sort_by_key(order);
    let others = beside.iter().filter_map(|&c| world.parcel(c).occupant);
    let others = others.filter(opening);
    let built: Vec<(Cell, Ground)> = standing
        .iter()
        .copied()
        .chain(others)
        .map(|s| (s.cell, Ground::of(scene::plot(roads, s.cell))))
        .collect();
    let mut taken = vec![false; lots.len()];
    let mut out: Vec<Site> = Vec::new();
    for i in 0..lots.len() {
        if taken[i] {
            continue;
        }
        let mut row = in_a_row(&lots, &taken, i);
        let (cells, base) = loop {
            let cells: Vec<Cell> = row.iter().map(|&k| lots[k].s.cell).collect();
            let base = under(&row.iter().map(|&k| lots[k].plot).collect::<Vec<_>>());
            let land = Land::around(&cells, &built, &out, roads, chunk);
            if row.len() == 1 || land.holds(&base) {
                break (cells, base);
            }
            row.pop();
        };
        let land = Land::around(&cells, &built, &out, roads, chunk);
        let ground = grown(base, lots[i].wish.most, |g| land.holds(g));
        for &k in &row {
            taken[k] = true;
        }
        let near = |s: &&Structure| {
            let at = scene::plot(roads, s.cell).at;
            (at[0] - ground.at[0]).hypot(at[1] - ground.at[1]) < 85.0
        };
        let mut around = [0; 2];
        for s in standing.iter().filter(near) {
            match s.state {
                StructureState::Workplace { jobs } => around[0] += jobs,
                StructureState::Completed { slots, .. } => around[1] += slots,
                _ => {}
            }
        }
        out.push(Site {
            owner: lots[i].s.owner,
            purpose: lots[i].wish.purpose,
            people: row.iter().map(|&k| lots[k].wish.people).sum(),
            around,
            ground,
            lots: stepped(base),
            cells,
            store: None,
        });
    }
    out
}

/// Lots of the same kind that lie in one line with the first, side by side.
fn in_a_row(lots: &[Lot], taken: &[bool], first: usize) -> Vec<usize> {
    let mut row = vec![first];
    let a = &lots[first];
    while row.len() < a.wish.lots {
        let next = (0..lots.len())
            .filter(|k| !taken[*k] && !row.contains(k))
            .find(|&k| {
                let b = &lots[k];
                let same = b.s.owner == a.s.owner
                    && b.wish.purpose == a.wish.purpose
                    && b.wish.people == a.wish.people;
                same && row.iter().any(|&r| joins(&lots[r].plot, &b.plot))
                    && row
                        .iter()
                        .all(|&r| (lots[r].plot.turn - b.plot.turn).cos() > 0.955)
            });
        match next {
            Some(k) => row.push(k),
            None => break,
        }
    }
    row
}

/// Whether two lots lie side by side on the same street.
fn joins(a: &Plot, b: &Plot) -> bool {
    let [x, z] = [b.at[0] - a.at[0], b.at[1] - a.at[1]];
    let (s, c) = a.turn.sin_cos();
    let (aside, ahead) = ((x * c - z * s).abs(), (x * s + z * c).abs());
    (11.0..19.5).contains(&aside) && ahead < 4.5
}

/// The rectangle over some lots, with its front no nearer to the street than
/// the front of any of them.
fn under(plots: &[Plot]) -> Ground {
    let (mut s, mut c) = (0.0, 0.0);
    for p in plots {
        s += p.turn.sin();
        c += p.turn.cos();
    }
    let turn = s.atan2(c);
    let (s, c) = turn.sin_cos();
    let local = |p: &Plot| [p.at[0] * c - p.at[1] * s, p.at[0] * s + p.at[1] * c];
    let (mut low, mut high, mut front) = (f32::INFINITY, f32::NEG_INFINITY, f32::INFINITY);
    for p in plots {
        let [x, z] = local(p);
        low = low.min(x);
        high = high.max(x);
        front = front.min(z);
    }
    let [x, z] = [(low + high) * 0.5, front];
    Ground {
        at: [x * c + z * s, z * c - x * s],
        turn,
        size: [high - low + LOT, LOT],
    }
}

/// The largest ground around a base that is clear and no larger than wished.
fn grown(base: Ground, most: [f32; 2], clear: impl Fn(&Ground) -> bool) -> Ground {
    let moved = |size: [f32; 2], x: f32| {
        // The front stays on its line.
        let z = (base.size[1] - size[1]) * 0.5;
        Ground {
            at: base.plot().place([x, z]),
            size,
            ..base
        }
    };
    let mut best = stepped(base);
    for &d in DEPTHS.iter().filter(|&&d| d <= most[1]) {
        for &w in WIDTHS.iter().filter(|&&w| w <= most[0].max(base.size[0])) {
            if w * d <= best.size[0] * best.size[1] || w + 4.0 < base.size[0] {
                continue;
            }
            // A site is never much deeper than wide.
            if d > w * 1.35 {
                continue;
            }
            let spare = ((w - base.size[0]) * 0.5).max(0.0);
            let found = [0.0, spare, -spare].map(|x| moved([w, d], x));
            if let Some(g) = found.into_iter().find(&clear) {
                best = g;
            }
        }
    }
    best
}

/// The same ground with sides in steps.
fn stepped(g: Ground) -> Ground {
    in_steps(g, &WIDTHS, &DEPTHS)
}

fn in_steps(g: Ground, widths: &[f32], depths: &[f32]) -> Ground {
    let fit = |all: &[f32], s: f32| all.iter().copied().find(|&v| v <= s).unwrap_or(14.0);
    let size = [fit(widths, g.size[0]), fit(depths, g.size[1])];
    let z = (g.size[1] - size[1]) * 0.5;
    Ground {
        at: g.plot().place([0.0, z]),
        size,
        ..g
    }
}

/// What may be in the way of a building.
struct Land<'a> {
    /// What stands around, and how near a building may come to it. Lots along a
    /// bend touch each other already, and may stay as they are.
    others: Vec<(Ground, f32)>,
    own: &'a [Cell],
    roads: &'a Roads,
    chunk: usize,
}

impl<'a> Land<'a> {
    fn around(
        own: &'a [Cell],
        built: &[(Cell, Ground)],
        sites: &[Site],
        roads: &'a Roads,
        chunk: usize,
    ) -> Self {
        let lots = built.iter().filter(|(c, _)| own.contains(c));
        let lots: Vec<Ground> = lots.map(|(_, g)| *g).collect();
        let near = |g: &Ground| lots.iter().any(|l| l.meets(g, 45.0));
        let gap = |g: &Ground| {
            let touching = lots.iter().any(|l| l.meets(g, GAP));
            if touching { -TOUCH } else { GAP }
        };
        let rest = built.iter().filter(|(c, _)| !own.contains(c));
        let rest = rest.map(|(_, g)| *g).filter(near).map(|g| (g, gap(&g)));
        let large = sites.iter().map(|s| s.ground).filter(near);
        Self {
            others: rest.chain(large.map(|g| (g, -TOUCH))).collect(),
            own,
            roads,
            chunk,
        }
    }

    fn holds(&self, g: &Ground) -> bool {
        let (mut low, mut high) = (f32::INFINITY, f32::NEG_INFINITY);
        let open = |[x, z]: [f32; 2]| {
            cell_at(x, z)
                .is_some_and(|c| c.chunk_address().0 == self.chunk || self.own.contains(&c))
                && self.roads.free(x, z, -TOUCH)
                && terrain::freeboard(x, z) > 0.8
        };
        self.others.iter().all(|(o, gap)| !o.meets(g, *gap))
            && g.points(5.0).all(|p| {
                let h = terrain::height(p[0], p[1]);
                (low, high) = (low.min(h), high.max(h));
                high - low < STEEPEST && open(p)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::grid::CHUNK_COUNT;
    use simulation::Simulation;

    fn town() -> (Snapshot, Roads) {
        let sim = Simulation::from_toml(simulation::TERM_SCENARIO, None).unwrap();
        let snapshot = sim.snapshot();
        let mut roads = Roads::default();
        roads.refresh(&snapshot);
        (snapshot, roads)
    }

    fn all(s: &Snapshot, roads: &Roads) -> Vec<Site> {
        (0..CHUNK_COUNT)
            .flat_map(|chunk| {
                let beside = roads.beside(chunk).to_vec();
                of(s, roads, chunk, &beside)
            })
            .collect()
    }

    #[test]
    fn a_tower_stands_between_the_sides_of_its_lot() {
        for lot in crate::roads::leaning().iter().map(Plot::from) {
            let ground = Ground::standing(lot);
            let half = ground.size.map(|s| s * 0.5);
            // The smallest one is wider than what the narrowest lots have behind.
            let room = lot.room(Plot::PAD)[1] - ground.size[0];
            for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let corner = ground.plot().place([x * half[0], z * half[1]]);
                let inside = lot.covers(corner, 0.0);
                assert!(inside || room < 0.0, "{lot:?} {ground:?}");
            }
        }
        for wide in [16.0, 24.0, 32.0, 40.0] {
            for deep in [16.0, 24.0, 32.0, 40.0] {
                let lot = Plot {
                    size: [wide, deep],
                    ..Plot::pad([500.0; 2], 1.0)
                };
                assert_eq!(Ground::standing(lot), stepped(Ground::of(lot)));
            }
        }
    }

    #[test]
    fn sites_hold_every_large_building_once_and_never_meet() {
        let (s, roads) = town();
        let sites = all(&s, &roads);
        assert_eq!(sites, all(&s, &roads), "sites differ from time to time");
        let mut cells: Vec<Cell> = sites.iter().flat_map(|s| s.cells.clone()).collect();
        let held = cells.len();
        cells.sort_by_key(|c| c.coordinates());
        cells.dedup();
        assert_eq!(cells.len(), held, "a lot belongs to two sites");
        let world = s.world_view();
        let large = (0..CHUNK_COUNT)
            .flat_map(|c| world.structures_in_chunk(c).collect::<Vec<_>>())
            .filter(|s| wish(s).is_some())
            .count();
        assert_eq!(held, large);
        for (i, a) in sites.iter().enumerate() {
            let grew = a.ground.size[0] * a.ground.size[1] > LOT * LOT + 1.0;
            for b in &sites[i + 1..] {
                if grew && b.ground.size != b.lots.size {
                    let apart = !a.ground.meets(&b.ground, -TOUCH);
                    assert!(apart, "{:?} {:?}", a.cells, b.cells);
                }
            }
        }
        // Most towers get a true width, and many stand on several lots.
        let wide = sites.iter().filter(|s| s.ground.size[0] > LOT).count();
        assert!(wide * 2 > sites.len(), "{wide} of {}", sites.len());
        assert!(sites.iter().any(|s| s.cells.len() == 3));
    }
}
