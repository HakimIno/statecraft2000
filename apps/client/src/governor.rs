//! Read-only governor summaries derived from a snapshot. No gameplay rules live here.
use crate::{format::grouped, lang::t};
use game_core::{
    NationId, Tick,
    commands::{Rejection, Sector, Service, Store, Tax, Zone},
    grid::Density,
};
use simulation::{DeveloperDecision, Snapshot, Unlock};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProjectSummary {
    pub cell: (u32, u32),
    pub elapsed: u64,
    pub duration: u64,
    pub workers: u32,
    pub wages_held_minor: u64,
    pub material_units: u32,
}

/// A zone private developers build on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Homes,
    Shops,
    Industry,
}

impl Kind {
    /// Whose demand a zone answers. Shops and offices share theirs.
    pub fn of(zone: Zone) -> Option<Self> {
        match zone {
            Zone::Residential(_) | Zone::Mixed => Some(Self::Homes),
            Zone::Commercial | Zone::Offices => Some(Self::Shops),
            Zone::Industrial => Some(Self::Industry),
            Zone::Park | Zone::Unzoned => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Homes => t!("zone.homes"),
            Self::Shops => t!("zone.shops"),
            Self::Industry => t!("zone.industry"),
        }
    }
}

/// How a zone's developer stands, from the player's side.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Tone {
    /// Starting or running projects.
    Building,
    /// Nothing to build for, or a wait the player need not act on.
    Idle,
    /// Demand the player can unblock: land, fee, workers or material.
    Blocked,
}

/// One zone's demand bar and its developer's state.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ZoneDemand {
    pub kind: Kind,
    /// Households for homes, jobs for shops and industry.
    pub wanted: u32,
    /// One building's worth in the same unit.
    pub per_building: u32,
    pub under_way: usize,
    pub status: &'static str,
    pub tone: Tone,
}

/// Commerce first, then industry, in each pair.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EconomySummary {
    pub sales: [u64; 2],
    pub wages: [u64; 2],
    pub balance: [u64; 2],
    pub workplaces: [usize; 2],
    pub decisions: [Option<DeveloperDecision>; 2],
    pub produced: u64,
    pub used: u64,
    pub imported: u64,
    pub exported: u64,
    /// Other nations' posted prices, by nation ID, with trade.
    pub prices: Vec<(u32, u64)>,
    /// Months of trailing use the stock covers.
    pub cover_months: Option<u64>,
}

/// Whether the player may use something a milestone can unlock.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum Access {
    /// The scenario does not have it.
    #[default]
    Absent,
    /// The milestone that unlocks it and the residents it takes.
    Locked(String, u64),
    Open,
}

/// One population milestone from the player's side.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GoalSummary {
    /// As the scenario names it.
    pub name: String,
    pub residents: u64,
    pub unlocks: Option<Unlock>,
    pub reached_at: Option<Tick>,
}

/// What a new town does before its first goal.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FirstSteps {
    /// Homes built, and the families that began without one.
    pub homes: (u32, u32),
    /// A shop is open.
    pub shop: bool,
}

/// One row of the ranking.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RivalSummary {
    pub id: NationId,
    pub score: game_core::view::ScoreView,
    pub residents: u32,
    /// The last milestone reached.
    pub milestone: Option<String>,
    /// What households compare, with migration.
    pub living_standard_minor: Option<u64>,
    /// Residents who came from the other nations less those who left for
    /// them, over the last 12 months.
    pub net_moved: i64,
}

/// The relocation grant: active, pending with its tick, and the next change.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GrantSummary {
    pub active_minor: u64,
    pub pending: Option<(u64, Tick)>,
    pub next_change_at: Tick,
    pub min_minor: u64,
    pub max_minor: u64,
    pub administration_minor: u64,
    pub paid_last_month: u64,
}

/// One order for the public crews.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorkSummary {
    pub name: String,
    /// Ticks since the crew got to it. `None` while it waits its turn.
    pub elapsed: Option<u64>,
    pub duration: u64,
    pub finish_at: Tick,
}

/// What the treasury builds and the clinics it runs.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorksSummary {
    pub projects: Vec<WorkSummary>,
    pub clinics: usize,
    pub hospitals: usize,
    pub coverage_ppm: u64,
}

/// A scheduled rate: active, pending with its tick, and the next allowed change.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RateSummary {
    pub active_ppm: u64,
    pub pending: Option<(u64, Tick)>,
    pub next_change_at: Tick,
    pub min_ppm: u64,
    pub max_ppm: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BudgetSummary {
    pub income_tax: RateSummary,
    pub property_tax: RateSummary,
    pub debt_minor: u64,
    pub ceiling_minor: u64,
    pub crisis_months: u32,
    pub crisis_limit: u32,
    pub ended_at: Option<Tick>,
    pub last_month: simulation::Month,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NationSummary {
    pub tick: Tick,
    pub nation: NationId,
    pub residents: u32,
    /// Children, adults and seniors.
    pub cohorts: (u32, u32, u32),
    /// Births, deaths, arrivals and departures since tick zero, when population changes.
    pub vital: Option<simulation::Vital>,
    pub households: u32,
    pub housing_slots: u32,
    pub unmet_households: u32,
    pub workers: u32,
    pub regular_jobs: u32,
    pub construction_jobs: u32,
    pub available_workers: u32,
    pub treasury_minor: u64,
    pub administration_minor: u64,
    pub active_fee_minor: Option<u64>,
    /// Pending fee and the tick it takes effect.
    pub pending_fee: Option<(u64, Tick)>,
    pub next_change_at: Option<Tick>,
    pub buildings: usize,
    pub material_key: String,
    pub material_units: u32,
    pub material_price_minor: u64,
    pub land_total: u32,
    pub land_buildable: u32,
    pub decision: Option<DeveloperDecision>,
    /// Homes, then shops and industry when firms exist. Empty without private housing.
    pub demand: Vec<ZoneDemand>,
    /// Housing under construction, in request order.
    pub projects: Vec<ProjectSummary>,
    pub budget: Option<BudgetSummary>,
    pub works: Option<WorksSummary>,
    pub economy: Option<EconomySummary>,
    /// Every nation by rank, with a budget.
    pub rivals: Vec<RivalSummary>,
    /// Population milestones in order.
    pub goals: Vec<GoalSummary>,
    /// Only in a town that its governor founded, until the first goal.
    pub first_steps: Option<FirstSteps>,
    /// Which zones it may lay out.
    pub zones: Vec<(Zone, Access)>,
    /// Which buildings for trade it may place, as far as the scenario has them.
    pub stores: Vec<(Store, Access)>,
    pub hospital: Access,
    pub grant_access: Access,
    pub grant: Option<GrantSummary>,
    pub warnings: Vec<crate::warnings::Warning>,
}

pub fn summarize(snapshot: &Snapshot, nation: NationId) -> Option<NationSummary> {
    let n = snapshot.nation(nation)?;
    let tick = snapshot.tick();
    let employment = n.employment();
    let fee = n.permit_fee;
    Some(NationSummary {
        tick,
        nation,
        residents: n.residents,
        cohorts: (n.children, n.adults(), n.seniors),
        vital: n.demography.map(|d| d.vital),
        households: n.households,
        housing_slots: n.housing_slots,
        unmet_households: n.unmet_households(),
        workers: n.workers,
        regular_jobs: employment.regular,
        construction_jobs: employment.construction,
        available_workers: employment.available,
        treasury_minor: n.treasury_minor,
        administration_minor: n.administration_minor,
        active_fee_minor: fee.map(|f| f.active_minor),
        pending_fee: fee
            .and_then(|f| f.pending)
            .map(|p| (p.fee_minor, p.effective_at)),
        next_change_at: fee.map(|f| f.next_change_at),
        buildings: n.buildings.len(),
        material_key: snapshot.material().key.clone(),
        material_units: n.stock.units,
        material_price_minor: snapshot.material_price(nation),
        land_total: snapshot.map().counts(nation).map_or(0, |c| c.total),
        land_buildable: snapshot.map().counts(nation).map_or(0, |c| c.buildable),
        decision: snapshot.developer_decision(nation),
        demand: demand_summary(snapshot, nation),
        projects: n
            .projects
            .iter()
            .map(|p| ProjectSummary {
                cell: p.cell.coordinates(),
                elapsed: tick.get().saturating_sub(p.started_at.get()),
                duration: p.finish_at.get() - p.started_at.get(),
                workers: p.workers,
                wages_held_minor: p.escrow.wages_minor,
                material_units: p.escrow.material_units,
            })
            .collect(),
        budget: budget_summary(snapshot, nation),
        rivals: rivals(snapshot),
        goals: snapshot
            .goals(nation)
            .iter()
            .map(|g| GoalSummary {
                name: g.name.to_owned(),
                residents: g.residents,
                unlocks: g.unlocks,
                reached_at: g.reached_at,
            })
            .collect(),
        first_steps: snapshot
            .settlers(nation)
            .filter(|_| n.milestones.is_empty() && n.founded.is_some())
            .map(|families| FirstSteps {
                homes: (n.housing_slots.min(families), families),
                shop: n.workplaces.iter().any(|w| w.sector == Sector::Commerce),
            }),
        zones: zones(snapshot, nation),
        stores: stores(snapshot, nation),
        hospital: access(
            snapshot,
            nation,
            Unlock::Hospital,
            snapshot
                .public_works_rules()
                .is_some_and(|w| w.hospital.is_some()),
        ),
        grant_access: access(
            snapshot,
            nation,
            Unlock::RelocationGrant,
            snapshot.migration_rules().is_some(),
        ),
        grant: grant_summary(snapshot, nation),
        warnings: {
            let view = snapshot.view_for(n.governor.map(game_core::commands::ActorId));
            let limit = snapshot.budget_rules().map_or(0, |r| r.crisis_months);
            view.nations
                .iter()
                .find(|v| v.id == nation)
                .map(|v| crate::warnings::warnings(v, &view.nations, tick, limit))
                .unwrap_or_default()
        },
        economy: economy_summary(snapshot, nation),
        works: snapshot.public_works_rules().map(|_| WorksSummary {
            projects: n
                .public_projects
                .iter()
                .map(|p| WorkSummary {
                    name: crate::ui::work_name(p.work),
                    elapsed: tick.get().checked_sub(p.started_at.get()),
                    duration: p.finish_at.get() - p.started_at.get(),
                    finish_at: p.finish_at,
                })
                .collect(),
            clinics: count(n, Service::Clinic),
            hospitals: count(n, Service::Hospital),
            coverage_ppm: n.coverage_ppm(),
        }),
    })
}

fn count(n: &simulation::Nation, service: Service) -> usize {
    n.clinics.iter().filter(|c| c.service == service).count()
}

fn access(snapshot: &Snapshot, nation: NationId, what: Unlock, exists: bool) -> Access {
    if !exists {
        return Access::Absent;
    }
    if snapshot.unlocked(nation, what) {
        return Access::Open;
    }
    snapshot
        .goals(nation)
        .into_iter()
        .find(|g| g.unlocks == Some(what))
        .map_or(Access::Open, |g| {
            Access::Locked(g.name.to_owned(), g.residents)
        })
}

/// Densities and offices are there when the scenario tells them apart, and
/// mixed ground where it has both flats and shops.
fn zones(snapshot: &Snapshot, nation: NationId) -> Vec<(Zone, Access)> {
    let homes = Density::ALL.map(|density| {
        let exists = density == Density::Low || snapshot.homes_by_density();
        (Zone::Residential(density), exists)
    });
    let business = snapshot.business_rules();
    let work = [
        (
            Zone::Mixed,
            business.is_some() && snapshot.homes_by_density(),
        ),
        (Zone::Commercial, business.is_some()),
        (Zone::Offices, business.is_some_and(|b| b.has_offices())),
        (Zone::Industrial, business.is_some()),
    ];
    homes
        .into_iter()
        .chain(work)
        .chain([(Zone::Park, true), (Zone::Unzoned, true)])
        .map(|(zone, exists)| {
            let access = match Unlock::of(zone) {
                Some(what) => access(snapshot, nation, what, exists),
                None if exists => Access::Open,
                None => Access::Absent,
            };
            (zone, access)
        })
        .collect()
}

fn stores(snapshot: &Snapshot, nation: NationId) -> Vec<(Store, Access)> {
    let Some(rules) = snapshot.public_works_rules() else {
        return Vec::new();
    };
    let access = |store| match snapshot.store_goal(nation, store) {
        Some(goal) => Access::Locked(goal.name.to_owned(), goal.residents),
        None => Access::Open,
    };
    let there = Store::ALL.into_iter().filter(|&s| rules.store(s).is_some());
    there.map(|store| (store, access(store))).collect()
}

fn rivals(snapshot: &Snapshot) -> Vec<RivalSummary> {
    let Some(scores) = snapshot.scores() else {
        return Vec::new();
    };
    let ids = snapshot.nations();
    let moved: Vec<[u32; 4]> = ids.iter().map(|&id| snapshot.moved_in(id)).collect();
    let mut out: Vec<_> = ids
        .iter()
        .enumerate()
        .filter_map(|(i, &id)| {
            let n = snapshot.nation(id)?;
            let came: i64 = moved[i].iter().map(|&r| i64::from(r)).sum();
            let left: i64 = moved.iter().map(|m| i64::from(m[i])).sum();
            let last = n.milestones.len().checked_sub(1);
            Some(RivalSummary {
                id,
                score: scores[i],
                residents: n.residents,
                milestone: last.map(|k| snapshot.milestones()[k].name.clone()),
                living_standard_minor: snapshot.living_standard(id),
                net_moved: came - left,
            })
        })
        .collect();
    out.sort_by_key(|r| r.score.rank);
    out
}

fn grant_summary(snapshot: &Snapshot, nation: NationId) -> Option<GrantSummary> {
    let rules = &snapshot.migration_rules()?.grant;
    let n = snapshot.nation(nation)?;
    let g = n.relocation_grant?;
    Some(GrantSummary {
        active_minor: g.active_minor,
        pending: g.pending.map(|p| (p.fee_minor, p.effective_at)),
        next_change_at: g.next_change_at,
        min_minor: rules.min_minor,
        max_minor: rules.max_minor,
        administration_minor: rules.administration_minor,
        paid_last_month: n.budget.map_or(0, |b| b.last_month.grants),
    })
}

fn demand_summary(snapshot: &Snapshot, nation: NationId) -> Vec<ZoneDemand> {
    use game_core::commands::Sector;
    let (Some(d), Some(n), Some(slots)) = (
        snapshot.demand(nation),
        snapshot.nation(nation),
        snapshot.housing_project_slots(),
    ) else {
        return Vec::new();
    };
    let zone = |kind, wanted, per_building, under_way, decision| {
        let (mut status, mut tone) = zone_status(kind, decision);
        // Firms share one limit: the other sector may hold every project.
        if under_way == 0 && decision == Some(DeveloperDecision::Wait(Rejection::AlreadyPending)) {
            (status, tone) = (t!("developer.elsewhere"), Tone::Idle);
        }
        ZoneDemand {
            kind,
            wanted,
            per_building,
            under_way,
            status,
            tone,
        }
    };
    let mut out = vec![zone(
        Kind::Homes,
        d.homes,
        slots,
        n.projects.len(),
        snapshot.developer_decision(nation),
    )];
    if let Some(rules) = snapshot.business_rules() {
        for (kind, sector, wanted) in [
            (Kind::Shops, Sector::Commerce, d.shops),
            (Kind::Industry, Sector::Industry, d.industry),
        ] {
            let under_way = n
                .business_projects
                .iter()
                .filter(|p| p.sector == sector)
                .count();
            out.push(zone(
                kind,
                wanted,
                rules.sector(sector).jobs,
                under_way,
                snapshot.business_decision(nation, sector),
            ));
        }
    }
    out
}

/// The developer's state in a player's words, and whether the player can help.
pub fn zone_status(kind: Kind, decision: Option<DeveloperDecision>) -> (&'static str, Tone) {
    use Rejection::*;
    let Some(decision) = decision else {
        return (t!("developer.unknown"), Tone::Idle);
    };
    let reason = match decision {
        DeveloperDecision::Propose { .. } => return (t!("developer.starting"), Tone::Building),
        DeveloperDecision::Wait(reason) => reason,
    };
    match (reason, kind) {
        (AlreadyPending, _) => (t!("developer.busy"), Tone::Building),
        (Cooldown, _) => (t!("developer.between"), Tone::Building),
        (NoDemand, Kind::Homes) => (t!("developer.no_demand_homes"), Tone::Idle),
        (NoDemand, Kind::Shops) => (t!("developer.no_demand_shops"), Tone::Idle),
        (NoDemand, Kind::Industry) => (t!("developer.no_demand_industry"), Tone::Idle),
        (LandTooCheap, _) => (t!("developer.cheap_homes"), Tone::Blocked),
        (NoEligibleSite, Kind::Homes) => (t!("developer.no_site_homes"), Tone::Blocked),
        (NoEligibleSite, Kind::Shops) => (t!("developer.no_site_shops"), Tone::Blocked),
        (NoEligibleSite, Kind::Industry) => (t!("developer.no_site_industry"), Tone::Blocked),
        (BelowMargin, Kind::Homes) => (t!("developer.low_homes"), Tone::Blocked),
        (BelowMargin, Kind::Shops) => (t!("developer.low_shops"), Tone::Blocked),
        (BelowMargin, Kind::Industry) => (t!("developer.low_industry"), Tone::Blocked),
        (InsufficientWorkers, _) => (t!("developer.no_workers"), Tone::Blocked),
        (InsufficientMaterials, _) => (t!("developer.no_material"), Tone::Blocked),
        (InsufficientFunds, _) => (t!("developer.no_money"), Tone::Idle),
        (TermEnded, _) => (t!("developer.term_ended"), Tone::Idle),
        (other, _) => (rejection_text(other), Tone::Idle),
    }
}

fn economy_summary(snapshot: &Snapshot, nation: NationId) -> Option<EconomySummary> {
    use game_core::commands::Sector;
    snapshot.business_rules()?;
    let n = snapshot.nation(nation)?;
    let b = n.budget?;
    let m = b.last_month;
    let count = |s: Sector| n.workplaces.iter().filter(|w| w.sector == s).count();
    let used: u64 = b.material_use.iter().sum();
    Some(EconomySummary {
        sales: [m.consumption, m.material_sales],
        wages: [m.wages_paid - m.industry_wages_paid, m.industry_wages_paid],
        balance: [b.employers_minor, n.supplier_minor],
        workplaces: [count(Sector::Commerce), count(Sector::Industry)],
        decisions: [Sector::Commerce, Sector::Industry]
            .map(|s| snapshot.business_decision(nation, s)),
        produced: m.produced,
        used: m.used,
        imported: m.imported,
        exported: m.exported,
        prices: if snapshot.trade_rules().is_some() {
            snapshot
                .nations()
                .iter()
                .filter(|&&id| id != nation)
                .map(|&id| (id.get(), snapshot.material_price(id)))
                .collect()
        } else {
            Vec::new()
        },
        cover_months: (used > 0).then(|| u64::from(n.stock.units) * 12 / used),
    })
}

fn budget_summary(snapshot: &Snapshot, nation: NationId) -> Option<BudgetSummary> {
    let rules = snapshot.budget_rules()?;
    let b = snapshot.nation(nation)?.budget?;
    let rate = |tax: Tax| {
        let (fee, r) = (
            b.rate(tax),
            match tax {
                Tax::Income => &rules.income_tax,
                Tax::Property => &rules.property_tax,
            },
        );
        RateSummary {
            active_ppm: fee.active_minor,
            pending: fee.pending.map(|p| (p.fee_minor, p.effective_at)),
            next_change_at: fee.next_change_at,
            min_ppm: r.min_ppm,
            max_ppm: r.max_ppm,
        }
    };
    Some(BudgetSummary {
        income_tax: rate(Tax::Income),
        property_tax: rate(Tax::Property),
        debt_minor: b.debt_minor,
        ceiling_minor: snapshot.debt_ceiling(nation)?,
        crisis_months: b.crisis_months,
        crisis_limit: rules.crisis_months,
        ended_at: b.ended_at,
        last_month: b.last_month,
    })
}

/// Plain-language reason for a refusal or a developer's wait, inside a sentence.
pub fn rejection_text(reason: Rejection) -> &'static str {
    match reason {
        Rejection::Unauthorized => t!("reason.unauthorized"),
        Rejection::InvalidSequence => t!("reason.sequence"),
        Rejection::Duplicate => t!("reason.duplicate"),
        Rejection::Expired => t!("reason.expired"),
        Rejection::TooFarAhead => t!("reason.too_far"),
        Rejection::FeeOutOfRange => t!("reason.out_of_range"),
        Rejection::Unchanged => t!("reason.unchanged"),
        Rejection::AlreadyPending => t!("reason.pending"),
        Rejection::Cooldown => t!("reason.cooldown"),
        Rejection::InsufficientFunds => t!("reason.funds"),
        Rejection::NoDemand => t!("reason.no_demand"),
        Rejection::NoEligibleSite => t!("reason.site"),
        Rejection::Occupied => t!("reason.occupied"),
        Rejection::InsufficientMaterials => t!("reason.materials"),
        Rejection::InsufficientWorkers => t!("reason.workers"),
        Rejection::BelowMargin => t!("reason.margin"),
        Rejection::Overflow => t!("reason.overflow"),
        Rejection::LandTooCheap => t!("reason.cheap"),
        Rejection::NotConnected => t!("reason.not_connected"),
        Rejection::DebtLimit => t!("reason.debt_limit"),
        Rejection::FiscalCrisis => t!("reason.crisis"),
        Rejection::TermEnded => t!("reason.term_ended"),
        Rejection::Locked => t!("reason.locked"),
        Rejection::QueueFull => t!("reason.queue_full"),
        Rejection::CutsOff => t!("reason.cuts_off"),
        Rejection::TooClose => t!("reason.too_close"),
        Rejection::NoLanding => t!("reason.no_landing"),
        Rejection::BridgeTooLong => t!("reason.bridge_long"),
        Rejection::Cramped => t!("reason.cramped"),
        Rejection::NoCoast => t!("reason.no_coast"),
        Rejection::TooSharp => t!("reason.too_sharp"),
        Rejection::TooShort => t!("reason.too_short"),
        Rejection::TooLong => t!("reason.too_long"),
        Rejection::TooSteep => t!("reason.too_steep"),
        Rejection::TooLow => t!("reason.too_low"),
    }
}

/// Rows of (label, played, unchanged policy) for the same tick.
pub fn compare(
    played: &NationSummary,
    baseline: &NationSummary,
) -> Vec<(&'static str, String, String)> {
    let fee = |s: &NationSummary| s.active_fee_minor.map_or(t!("amount.none").into(), grouped);
    let row = |label, value: fn(&NationSummary) -> u64| {
        (label, grouped(value(played)), grouped(value(baseline)))
    };
    vec![
        (t!("compare.fee"), fee(played), fee(baseline)),
        row(t!("compare.unmet"), |s| s.unmet_households.into()),
        row(t!("compare.homes"), |s| s.housing_slots.into()),
        row(t!("compare.completed"), |s| s.buildings as u64),
        row(t!("compare.workers"), |s| s.construction_jobs.into()),
        row(t!("compare.treasury"), |s| s.treasury_minor),
        row(t!("compare.administration"), |s| s.administration_minor),
        (t!("compare.debt"), debt(played), debt(baseline)),
    ]
}

fn debt(s: &NationSummary) -> String {
    s.budget.map_or("–".into(), |b| grouped(b.debt_minor))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::{FeeChange, run_review};
    use simulation::Simulation;

    #[test]
    fn summaries_explain_the_three_review_stages() {
        let home = NationId::new(1).unwrap();
        let change = FeeChange {
            nation: home,
            fee_minor: 2000,
        };
        let held = run_review(Simulation::new(42), Some(change), &[20, 30, 100, 141]).unwrap();
        let s: Vec<_> = held.iter().map(|h| summarize(h, home).unwrap()).collect();

        assert_eq!(
            s[0].decision,
            Some(DeveloperDecision::Wait(Rejection::BelowMargin))
        );
        assert_eq!(
            s[1].pending_fee,
            Some((2000, Tick::ZERO.checked_add(41).unwrap()))
        );
        assert_eq!(s[1].active_fee_minor, Some(10_000));
        assert_eq!(s[1].administration_minor, 5_000);

        let p = s[2].projects[0];
        assert_eq!(
            (p.cell, p.elapsed, p.duration, p.workers),
            ((100, 100), 39, 80, 8)
        );
        assert_eq!(s[2].construction_jobs, 8);
        assert_eq!(s[2].unmet_households, 200);
        assert_eq!(s[2].pending_fee, None);

        assert_eq!((s[3].unmet_households, s[3].buildings), (190, 1));
        assert!(s[3].projects.is_empty());
        assert_eq!(s[3].construction_jobs, 0);
        assert_eq!(
            s[2].available_workers,
            s[2].workers - s[2].regular_jobs - s[2].construction_jobs
        );
    }

    #[test]
    fn comparison_rows_pair_the_same_metric() {
        let home = NationId::new(1).unwrap();
        let base = run_review(Simulation::new(42), None, &[141]).unwrap();
        let played = run_review(
            Simulation::new(42),
            Some(FeeChange {
                nation: home,
                fee_minor: 2000,
            }),
            &[141],
        )
        .unwrap();
        let rows = compare(
            &summarize(&played[0], home).unwrap(),
            &summarize(&base[0], home).unwrap(),
        );
        let row = |label| rows.iter().find(|r| r.0 == label).unwrap();
        assert_eq!(row("Unmet households").1, "190");
        assert_eq!(row("Unmet households").2, "200");
        assert_eq!(row("Active fee").2, "10,000");
        assert!(
            rows.iter().all(|r| r.0 != "Developer"),
            "long text stays out of the grid"
        );
    }

    #[test]
    fn demand_rows_follow_the_developers_in_plain_words() {
        let mut sim = Simulation::from_toml(simulation::GRID_SCENARIO, None).unwrap();
        while sim.snapshot().tick().get() < 100 {
            sim.step().unwrap();
        }
        let s = summarize(&sim.snapshot(), NationId::new(1).unwrap()).unwrap();
        let kinds: Vec<_> = s.demand.iter().map(|z| z.kind).collect();
        assert_eq!(kinds, [Kind::Homes, Kind::Shops, Kind::Industry]);
        let homes = &s.demand[0];
        assert_eq!(
            (homes.wanted, homes.per_building, homes.under_way),
            (120, 20, 4)
        );
        assert_eq!(homes.tone, Tone::Building);
        assert_eq!(s.projects.len(), 4);
        // Every wait a player can fix says what to do.
        let blocked = [Rejection::NoEligibleSite, Rejection::BelowMargin];
        for kind in [Kind::Homes, Kind::Shops, Kind::Industry] {
            for r in blocked {
                let (text, tone) = zone_status(kind, Some(DeveloperDecision::Wait(r)));
                assert_eq!(tone, Tone::Blocked, "{text}");
                assert!(
                    !text.contains("margin") && !text.contains("threshold"),
                    "{text}"
                );
            }
        }
        // The review fixture has no firms: homes only.
        let plain = summarize(&Simulation::new(42).snapshot(), NationId::new(1).unwrap()).unwrap();
        assert_eq!(plain.demand.len(), 1);
    }

    #[test]
    fn goals_lock_what_a_milestone_opens_and_rivals_come_by_rank() {
        let home = NationId::new(1).unwrap();
        let run = |text: &str, tick: u64| {
            let mut sim = Simulation::from_toml(text, None).unwrap();
            while sim.snapshot().tick().get() < tick {
                sim.step().unwrap();
            }
            summarize(&sim.snapshot(), home).unwrap()
        };
        let s = run(simulation::TERM_SCENARIO, 300);
        assert_eq!(s.goals.len(), 3);
        assert_eq!(s.goals[0].unlocks, Some(Unlock::Hospital));
        assert_eq!(s.hospital, Access::Locked("Town".into(), 14_400));
        assert_eq!(s.grant_access, Access::Locked("City".into(), 18_000));
        assert_eq!(s.grant.unwrap().active_minor, 0);
        let ranks: Vec<_> = s.rivals.iter().map(|r| r.score.rank).collect();
        assert_eq!(ranks, [1, 2, 3, 4]);
        assert!(s.rivals.iter().all(|r| r.living_standard_minor > Some(0)));
        // Every move out of one nation is a move into another.
        assert_eq!(s.rivals.iter().map(|r| r.net_moved).sum::<i64>(), 0);

        // A milestone 0.1% above the opening is reached in the first years.
        let easy = simulation::TERM_SCENARIO.replacen("1200000", "1001000", 1);
        let s = run(&easy, 12_000);
        assert!(s.goals[0].reached_at.is_some());
        assert_eq!(s.hospital, Access::Open);
        let own = s.rivals.iter().find(|r| r.id == home).unwrap();
        assert_eq!(own.milestone.as_deref(), Some("Town"));

        // The review fixture has neither goals nor migration.
        let plain = summarize(&Simulation::new(42).snapshot(), home).unwrap();
        assert!(plain.goals.is_empty() && plain.rivals.is_empty());
        assert_eq!(
            (plain.hospital, plain.grant_access),
            (Access::Absent, Access::Absent)
        );
    }

    #[test]
    fn nothing_is_decided_before_an_evaluation() {
        let snapshot = Simulation::new(42).snapshot();
        let s = summarize(&snapshot, NationId::new(1).unwrap()).unwrap();
        assert_eq!(s.decision, None);
        assert_eq!(zone_status(Kind::Homes, None).0, "Not evaluated yet.");
        assert!(summarize(&snapshot, NationId::new(99).unwrap()).is_none());
    }

    #[test]
    fn the_longest_bridge_is_named_as_it_is() {
        let longest = simulation::LONGEST_BRIDGE.to_string();
        assert!(rejection_text(Rejection::BridgeTooLong).contains(&longest));
    }
}
