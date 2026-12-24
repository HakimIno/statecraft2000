//! The term score ([ADR 0020](../../../docs/adr/0020-game-frame.md)). Derived
//! from the current state and each nation's opening values: no state, command
//! or phase of its own.
use crate::{BUDGET_INTERVAL, Nation, Snapshot, budget::BudgetRules};
use game_core::{
    NationId, Tick,
    view::{Component, ScoreView},
};
use serde::Deserialize;
use std::fmt;

const PPM: u64 = 1_000_000;
/// A component at the opening value.
const PAR_PPM: u64 = 500_000;
/// Homes and jobs reach a million at this multiple of the opening value. A
/// very good term about triples a nation, so the scale does not run out.
const FULL_GROWTH: u64 = 3;
/// Income per household scores a million this far above its opening value and
/// zero this far below: it moves by percents while homes and jobs multiply.
const FULL_INCOME_PPM: u64 = 400_000;

/// Each nation's values at tick zero, fixed at load.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Opening {
    pub residents: u64,
    housed: u64,
    employed: u64,
    /// Monthly wages after income tax.
    income: u64,
    households: u64,
    finances: u64,
}

impl Opening {
    /// Households that begin without a home.
    pub(crate) fn unhoused(&self) -> u32 {
        (self.households - self.housed) as u32
    }
}

/// What a nation scores half of the points for, where every nation starts from
/// too little to be measured by its opening.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Par {
    homes: u64,
    jobs: u64,
    /// Pay after income tax of one household in a month.
    income_minor: u64,
    finances_minor: u64,
}

impl Par {
    pub fn validate(&self) -> Result<(), String> {
        let all = [
            self.homes,
            self.jobs,
            self.income_minor,
            self.finances_minor,
        ];
        if all.contains(&0) || self.homes.checked_mul(self.income_minor).is_none() {
            return Err("par: every value must be positive".into());
        }
        Ok(())
    }

    /// As if a nation had opened with it.
    fn opening(&self) -> Opening {
        Opening {
            residents: 0,
            housed: self.homes,
            employed: self.jobs,
            income: self.homes * self.income_minor,
            households: self.homes,
            finances: self.finances_minor,
        }
    }
}

impl Opening {
    pub fn of(n: &Nation, rules: Option<&BudgetRules>) -> Self {
        let wages = rules.map_or(0, |r| r.wage_minor * u64::from(n.employment().regular));
        let tax = rules.map_or(0, |r| {
            (u128::from(wages) * u128::from(r.income_tax.initial_ppm) / u128::from(PPM)) as u64
        });
        Self {
            residents: n.residents.into(),
            housed: housed(n),
            employed: u64::from(n.employment().employed()),
            income: wages - tax,
            households: u64::from(n.households),
            finances: n.treasury_minor,
        }
    }
}

fn housed(n: &Nation) -> u64 {
    u64::from(n.households.min(n.housing_slots))
}

/// `PAR_PPM` at `start`, falling to zero with it and rising to a million at
/// `FULL_GROWTH` times it.
fn growth(now: u64, start: u64) -> u64 {
    if start == 0 {
        return PAR_PPM;
    }
    let (now, start, par) = (u128::from(now), u128::from(start), u128::from(PAR_PPM));
    let score = if now <= start {
        par * now / start
    } else {
        par + par * (now - start) / (start * u128::from(FULL_GROWTH - 1))
    };
    score.min(u128::from(PPM)) as u64
}

/// `PAR_PPM` at the opening income per household, moving with its change.
/// The incomes compare as `now / households` against `start / opened`.
fn standard(now: u64, households: u64, start: u64, opened: u64) -> u64 {
    if start == 0 || opened == 0 {
        return PAR_PPM;
    }
    if households == 0 {
        return 0;
    }
    let ratio = u128::from(PPM) * u128::from(now) * u128::from(opened)
        / (u128::from(households) * u128::from(start));
    let floor = u128::from(PPM - FULL_INCOME_PPM);
    (ratio.saturating_sub(floor) * u128::from(PAR_PPM) / u128::from(FULL_INCOME_PPM))
        .min(u128::from(PPM)) as u64
}

/// Last month's wages after tax, or the opening estimate before the first
/// month closes.
fn income(n: &Nation, o: &Opening, tick: Tick) -> u64 {
    if tick < Tick::ZERO.checked_add_const(BUDGET_INTERVAL.get()) {
        return o.income;
    }
    let m = n.budget.map(|b| b.last_month).unwrap_or_default();
    m.wages_paid - m.income_tax
}

/// Raw value of each component now: housed households, employed workers,
/// net monthly wages per household in minor units, treasury minus debt.
fn values(n: &Nation, o: &Opening, tick: Tick) -> [u64; 4] {
    [
        housed(n),
        u64::from(n.employment().employed()),
        income(n, o, tick)
            .checked_div(u64::from(n.households))
            .unwrap_or(0),
        n.treasury_minor
            .saturating_sub(n.budget.map_or(0, |b| b.debt_minor)),
    ]
}

/// Millionths of each component. `base` is what scores half of the points.
fn components(n: &Nation, o: &Opening, base: &Opening, tick: Tick) -> [u64; 4] {
    let income = income(n, o, tick);
    let [homes, jobs, _, finances] = values(n, o, tick);
    [
        growth(homes, base.housed),
        growth(jobs, base.employed),
        standard(income, n.households.into(), base.income, base.households),
        // Saving beyond the base treasury earns nothing; a shortfall costs.
        growth(finances, base.finances).min(PAR_PPM),
    ]
}

impl Snapshot {
    /// Every nation's score in nation order, ranked. Needs a budget.
    pub fn scores(&self) -> Option<Vec<ScoreView>> {
        self.scenario.budget.as_ref()?;
        let par = self.scenario.par.as_ref().map(Par::opening);
        let score = |i: usize| {
            let (n, opening) = (&self.nations[i], &self.scenario.opening[i]);
            let [homes, jobs, income, finances] =
                components(n, opening, par.as_ref().unwrap_or(opening), self.tick);
            ScoreView {
                homes_ppm: homes,
                jobs_ppm: jobs,
                income_ppm: income,
                finances_ppm: finances,
                index_ppm: if n.term_ended() {
                    0
                } else {
                    (homes + jobs + income + finances) / 4
                },
                rank: 0,
            }
        };
        let mut scores: Vec<ScoreView> = (0..self.nations.len()).map(score).collect();
        let mut order: Vec<usize> = (0..scores.len()).collect();
        // Finished nations first, then by index, then by nation ID.
        order.sort_by_key(|&i| {
            (
                self.nations[i].term_ended(),
                std::cmp::Reverse(scores[i].index_ppm),
                self.nations[i].id,
            )
        });
        for (place, &i) in order.iter().enumerate() {
            scores[i].rank = place as u32 + 1;
        }
        Some(scores)
    }

    pub fn score(&self, id: NationId) -> Option<ScoreView> {
        let i = self.nations.iter().position(|n| n.id == id)?;
        Some(self.scores()?[i])
    }
}

/// One component of one nation at the end of the term.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ComponentResult {
    pub component: Component,
    pub start: u64,
    pub end: u64,
    pub ppm: u64,
    /// Among all nations, by score, ties by nation ID.
    pub rank: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NationResult {
    pub id: NationId,
    pub score: ScoreView,
    pub ended_at: Option<Tick>,
    /// At the opening and at the end.
    pub residents: [u32; 2],
    /// The last milestone reached.
    pub milestone: Option<String>,
    /// Residents who came from and left for the other nations over the term.
    pub moved: [u64; 2],
    pub components: [ComponentResult; 4],
    /// The component furthest ahead of the best rival, and by how much.
    pub lead: Option<(Component, u64)>,
    /// The component furthest behind the best rival, and by how much.
    pub gap: Option<(Component, u64)>,
}

impl NationResult {
    /// One line on who lives there now, for reports.
    pub fn people(&self) -> String {
        let [start, end] = self.residents;
        let [came, left] = self.moved;
        let mut text = format!("Residents {start} -> {end}");
        if let Some(m) = &self.milestone {
            text += &format!(" ({m})");
        }
        text + &format!(". {came} came from other nations, {left} left for them")
    }
}

/// The end-of-term result, in rank order. The same for headless runs and the client.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TermReport {
    pub tick: Tick,
    pub nations: Vec<NationResult>,
}

impl TermReport {
    pub fn new(s: &Snapshot) -> Option<Self> {
        let scores = s.scores()?;
        let ppm = |i: usize, c: usize| component_ppm(&scores[i], c);
        let mut nations: Vec<_> = (0..scores.len())
            .map(|i| {
                let n = &s.nations[i];
                let o = &s.scenario.opening[i];
                let start = [
                    o.housed,
                    o.employed,
                    o.income.checked_div(o.households).unwrap_or(0),
                    o.finances,
                ];
                let end = values(n, o, s.tick);
                let components = std::array::from_fn(|c| ComponentResult {
                    component: Component::ALL[c],
                    start: start[c],
                    end: end[c],
                    ppm: ppm(i, c),
                    rank: 1
                        + (0..scores.len())
                            .filter(|&j| ppm(j, c) > ppm(i, c) || (ppm(j, c) == ppm(i, c) && j < i))
                            .count() as u32,
                });
                // Own score minus the best rival's, per component. A nation
                // alone is neither ahead nor behind.
                let diff: Vec<i128> = (0..4)
                    .map(|c| {
                        let rivals = (0..scores.len()).filter(|&j| j != i);
                        let rival = rivals.map(|j| ppm(j, c)).max();
                        rival.map_or(0, |r| i128::from(ppm(i, c)) - i128::from(r))
                    })
                    .collect();
                let best = (0..4).max_by_key(|&c| (diff[c], std::cmp::Reverse(c)));
                let worst = (0..4).min_by_key(|&c| (diff[c], c));
                NationResult {
                    id: n.id,
                    score: scores[i],
                    ended_at: n.budget.and_then(|b| b.ended_at),
                    residents: [o.residents as u32, n.residents],
                    milestone: n
                        .milestones
                        .len()
                        .checked_sub(1)
                        .map(|k| s.milestones()[k].name.clone()),
                    moved: n.demography.map_or([0; 2], |d| {
                        [d.vital.arrived_from_nations, d.vital.left_for_nations]
                    }),
                    components,
                    lead: best
                        .filter(|&c| diff[c] > 0)
                        .map(|c| (Component::ALL[c], diff[c] as u64)),
                    gap: worst
                        .filter(|&c| diff[c] < 0)
                        .map(|c| (Component::ALL[c], diff[c].unsigned_abs() as u64)),
                }
            })
            .collect();
        nations.sort_by_key(|r| r.score.rank);
        Some(Self {
            tick: s.tick,
            nations,
        })
    }
}

fn component_ppm(s: &ScoreView, c: usize) -> u64 {
    [s.homes_ppm, s.jobs_ppm, s.income_ppm, s.finances_ppm][c]
}

/// Tenths of a point, from parts per million of 100 points.
pub fn points(ppm: u64) -> String {
    format!("{}.{}", ppm / 10_000, ppm / 1_000 % 10)
}

impl fmt::Display for TermReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "Term report, {}",
            game_core::calendar::Date::of(self.tick)
        )?;
        for r in &self.nations {
            write!(
                f,
                "{}. Nation {}  {} points",
                r.score.rank,
                r.id.get(),
                points(r.score.index_ppm)
            )?;
            if let Some(at) = r.ended_at {
                write!(f, "  (term ended {})", game_core::calendar::Date::of(at))?;
            }
            writeln!(f)?;
            writeln!(f, "   {}", r.people())?;
            for c in &r.components {
                writeln!(
                    f,
                    "   {:<9} {:>10} -> {:>10}  {:>5} points  rank {}",
                    c.component.label(),
                    c.start,
                    c.end,
                    points(c.ppm),
                    c.rank
                )?;
            }
            if let Some((c, by)) = r.lead {
                writeln!(
                    f,
                    "   Ahead most in {}, by {} points",
                    c.label().to_lowercase(),
                    points(by)
                )?;
            }
            if let Some((c, by)) = r.gap {
                writeln!(
                    f,
                    "   Behind most in {}, by {} points",
                    c.label().to_lowercase(),
                    points(by)
                )?;
            }
        }
        Ok(())
    }
}
