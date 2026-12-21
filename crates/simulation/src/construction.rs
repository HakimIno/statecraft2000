use crate::{Escrow, Simulation, developer::Site, economy::Funding};
use game_core::{
    NationId, Tick,
    commands::{ActorId, Fact, Rejection, RequestId},
    grid::Cell,
};
use std::sync::Arc;

/// One live, fully funded project per developer. Its presence reserves the site and labor.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub id: RequestId,
    pub cell: Cell,
    pub started_at: Tick,
    pub finish_at: Tick,
    pub slots: u32,
    pub workers: u32,
    pub fee_minor: u64,
    pub materials_minor: u64,
    pub escrow: Escrow,
}

pub(super) struct HousingPlan {
    pub cell: Cell,
    pub margin_minor: u64,
    funding: Funding,
    finish_at: Tick,
}

impl Simulation {
    pub(super) fn developer_slot(
        &self,
        actor: ActorId,
        nation: NationId,
    ) -> Result<usize, Rejection> {
        self.scenario
            .housing
            .as_ref()
            .and_then(|rules| {
                rules
                    .developers
                    .iter()
                    .position(|d| d.actor == actor.0 && d.nation_id == nation.get())
            })
            .ok_or(Rejection::Unauthorized)
    }

    /// Quote again at execution against live rates, eligibility, inventory and labor.
    pub(super) fn housing_plan(
        &self,
        i: usize,
        start: Tick,
        site: Option<&Site>,
    ) -> Result<HousingPlan, Rejection> {
        let rules = self
            .scenario
            .housing
            .as_ref()
            .ok_or(Rejection::Unauthorized)?;
        let n = &self.nations[i];
        if n.term_ended() {
            return Err(Rejection::TermEnded);
        }
        if n.project.is_some() {
            return Err(Rejection::AlreadyPending);
        }
        if let Some(last) = n.buildings.last()
            && start
                < last
                    .completed_at
                    .checked_add(rules.cooldown_ticks)
                    .ok_or(Rejection::Overflow)?
        {
            return Err(Rejection::Cooldown);
        }
        // With population dynamics, homes for migrants that vacant jobs would draw count too.
        let latent = self
            .scenario
            .population
            .as_ref()
            .map_or(0, |p| p.latent_households(n));
        let demand = n.unmet_households().saturating_add(latent);
        if demand == 0 {
            return Err(Rejection::NoDemand);
        }
        // Demand comes first, so a missing site means demand without land.
        let site = site.ok_or(Rejection::NoEligibleSite)?;
        self.scenario.check_site(i, n, site.cell)?;
        // A funded project may draw workers away from regular jobs when the rules allow it.
        let free = if rules.hires_from_jobs {
            n.workers - n.employment().construction
        } else {
            n.employment().available
        };
        if free < rules.workers {
            return Err(Rejection::InsufficientWorkers);
        }
        n.housing_slots
            .checked_add(rules.slots)
            .ok_or(Rejection::Overflow)?;
        let quote = self.quote_material(i, rules.material_units)?;
        let funding = Funding::plan(n, rules, quote)?;
        let expected = u64::from(demand.min(rules.slots)) * rules.expected_per_slot_minor;
        let margin_minor = expected
            .checked_sub(funding.total)
            .and_then(|m| m.checked_sub(site.risk_minor))
            .filter(|m| *m >= rules.minimum_margin_minor)
            .ok_or(Rejection::BelowMargin)?;
        let finish_at = start
            .checked_add(rules.duration_ticks)
            .ok_or(Rejection::Overflow)?;
        finish_at
            .checked_add(rules.cooldown_ticks)
            .ok_or(Rejection::Overflow)?;
        Ok(HousingPlan {
            cell: site.cell,
            margin_minor,
            funding,
            finish_at,
        })
    }

    pub(super) fn start_housing(
        &mut self,
        tick: Tick,
        id: RequestId,
        nation: NationId,
        cell: Cell,
    ) -> Result<(), Rejection> {
        let i = self.developer_slot(id.actor, nation)?;
        let site = self.current_site(i).filter(|s| s.cell == cell);
        let HousingPlan {
            funding, finish_at, ..
        } = self.housing_plan(i, tick, site.as_ref())?;
        let rules = self
            .scenario
            .housing
            .as_ref()
            .ok_or(Rejection::Unauthorized)?;
        let project = Project {
            id,
            cell,
            started_at: tick,
            finish_at,
            slots: rules.slots,
            workers: rules.workers,
            escrow: funding.escrow,
            fee_minor: funding.fee,
            materials_minor: funding.materials,
        };
        let nation_state = &mut Arc::make_mut(&mut self.nations)[i];
        funding.commit(nation_state);
        nation_state.project = Some(project);
        self.commit_material(i, &funding.quote);
        self.refresh_candidate(cell);
        self.emit(
            tick,
            id,
            nation,
            Fact::HousingStarted {
                cell,
                fee_minor: project.fee_minor,
                materials_minor: project.materials_minor,
                wages_minor: project.escrow.wages_minor,
                workers: project.workers,
                finish_at,
            },
        );
        self.emit_imports(tick, id, nation, &funding.quote);
        Ok(())
    }

    pub(super) fn advance_housing(&mut self, tick: Tick) {
        // All inputs are locked for the full duration. There is no partial release or cancellation.
        if !self
            .nations
            .iter()
            .any(|n| n.project.is_some_and(|p| p.finish_at == tick))
        {
            return;
        }
        let mut order = [0, 1, 2, 3];
        order.sort_unstable_by_key(|&i| self.nations[i].project.map(|p| p.id));
        for i in order {
            let Some(p) = self.nations[i].project else {
                continue;
            };
            if p.finish_at != tick {
                continue;
            }
            let n = &mut Arc::make_mut(&mut self.nations)[i];
            n.project = None;
            p.escrow.settle(n);
            n.occupy(p);
            let nation = n.id;
            let unmet_households = n.unmet_households();
            self.emit(
                tick,
                p.id,
                nation,
                Fact::HousingCompleted {
                    cell: p.cell,
                    slots: p.slots,
                    materials_consumed: p.escrow.material_units,
                    wages_paid_minor: p.escrow.wages_minor,
                    unmet_households,
                },
            );
        }
    }
}
