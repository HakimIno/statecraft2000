//! The decision rules. One difficulty, in priority order. Money thresholds
//! are months of obligations: last month's interest, upkeep and staff due.
use crate::{Static, cells};
use game_core::{
    NationId,
    commands::{Command, Rejection, Service, Tax, Zone},
    grid::{Cell, CellUse},
    view::{DeveloperView, LandRow, View},
};
use std::collections::BTreeSet;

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

    // Developers with demand but no land get the nearest empty block.
    let land = Land::new(rules, view, nation);
    let mut taken = BTreeSet::new();
    let business = p.business.unwrap_or_default();
    let needs = [
        (p.developer, Zone::Residential),
        (business[1], Zone::Commercial),
        (business[0], Zone::Industrial),
    ];
    if let Some(cost) = rules.zone_minor {
        for (decision, zone) in needs {
            if decision != Some(DeveloperView::Wait(Rejection::NoEligibleSite)) || cash < cost {
                continue;
            }
            let Some(&(min, max)) = home
                .blocks
                .iter()
                .find(|b| !taken.contains(&b.0.coordinates()) && land.vacant(**b))
            else {
                break;
            };
            taken.insert(min.coordinates());
            out.push(Command::SetZone {
                nation,
                min,
                max,
                zone,
            });
            cash -= cost;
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

    // A hospital, or a clinic, when coverage is low and the treasury can carry it.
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
        if let Some((service, _)) = affordable
            && let Some(cell) = home
                .blocks
                .iter()
                .filter(|b| !taken.contains(&b.0.coordinates()) && land.vacant(**b))
                .find_map(|&(min, max)| cells(min, max).find(|&c| land.reachable(c)))
        {
            out.push(Command::BuildService {
                nation,
                service,
                cell,
            });
        }
    }
    out
}

/// Current land use and occupied cells of one nation, from its view.
struct Land<'a> {
    opening: &'a simulation::LandUse,
    rows: &'a [LandRow],
    occupied: BTreeSet<(u32, u32)>,
}

impl<'a> Land<'a> {
    fn new(rules: &'a Static, view: &'a View, nation: NationId) -> Self {
        Self {
            opening: &rules.opening,
            rows: &view.land,
            occupied: view
                .structures
                .iter()
                .filter(|s| s.owner == nation)
                .map(|s| s.cell.coordinates())
                .collect(),
        }
    }

    fn at(&self, cell: Cell) -> CellUse {
        let (x, z) = cell.coordinates();
        self.rows
            .binary_search_by_key(&z, |r| r.z)
            .ok()
            .and_then(|i| {
                self.rows[i]
                    .runs
                    .iter()
                    .find(|r| (r.x..r.x + r.len).contains(&x))
            })
            .map_or_else(|| self.opening.at(cell), |r| r.kind)
    }

    /// Unzoned and unbuilt throughout. Opening structures were excluded statically.
    fn vacant(&self, (min, max): (Cell, Cell)) -> bool {
        cells(min, max)
            .all(|c| self.at(c) == CellUse::Unzoned && !self.occupied.contains(&c.coordinates()))
    }

    fn reachable(&self, cell: Cell) -> bool {
        cell.neighbours().any(|c| self.at(c) == CellUse::Road)
    }
}
