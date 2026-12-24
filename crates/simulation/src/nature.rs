//! What the land holds by nature: woods, soil, fresh water, fish and minerals.
//! It follows from the relief, the borders and the seed of the session alone, in
//! whole numbers, so every machine finds the same. Nothing here is saved, and
//! nothing here changes during a game.
//!
//! See `docs/systems/resources.md`.
use crate::{
    relief::{FREEBOARD, Relief, distances},
    resources::{Mineral, RESOURCES, Registry},
    world::WorldMap,
};
use game_core::{
    NationId, ResourceId,
    grid::{CELL_METRES, CELLS_PER_SIDE, Cell},
};

/// Something that the land has more of in one place than in another.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Wealth {
    Forest,
    /// Ground that crops grow well on.
    Soil,
    FreshWater,
    Fish,
    /// A mineral of the registry.
    Deposit(ResourceId),
}

/// A body of one mineral in the ground.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Deposit {
    pub resource: ResourceId,
    /// The middle, where it is richest.
    pub at: Cell,
    /// All that it holds before anyone digs.
    pub units: u64,
    /// How pure it is, and how easily one gets to it, in percent.
    pub quality: u8,
    pub access: u8,
    /// Squares of the survey that it lies under.
    pub cells: u32,
}

/// The whole of a share. Everything between is in parts of it.
const ONE: i64 = 1024;
/// Metres around a place within which its relief is measured.
const AROUND: u32 = 288;

#[derive(Debug, Eq, PartialEq)]
pub struct Nature {
    /// Squares along a side of the map, and cells of 16 m along one of theirs.
    side: usize,
    cells: u32,
    forest: Box<[u8]>,
    soil: Box<[u8]>,
    fresh: Box<[u8]>,
    fish: Box<[u8]>,
    /// In each square the deposit by its place in the list, from 1, and how rich
    /// it is there.
    under: Box<[(u16, u8)]>,
    deposits: Vec<Deposit>,
    /// What each nation has of everything, by its slot.
    totals: Vec<(Wealth, Vec<u64>)>,
    nations: usize,
}

/// What a country is good at. Every choice but the first gains one thing and
/// loses another.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Strength {
    #[default]
    Mixed,
    Mines,
    Farms,
    Fishing,
    Woods,
}

/// How much the land holds, and how evenly countries have it.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Riches {
    /// As the ground has it. Whole provinces have a mineral or lack it.
    #[default]
    Natural,
    /// Countries of one strength have about the same.
    Balanced,
    /// Each has plenty of a few things and hardly any of the others.
    Uneven,
    Scarce,
    Plenty,
}

/// What a session says about its land's goods.
#[derive(Clone, Debug, Default)]
pub(crate) struct Terms {
    pub riches: Riches,
    /// By nation slot.
    pub strengths: Vec<Strength>,
}

/// What strengths make better or worse.
#[derive(Clone, Copy)]
enum Good {
    Forest,
    Soil,
    Fresh,
    Fish,
    Stone,
    Ore,
}

impl Strength {
    pub const ALL: [Self; 5] = [
        Self::Mixed,
        Self::Mines,
        Self::Farms,
        Self::Fishing,
        Self::Woods,
    ];

    /// Percent of what a country without a strength has.
    fn percent(self, good: Good) -> i64 {
        let [forest, soil, fresh, fish, stone, ore] = match self {
            Self::Mixed => [100; 6],
            Self::Mines => [85, 55, 90, 85, 190, 190],
            Self::Farms => [80, 135, 130, 100, 40, 25],
            Self::Fishing => [55, 80, 100, 210, 75, 60],
            Self::Woods => [155, 75, 100, 90, 85, 35],
        };
        match good {
            Good::Forest => forest,
            Good::Soil => soil,
            Good::Fresh => fresh,
            Good::Fish => fish,
            Good::Stone => stone,
            Good::Ore => ore,
        }
    }
}

impl Riches {
    /// What a new game can choose.
    pub const CHOICES: [Self; 4] = [Self::Balanced, Self::Uneven, Self::Scarce, Self::Plenty];

    /// Percent of what grows, of the number of deposits and of what each holds.
    fn percent(self) -> [i64; 3] {
        match self {
            Self::Natural | Self::Balanced | Self::Uneven => [100; 3],
            Self::Scarce => [68, 50, 70],
            Self::Plenty => [125, 170, 130],
        }
    }
}

impl Terms {
    /// Percent that the nation in a slot has of a good. Chance decides what an
    /// uneven land gives to whom.
    fn percent(&self, slot: usize, good: Good, salt: u32) -> i64 {
        let own = self.strengths.get(slot).copied().unwrap_or_default();
        let own = own.percent(good);
        if self.riches != Riches::Uneven {
            return own;
        }
        let luck = [35, 60, 150, 175][hash(slot as u32, good as u32, salt) as usize % 4];
        // A chosen strength counts for more than luck.
        let luck = if own == 100 { luck } else { 100 };
        own * own / 100 * luck / 100
    }
}

/// What the relief says about a square.
#[derive(Clone, Copy)]
struct Site {
    /// Shares of dry ground, of sea and of fresh water.
    dry: i64,
    sea: i64,
    fresh: i64,
    /// Decimetres: how high the dry ground stands, how much it rises within the
    /// square and within [`AROUND`], and how deep the sea is.
    height: i64,
    slope: i64,
    relief: i64,
    depth: i64,
}

/// What deposits need to know of the squares.
struct Land<'a> {
    sites: &'a [Site],
    to_sea: &'a dyn Fn(usize) -> i64,
    owners: &'a [usize],
}

impl Terms {
    /// How many deposits each nation may have. None where only the ground decides.
    fn quotas(&self, count: usize, wanted: &[i64]) -> Option<Vec<usize>> {
        if self.riches == Riches::Natural && wanted.iter().all(|&w| w == 100) {
            return None;
        }
        let [_, number, _] = self.riches.percent();
        // One alone has half of what a map holds.
        let each = count as i64 * number / (100 * wanted.len().max(2) as i64);
        Some(
            (wanted.iter())
                .map(|w| ((2 * each * w + 100) / 200) as usize)
                .collect(),
        )
    }
}

/// Even out steps between neighbours, within some 600 m.
fn blend(mut own: Vec<i64>, side: usize) -> Vec<i64> {
    const REACH: usize = 5;
    if own.windows(2).all(|w| w[0] == w[1]) {
        return own;
    }
    for (step, along) in [(1, true), (side, false)].repeat(2) {
        let from = own.clone();
        for (i, own) in own.iter_mut().enumerate() {
            let k = if along { i % side } else { i / side };
            let (a, b) = (k.min(REACH), (side - 1 - k).min(REACH));
            let near = (0..=a + b).map(|n| from[i + n * step - a * step]);
            *own = near.sum::<i64>() / (a + b + 1) as i64;
        }
    }
    own
}

impl Nature {
    pub(crate) fn of(relief: &Relief, map: &WorldMap, seed: u64, terms: &Terms) -> Self {
        Self::by(&RESOURCES, relief, map, seed, terms)
    }

    fn by(registry: &Registry, relief: &Relief, map: &WorldMap, seed: u64, terms: &Terms) -> Self {
        let rules = &registry.survey;
        let cells = rules.cell_metres / CELL_METRES;
        let side = (CELLS_PER_SIDE / cells) as usize;
        let sites = sites(relief, cells as usize, side);
        let salt = (seed ^ (seed >> 32)) as u32;
        // Lengths are given in metres, and a square may be of any size.
        let steps = |metres: u32| (metres / rules.cell_metres).max(1);
        let grain = |i: usize, metres: u32, own: u32| {
            let [x, z] = [i % side, i / side].map(|v| v as u32);
            noise(x, z, steps(metres), salt.wrapping_add(own))
        };
        // Metres to the nearest fresh water and to the sea.
        let far = |of: fn(&Site) -> i64| {
            let near = distances(sites.iter().map(|s| of(s) * 5 > ONE), side);
            move |i: usize| i64::from(near[i]) * i64::from(rules.cell_metres) / 3
        };
        let (to_fresh, to_sea) = (far(|s| s.fresh), far(|s| s.sea));
        let owners: Vec<usize> = (0..side * side)
            .map(|i| {
                let [x, z] = [i % side, i / side].map(|v| v as u32 * cells + cells / 2);
                map.slot(map.land(Cell::new(x, z).expect("inside the map")).owner)
            })
            .collect();
        let [grown, ..] = terms.riches.percent();
        // What a country's strength does, with no edge at its border.
        let gain = |good: Good| {
            let own: Vec<i64> = (0..map.nations())
                .map(|slot| terms.percent(slot, good, salt) * grown / 100)
                .collect();
            blend(owners.iter().map(|&slot| own[slot]).collect(), side)
        };
        let (more_forest, more_soil) = (gain(Good::Forest), gain(Good::Soil));
        let (more_fresh, more_fish) = (gain(Good::Fresh), gain(Good::Fish));
        let layer = |of: &dyn Fn(usize, &Site) -> i64| -> Box<[u8]> {
            let all = sites.iter().enumerate();
            all.map(|(i, s)| (of(i, s).clamp(0, ONE) * 255 / ONE) as u8)
                .collect()
        };
        let soil = layer(&|i, s| {
            let level = ramp(s.slope, 90, 12);
            let low = ramp(s.height, 1500, 350);
            let moist = 330 + part(694, ramp(to_fresh(i), 1500, 200));
            // Salt and sand by the sea.
            let sweet = 400 + part(624, ramp(to_sea(i), 60, 320));
            let kind = 560 + part(700, (grain(i, 900, 11) + grain(i, 350, 12)) / 2);
            let own = [level, low, moist, sweet, kind]
                .into_iter()
                .fold(s.dry, part);
            own * more_soil[i] / 100
        });
        let forest = layer(&|i, s| {
            let grows =
                (45 * grain(i, 1500, 21) + 35 * grain(i, 520, 22) + 20 * grain(i, 190, 23)) / 100;
            // Hills are left to the woods, and the best soil is open.
            let hills = part(170, ramp(s.relief, 200, 1300));
            let open = part(130, i64::from(soil[i]) * ONE / 255);
            let warm = ramp(s.height, 3200, 2500);
            let more = 2 * (more_forest[i] - 100);
            let dense = ramp(grows + hills - open + more, 440, 780);
            part(part(dense, warm), s.dry)
        });
        let fresh = layer(&|i, s| {
            let bank = ramp(to_fresh(i), 750, 60);
            let ground = part(420, part(ramp(s.height, 1200, 200), grain(i, 1100, 31)));
            let sweet = ramp(to_sea(i), 0, 260);
            let own = part(part(bank * 9 / 10 + ground, sweet), s.dry);
            s.fresh.max(own * more_fresh[i] / 100)
        });
        let fish = layer(&|i, s| {
            let shelf = part(ramp(s.depth, 5, 60), ramp(s.depth, 620, 170));
            let swarm = (2 * grain(i, 1400, 41) + grain(i, 420, 42)) / 3;
            let shoal = ramp(swarm + 2 * (more_fish[i] - 100), 330, 690);
            // Rivers feed them.
            let mouth = part(420, ramp(to_fresh(i), 1200, 200));
            part(part(shelf, (shoal + mouth).min(ONE)), s.sea).max(s.fresh / 3)
        });
        let mut own = Self {
            side,
            cells,
            forest,
            soil,
            fresh,
            fish,
            under: vec![(0, 0); side * side].into(),
            deposits: Vec::new(),
            totals: Vec::new(),
            nations: map.nations(),
        };
        for (k, mineral) in rules.minerals.iter().enumerate() {
            let id = registry.named(&mineral.resource).expect("checked").id;
            let own_salt = salt.wrapping_add(100 + 10 * k as u32);
            let good = if mineral.resource == "stone" {
                Good::Stone
            } else {
                Good::Ore
            };
            let wanted: Vec<i64> = (0..map.nations())
                .map(|slot| terms.percent(slot, good, own_salt))
                .collect();
            let quotas = terms.quotas(mineral.count, &wanted);
            let land = Land {
                sites: &sites,
                to_sea: &to_sea,
                owners: &owners,
            };
            own.lay(mineral, id, &land, quotas, (rules.cell_metres, own_salt));
        }
        let [.., units] = terms.riches.percent();
        for d in &mut own.deposits {
            d.units = d.units * units as u64 / 100;
        }
        own.count(&owners);
        own
    }

    /// Find places for the deposits of one mineral, the best first. With quotas a
    /// nation gets no more than its own.
    fn lay(
        &mut self,
        rules: &Mineral,
        resource: ResourceId,
        &Land {
            sites,
            to_sea,
            owners,
        }: &Land,
        mut quotas: Option<Vec<usize>>,
        (metres, salt): (u32, u32),
    ) {
        let side = self.side;
        let steps = |m: u32| (m / metres).max(1);
        let place = |i: usize| [i % side, i / side].map(|v| v as i64);
        let [none, best, still, end] = rules.relief_m.map(|m| i64::from(m) * 10);
        let suits = |s: &Site| {
            if s.dry * 4 < 3 * ONE {
                return 0;
            }
            part(ramp(s.relief, none, best), ramp(s.relief, end, still))
        };
        let by_quota = quotas.is_some();
        // Whole provinces have a mineral or lack it, as the noise has it.
        let mut good: Vec<(i64, usize)> = (sites.iter().enumerate())
            .filter_map(|(i, s)| {
                let [x, z] = place(i).map(|v| v as u32);
                let province = ramp(noise(x, z, steps(3000), salt), 400, 700);
                // A country that is to have some must not lie in a poor one.
                let province = if by_quota {
                    ONE / 2 + province / 2
                } else {
                    province
                };
                let own = 400 + part(624, noise(x, z, steps(330), salt + 1));
                let score = part(part(suits(s), province), own);
                (score > ONE / 8).then_some((score, i))
            })
            .collect();
        good.sort_unstable_by_key(|&(score, i)| (std::cmp::Reverse(score), i));
        let apart = i64::from(steps(rules.apart_m));
        let mut laid: Vec<[i64; 2]> = Vec::new();
        for (score, i) in good {
            if quotas.is_none() && laid.len() == rules.count {
                break;
            }
            if quotas.as_ref().is_some_and(|q| q[owners[i]] == 0) {
                continue;
            }
            let at = place(i);
            let near = |b: &[i64; 2]| {
                let [x, z] = [0, 1].map(|a| at[a] - b[a]);
                x * x + z * z < apart * apart
            };
            if self.under[i].0 != 0 || laid.iter().any(near) {
                continue;
            }
            laid.push(at);
            if let Some(quotas) = &mut quotas {
                quotas[owners[i]] -= 1;
            }
            self.dig(
                (rules, resource),
                i,
                (score, to_sea(i)),
                sites,
                (metres, salt),
            );
        }
    }

    /// Lay one deposit: a round body with a ragged edge, in one piece.
    fn dig(
        &mut self,
        (rules, resource): (&Mineral, ResourceId),
        middle: usize,
        (score, to_sea): (i64, i64),
        sites: &[Site],
        (metres, salt): (u32, u32),
    ) {
        let side = self.side;
        let place = |i: usize| [i % side, i / side].map(|v| v as i64);
        let [x0, z0] = place(middle);
        let pick = hash(x0 as u32, z0 as u32, salt + 2);
        let [least, most] = rules.radius_m.map(i64::from);
        let radius = least + (most - least) * i64::from(pick & 0xff) / 255;
        let number = u16::try_from(self.deposits.len() + 1).expect("few deposits");
        // How rich the ground is at a place, or `None` beyond the edge.
        let rich = |i: usize| {
            let [x, z] = place(i);
            let away = ((x - x0).pow(2) + (z - z0).pow(2)).isqrt() * i64::from(metres);
            let rough = 420 + part(1000, noise(x as u32, z as u32, 3, salt + 3));
            let left = ONE - away * ONE / part(radius, rough).max(1);
            (left > 0 && sites[i].dry * 2 > ONE).then_some((80 + part(175, left)).min(255) as u8)
        };
        let mut open = vec![middle];
        let mut units = 0;
        let mut cells = 0;
        while let Some(i) = open.pop() {
            if self.under[i].0 != 0 {
                continue;
            }
            let own = if i == middle { Some(255) } else { rich(i) };
            let Some(own) = own else { continue };
            self.under[i] = (number, own);
            units += rules.units_per_cell * u64::from(own) / 255;
            cells += 1;
            let [x, z] = place(i);
            for [dx, dz] in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
                let ([x, z], end) = ([x + dx, z + dz], side as i64);
                if (0..end).contains(&x) && (0..end).contains(&z) {
                    open.push((z * end + x) as usize);
                }
            }
        }
        let s = &sites[middle];
        // Steep, high and far from any port is hard to reach.
        let access = 25
            + ramp(s.slope, 350, 60) * 30 / ONE
            + ramp(s.height, 2500, 300) * 20 / ONE
            + ramp(to_sea, 4000, 500) * 25 / ONE;
        self.deposits.push(Deposit {
            resource,
            at: self.middle(middle),
            units,
            quality: (45 + score * 35 / ONE + i64::from((pick >> 8) & 0xff) * 20 / 255) as u8,
            access: access as u8,
            cells,
        });
    }

    /// Add up what every nation has.
    fn count(&mut self, owners: &[usize]) {
        let minerals: Vec<_> = self.minerals().map(Wealth::Deposit).collect();
        let all = [
            Wealth::Forest,
            Wealth::Soil,
            Wealth::FreshWater,
            Wealth::Fish,
        ];
        for wealth in all.into_iter().chain(minerals) {
            let mut own = vec![0; self.nations];
            for (i, &owner) in owners.iter().enumerate() {
                own[owner] += u64::from(self.level(wealth, i));
            }
            self.totals.push((wealth, own));
        }
    }

    /// The minerals of the map, in the order of the registry's survey.
    fn minerals(&self) -> impl Iterator<Item = ResourceId> {
        let mut seen: Vec<ResourceId> = Vec::new();
        for d in &self.deposits {
            if !seen.contains(&d.resource) {
                seen.push(d.resource);
            }
        }
        seen.into_iter()
    }

    /// The cell in the middle of a square of the survey.
    fn middle(&self, i: usize) -> Cell {
        let [x, z] = [i % self.side, i / self.side].map(|v| v as u32 * self.cells + self.cells / 2);
        Cell::new(x, z).expect("inside the map")
    }

    fn square(&self, cell: Cell) -> usize {
        let (x, z) = cell.coordinates();
        (z / self.cells) as usize * self.side + (x / self.cells) as usize
    }

    fn level(&self, wealth: Wealth, i: usize) -> u8 {
        match wealth {
            Wealth::Forest => self.forest[i],
            Wealth::Soil => self.soil[i],
            Wealth::FreshWater => self.fresh[i],
            Wealth::Fish => self.fish[i],
            Wealth::Deposit(resource) => match self.under[i] {
                (0, _) => 0,
                (n, rich) if self.deposits[usize::from(n) - 1].resource == resource => rich,
                _ => 0,
            },
        }
    }

    /// Everything that there is on the map.
    pub fn wealth(&self) -> impl Iterator<Item = Wealth> {
        self.totals.iter().map(|&(wealth, _)| wealth)
    }

    /// How much of it there is at a cell, from 0 to 255.
    pub fn at(&self, wealth: Wealth, cell: Cell) -> u8 {
        self.level(wealth, self.square(cell))
    }

    /// How much there is at a point in cells from the north-west corner of the map,
    /// from 0 to 1. It changes evenly from one square to the next. For pictures only.
    pub fn smooth(&self, wealth: Wealth, [x, z]: [f32; 2]) -> f32 {
        let last = self.side - 1;
        let axis = |v: f32| {
            let t = (v / self.cells as f32 - 0.5).clamp(0.0, last as f32);
            let k = (t as usize).min(last - 1);
            (k, t - k as f32)
        };
        let ((i, u), (j, v)) = (axis(x), axis(z));
        let at = |i: usize, j: usize| f32::from(self.level(wealth, j * self.side + i)) / 255.0;
        let near = at(i, j) * (1.0 - u) + at(i + 1, j) * u;
        let far = at(i, j + 1) * (1.0 - u) + at(i + 1, j + 1) * u;
        near * (1.0 - v) + far * v
    }

    /// The deposit under a cell.
    pub fn deposit(&self, cell: Cell) -> Option<&Deposit> {
        let (number, _) = self.under[self.square(cell)];
        self.deposits.get(usize::from(number).checked_sub(1)?)
    }

    pub fn deposits(&self) -> &[Deposit] {
        &self.deposits
    }

    /// What part of all that the map holds lies in each nation, in millionths and
    /// in the order of their slots.
    pub fn shares(&self, wealth: Wealth) -> Vec<u32> {
        let own = self.totals.iter().find(|(w, _)| *w == wealth);
        // Without a deposit on the map, nobody has a share.
        let own = own.map_or(vec![0; self.nations], |(_, own)| own.clone());
        let all = own.iter().sum::<u64>().max(1);
        own.iter().map(|v| (v * 1_000_000 / all) as u32).collect()
    }

    /// The nation that has the most of it.
    pub fn richest(&self, wealth: Wealth, ids: &[NationId]) -> Option<NationId> {
        let shares = self.shares(wealth);
        let best = (0..ids.len()).max_by_key(|&i| (shares[i], std::cmp::Reverse(i)))?;
        (shares[best] > 0).then(|| ids[best])
    }
}

/// Read the relief square by square.
fn sites(relief: &Relief, cells: usize, side: usize) -> Vec<Site> {
    let (heights, water) = (relief.heights(), relief.water());
    let mut out: Vec<Site> = (0..side * side)
        .map(|i| {
            let corner = [i % side, i / side].map(|v| v * cells);
            let (mut dry, mut sea, mut fresh) = (0, 0, 0);
            let (mut sum, mut deep) = (0, 0);
            let (mut low, mut high) = (i64::MAX, i64::MIN);
            for z in 0..=cells {
                for x in 0..=cells {
                    let k = (corner[1] + z) * Relief::SIDE + corner[0] + x;
                    let h = i64::from(heights[k]);
                    if heights[k] >= water[k] + FREEBOARD {
                        dry += 1;
                        sum += h;
                        (low, high) = (low.min(h), high.max(h));
                    } else if water[k] == 0 {
                        sea += 1;
                        deep -= h;
                    } else {
                        fresh += 1;
                    }
                }
            }
            let all: i64 = dry + sea + fresh;
            let share = |n: i64| n * ONE / all;
            Site {
                dry: share(dry),
                sea: share(sea),
                fresh: share(fresh),
                height: sum / dry.max(1),
                slope: if dry > 0 { high - low } else { 0 },
                relief: 0,
                depth: deep / sea.max(1),
            }
        })
        .collect();
    // The highest less the lowest ground around, along rows and then columns.
    let reach = (AROUND / (cells as u32 * CELL_METRES)).max(1) as usize;
    let own = out.iter().map(|s| {
        if s.dry * 2 > ONE {
            [s.height - s.slope / 2, s.height + s.slope / 2]
        } else {
            [i64::MAX, i64::MIN]
        }
    });
    let spread = |from: Vec<[i64; 2]>, step: usize, along: fn(usize, usize) -> usize| {
        let one = |i: usize| {
            let k = along(i, side);
            let (a, b) = (k.min(reach), (side - 1 - k).min(reach));
            let near = (0..=a + b).map(|n| from[i + n * step - a * step]);
            near.fold([i64::MAX, i64::MIN], |r, v| {
                [r[0].min(v[0]), r[1].max(v[1])]
            })
        };
        (0..from.len()).map(one).collect::<Vec<_>>()
    };
    let rows = spread(own.collect(), 1, |i, side| i % side);
    let all = spread(rows, side, |i, side| i / side);
    for (site, [low, high]) in out.iter_mut().zip(all) {
        site.relief = high.saturating_sub(low).max(0);
    }
    out
}

/// A share of something.
fn part(of: i64, share: i64) -> i64 {
    of * share / ONE
}

/// Nothing at `none` and all at `all`, whichever is larger, and even between.
fn ramp(v: i64, none: i64, all: i64) -> i64 {
    if none == all {
        return if v >= all { ONE } else { 0 };
    }
    ((v - none) * ONE / (all - none)).clamp(0, ONE)
}

fn hash(x: u32, z: u32, salt: u32) -> u32 {
    let mut h = x.wrapping_mul(0x85eb_ca6b) ^ z.wrapping_mul(0x9e37_79b9);
    h ^= salt.wrapping_mul(0xc2b2_ae35);
    h = (h ^ (h >> 16)).wrapping_mul(0x7feb_352d);
    h = (h ^ (h >> 15)).wrapping_mul(0x846c_a68b);
    h ^ (h >> 16)
}

/// Smooth noise from 0 to [`ONE`] that changes over `step` squares.
fn noise(x: u32, z: u32, step: u32, salt: u32) -> i64 {
    let ease = |v: u32| {
        let t = i64::from(v % step) * ONE / i64::from(step);
        t * t / ONE * (3 * ONE - 2 * t) / ONE
    };
    let (i, j) = (x / step, z / step);
    let at = |i: u32, j: u32| i64::from(hash(i, j, salt ^ step.wrapping_mul(977)) >> 22);
    let (u, v) = (ease(x), ease(z));
    let mix = |a: i64, b: i64, t: i64| a + (b - a) * t / ONE;
    let near = mix(at(i, j), at(i + 1, j), u);
    let far = mix(at(i, j + 1), at(i + 1, j + 1), u);
    mix(near, far, v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FOUR_SEAS, NEW_CITY_SCENARIO, Simulation};

    fn nature(seed: u64) -> Nature {
        let sim = Simulation::from_toml(NEW_CITY_SCENARIO, None).unwrap();
        Nature::of(&FOUR_SEAS, sim.snapshot().map(), seed, &Terms::default())
    }

    /// The cells in the middle of the survey's squares.
    fn squares(nature: &Nature) -> impl Iterator<Item = (usize, Cell)> {
        (0..nature.side * nature.side).map(|i| (i, nature.middle(i)))
    }

    #[test]
    fn a_seed_always_finds_the_same_and_another_finds_something_else() {
        let first = nature(42);
        assert_eq!(first, nature(42));
        let other = nature(43);
        assert_ne!(first.deposits, other.deposits);
        assert_ne!(first.forest, other.forest);
    }

    #[test]
    fn a_session_sees_its_own_nature_and_does_not_change_it() {
        let mut sim = Simulation::from_toml(NEW_CITY_SCENARIO, Some(7)).unwrap();
        let before = sim.snapshot();
        assert_eq!(*before.nature(), nature(7));
        for _ in 0..30 {
            sim.step().unwrap();
        }
        // It is the survey of the start, not another one.
        assert!(std::ptr::eq(before.nature(), sim.snapshot().nature()));
    }

    #[test]
    fn everything_lies_where_it_belongs() {
        for seed in [42, 7, 2000] {
            let nature = nature(seed);
            let sites = sites(&FOUR_SEAS, nature.cells as usize, nature.side);
            for (i, cell) in squares(&nature) {
                let s = &sites[i];
                let at = |wealth| nature.at(wealth, cell);
                if s.dry == 0 || s.height > 3200 {
                    assert_eq!(at(Wealth::Forest), 0, "{cell:?} grows trees");
                }
                if s.dry == 0 || s.height > 1500 {
                    assert_eq!(at(Wealth::Soil), 0, "{cell:?} has soil");
                }
                if s.dry == ONE {
                    assert_eq!(at(Wealth::Fish), 0, "{cell:?} has fish");
                }
                if let Some(d) = nature.deposit(cell) {
                    assert!(s.dry * 2 > ONE, "{d:?} lies under water");
                }
            }
        }
    }

    #[test]
    fn deposits_lie_apart_in_one_piece_and_on_land() {
        let nature = nature(42);
        let rules = &RESOURCES.survey;
        for mineral in &rules.minerals {
            let id = RESOURCES.named(&mineral.resource).unwrap().id;
            let own: Vec<&Deposit> = (nature.deposits.iter())
                .filter(|d| d.resource == id)
                .collect();
            assert!(!own.is_empty() && own.len() <= mineral.count);
            for (i, a) in own.iter().enumerate() {
                assert!(a.units > 0 && a.cells > 0);
                assert!(a.quality <= 100 && a.access <= 100);
                assert_eq!(nature.deposit(a.at), Some(*a));
                assert_eq!(nature.at(Wealth::Deposit(id), a.at), 255, "richest there");
                for b in &own[..i] {
                    let (p, q) = (a.at.coordinates(), b.at.coordinates());
                    let away = p.0.abs_diff(q.0).pow(2) + p.1.abs_diff(q.1).pow(2);
                    let least = (mineral.apart_m - rules.cell_metres) / CELL_METRES;
                    assert!(away >= least * least, "{a:?} {b:?}");
                }
            }
        }
        // What lies under the squares adds up to what the deposits say.
        for (n, d) in nature.deposits.iter().enumerate() {
            let own = |&(_, cell): &(usize, Cell)| nature.deposit(cell) == Some(d);
            let mine: Vec<usize> = squares(&nature).filter(own).map(|(i, _)| i).collect();
            assert_eq!(mine.len(), d.cells as usize, "deposit {n}");
            let mut open = vec![mine[0]];
            let mut seen = vec![mine[0]];
            while let Some(i) = open.pop() {
                for k in [
                    i.wrapping_sub(1),
                    i + 1,
                    i.wrapping_sub(nature.side),
                    i + nature.side,
                ] {
                    if mine.contains(&k) && !seen.contains(&k) {
                        seen.push(k);
                        open.push(k);
                    }
                }
            }
            assert_eq!(seen.len(), mine.len(), "deposit {n} is in one piece");
        }
    }

    #[test]
    fn no_two_countries_have_the_same() {
        for seed in [42, 7, 99, 2000] {
            let nature = nature(seed);
            for wealth in nature.wealth() {
                let shares = nature.shares(wealth);
                let all: u32 = shares.iter().sum();
                assert!(
                    (999_990..=1_000_000).contains(&all),
                    "{wealth:?} {shares:?}"
                );
            }
            // The city island is flat, so it has to buy every mineral.
            for resource in nature.minerals() {
                assert_eq!(nature.shares(Wealth::Deposit(resource))[3], 0);
            }
            assert!(nature.shares(Wealth::Fish)[3] > 0);
            // The islands live by the sea more than the mainland.
            let fish = nature.shares(Wealth::Fish);
            assert!(fish[1] > fish[0], "{fish:?}");
        }
    }

    #[test]
    fn pictures_run_evenly_from_square_to_square() {
        let nature = nature(42);
        for (i, cell) in squares(&nature).step_by(97) {
            let middle =
                [i % nature.side, i / nature.side].map(|v| (v as f32 + 0.5) * nature.cells as f32);
            let own = f32::from(nature.at(Wealth::Soil, cell)) / 255.0;
            assert!((nature.smooth(Wealth::Soil, middle) - own).abs() < 1e-4);
        }
        // Beyond the outermost middles it stays as it is there.
        let end = CELLS_PER_SIDE as f32;
        for at in [[0.0, 0.0], [end, end], [0.0, end]] {
            assert!((0.0..=1.0).contains(&nature.smooth(Wealth::Fish, at)));
        }
    }
}
