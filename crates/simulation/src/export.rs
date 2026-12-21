//! Authorized views for remote consumers. Filtering happens here, before any
//! encoding, so a transport never holds data its client may not see.
use crate::{DeveloperDecision, Nation, Snapshot};
use game_core::{
    commands::ActorId,
    view::{
        BudgetView, BuiltState, BuiltView, DeveloperView, NationView, PendingFeeView,
        PrivateNation, View,
    },
};

impl Snapshot {
    /// Every nation's public conditions and all built structures. Private
    /// accounts and the developer's reasoning go only to that nation's governor.
    pub fn view_for(&self, actor: Option<ActorId>) -> View {
        let nations = self
            .nations
            .iter()
            .enumerate()
            .map(|(i, n)| {
                let governs = actor.is_some_and(|a| n.governor == Some(a.0));
                nation_view(n, governs.then(|| self.decisions[i]))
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
                let active = n.project.map(|p| BuiltView {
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
                        completed_at: c.completed_at,
                        capacity: c.capacity,
                    },
                });
                let works = n.clinic_works().map(|(p, cell)| BuiltView {
                    id: p.id,
                    owner: n.id,
                    cell,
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
                    },
                });
                let firm_works = n.business_project.map(|p| BuiltView {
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
        View {
            tick: self.tick,
            nations,
            structures,
            land: self.land_use.rows(&self.opening_land_use()),
        }
    }
}

fn nation_view(n: &Nation, private: Option<Option<DeveloperDecision>>) -> NationView {
    let fee = n.permit_fee;
    NationView {
        id: n.id,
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
        private: private.map(|decision| PrivateNation {
            treasury_minor: n.treasury_minor,
            administration_minor: n.administration_minor,
            stock_units: n.stock.units,
            next_fee_change_at: fee.map(|f| f.next_change_at),
            developer: decision.map(|d| match d {
                DeveloperDecision::Wait(reason) => DeveloperView::Wait(reason),
                DeveloperDecision::Propose {
                    cell, execute_at, ..
                } => DeveloperView::Propose { cell, execute_at },
            }),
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
