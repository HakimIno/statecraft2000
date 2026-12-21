//! Read-only governor summaries derived from a snapshot. No gameplay rules live here.
use game_core::{
    NationId, Tick,
    commands::{Rejection, Tax},
};
use simulation::{DeveloperDecision, Snapshot};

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
    pub fn label(self) -> &'static str {
        match self {
            Self::Homes => "Homes",
            Self::Shops => "Shops",
            Self::Industry => "Industry",
        }
    }

    /// What the demand counts.
    pub fn unit(self) -> &'static str {
        match self {
            Self::Homes => "households",
            Self::Shops | Self::Industry => "jobs",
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
    pub decisions: [String; 2],
    pub produced: u64,
    pub used: u64,
    pub imported: u64,
    pub exported: u64,
    /// Other nations' posted prices, by nation ID, with trade.
    pub prices: Vec<(u32, u64)>,
    /// Months of trailing use the stock covers.
    pub cover_months: Option<u64>,
}

/// The treasury's current project and the clinics it runs.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorksSummary {
    pub project: Option<(String, u64, u64)>,
    pub clinics: usize,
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
    pub decision: String,
    /// Homes, then shops and industry when firms exist. Empty without private housing.
    pub demand: Vec<ZoneDemand>,
    /// Housing under construction, in request order.
    pub projects: Vec<ProjectSummary>,
    pub budget: Option<BudgetSummary>,
    pub works: Option<WorksSummary>,
    pub economy: Option<EconomySummary>,
    /// Every nation's score in nation order, with a budget.
    pub scores: Vec<(NationId, game_core::view::ScoreView)>,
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
        decision: decision_text(snapshot.developer_decision(nation)),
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
        scores: snapshot
            .scores()
            .map(|s| snapshot.nations().iter().copied().zip(s).collect())
            .unwrap_or_default(),
        warnings: {
            let view = snapshot.view_for(n.governor.map(game_core::commands::ActorId));
            let limit = snapshot.budget_rules().map_or(0, |r| r.crisis_months);
            view.nations
                .iter()
                .find(|v| v.id == nation)
                .map(|v| crate::warnings::warnings(v, tick, limit))
                .unwrap_or_default()
        },
        economy: economy_summary(snapshot, nation),
        works: snapshot.public_works_rules().map(|_| WorksSummary {
            project: n.public_project.map(|p| {
                let label = match p.work {
                    game_core::commands::Work::Road { min, max } => format!(
                        "Road, {} cells",
                        game_core::grid::Area::spanning(min, max).cells_len()
                    ),
                    game_core::commands::Work::Clinic { cell } => {
                        let (x, z) = cell.coordinates();
                        format!("Clinic at ({x}, {z})")
                    }
                };
                (
                    label,
                    tick.get().saturating_sub(p.started_at.get()),
                    p.finish_at.get() - p.started_at.get(),
                )
            }),
            clinics: n.clinics.len(),
            coverage_ppm: n.coverage_ppm(),
        }),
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
            (status, tone) = ("Firms are busy with their other projects.", Tone::Idle);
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
        return ("Not evaluated yet.", Tone::Idle);
    };
    let reason = match decision {
        DeveloperDecision::Propose { .. } => {
            return ("Starting a new building.", Tone::Building);
        }
        DeveloperDecision::Wait(reason) => reason,
    };
    match (reason, kind) {
        (AlreadyPending, _) => ("Building as fast as developers can.", Tone::Building),
        (Cooldown, _) => ("Between projects.", Tone::Building),
        (NoDemand, Kind::Homes) => (
            "No one is looking for a home. New jobs bring families.",
            Tone::Idle,
        ),
        (NoDemand, Kind::Shops) => (
            "Shop sales do not cover wages. Lower income tax to raise spending.",
            Tone::Idle,
        ),
        (NoDemand, Kind::Industry) => (
            "Material stock covers use. Industry waits for a shortage.",
            Tone::Idle,
        ),
        (NoEligibleSite, Kind::Homes) => (
            "No zoned lot on a road left. Zone more land for homes.",
            Tone::Blocked,
        ),
        (NoEligibleSite, Kind::Shops) => (
            "No zoned lot on a road left. Zone more land for shops.",
            Tone::Blocked,
        ),
        (NoEligibleSite, Kind::Industry) => (
            "No zoned lot on a road left. Zone more land for industry.",
            Tone::Blocked,
        ),
        (BelowMargin, Kind::Homes) => (
            "Homes would not sell for enough at this permit fee. Lower the fee, or zone homes near jobs and clinics.",
            Tone::Blocked,
        ),
        (BelowMargin, Kind::Shops) => (
            "Shops already have jobs waiting for workers. New homes bring families; a lower permit fee helps too.",
            Tone::Blocked,
        ),
        (BelowMargin, _) => (
            "New works would not pay: few workers are free, or the permit fee is too high.",
            Tone::Blocked,
        ),
        (InsufficientWorkers, _) => ("Not enough free workers to build.", Tone::Blocked),
        (InsufficientMaterials, _) => ("Not enough construction material.", Tone::Blocked),
        (InsufficientFunds, _) => ("The developer is short of money.", Tone::Idle),
        (TermEnded, _) => ("The term has ended.", Tone::Idle),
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
            .map(|s| decision_text(snapshot.business_decision(nation, s))),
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

/// Plain-language reason for a refusal or a developer's wait.
pub fn rejection_text(reason: Rejection) -> &'static str {
    match reason {
        Rejection::Unauthorized => "not authorized for this nation",
        Rejection::InvalidSequence => "invalid request sequence",
        Rejection::Duplicate => "duplicate request",
        Rejection::Expired => "request arrived after its tick",
        Rejection::TooFarAhead => "request scheduled too far ahead",
        Rejection::FeeOutOfRange => "outside the allowed range",
        Rejection::Unchanged => "nothing would change",
        Rejection::AlreadyPending => "a change or project is already pending",
        Rejection::Cooldown => "still in cooldown after the last change",
        Rejection::InsufficientFunds => "not enough funds",
        Rejection::NoDemand => "no unmet housing demand",
        Rejection::NoEligibleSite => "not this nation's buildable land",
        Rejection::Occupied => "site is occupied",
        Rejection::InsufficientMaterials => "not enough materials",
        Rejection::InsufficientWorkers => "not enough available workers",
        Rejection::BelowMargin => "expected margin is below the investment threshold",
        Rejection::Overflow => "value out of range",
        Rejection::InvalidArea => "area too large for one command",
        Rejection::NotConnected => "a new road must touch an existing road",
        Rejection::DebtLimit => "debt would exceed the ceiling",
        Rejection::FiscalCrisis => "no borrowing during a fiscal crisis",
        Rejection::TermEnded => "the term ended in a fiscal crisis",
    }
}

pub fn decision_text(decision: Option<DeveloperDecision>) -> String {
    match decision {
        None => "not evaluated yet".into(),
        Some(DeveloperDecision::Wait(reason)) => {
            let why = match reason {
                Rejection::AlreadyPending => "already building a project",
                Rejection::Cooldown => "cooling down after the last completion",
                Rejection::NoEligibleSite => "no eligible site left",
                other => rejection_text(other),
            };
            format!("waiting: {why}")
        }
        Some(DeveloperDecision::Propose {
            cell,
            margin_minor,
            execute_at,
        }) => {
            let (x, z) = cell.coordinates();
            format!(
                "proposes ({x}, {z}), margin {margin_minor}, review at tick {}",
                execute_at.get()
            )
        }
    }
}

/// Rows of (label, played, unchanged policy) for the same tick.
pub fn compare(
    played: &NationSummary,
    baseline: &NationSummary,
) -> Vec<(&'static str, String, String)> {
    let fee = |s: &NationSummary| s.active_fee_minor.map_or("none".into(), |f| f.to_string());
    vec![
        ("Active fee", fee(played), fee(baseline)),
        (
            "Unmet households",
            played.unmet_households.to_string(),
            baseline.unmet_households.to_string(),
        ),
        (
            "Housing slots",
            played.housing_slots.to_string(),
            baseline.housing_slots.to_string(),
        ),
        (
            "Buildings completed",
            played.buildings.to_string(),
            baseline.buildings.to_string(),
        ),
        (
            "Construction workers",
            played.construction_jobs.to_string(),
            baseline.construction_jobs.to_string(),
        ),
        (
            "Treasury",
            played.treasury_minor.to_string(),
            baseline.treasury_minor.to_string(),
        ),
        (
            "Administration spent",
            played.administration_minor.to_string(),
            baseline.administration_minor.to_string(),
        ),
        ("Debt", debt(played), debt(baseline)),
    ]
}

fn debt(s: &NationSummary) -> String {
    s.budget.map_or("–".into(), |b| b.debt_minor.to_string())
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
            "waiting: expected margin is below the investment threshold"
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
        assert_eq!(row("Active fee").2, "10000");
        assert!(
            rows.iter().all(|r| r.0 != "Developer"),
            "long text stays out of the grid"
        );
    }

    #[test]
    fn demand_rows_follow_the_developers_in_plain_words() {
        let mut sim = Simulation::from_toml(simulation::TERM_SCENARIO, None).unwrap();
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
    fn decision_text_without_an_evaluation() {
        assert_eq!(decision_text(None), "not evaluated yet");
        let snapshot = Simulation::new(42).snapshot();
        let s = summarize(&snapshot, NationId::new(1).unwrap()).unwrap();
        assert_eq!(s.decision, "not evaluated yet");
        assert!(summarize(&snapshot, NationId::new(99).unwrap()).is_none());
    }
}
