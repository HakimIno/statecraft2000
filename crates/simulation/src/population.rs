//! Cohorts, employment and housing demand. Monthly demography and migration
//! run only when the scenario has a `[population]` table.
use crate::{MAX_NATIONS, Nation, Simulation};
use game_core::Tick;
use serde::{Deserialize, Serialize};
use std::{num::NonZeroU64, sync::Arc};

/// Thirty days at ten ticks per day.
pub const POPULATION_INTERVAL: NonZeroU64 = NonZeroU64::new(300).unwrap();
const MONTHS_PER_YEAR: u64 = 12;
const PPM: u64 = 1_000_000;

/// Each eligible worker has at most one assignment. A construction
/// reservation keeps its workers, then existing jobs take the rest.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Employment {
    pub regular: u32,
    pub construction: u32,
    pub available: u32,
}

impl Employment {
    pub fn employed(self) -> u32 {
        self.regular + self.construction
    }
}

impl Nation {
    pub fn employment(&self) -> Employment {
        let reserved = self.projects.iter().map(|p| p.workers).sum::<u32>()
            + self.public_crews()
            + self
                .business_projects
                .iter()
                .map(|p| p.workers)
                .sum::<u32>();
        let construction = reserved.min(self.workers);
        let regular = self.jobs.min(self.workers - construction);
        Employment {
            regular,
            construction,
            available: self.workers - regular - construction,
        }
    }

    pub fn unmet_households(&self) -> u32 {
        self.households.saturating_sub(self.housing_slots)
    }

    /// A fiscal crisis ended this nation's term.
    pub fn term_ended(&self) -> bool {
        self.budget.is_some_and(|b| b.ended_at.is_some())
    }

    pub fn adults(&self) -> u32 {
        self.residents - self.children - self.seniors
    }

    fn vacant_slots(&self) -> u32 {
        self.housing_slots.saturating_sub(self.households)
    }

    pub(crate) fn vacant_jobs(&self) -> u32 {
        self.jobs.saturating_sub(self.workers)
    }
}

/// Yearly rates in parts per million. A month applies one twelfth.
#[derive(Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PopulationRules {
    birth_ppm: u64,
    child_death_ppm: u64,
    adult_death_ppm: u64,
    senior_death_ppm: u64,
    child_ageing_ppm: u64,
    adult_ageing_ppm: u64,
    /// Share of unhoused and excess-unemployed households that leave.
    departure_ppm: u64,
    /// Unemployment above this share of workers pushes households out.
    unemployment_threshold_ppm: u64,
    /// Households that may look for work at once before more stay away. They
    /// move into vacant homes although no job waits, so that a town can start
    /// from nothing. Without any, people only come for jobs.
    #[serde(default)]
    newcomers: u32,
    /// Yearly share of the room for households, vacant homes with jobs for
    /// them, that arrives from abroad. Up to twelve times the room: all of it
    /// within a month.
    immigration_ppm: u64,
    migrant_household: Composition,
    #[serde(skip)]
    openings: [Opening; MAX_NATIONS],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Composition {
    adults: u32,
    children: u32,
}

/// Opening ratios that derive workers and households from cohorts.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct Opening {
    workers: u64,
    adults: u64,
    households: u64,
    residents: u64,
}

/// Remainders of every monthly product, so long runs do not drift.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Carries {
    births: u64,
    child_deaths: u64,
    child_ageing: u64,
    adult_deaths: u64,
    adult_ageing: u64,
    senior_deaths: u64,
    departures: u64,
    immigration: u64,
    #[serde(default)]
    relocation: u64,
}

/// Cumulative flows since tick zero. Residents always equal the opening
/// count plus births and arrivals minus deaths and departures.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Vital {
    pub births: u64,
    pub deaths: u64,
    pub arrived_from_nations: u64,
    pub arrived_from_abroad: u64,
    pub left_for_nations: u64,
    pub left_the_map: u64,
}

/// Present only when the scenario enables population dynamics.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Demography {
    pub carries: Carries,
    pub vital: Vital,
    /// Residents who moved in from each nation slot in each of the last 12
    /// months, oldest first.
    #[serde(default)]
    pub moved_in: [[u32; MAX_NATIONS]; MONTHS_PER_YEAR as usize],
}

impl Demography {
    /// Residents who moved in from each nation, in nation order.
    pub fn moved_in_last_year(&self) -> [u32; MAX_NATIONS] {
        std::array::from_fn(|from| self.moved_in.iter().map(|month| month[from]).sum())
    }
}

/// One month's share of `base × ppm` per year, carrying the remainder.
fn take(carry: &mut u64, base: u32, ppm: u64) -> u32 {
    let total = u64::from(base) * ppm + *carry;
    *carry = total % (MONTHS_PER_YEAR * PPM);
    (total / (MONTHS_PER_YEAR * PPM)) as u32
}

impl PopulationRules {
    pub fn validate(&mut self, nations: &mut [Nation]) -> Result<(), String> {
        let rates = [
            self.birth_ppm,
            self.child_death_ppm,
            self.adult_death_ppm,
            self.senior_death_ppm,
            self.child_ageing_ppm,
            self.adult_ageing_ppm,
            self.departure_ppm,
            self.unemployment_threshold_ppm,
        ];
        if rates.iter().any(|&r| r > PPM)
            || self.child_death_ppm + self.child_ageing_ppm > PPM
            || self.adult_death_ppm + self.adult_ageing_ppm > PPM
        {
            return Err("population: rates must be at most 1,000,000 ppm per cohort".into());
        }
        if self.immigration_ppm > MONTHS_PER_YEAR * PPM {
            return Err(
                "population: immigration_ppm is at most 12,000,000, all room in a month".into(),
            );
        }
        if self.migrant_household.adults == 0 {
            return Err("population: a migrant household needs at least one adult".into());
        }
        for (i, n) in nations.iter_mut().enumerate() {
            let adults = n
                .residents
                .checked_sub(n.children)
                .and_then(|r| r.checked_sub(n.seniors))
                .filter(|&a| a > 0 && n.workers <= a)
                .ok_or_else(|| {
                    format!(
                        "nation {}: children and seniors leave no adults for its workers",
                        n.id.get()
                    )
                })?;
            if n.households == 0 {
                return Err(format!(
                    "nation {}: population needs households",
                    n.id.get()
                ));
            }
            self.openings[i] = Opening {
                workers: n.workers.into(),
                adults: adults.into(),
                households: n.households.into(),
                residents: n.residents.into(),
            };
            n.demography = Some(Demography::default());
        }
        Ok(())
    }

    /// Recompute workers and households from cohorts at the opening ratios.
    fn derive(&self, i: usize, n: &mut Nation) {
        let o = self.openings[i];
        n.workers = (u64::from(n.adults()) * o.workers / o.adults) as u32;
        n.households = (u64::from(n.residents) * o.households).div_ceil(o.residents) as u32;
    }

    /// `survival_ppm` scales every death rate: clinics lower it.
    fn age(&self, n: &mut Nation, d: &mut Demography, survival_ppm: u64) {
        let c = &mut d.carries;
        let rate = |ppm: u64| ppm * survival_ppm / PPM;
        let (children, adults, seniors) = (n.children, n.adults(), n.seniors);
        let headroom = u32::MAX - n.residents;
        let births = take(&mut c.births, adults, self.birth_ppm).min(headroom);
        let child_deaths =
            take(&mut c.child_deaths, children, rate(self.child_death_ppm)).min(children);
        let child_ageing =
            take(&mut c.child_ageing, children, self.child_ageing_ppm).min(children - child_deaths);
        let adult_deaths =
            take(&mut c.adult_deaths, adults, rate(self.adult_death_ppm)).min(adults);
        let adult_ageing =
            take(&mut c.adult_ageing, adults, self.adult_ageing_ppm).min(adults - adult_deaths);
        let senior_deaths =
            take(&mut c.senior_deaths, seniors, rate(self.senior_death_ppm)).min(seniors);
        let deaths = child_deaths + adult_deaths + senior_deaths;
        n.children = children - child_deaths - child_ageing + births;
        n.seniors = seniors - senior_deaths + adult_ageing;
        n.residents = n.residents - deaths + births;
        d.vital.births += u64::from(births);
        d.vital.deaths += u64::from(deaths);
    }

    /// Whole migrant households that can leave without emptying a cohort.
    fn leavers(&self, n: &Nation, households: u32) -> u32 {
        let m = self.migrant_household;
        let by_children = n.children.checked_div(m.children).unwrap_or(u32::MAX);
        households.min(n.adults() / m.adults).min(by_children)
    }

    /// Households that jobs would draw, and those that come to look for one.
    fn drawn(&self, n: &Nation) -> u32 {
        let adults = self.migrant_household.adults;
        let looking = n.employment().available / adults;
        n.vacant_jobs() / adults + self.newcomers.saturating_sub(looking)
    }

    /// Households a nation can take: those that would come, as far as homes
    /// are vacant.
    pub(crate) fn room(&self, n: &Nation) -> u32 {
        n.vacant_slots().min(self.drawn(n))
    }

    fn people(&self, households: u32) -> (u32, u32) {
        let m = self.migrant_household;
        (households * m.adults, households * m.children)
    }

    pub(crate) fn remove(&self, i: usize, n: &mut Nation, households: u32) {
        let (adults, children) = self.people(households);
        n.children -= children;
        n.residents -= adults + children;
        self.derive(i, n);
    }

    fn add(&self, i: usize, n: &mut Nation, households: u32) {
        let (adults, children) = self.people(households);
        n.children += children;
        n.residents += adults + children;
        self.derive(i, n);
    }

    /// Households that leave `n` this month at a yearly rate.
    pub(crate) fn relocating(&self, n: &mut Nation, yearly_ppm: u64) -> u32 {
        let mut d = n.demography.expect("enabled with the rules");
        let moving = take(&mut d.carries.relocation, n.households, yearly_ppm);
        n.demography = Some(d);
        self.leavers(n, moving)
    }

    /// Households already removed from `origin` join `dest`.
    pub(crate) fn settle(
        &self,
        nations: &mut [Nation],
        origin: usize,
        dest: usize,
        households: u32,
    ) {
        self.add(dest, &mut nations[dest], households);
        let (adults, children) = self.people(households);
        let people = adults + children;
        let left = nations[origin].demography.as_mut().expect("enabled");
        left.vital.left_for_nations += u64::from(people);
        let joined = nations[dest].demography.as_mut().expect("enabled");
        joined.vital.arrived_from_nations += u64::from(people);
        joined.moved_in[MONTHS_PER_YEAR as usize - 1][origin] += people;
    }

    /// Households that would come if homes existed, beyond vacant homes.
    pub fn latent_households(&self, n: &Nation) -> u32 {
        self.drawn(n).saturating_sub(n.vacant_slots())
    }

    fn pressure(&self, n: &Nation) -> u32 {
        let usual = u64::from(n.workers) * self.unemployment_threshold_ppm / PPM;
        let looking = u64::from(self.newcomers) * u64::from(self.migrant_household.adults);
        let excess = u64::from(n.employment().available).saturating_sub(usual.max(looking));
        let unemployed = excess * u64::from(n.households) / u64::from(n.workers.max(1));
        n.unmet_households()
            .saturating_add(unemployed.min(u32::MAX.into()) as u32)
    }
}

impl Simulation {
    /// Demography, departures, transfers between nations, relocation by
    /// living standard, arrivals from abroad, then milestones.
    pub(super) fn advance_population(&mut self, tick: Tick) {
        if !tick.is_due(POPULATION_INTERVAL) {
            return;
        }
        let scenario = Arc::clone(&self.scenario);
        let Some(rules) = &scenario.population else {
            return;
        };
        let reduction = scenario
            .public_works
            .as_ref()
            .map_or(0, |w| w.clinic.death_reduction_ppm);
        let nations = Arc::make_mut(&mut self.nations);
        let mut leaving = [0_u32; MAX_NATIONS];
        for (i, n) in nations.iter_mut().enumerate() {
            let mut d = n.demography.expect("enabled with the rules");
            d.moved_in.rotate_left(1);
            d.moved_in[MONTHS_PER_YEAR as usize - 1] = [0; MAX_NATIONS];
            let survival = PPM - n.coverage_ppm() * reduction / PPM;
            rules.age(n, &mut d, survival);
            rules.derive(i, n);
            let pushed = take(
                &mut d.carries.departures,
                rules.pressure(n),
                rules.departure_ppm,
            );
            leaving[i] = rules.leavers(n, pushed);
            rules.remove(i, n, leaving[i]);
            let (adults, children) = rules.people(leaving[i]);
            d.vital.left_the_map += u64::from(adults + children);
            n.demography = Some(d);
        }
        // Leavers prefer the nation with the most vacant jobs, then the lowest ID.
        for origin in 0..nations.len() {
            let mut remaining = leaving[origin];
            while remaining > 0 {
                let best = (0..nations.len())
                    .filter(|&j| j != origin && rules.room(&nations[j]) > 0)
                    .max_by_key(|&j| (nations[j].vacant_jobs(), std::cmp::Reverse(j)));
                let Some(dest) = best else { break };
                let moved = remaining.min(rules.room(&nations[dest]));
                rules.settle(nations, origin, dest, moved);
                let (adults, children) = rules.people(moved);
                let d = nations[origin].demography.as_mut().unwrap();
                d.vital.left_the_map -= u64::from(adults + children);
                remaining -= moved;
            }
        }
        let drawn = self.relocate_households();
        let nations = Arc::make_mut(&mut self.nations);
        for (i, n) in nations.iter_mut().enumerate() {
            let mut d = n.demography.unwrap();
            let room = rules.room(n);
            // Income tax makes a nation less attractive in proportion.
            let kept = n
                .budget
                .map_or(PPM, |b| PPM - b.income_tax.active_minor.min(PPM));
            // So does a rival that lives better.
            let ppm = rules.immigration_ppm * kept / PPM * drawn[i] / PPM;
            let arriving = take(&mut d.carries.immigration, room, ppm).min(room);
            rules.add(i, n, arriving);
            let (a, c) = rules.people(arriving);
            d.vital.arrived_from_abroad += u64::from(a + c);
            n.demography = Some(d);
        }
        self.reach_milestones(tick);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Simulation;

    #[test]
    fn excess_jobs_and_capacity_do_not_create_people() {
        let snapshot = Simulation::new(42).snapshot();
        let mut nation = snapshot.nation(snapshot.nations()[0]).unwrap().clone();
        nation.jobs = u32::MAX;
        nation.housing_slots = u32::MAX;
        assert_eq!(nation.employment().employed(), nation.workers);
        assert_eq!(nation.employment().available, 0);
        assert_eq!(nation.unmet_households(), 0);
    }

    #[test]
    fn a_shrinking_workforce_keeps_construction_reservations() {
        let snapshot = Simulation::new(42).snapshot();
        let mut nation = snapshot.nation(snapshot.nations()[0]).unwrap().clone();
        nation.projects.push(crate::Project {
            id: game_core::commands::RequestId {
                actor: game_core::commands::ActorId(201.try_into().unwrap()),
                sequence: 1,
            },
            cell: game_core::grid::Cell::new(100, 100).unwrap(),
            started_at: Tick::ZERO,
            finish_at: Tick::ZERO,
            slots: 10,
            workers: 8,
            fee_minor: 0,
            materials_minor: 0,
            escrow: crate::Escrow {
                material_units: 0,
                wages_minor: 0,
            },
            level: 1,
        });
        nation.workers = 6805;
        let e = nation.employment();
        assert_eq!((e.construction, e.regular, e.available), (8, 6797, 0));
        nation.workers = 5;
        let e = nation.employment();
        assert_eq!((e.construction, e.regular, e.available), (5, 0, 0));
    }

    #[test]
    fn monthly_shares_carry_their_remainders() {
        let mut carry = 0;
        let months: u32 = (0..12).map(|_| take(&mut carry, 1000, 13_000)).sum();
        assert_eq!(
            months, 13,
            "a year of monthly shares equals the yearly rate"
        );
        assert_eq!(carry, 0);
        let mut carry = 0;
        let total: u32 = (0..120).map(|_| take(&mut carry, 7, 500_000)).sum();
        assert_eq!(total, 35);
    }
}
