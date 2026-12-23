use crate::{Escrow, HousingType, Nation, Simulation, developer::Site, economy::Funding};
use game_core::{
    NationId, Tick,
    commands::{ActorId, Fact, Rejection, RequestId},
    grid::{Cell, CellUse, Density},
};
use std::sync::Arc;

/// A live, fully funded project. Its presence reserves the site and labor.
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
    building: HousingType,
}

impl crate::Scenario {
    /// Households the housing developer builds for: unmet households and,
    /// with population dynamics, latent ones, less slots already under way.
    pub(crate) fn housing_demand(&self, n: &Nation) -> u32 {
        let latent = self
            .population
            .as_ref()
            .map_or(0, |p| p.latent_households(n));
        let building: u32 = n.projects.iter().map(|p| p.slots).sum();
        n.unmet_households()
            .saturating_add(latent)
            .saturating_sub(building)
    }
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
        if n.projects.len() >= rules.max_projects as usize {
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
        let demand = self.scenario.housing_demand(n);
        if demand == 0 {
            return Err(Rejection::NoDemand);
        }
        // Demand comes first, so a missing site means demand without land.
        let site = site.ok_or(Rejection::NoEligibleSite)?;
        self.scenario.check_site(i, n, site.cell)?;
        // Land value decides what stands on the lot and what each home fetches.
        let value = self.scenario.land_value(i, n, site.cell).value_ppm;
        let density = match self.land_use.at(site.cell) {
            CellUse::Residential(density) => density,
            _ => Density::High,
        };
        let building = rules
            .type_at(value, density)
            .ok_or(Rejection::LandTooCheap)?;
        // A funded project may draw workers away from regular jobs when the rules allow it.
        let free = if rules.hires_from_jobs {
            n.workers - n.employment().construction
        } else {
            n.employment().available
        };
        if free < building.workers {
            return Err(Rejection::InsufficientWorkers);
        }
        n.housing_slots
            .checked_add(building.slots)
            .ok_or(Rejection::Overflow)?;
        let quote = self.quote_material(i, building.material_units)?;
        let funding = Funding::plan(n, rules, &building, quote)?;
        let expected = (u128::from(demand.min(building.slots))
            * u128::from(building.expected_per_slot_minor)
            * u128::from(value)
            / 1_000_000)
            .min(u64::MAX.into()) as u64;
        let margin_minor = expected
            .checked_sub(funding.total)
            .and_then(|m| m.checked_sub(rules.share(site.risk_minor, building.slots)))
            .filter(|m| *m >= rules.share(rules.minimum_margin_minor, building.slots))
            .ok_or(Rejection::BelowMargin)?;
        let finish_at = start
            .checked_add(building.duration_ticks)
            .ok_or(Rejection::Overflow)?;
        finish_at
            .checked_add(rules.cooldown_ticks)
            .ok_or(Rejection::Overflow)?;
        Ok(HousingPlan {
            cell: site.cell,
            margin_minor,
            funding,
            finish_at,
            building,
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
        let site = match self.land_use.at(cell) {
            CellUse::Residential(density) => self.zoned_site(i, density),
            _ if self.scenario.zoning.is_some() => None,
            _ => self.listed_site(i),
        };
        let site = site.filter(|s| s.cell == cell);
        let HousingPlan {
            funding,
            finish_at,
            building,
            ..
        } = self.housing_plan(i, tick, site.as_ref())?;
        let project = Project {
            id,
            cell,
            started_at: tick,
            finish_at,
            slots: building.slots,
            workers: building.workers,
            escrow: funding.escrow,
            fee_minor: funding.fee,
            materials_minor: funding.materials,
        };
        let nation_state = &mut Arc::make_mut(&mut self.nations)[i];
        funding.commit(nation_state);
        nation_state.projects.push(project);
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
        let mut due: Vec<(RequestId, usize)> = self
            .nations
            .iter()
            .enumerate()
            .flat_map(|(i, n)| {
                n.projects
                    .iter()
                    .filter(|p| p.finish_at == tick)
                    .map(move |p| (p.id, i))
            })
            .collect();
        if due.is_empty() {
            return;
        }
        due.sort_unstable();
        for (id, i) in due {
            let n = &mut Arc::make_mut(&mut self.nations)[i];
            let k = n
                .projects
                .iter()
                .position(|p| p.id == id)
                .expect("collected above");
            let p = n.projects.remove(k);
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
