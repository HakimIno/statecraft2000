//! Warnings derived from the governor's own view. Presentation only: the
//! simulation never reads them.
use crate::lang::t;
use game_core::{
    NationId, Tick,
    calendar::{TERM_END, TICKS_PER_DAY},
    commands::Rejection,
    view::{DeveloperView, NationView},
};

const LOW_COVER_MONTHS: u64 = 3;
/// A year before the end of the term, in ticks.
const TERM_ENDING_TICKS: u64 = 365 * TICKS_PER_DAY;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Warning {
    /// Months in crisis and months left before the term ends.
    Crisis {
        months: u32,
        left: u32,
    },
    LowCover {
        months: u64,
    },
    UnmetHouseholds {
        households: u32,
        reason: Option<Rejection>,
    },
    FirmsWithoutLand,
    /// People move to a nation that lives better.
    Leaving {
        /// Net residents lost to the other nations in 12 months.
        residents: u32,
        to: NationId,
        /// How far ahead its living standard is, in percent.
        ahead: u64,
    },
    TermEnding {
        days: u64,
    },
}

impl Warning {
    /// Fiscal warnings are urgent, the rest are advice.
    pub fn urgent(&self) -> bool {
        matches!(self, Self::Crisis { .. } | Self::LowCover { .. })
    }

    pub fn text(&self) -> String {
        match self {
            Self::Crisis { months, left } => t!("warning.crisis", month = *months, n = *left),
            Self::LowCover { months } => t!("warning.cover", n = *months),
            Self::UnmetHouseholds { households, reason } => {
                let unmet = t!("warning.unmet", n = *households);
                let Some(r) = reason else { return unmet };
                let decision = Some(simulation::DeveloperDecision::Wait(*r));
                let (why, _) = crate::governor::zone_status(crate::governor::Kind::Homes, decision);
                format!("{unmet} {why}")
            }
            Self::FirmsWithoutLand => t!("warning.firms").into(),
            Self::Leaving {
                residents,
                to,
                ahead,
            } => {
                let mut text = t!("warning.leaving", n = *residents);
                if *ahead > 0 {
                    text += " ";
                    text += &t!("warning.better", nation = to.get(), ahead = *ahead);
                }
                text + " " + t!("warning.keep")
            }
            Self::TermEnding { days } => t!("warning.ending", n = *days),
        }
    }
}

/// A yearly net loss of one resident in this many is worth a warning.
const LEAVING_SHARE: u32 = 100;

fn leaving(n: &NationView, all: &[NationView]) -> Option<Warning> {
    let own = n.migration.as_ref()?;
    let came: u32 = own.moved_in.iter().map(|m| m.residents).sum();
    let left: u32 = all
        .iter()
        .filter_map(|o| o.migration.as_ref())
        .flat_map(|m| &m.moved_in)
        .filter(|m| m.from == n.id)
        .map(|m| m.residents)
        .sum();
    let residents = left.checked_sub(came)?;
    if residents == 0 || residents < n.residents / LEAVING_SHARE {
        return None;
    }
    let (best, to) = all
        .iter()
        .filter(|o| o.id != n.id)
        .filter_map(|o| Some((o.migration.as_ref()?.living_standard_minor, o.id)))
        .max_by_key(|&(standard, id)| (standard, std::cmp::Reverse(id)))?;
    let lead = best.saturating_sub(own.living_standard_minor);
    Some(Warning::Leaving {
        residents,
        to,
        ahead: (lead * 100)
            .checked_div(own.living_standard_minor)
            .unwrap_or(0),
    })
}

/// Most urgent first. `all` is every nation in the same view. Empty for
/// another nation's view, which has no private section.
pub fn warnings(n: &NationView, all: &[NationView], tick: Tick, crisis_limit: u32) -> Vec<Warning> {
    let Some(p) = n.private else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if let Some(b) = n.budget
        && b.ended_at.is_none()
    {
        if b.crisis_months > 0 {
            out.push(Warning::Crisis {
                months: b.crisis_months,
                left: crisis_limit.saturating_sub(b.crisis_months),
            });
        }
        if let Some(pb) = p.budget
            && pb.obligations_due_minor > 0
        {
            let months = p.treasury_minor / pb.obligations_due_minor;
            if months < LOW_COVER_MONTHS {
                out.push(Warning::LowCover { months });
            }
        }
    }
    // Before the first home, the first steps of a new town say what to do.
    let begun = n.housing_slots > 0;
    let unmet = n.households.saturating_sub(n.housing_slots);
    if begun && unmet > 0 {
        let reason = match p.developer {
            Some(DeveloperView::Wait(r)) => Some(r),
            _ => None,
        };
        // Projects under way are already the answer.
        if !matches!(
            p.developer,
            Some(DeveloperView::Wait(
                Rejection::AlreadyPending | Rejection::Cooldown
            ))
        ) {
            out.push(Warning::UnmetHouseholds {
                households: unmet,
                reason,
            });
        }
    }
    let without_land = Some(DeveloperView::Wait(Rejection::NoEligibleSite));
    if begun && p.business.is_some_and(|b| b.contains(&without_land)) {
        out.push(Warning::FirmsWithoutLand);
    }
    out.extend(leaving(n, all));
    let left = TERM_END.get().saturating_sub(tick.get());
    if left > 0 && left <= TERM_ENDING_TICKS {
        out.push(Warning::TermEnding {
            days: left.div_ceil(TICKS_PER_DAY),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::commands::ActorId;
    use simulation::{Simulation, TERM_SCENARIO};

    fn view() -> NationView {
        let mut sim = Simulation::from_toml(TERM_SCENARIO, None).unwrap();
        while sim.snapshot().tick().get() < 300 {
            sim.step().unwrap();
        }
        let mut n = sim
            .snapshot()
            .view_for(Some(ActorId(101.try_into().unwrap())))
            .nations[0]
            .clone();
        n.housing_slots = n.households;
        let p = n.private.as_mut().unwrap();
        p.developer = Some(DeveloperView::Wait(Rejection::NoDemand));
        p.budget.as_mut().unwrap().obligations_due_minor = 100_000;
        p.treasury_minor = 1_000_000;
        n
    }

    fn tick(t: u64) -> Tick {
        Tick::ZERO.checked_add(t).unwrap()
    }

    #[test]
    fn a_healthy_nation_has_no_warnings_and_others_are_not_shown() {
        let n = view();
        assert_eq!(warnings(&n, &[], tick(300), 12), []);
        let mut public = n.clone();
        public.private = None;
        public.budget.as_mut().unwrap().crisis_months = 3;
        assert_eq!(warnings(&public, &[], tick(300), 12), []);
    }

    #[test]
    fn a_town_without_a_home_is_told_by_its_first_steps_alone() {
        let mut n = view();
        let p = n.private.as_mut().unwrap();
        p.developer = Some(DeveloperView::Wait(Rejection::NoEligibleSite));
        n.housing_slots = 1;
        assert_eq!(warnings(&n, &[], tick(300), 12).len(), 1);
        n.housing_slots = 0;
        assert_eq!(warnings(&n, &[], tick(300), 12), []);
    }

    #[test]
    fn each_warning_fires_most_urgent_first() {
        let mut n = view();
        n.budget.as_mut().unwrap().crisis_months = 2;
        let p = n.private.as_mut().unwrap();
        p.treasury_minor = 150_000;
        p.developer = Some(DeveloperView::Wait(Rejection::BelowMargin));
        p.business = Some([Some(DeveloperView::Wait(Rejection::NoEligibleSite)), None]);
        n.households += 40;
        let near_end = TERM_END.get() - 30 * TICKS_PER_DAY;
        let w = warnings(&n, &[], tick(near_end), 12);
        assert_eq!(
            w,
            [
                Warning::Crisis {
                    months: 2,
                    left: 10
                },
                Warning::LowCover { months: 1 },
                Warning::UnmetHouseholds {
                    households: 40,
                    reason: Some(Rejection::BelowMargin)
                },
                Warning::FirmsWithoutLand,
                Warning::TermEnding { days: 30 },
            ]
        );
        assert!(w[0].urgent() && w[1].urgent() && !w[2].urgent());
        assert!(w.iter().all(|w| !w.text().is_empty()));
        // An ended term warns about nothing fiscal; a running project hides unmet homes.
        n.budget.as_mut().unwrap().ended_at = Some(tick(1));
        n.private.as_mut().unwrap().developer =
            Some(DeveloperView::Wait(Rejection::AlreadyPending));
        assert_eq!(
            warnings(&n, &[], tick(1_000), 12),
            [Warning::FirmsWithoutLand]
        );
    }

    #[test]
    fn a_net_loss_of_residents_names_the_nation_that_lives_best() {
        use game_core::view::{MigrationView, MovedIn};
        let home = view();
        let id = |i| NationId::new(i).unwrap();
        let migration = |standard, from, residents| {
            Some(MigrationView {
                living_standard_minor: standard,
                grant_minor: 0,
                moved_in: vec![MovedIn { from, residents }],
            })
        };
        let mut all: Vec<_> = (1..=3)
            .map(|i| NationView {
                id: id(i),
                ..home.clone()
            })
            .collect();
        all[0].migration = migration(1_000, id(2), 30);
        all[1].migration = migration(1_100, id(1), 100);
        all[2].migration = migration(1_250, id(1), 80);
        let expected = Warning::Leaving {
            residents: 150,
            to: id(3),
            ahead: 25,
        };
        assert_eq!(warnings(&all[0], &all, tick(300), 12), [expected]);
        let text = warnings(&all[0], &all, tick(300), 12)[0].text();
        assert!(text.contains("150") && text.contains("Nation 3 lives 25% better"));
        // Nation 2 gained people. A handful leaving is no warning.
        assert_eq!(warnings(&all[1], &all, tick(300), 12), []);
        all[2].migration = migration(1_250, id(1), 20);
        assert_eq!(warnings(&all[0], &all, tick(300), 12), []);
    }
}
