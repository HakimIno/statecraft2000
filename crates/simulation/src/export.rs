//! Authorized views for remote consumers. Filtering happens here, before any
//! encoding, so a transport never holds data its client may not see.
use crate::{DeveloperDecision, Nation, Snapshot};
use game_core::{
    commands::ActorId,
    view::{
        BudgetView, BuiltState, BuiltView, DemandView, DeveloperView, MigrationView, MovedIn,
        NationView, PendingFeeView, PrivateBudget, PrivateNation, RateView, ScoreView, View,
    },
};

/// What only the nation's governor sees besides its accounts.
struct Private {
    developer: Option<DeveloperDecision>,
    business: Option<[Option<DeveloperDecision>; 2]>,
    debt_ceiling_minor: u64,
}

fn developer_view(d: DeveloperDecision) -> DeveloperView {
    match d {
        DeveloperDecision::Wait(reason) => DeveloperView::Wait(reason),
        DeveloperDecision::Propose {
            cell, execute_at, ..
        } => DeveloperView::Propose { cell, execute_at },
    }
}

fn rate_view(fee: &crate::PermitFee) -> RateView {
    RateView {
        pending: fee.pending.map(|p| (p.fee_minor, p.effective_at)),
        next_change_at: fee.next_change_at,
    }
}

impl Snapshot {
    /// Every nation's public conditions and all built structures. Private
    /// accounts and the developer's reasoning go only to that nation's governor.
    pub fn view_for(&self, actor: Option<ActorId>) -> View {
        let scores = self.scores();
        let nations = self
            .nations
            .iter()
            .enumerate()
            .map(|(i, n)| {
                let governs = actor.is_some_and(|a| n.governor == Some(a.0));
                nation_view(
                    n,
                    scores.as_ref().map(|s| s[i]),
                    self.demand(n.id),
                    self.migration_view(n),
                    governs.then(|| Private {
                        developer: self.decisions[i],
                        business: self
                            .scenario
                            .business
                            .is_some()
                            .then_some(self.business_decisions[i]),
                        debt_ceiling_minor: self.debt_ceiling(n.id).unwrap_or(0),
                    }),
                )
            })
            .collect();
        let mut structures: Vec<BuiltView> = self
            .nations
            .iter()
            .flat_map(|n| {
                let built = n.buildings.iter().map(|b| BuiltView {
                    id: b.id,
                    owner: n.id,
                    cell: b.cell,
                    state: BuiltState::Completed {
                        completed_at: b.completed_at,
                        slots: b.slots,
                    },
                });
                let active = n.projects.iter().map(|p| BuiltView {
                    id: p.id,
                    owner: n.id,
                    cell: p.cell,
                    state: BuiltState::UnderConstruction {
                        started_at: p.started_at,
                        finish_at: p.finish_at,
                        workers: p.workers,
                    },
                });
                let clinics = n.clinics.iter().map(|c| BuiltView {
                    id: c.id,
                    owner: n.id,
                    cell: c.cell,
                    state: BuiltState::Clinic {
                        service: c.service,
                        completed_at: c.completed_at,
                        capacity: c.capacity,
                    },
                });
                let works = n.public_projects.iter().map(|p| BuiltView {
                    id: p.id,
                    owner: n.id,
                    cell: p.work.cell(),
                    state: BuiltState::UnderConstruction {
                        started_at: p.started_at,
                        finish_at: p.finish_at,
                        workers: p.workers,
                    },
                });
                let firms = n.workplaces.iter().map(|w| BuiltView {
                    id: w.id,
                    owner: n.id,
                    cell: w.cell,
                    state: BuiltState::Workplace {
                        sector: w.sector,
                        completed_at: w.completed_at,
                        jobs: w.jobs,
                        offices: w.offices,
                        store: w.store,
                    },
                });
                let firm_works = n.business_projects.iter().map(|p| BuiltView {
                    id: p.id,
                    owner: n.id,
                    cell: p.cell,
                    state: BuiltState::UnderConstruction {
                        started_at: p.started_at,
                        finish_at: p.finish_at,
                        workers: p.workers,
                    },
                });
                built
                    .chain(active)
                    .chain(clinics)
                    .chain(works)
                    .chain(firms)
                    .chain(firm_works)
            })
            .collect();
        structures.sort_by_key(|s| s.id);
        let opening = self.opening_land_use();
        let (roads, roads_gone) = self.land_use.road_views(&opening);
        let cleared = self.nations.iter().flat_map(|n| n.cleared.cells());
        let mut cleared: Vec<_> = cleared.collect();
        cleared.sort_unstable_by_key(|c| (c.coordinates().1, c.coordinates().0));
        View {
            tick: self.tick,
            nations,
            structures,
            land: self.land_use.rows(&opening),
            zones: self.land_use.zone_rows(&opening),
            roads,
            roads_gone,
            lots: self.land_use.lot_views(&opening),
            cleared,
        }
    }
}

impl Snapshot {
    fn migration_view(&self, n: &Nation) -> Option<MigrationView> {
        Some(MigrationView {
            living_standard_minor: self.living_standard(n.id)?,
            grant_minor: n.relocation_grant.map_or(0, |g| g.active_minor),
            moved_in: self
                .nations()
                .iter()
                .zip(self.moved_in(n.id))
                .filter(|&(_, residents)| residents > 0)
                .map(|(&from, residents)| MovedIn { from, residents })
                .collect(),
        })
    }

    /// What the nation's developers would build for now. Present when the
    /// scenario has private housing. Sectors read zero without firms.
    pub fn demand(&self, id: game_core::NationId) -> Option<DemandView> {
        self.scenario.housing.as_ref()?;
        let n = self.nation(id)?;
        let jobs = |sector| self.scenario.sector_demand(n, sector).jobs;
        Some(DemandView {
            homes: self.scenario.housing_demand(n),
            shops: jobs(game_core::commands::Sector::Commerce),
            industry: jobs(game_core::commands::Sector::Industry),
        })
    }
}

fn nation_view(
    n: &Nation,
    score: Option<ScoreView>,
    demand: Option<DemandView>,
    migration: Option<MigrationView>,
    private: Option<Private>,
) -> NationView {
    let fee = n.permit_fee;
    NationView {
        id: n.id,
        town: n.founded.map(|f| f.at),
        residents: n.residents,
        children: n.children,
        seniors: n.seniors,
        households: n.households,
        housing_slots: n.housing_slots,
        workers: n.workers,
        jobs: n.jobs,
        construction_workers: n.employment().construction,
        active_fee_minor: fee.map(|f| f.active_minor),
        pending_fee: fee.and_then(|f| f.pending).map(|p| PendingFeeView {
            fee_minor: p.fee_minor,
            effective_at: p.effective_at,
        }),
        buildings: n.buildings.len() as u32,
        workplaces: n.workplaces.len() as u32,
        material_price_minor: n.budget.and_then(|b| b.posted_price_minor),
        clinics: n.clinics.len() as u32,
        coverage_ppm: n.coverage_ppm(),
        budget: n.budget.map(|b| BudgetView {
            income_tax_ppm: b.income_tax.active_minor,
            property_tax_ppm: b.property_tax.active_minor,
            debt_minor: b.debt_minor,
            crisis_months: b.crisis_months,
            ended_at: b.ended_at,
        }),
        score,
        demand,
        milestones: n.milestones.clone(),
        migration,
        private: private.map(|p| PrivateNation {
            treasury_minor: n.treasury_minor,
            administration_minor: n.administration_minor,
            stock_units: n.stock.units,
            next_fee_change_at: fee.map(|f| f.next_change_at),
            developer: p.developer.map(developer_view),
            budget: n.budget.map(|b| {
                let m = b.last_month;
                PrivateBudget {
                    taxes_minor: m.taxes(),
                    obligations_due_minor: m.interest_due + m.upkeep_due + m.staff_due,
                    obligations_paid_minor: m.interest_paid + m.upkeep_paid + m.staff_paid,
                    debt_ceiling_minor: p.debt_ceiling_minor,
                    income_tax: rate_view(&b.income_tax),
                    property_tax: rate_view(&b.property_tax),
                }
            }),
            business: p.business.map(|d| d.map(|d| d.map(developer_view))),
            public_works_busy: !n.public_projects.is_empty(),
            grant: n.relocation_grant.as_ref().map(rate_view),
        }),
    }
}

#[cfg(test)]
mod tests {
    use crate::Simulation;
    use game_core::commands::ActorId;

    fn actor(id: u32) -> Option<ActorId> {
        Some(ActorId(id.try_into().unwrap()))
    }

    #[test]
    fn the_governor_sees_its_ledger_firms_and_works() {
        let sim = Simulation::from_toml(crate::TERM_SCENARIO, None).unwrap();
        let s = sim.snapshot();
        let own = &s.view_for(actor(101)).nations[0];
        let p = own.private.unwrap();
        let b = p.budget.unwrap();
        assert_eq!(Some(b.debt_ceiling_minor), s.debt_ceiling(own.id));
        assert_eq!(b.income_tax.pending, None);
        assert_eq!(p.business, Some([None, None]));
        assert!(!p.public_works_busy);
        let plain = Simulation::new(42).snapshot();
        let p = plain.view_for(actor(101)).nations[0].private.unwrap();
        assert_eq!((p.budget, p.business), (None, None));
    }

    #[test]
    fn only_the_governor_sees_private_accounts() {
        let snapshot = Simulation::new(42).snapshot();
        let own = snapshot.view_for(actor(101));
        assert!(own.nations[0].private.is_some());
        assert!(own.nations[1..].iter().all(|n| n.private.is_none()));
        for anonymous in [None, actor(201), actor(999)] {
            let view = snapshot.view_for(anonymous);
            assert!(view.nations.iter().all(|n| n.private.is_none()));
            let public: Vec<_> = own
                .nations
                .iter()
                .map(|n| (n.id, n.housing_slots))
                .collect();
            assert_eq!(
                view.nations
                    .iter()
                    .map(|n| (n.id, n.housing_slots))
                    .collect::<Vec<_>>(),
                public
            );
        }
        assert_eq!(own.nations[0].private.unwrap().treasury_minor, 150_000_000);
    }
}
