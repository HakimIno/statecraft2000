//! Who lives in each home, what they earn and put aside, and when that pays for a
//! better one. Runs every month after the budget, and only with
//! `[housing.evolution]`.
//!
//! Work is given out person by person: work in offices first, then all other work.
//! Those who have lived in the nation for long and close to its offices come first,
//! and some are better at it than others. Nobody earns what no one paid: the pay of
//! a home follows from the wages and the tax that the budget posted this month.
use crate::{Building, EvolutionRules, Nation, Simulation, developer::LevelStep, town::Use};
use game_core::{Tick, commands::Fact, grid::Cell};
use serde::{Deserialize, Serialize};
use std::{cmp::Reverse, sync::Arc};

const PPM: u64 = 1_000_000;
/// Levels of a house, from the first that stands on open land.
pub const TOP_LEVEL: u8 = 5;
/// Homes of more households are apartments, which have no levels.
pub const MOST_IN_A_HOUSE: u32 = 7;
/// Months of living in one place that still make somebody more experienced.
const EXPERIENCE: u64 = 60;
/// What living beside the offices is worth, in months of experience, and what a
/// household and a person are better or worse at it than others.
const NEARNESS: u64 = 60;
const OWN_HOUSEHOLD: u64 = 240;
const OWN_PERSON: u64 = 80;

/// The people of one building, as the last month left them.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Living {
    pub households: u32,
    pub workers: u32,
    /// Workers with a job, and those of them who work in an office.
    pub employed: u32,
    pub in_offices: u32,
    /// What one household earned in the month, after tax.
    pub pay_minor: u64,
    /// What each household has put aside for its home.
    pub savings_minor: u64,
}

/// What keeps a home from its next level.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Lack {
    /// Nobody lives there.
    People,
    Pay,
    /// The land around is not worth it: work, water, green or a clinic is far.
    Place,
    Savings,
}

/// How a home stands, and what its next level asks for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Outlook {
    pub level: u8,
    pub living: Living,
    pub value_ppm: u64,
    /// None for the highest level, and for apartments.
    pub next: Option<LevelStep>,
}

impl Outlook {
    /// The first thing that is missing. None at the top, and where a home only waits
    /// for the end of the month or for material.
    pub fn lacks(&self) -> Option<Lack> {
        let next = self.next?;
        if self.living.households == 0 {
            Some(Lack::People)
        } else if self.living.pay_minor < next.pay_minor {
            Some(Lack::Pay)
        } else if self.value_ppm < next.value_ppm {
            Some(Lack::Place)
        } else if self.living.savings_minor < next.savings_minor {
            Some(Lack::Savings)
        } else {
            None
        }
    }
}

impl EvolutionRules {
    /// What a house of this level needs for the next one.
    pub fn after(&self, level: u8) -> Option<LevelStep> {
        let k = usize::from(level.max(1)) - 1;
        self.steps.get(k).copied()
    }

    /// What a household has put aside after a month in a house of this level. Who
    /// earns less than the house asks for lives on what it has.
    fn saved(&self, level: u8, living: &Living) -> u64 {
        let Some(next) = self.after(level) else {
            return 0;
        };
        let keep = match level {
            0 | 1 => 0,
            l => self.steps[usize::from(l) - 2].pay_minor,
        };
        if living.pay_minor < keep {
            return living.savings_minor.saturating_sub(keep - living.pay_minor);
        }
        let aside = part(living.pay_minor, self.saving_ppm);
        (living.savings_minor.saturating_add(aside)).min(next.savings_minor)
    }
}

fn part(of: u64, ppm: u64) -> u64 {
    (u128::from(of) * u128::from(ppm) / u128::from(PPM)) as u64
}

/// A number below `most` that belongs to a place or a person for good.
fn own(seed: u64, cell: Cell, person: u64, most: u64) -> u64 {
    let (x, z) = cell.coordinates();
    let mut h = seed ^ (u64::from(x) << 40) ^ (u64::from(z) << 20) ^ person;
    for by in [0xbf58_476d_1ce4_e5b9, 0x94d0_49bb_1331_11eb] {
        h = (h ^ (h >> 30))
            .wrapping_add(0x9e37_79b9_7f4a_7c15)
            .wrapping_mul(by);
    }
    (h ^ (h >> 31)) % most
}

/// A building with homes, in the order in which they fill.
struct Home {
    cell: Cell,
    since: Tick,
    slots: u32,
}

/// The work there is for the people in homes.
struct Work {
    offices: u32,
    other: u32,
    /// After tax, for one worker.
    office_pay: u64,
    pay: u64,
}

impl Simulation {
    /// The work of a nation in the month that the budget has just closed. People who
    /// build are paid by their project, and count as other work.
    fn work(&self, n: &Nation, workers: u32) -> Option<Work> {
        let rules = self.scenario.budget.as_ref()?;
        let b = n.budget.as_ref()?;
        let e = n.employment();
        let offices = n
            .office_jobs()
            .min(e.regular.saturating_sub(n.industry_jobs()));
        // Those without a home work too.
        let housed =
            |jobs: u32| (u64::from(jobs) * u64::from(workers) / u64::from(n.workers.max(1))) as u32;
        let m = &b.last_month;
        let paid = |wage: u64| {
            let net = PPM - b.income_tax.active_minor.min(PPM);
            let whole = u128::from(part(wage, net)) * u128::from(m.wages_paid);
            (whole.checked_div(m.wages_due.into())).unwrap_or(0) as u64
        };
        Some(Work {
            offices: housed(offices),
            other: housed(e.employed() - offices),
            office_pay: paid(rules.office_wage()),
            pay: paid(rules.wage_minor),
        })
    }

    /// The people of every building of nation slot `i`, in the order of `buildings`.
    fn households(&self, i: usize, tick: Tick) -> Vec<Living> {
        let n = &self.nations[i];
        let opening = self.scenario.towns[i].iter();
        let opening = opening.filter(|o| !n.cleared.has(o.cell));
        let homes: Vec<Home> = opening
            .filter_map(|o| match o.use_ {
                Use::Housing { slots } => Some((o.cell, Tick::ZERO, slots)),
                Use::Work { .. } => None,
            })
            .chain(
                n.buildings
                    .iter()
                    .map(|b| (b.cell, b.completed_at, b.slots)),
            )
            .map(|(cell, since, slots)| Home { cell, since, slots })
            .collect();
        let first_built = homes.len() - n.buildings.len();

        // Homes fill from the oldest. Every household has its share of the workers.
        let mut lives = vec![Living::default(); homes.len()];
        let (mut housed, mut workers) = (0_u32, 0_u32);
        for (home, own) in homes.iter().zip(&mut lives) {
            own.households = home.slots.min(n.households - housed);
            housed += own.households;
            let until = u64::from(n.workers) * u64::from(housed) / u64::from(n.households.max(1));
            own.workers = until as u32 - workers;
            workers = until as u32;
        }

        let Some(work) = self.work(n, workers) else {
            return lives.split_off(first_built);
        };
        let offices: Vec<(Cell, u64)> = n
            .workplaces
            .iter()
            .filter(|w| w.offices)
            .map(|w| (w.cell, w.jobs.into()))
            .collect();
        let radius = (self.scenario.land_value.as_ref()).map_or(1, |r| r.jobs_radius_cells);
        let mut people: Vec<(Reverse<u64>, u32, u32)> = Vec::with_capacity(workers as usize);
        for (k, (home, own_life)) in homes.iter().zip(&lives).enumerate() {
            let months = tick.get().saturating_sub(home.since.get()) / super::BUDGET_INTERVAL;
            let chance = months.min(EXPERIENCE)
                + nearness(home.cell, &offices, radius)
                + own(self.seed, home.cell, 0, OWN_HOUSEHOLD);
            for p in 0..own_life.workers {
                let person = own(self.seed, home.cell, u64::from(p) + 1, OWN_PERSON);
                people.push((Reverse(chance + person), k as u32, p));
            }
        }
        // Whoever comes first works in an office, and who comes last has no work.
        let offices = (work.offices as usize).min(people.len());
        let employed = (offices + work.other as usize).min(people.len());
        if employed < people.len() {
            people.select_nth_unstable(employed);
        }
        if offices < employed {
            people[..employed].select_nth_unstable(offices);
        }
        for (at, &(_, k, _)) in people[..employed].iter().enumerate() {
            let own = &mut lives[k as usize];
            own.employed += 1;
            own.in_offices += u32::from(at < offices);
        }
        for own in &mut lives {
            let all = u64::from(own.in_offices) * work.office_pay
                + u64::from(own.employed - own.in_offices) * work.pay;
            own.pay_minor = all.checked_div(own.households.into()).unwrap_or(0);
        }
        lives.split_off(first_built)
    }

    /// The month of every household: work, pay, savings, and a better house for those
    /// who can pay for one where the land is worth it.
    pub(super) fn advance_households(&mut self, tick: Tick) {
        let Some(ev) = self.scenario.housing.as_ref().and_then(|h| h.evolution) else {
            return;
        };
        for i in 0..self.nations.len() {
            let lives = self.households(i, tick);
            let n = &mut Arc::make_mut(&mut self.nations)[i];
            n.buildings.update_each(lives, |b, mut living| {
                if b.is_house() && living.households > 0 {
                    living.savings_minor = b.living.savings_minor;
                    living.savings_minor = ev.saved(b.level, &living);
                }
                b.living = living;
            });
            // In a fiscal crisis nobody builds.
            let n = &self.nations[i];
            if n.term_ended() || n.budget.is_some_and(|b| b.crisis_months > 0) {
                continue;
            }
            let ready: Vec<Cell> = (n.buildings.iter())
                .filter(|b| b.is_house() && self.outlook(i, b).lacks().is_none())
                .filter(|b| b.level < TOP_LEVEL)
                .map(|b| b.cell)
                .collect();
            for cell in ready {
                self.improve(tick, i, cell, &ev);
            }
        }
    }

    fn outlook(&self, i: usize, b: &Building) -> Outlook {
        let n = &self.nations[i];
        (self.scenario).outlook(b, || {
            let value = self.scenario.land_value(i, n, &self.land_use, b.cell);
            value.value_ppm
        })
    }

    /// The households of a house make it a better one. Part of what they saved buys
    /// material. The rest pays builders, who are households of the same nation, so
    /// it stays in the same account.
    fn improve(&mut self, tick: Tick, i: usize, cell: Cell, ev: &EvolutionRules) {
        let price = crate::trade::material_price(&self.scenario, &self.nations, i);
        let n = &mut Arc::make_mut(&mut self.nations)[i];
        let Some(old) = n.buildings.at(cell).copied() else {
            return;
        };
        let Some(step) = ev.after(old.level) else {
            return;
        };
        let cost = (step.savings_minor).saturating_mul(old.living.households.into());
        let units = part(cost, ev.material_ppm).checked_div(price).unwrap_or(0);
        let Ok(units) = u32::try_from(units) else {
            return;
        };
        let material = price * u64::from(units);
        if n.households_minor < material || n.stock.units < units {
            return;
        }
        n.households_minor -= material;
        if units > 0 {
            n.sell_material(units, material);
        }
        n.buildings.update(cell, |b| {
            b.level += 1;
            b.living.savings_minor = 0;
            b.output_minor = b.output_minor.saturating_add(cost);
            b.materials_consumed = b.materials_consumed.saturating_add(units);
        });
        let nation = n.id;
        self.emit(
            tick,
            old.id,
            nation,
            Fact::HousingUpgraded {
                cell,
                old_level: old.level,
                new_level: old.level + 1,
                pay_minor: old.living.pay_minor,
                cost_minor: cost,
            },
        );
    }
}

/// How close the offices of a nation are to a home: all of [`NEARNESS`] beside them,
/// and nothing beyond the way that people go to work.
fn nearness(cell: Cell, offices: &[(Cell, u64)], radius: u32) -> u64 {
    let (x, z) = cell.coordinates();
    let far = u64::from(radius).pow(2);
    let (near, all) = offices.iter().fold((0, 0), |(near, all), &(at, jobs)| {
        let (ox, oz) = at.coordinates();
        let d = u64::from(x.abs_diff(ox)).pow(2) + u64::from(z.abs_diff(oz)).pow(2);
        (near + far.saturating_sub(d) * jobs, all + far * jobs)
    });
    (near * NEARNESS).checked_div(all).unwrap_or(0)
}

impl crate::Scenario {
    fn outlook(&self, b: &Building, value: impl FnOnce() -> u64) -> Outlook {
        let rules = self.housing.as_ref().and_then(|h| h.evolution);
        let next = rules
            .filter(|_| b.is_house())
            .and_then(|r| r.after(b.level));
        let mut out = Outlook {
            level: b.level,
            living: b.living,
            value_ppm: 0,
            next,
        };
        // The land is only looked at where it can still matter.
        if next.is_some() {
            out.value_ppm = value();
        }
        out
    }
}

impl Building {
    /// A house of one or a few households. Others are apartments.
    pub fn is_house(&self) -> bool {
        self.slots <= MOST_IN_A_HOUSE
    }
}

impl crate::Snapshot {
    /// How the people of a built home live, and what its next level asks for. None
    /// for all else, and without `[housing.evolution]`.
    pub fn outlook(&self, cell: Cell) -> Option<Outlook> {
        self.scenario.housing.as_ref()?.evolution?;
        let owner = self.scenario.map.land(cell).owner;
        let b = self.nation(owner)?.buildings.at(cell)?;
        let value = || self.land_value(cell).map_or(PPM, |v| v.value_ppm);
        Some(self.scenario.outlook(b, value))
    }
}
