//! Warnings derived from the governor's own view. Presentation only: the
//! simulation never reads them.
use game_core::{
    Tick,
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
            Self::Crisis { months, left } => format!(
                "Fiscal crisis for {months} month(s): pay obligations within {left} month(s) or the term ends."
            ),
            Self::LowCover { months } => format!(
                "Treasury covers {months} month(s) of interest, upkeep and staff. Raise taxes or borrow."
            ),
            Self::UnmetHouseholds { households, reason } => match reason {
                Some(r) => {
                    let decision = Some(simulation::DeveloperDecision::Wait(*r));
                    let (why, _) =
                        crate::governor::zone_status(crate::governor::Kind::Homes, decision);
                    format!("{households} households lack homes. {why}")
                }
                None => format!("{households} households lack homes."),
            },
            Self::FirmsWithoutLand => {
                "Firms have demand but no land: zone shops or industry beside a road.".into()
            }
            Self::TermEnding { days } => format!("The term ends in {days} days."),
        }
    }
}

/// Most urgent first. Empty for another nation's view, which has no private section.
pub fn warnings(n: &NationView, tick: Tick, crisis_limit: u32) -> Vec<Warning> {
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
    let unmet = n.households.saturating_sub(n.housing_slots);
    if unmet > 0 {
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
    if p.business.is_some_and(|b| b.contains(&without_land)) {
        out.push(Warning::FirmsWithoutLand);
    }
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
        assert_eq!(warnings(&n, tick(300), 12), []);
        let mut public = n.clone();
        public.private = None;
        public.budget.as_mut().unwrap().crisis_months = 3;
        assert_eq!(warnings(&public, tick(300), 12), []);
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
        let w = warnings(&n, tick(near_end), 12);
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
        assert_eq!(warnings(&n, tick(1_000), 12), [Warning::FirmsWithoutLand]);
    }
}
