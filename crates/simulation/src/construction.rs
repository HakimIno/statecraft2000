use crate::{
    Escrow, HousingType, Nation, Simulation, developer::Site, economy::Funding,
    land_use::density_in,
};
use game_core::{
    NationId, Tick,
    commands::{ActorId, Fact, Rejection, RequestId},
    grid::{Cell, Density},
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
    /// Starting architectural tier (1..=3) for low-density homes.
    #[serde(default = "crate::world::default_level")]
    pub level: u8,
}

pub(super) struct HousingPlan {
    pub cell: Cell,
    pub margin_minor: u64,
    funding: Funding,
    finish_at: Tick,
    building: HousingType,
    level: u8,
    replaces_slots: Option<u32>,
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
        let mut replaces_slots = None;
        match self.scenario.check_site(i, n, site.cell) {
            Ok(()) => {}
            Err(Rejection::Occupied)
                if self.scenario.zoning.is_some()
                    && let Some(ev) = rules.evolution.filter(|e| e.allow_redevelopment)
                    && let Some(old) = n.buildings.at(site.cell)
                    && !n.projects.iter().any(|p| p.cell == site.cell)
                    && start.get().saturating_sub(old.completed_at.get()) >= ev.min_age_ticks =>
            {
                replaces_slots = Some(old.slots);
            }
            Err(why) => return Err(why),
        }
        // Land value decides what stands on the lot and what each home fetches.
        let value = self.scenario.land_value(i, n, &self.land_use, site.cell);
        let value = value.value_ppm;
        let density = density_in(self.land_use.at(site.cell)).unwrap_or(Density::High);
        let building = rules
            .type_at(value, density)
            .ok_or(Rejection::LandTooCheap)?;
        let net_slots = match replaces_slots {
            Some(old_slots) => {
                if building.slots < old_slots.saturating_mul(2) {
                    return Err(Rejection::Occupied);
                }
                building.slots - old_slots
            }
            None => building.slots,
        };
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
            .checked_add(net_slots)
            .ok_or(Rejection::Overflow)?;
        let quote = self.quote_material(i, building.material_units)?;
        let funding = Funding::plan(n, rules, &building, quote)?;
        let expected = (u128::from(demand.min(net_slots))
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
        let level = if building.slots <= 7 {
            rules.level_for(value)
        } else {
            1
        };
        Ok(HousingPlan {
            cell: site.cell,
            margin_minor,
            funding,
            finish_at,
            building,
            level,
            replaces_slots,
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
        let site = if self.scenario.zoning.is_some() {
            let zone = self.land_use.at(cell);
            self.zoned_site(i, zone)
                .filter(|s| s.cell == cell)
                .or_else(|| {
                    self.redevelop_site(i, zone, tick)
                        .filter(|s| s.cell == cell)
                })
        } else {
            self.listed_site(i).filter(|s| s.cell == cell)
        };
        let HousingPlan {
            funding,
            finish_at,
            building,
            level,
            replaces_slots,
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
            level,
        };
        let nation_state = &mut Arc::make_mut(&mut self.nations)[i];
        if let Some(old_slots) = replaces_slots {
            nation_state.buildings.remove(|c| c == cell);
            nation_state.housing_slots -= old_slots;
        }
        funding.commit(nation_state);
        nation_state.projects.push(project);
        self.commit_material(i, &funding.quote);
        self.refresh_candidate(cell);
        if let Some(old_slots) = replaces_slots {
            self.emit(
                tick,
                id,
                nation,
                Fact::HousingRedeveloped {
                    cell,
                    old_slots,
                    new_slots: project.slots,
                },
            );
        }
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

    /// Monthly organic evolution (Lv.1 -> Lv.2 -> Lv.3) for aging low-density
    /// homes whose land value has risen past the next tier threshold.
    pub(super) fn advance_evolution(&mut self, tick: Tick) {
        let Some(ev) = self.scenario.housing.as_ref().and_then(|h| h.evolution) else {
            return;
        };
        let nation_count = self.nations.len();
        for i in 0..nation_count {
            let (nation_id, candidates) = {
                let n = &self.nations[i];
                if n.term_ended() || n.budget.is_some_and(|b| b.crisis_months > 0) {
                    continue;
                }
                let mut list: Vec<(u64, u32, u32, Cell, u8)> = Vec::new();
                for b in n.buildings.iter() {
                    if b.slots > 7 || b.level >= 3 {
                        continue;
                    }
                    let min_age = ev.min_age_ticks.saturating_mul(u64::from(b.level));
                    if tick.get().saturating_sub(b.completed_at.get()) < min_age {
                        continue;
                    }
                    let lv = self.scenario.land_value(i, n, &self.land_use, b.cell);
                    let target = if b.level <= 1 && lv.value_ppm >= ev.level2_value_ppm {
                        2
                    } else if b.level == 2 && lv.value_ppm >= ev.level3_value_ppm {
                        3
                    } else {
                        continue;
                    };
                    let (x, z) = b.cell.coordinates();
                    // Highest land value first, then deterministic row-major (z, x).
                    list.push((u64::MAX - lv.value_ppm, z, x, b.cell, target));
                }
                list.sort_unstable_by_key(|&(rank, z, x, _, _)| (rank, z, x));
                (n.id, list)
            };
            let mut upgraded = 0u32;
            for (_, _, _, cell, new_level) in candidates {
                if upgraded >= ev.max_upgrades_per_month {
                    break;
                }
                let mat = ev.upgrade_material_units;
                let unit_price = crate::trade::material_price(&self.scenario, &self.nations, i);
                let Some(mat_cost) = unit_price.checked_mul(u64::from(mat)) else {
                    break;
                };
                let Some(total_cost) = mat_cost.checked_add(ev.upgrade_cost_minor) else {
                    break;
                };
                let (req_id, old_level, added_slots) = {
                    let n = &mut Arc::make_mut(&mut self.nations)[i];
                    if n.developer_minor < total_cost || n.stock.units < mat {
                        break;
                    }
                    if n.housing_slots
                        .checked_add(ev.bonus_slots_per_level)
                        .is_none()
                    {
                        break;
                    }
                    let Some(old) = n.buildings.at(cell).copied() else {
                        continue;
                    };
                    // Conservation: developer pays domestic supplier for materials
                    // and households for renovation labour; no money is created.
                    n.developer_minor -= total_cost;
                    if mat > 0 {
                        n.sell_material(mat, mat_cost);
                    }
                    n.households_minor += ev.upgrade_cost_minor;
                    n.housing_slots += ev.bonus_slots_per_level;
                    n.buildings.update(cell, |b| {
                        b.level = new_level;
                        b.slots += ev.bonus_slots_per_level;
                        b.output_minor = b.output_minor.saturating_add(total_cost);
                        b.materials_consumed = b.materials_consumed.saturating_add(mat);
                    });
                    (old.id, old.level, ev.bonus_slots_per_level)
                };
                upgraded += 1;
                self.emit(
                    tick,
                    req_id,
                    nation_id,
                    Fact::HousingUpgraded {
                        cell,
                        old_level,
                        new_level,
                        added_slots,
                        cost_minor: total_cost,
                    },
                );
            }
        }
    }
}
