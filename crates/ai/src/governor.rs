//! The decision rules. One difficulty, in priority order. Money thresholds
//! are months of obligations: last month's interest, upkeep and staff due.
use crate::{Patch, Static, land::Land};
use game_core::{
    NationId,
    commands::{Command, Rejection, Service, Tax, Zone},
    grid::Density,
    road::RoadKind,
    view::{DeveloperView, View},
};
use simulation::LandUse;

/// Two points of a rate in parts per million.
const TAX_UP_PPM: u64 = 20_000;
const TAX_DOWN_PPM: u64 = 10_000;
const FEE_STEP_MINOR: u64 = 2_000;
const LOW_COVER_MONTHS: u64 = 3;
const BORROW_BELOW_MONTHS: u64 = 2;
const BORROW_TO_MONTHS: u64 = 6;
const KEEP_MONTHS: u64 = 12;
const RICH_COVER_MONTHS: u64 = 24;
/// Share of the debt ceiling the AI borrows up to.
const CEILING_SHARE_PERCENT: u64 = 80;
const CLINIC_TARGET_PPM: u64 = 500_000;
const GRANT_STEP_MINOR: u64 = 1_000;

/// Commands for `nation`'s governor from its view. Empty without the private
/// section, which only that governor's view carries.
pub fn decide(rules: &Static, view: &View, nation: NationId) -> Vec<Command> {
    decide_with(rules, view, nation, None)
}

/// The same commands, sooner where the squares beside the roads of the view have
/// been laid before.
pub(crate) fn decide_with(
    rules: &Static,
    view: &View,
    nation: NationId,
    laid: Option<&LandUse>,
) -> Vec<Command> {
    let Some(n) = view.nations.iter().find(|n| n.id == nation) else {
        return Vec::new();
    };
    let (Some(p), Some(home)) = (n.private, rules.nation(nation)) else {
        return Vec::new();
    };
    if n.budget.is_some_and(|b| b.ended_at.is_some()) {
        return Vec::new();
    }
    let Some(next) = view.tick.next() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    // Treasury after the commands chosen so far.
    let mut cash = p.treasury_minor;

    // Fiscal levers need a budget.
    if let (Some(b), Some(pb)) = (n.budget, p.budget) {
        let due = pb.obligations_due_minor;
        let months = |cash: u64, m: u64| cash >= due.saturating_mul(m);
        let opening = cash;
        let mut debt = b.debt_minor;
        if !months(cash, BORROW_BELOW_MONTHS) {
            let want = due.saturating_mul(BORROW_TO_MONTHS) - cash;
            let room = (pb.debt_ceiling_minor / 100 * CEILING_SHARE_PERCENT).saturating_sub(debt);
            let amount_minor = want.min(room);
            if amount_minor > 0 {
                out.push(Command::Borrow {
                    nation,
                    amount_minor,
                });
                cash += amount_minor;
                debt += amount_minor;
            }
        } else if debt > 0 && cash > due.saturating_mul(KEEP_MONTHS) {
            let amount_minor = debt.min(cash - due.saturating_mul(KEEP_MONTHS));
            out.push(Command::Repay {
                nation,
                amount_minor,
            });
            cash -= amount_minor;
            debt -= amount_minor;
        }
        if let Some(t) = rules.income_tax
            && pb.income_tax.pending.is_none()
            && next >= pb.income_tax.next_change_at
            && cash >= t.administration_minor
        {
            let rate = b.income_tax_ppm;
            let deficit = pb.taxes_minor < due;
            let target = if b.crisis_months > 0
                || !months(opening, LOW_COVER_MONTHS)
                || (deficit && !months(opening, KEEP_MONTHS))
            {
                (rate + TAX_UP_PPM).min(t.max)
            } else if debt == 0
                && due > 0
                && opening > due.saturating_mul(RICH_COVER_MONTHS)
                && !deficit
            {
                rate.saturating_sub(TAX_DOWN_PPM).max(t.min)
            } else {
                rate
            };
            if target != rate {
                out.push(Command::SetTaxRate {
                    nation,
                    tax: Tax::Income,
                    rate_ppm: target,
                });
                cash -= t.administration_minor;
            }
        }
    }

    // The permit fee follows the housing developer's reason for waiting.
    if let (Some(f), Some(active)) = (rules.fee, n.active_fee_minor)
        && n.pending_fee.is_none()
        && p.next_fee_change_at.is_none_or(|at| next >= at)
        && cash >= f.administration_minor
    {
        let target = match p.developer {
            Some(DeveloperView::Wait(Rejection::BelowMargin)) if n.households > n.housing_slots => {
                active.saturating_sub(FEE_STEP_MINOR).max(f.min)
            }
            Some(DeveloperView::Wait(Rejection::NoDemand)) if active < f.initial => {
                (active + FEE_STEP_MINOR).min(f.initial).min(f.max)
            }
            _ => active,
        };
        if target != active {
            out.push(Command::SetPermitFee {
                nation,
                fee_minor: target,
            });
            cash -= f.administration_minor;
        }
    }

    let land = Land::new(rules, view, home, laid);
    let business = p.business.unwrap_or_default();
    let needs = [p.developer, business[1], business[0]];
    // Lots that wait for dearer land hold up nobody who gets cheaper homes.
    let cheap = Some(DeveloperView::Wait(Rejection::LandTooCheap));
    let waits = |d| d == Some(DeveloperView::Wait(Rejection::NoEligibleSite)) || d == cheap;
    // A hospital, or a clinic, when coverage is low and the treasury can carry
    // it. It picks its lot before developers do, or none would ever be left.
    let mut service = None;
    if let (Some(b), Some(pb)) = (n.budget, p.budget)
        && b.crisis_months == 0
        && !p.public_works_busy
        && n.coverage_ppm < CLINIC_TARGET_PPM
        && n.residents > 0
    {
        let price = n.material_price_minor.unwrap_or(rules.price_minor);
        let hospital = rules
            .hospital
            .filter(|&(_, needed)| n.milestones.len() >= needed)
            .map(|(terms, _)| (Service::Hospital, terms));
        let affordable = hospital
            .into_iter()
            .chain(rules.clinic.map(|terms| (Service::Clinic, terms)))
            .find(|(_, t)| {
                let build = u64::from(t.material_units)
                    .saturating_mul(price)
                    .saturating_add(t.wage_minor);
                let carry = (pb.obligations_due_minor + t.staff_minor).saturating_mul(KEEP_MONTHS);
                cash >= build.saturating_add(carry)
            });
        service = affordable.map(|(s, _)| s);
    }

    // Open land, nearest the centre first.
    let mut patches = if service.is_some() || needs.into_iter().any(waits) {
        land.open()
    } else {
        Vec::new()
    };
    let (mut landless, mut unplaced) = (None, None);
    let mut service_order = None;
    if let Some(service) = service {
        let site = patches.iter().enumerate().find_map(|(i, p)| {
            let cell = p.lots.iter().copied().find(|&c| land.reachable(c))?;
            Some((i, cell))
        });
        if let Some((i, cell)) = site {
            patches.remove(i);
            service_order = Some(Command::BuildService {
                nation,
                service,
                cell,
            });
        } else {
            unplaced = Some(service);
        }
    }

    // Developers with demand but no land get the nearest open patch.
    let zone = |k: usize, decision, patch: &Patch| {
        let (away, reached) = (patch.distance(land.centre).0, n.milestones.len());
        match k {
            0 if decision == cheap => Zone::Residential(Density::Low),
            0 => rules.zones.homes(away, reached),
            1 => rules.zones.work(away, reached),
            _ => Zone::Industrial,
        }
    };
    let paint = |patch: &Patch, zone| {
        let ground = land.ground(patch).into_iter();
        ground.map(move |lots| Command::SetZone { nation, lots, zone })
    };
    if let Some(cost) = rules.zone_minor {
        for (k, decision) in needs.into_iter().enumerate() {
            if !waits(decision) || cash < cost {
                continue;
            }
            if patches.is_empty() {
                landless = Some((k, decision, cost));
                break;
            }
            let patch = patches.remove(0);
            for order in paint(&patch, zone(k, decision, &patch)) {
                if cash >= cost {
                    out.push(order);
                    cash -= cost;
                }
            }
        }
    }

    // The relocation grant rises with a year of reserves and stops without them.
    if let (Some((g, needed)), Some(m), Some(schedule), Some(pb)) =
        (rules.grant, &n.migration, p.grant, p.budget)
        && n.milestones.len() >= needed
        && schedule.pending.is_none()
        && next >= schedule.next_change_at
        && cash >= g.administration_minor
    {
        let due = pb.obligations_due_minor;
        let target = if cash < due.saturating_mul(LOW_COVER_MONTHS) {
            g.min
        } else if pb.taxes_minor >= due && cash > due.saturating_mul(KEEP_MONTHS) {
            (m.grant_minor + GRANT_STEP_MINOR).min(g.max)
        } else {
            m.grant_minor
        };
        if target != m.grant_minor {
            out.push(Command::SetRelocationGrant {
                nation,
                grant_minor: target,
            });
            cash -= g.administration_minor;
        }
    }

    if let Some(order) = service_order {
        out.push(order);
        return out;
    }

    // A side street when no open lot is left on the streets there are, or the
    // lots kept for one where none fits any more.
    if let (true, Some((units, wage))) = (landless.is_some() || unplaced.is_some(), rules.road) {
        let Some(course) = land.side_street() else {
            let Some(patch) = land.left_over().into_iter().next() else {
                return out;
            };
            match (unplaced, landless) {
                (Some(service), _) => out.push(Command::BuildService {
                    nation,
                    service,
                    cell: patch.lots[0],
                }),
                (None, Some((k, decision, cost))) => {
                    let affordable = cash.checked_div(cost).unwrap_or(u64::MAX);
                    let orders = paint(&patch, zone(k, decision, &patch));
                    out.extend(orders.take(affordable.min(64) as usize));
                }
                (None, None) => {}
            }
            return out;
        };
        let price = n.material_price_minor.unwrap_or(rules.price_minor);
        let long: i64 = course.curves().map(|c| c.line().length()).sum();
        let cost = (long as u64).div_ceil(1_600) * (u64::from(units) * price + wage);
        let due = p.budget.map_or(0, |b| b.obligations_due_minor);
        if cash >= cost.saturating_add(due.saturating_mul(LOW_COVER_MONTHS)) {
            out.push(Command::BuildRoad {
                nation,
                course,
                kind: RoadKind::Street,
            });
        }
    }
    out
}
