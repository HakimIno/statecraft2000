//! Pulling down what stands on a lot: for a road that needs the ground, or
//! because the governor says so. The treasury pays the owner what it takes to
//! build the same again.
use crate::{Nation, Scenario, Simulation, Snapshot, Use, economy::AdministrationPayment, trade};
use game_core::{
    NationId, Tick,
    commands::{Fact, Rejection, RequestId, Sector},
    grid::Cell,
};
use std::{collections::BTreeSet, sync::Arc};

/// Opening structures that were pulled down. The town itself never changes.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Cleared {
    /// As `(z, x)`.
    cells: Arc<BTreeSet<(u32, u32)>>,
    /// Homes among them.
    pub(crate) slots: u32,
}

impl Cleared {
    pub fn has(&self, cell: Cell) -> bool {
        let (x, z) = cell.coordinates();
        self.cells.contains(&(z, x))
    }

    /// By rows.
    pub fn cells(&self) -> impl Iterator<Item = Cell> + '_ {
        self.cells.iter().filter_map(|&(z, x)| Cell::new(x, z))
    }
}

/// Something that would go, and what its owner gets for it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Razed {
    pub cell: Cell,
    pub homes: u32,
    pub jobs: u32,
    pub paid_minor: u64,
    owner: Owner,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Owner {
    Households,
    Developer,
    Firm(Sector),
    Treasury,
}

impl Scenario {
    /// An opening structure that is still there.
    pub(crate) fn opening_at(&self, i: usize, n: &Nation, cell: Cell) -> Option<&crate::Opening> {
        self.towns[i].at(cell).filter(|_| !n.cleared.has(cell))
    }

    /// A structure or a project of the nation takes the cell.
    pub(crate) fn stands(&self, i: usize, n: &Nation, cell: Cell) -> bool {
        self.opening_at(i, n, cell).is_some() || !n.vacant(cell)
    }

    /// What an opening structure costs to build again.
    fn opening_value(&self, price: u64, use_: Use) -> u64 {
        let share = |count: u32, of: u32, units: u32, wages: u64| {
            let whole = u128::from(price) * u128::from(units) + u128::from(wages);
            let part = whole * u128::from(count) / u128::from(of.max(1));
            part.min(u64::MAX.into()) as u64
        };
        match use_ {
            Use::Housing { slots } => self.housing.as_ref().map_or(0, |h| {
                let wages = h.wage_per_worker_minor * u64::from(h.workers);
                share(slots, h.slots, h.material_units, wages)
            }),
            Use::Work { jobs } => self.business.as_ref().map_or(0, |b| {
                let shop = &b.commerce;
                let wages = shop.wage_per_worker_minor * u64::from(shop.workers);
                share(jobs, shop.jobs, shop.material_units, wages)
            }),
        }
    }
}

impl Snapshot {
    /// What pulling down the structure on a cell takes away, and its price.
    pub fn razed(&self, nation: NationId, cell: Cell) -> Option<Razed> {
        let i = self.scenario.map.slot(nation);
        let n = &self.nations[i];
        let gone = |homes, jobs, paid_minor, owner| Razed {
            cell,
            homes,
            jobs,
            paid_minor,
            owner,
        };
        let price = trade::material_price(&self.scenario, &self.nations, i);
        if let Some(opening) = self.scenario.opening_at(i, n, cell) {
            let paid = self.scenario.opening_value(price, opening.use_);
            return Some(match opening.use_ {
                Use::Housing { slots } => gone(slots, 0, paid, Owner::Households),
                Use::Work { jobs } if n.budget.is_some() => {
                    gone(0, jobs, paid, Owner::Firm(Sector::Commerce))
                }
                Use::Work { jobs } => gone(0, jobs, 0, Owner::Treasury),
            });
        }
        if let Some(b) = n.buildings.at(cell) {
            return Some(gone(b.slots, 0, b.output_minor, Owner::Developer));
        }
        if let Some(w) = n.workplace_at(cell) {
            return Some(gone(0, w.jobs, w.output_minor, Owner::Firm(w.sector)));
        }
        if let Some(p) = n.projects.iter().find(|p| p.cell == cell) {
            let paid = p.materials_minor + p.escrow.wages_minor;
            return Some(gone(0, 0, paid, Owner::Developer));
        }
        if let Some(p) = n.business_projects.iter().find(|p| p.cell == cell) {
            let paid = p.materials_minor + p.escrow.wages_minor;
            return Some(gone(0, 0, paid, Owner::Firm(p.sector)));
        }
        let ordered = || n.public_projects.iter().any(|p| p.work.cell() == cell);
        let own = n.clinic_at(cell).is_some() || ordered();
        own.then(|| gone(0, 0, 0, Owner::Treasury))
    }
}

impl Simulation {
    /// Pull down what a plan lists. The treasury can pay for all of it.
    pub(crate) fn raze(&mut self, tick: Tick, id: RequestId, i: usize, all: &[Razed]) {
        if all.is_empty() {
            return;
        }
        let gone: BTreeSet<(u32, u32)> = all.iter().map(|r| r.cell.coordinates()).collect();
        let takes = |c: Cell| gone.contains(&c.coordinates());
        let n = &mut Arc::make_mut(&mut self.nations)[i];
        for r in all {
            // The validated map total bounds every recipient.
            n.treasury_minor -= r.paid_minor;
            match r.owner {
                Owner::Households => n.households_minor += r.paid_minor,
                Owner::Developer => n.developer_minor += r.paid_minor,
                Owner::Firm(sector) => *n.sector_minor_mut(sector) += r.paid_minor,
                Owner::Treasury => n.treasury_minor += r.paid_minor,
            }
            n.housing_slots -= r.homes;
            n.jobs -= r.jobs;
            if self.scenario.opening_at(i, n, r.cell).is_some() {
                let (x, z) = r.cell.coordinates();
                Arc::make_mut(&mut n.cleared.cells).insert((z, x));
                n.cleared.slots += r.homes;
            }
        }
        n.buildings.remove(takes);
        if n.workplaces.iter().any(|w| takes(w.cell)) {
            Arc::make_mut(&mut n.workplaces).retain(|w| !takes(w.cell));
        }
        n.clinics.retain(|c| !takes(c.cell));
        // Workers are paid for the whole job, and find another one.
        let mut wages = 0;
        n.projects.retain(|p| {
            wages += u64::from(takes(p.cell)) * p.escrow.wages_minor;
            !takes(p.cell)
        });
        n.business_projects.retain(|p| {
            wages += u64::from(takes(p.cell)) * p.escrow.wages_minor;
            !takes(p.cell)
        });
        n.public_projects.retain(|p| {
            let gone = takes(p.work.cell());
            wages += u64::from(gone) * p.escrow.wages_minor;
            !gone
        });
        n.households_minor += wages;
        let nation = n.id;
        for r in all {
            self.refresh_candidate(r.cell);
            self.revalue_near(i, r.cell);
            self.emit(
                tick,
                id,
                nation,
                Fact::Demolished {
                    cell: r.cell,
                    homes: r.homes,
                    jobs: r.jobs,
                    paid_minor: r.paid_minor,
                },
            );
        }
    }

    pub(super) fn demolish(
        &mut self,
        tick: Tick,
        id: RequestId,
        nation: NationId,
        cell: Cell,
    ) -> Result<(), Rejection> {
        let i = self.governor_slot(id.actor, nation)?;
        let (gone, amount_minor) = self.snapshot().plan_demolition(nation, cell)?;
        let payment = AdministrationPayment::plan(&self.nations[i], amount_minor)?;
        payment.commit(&mut Arc::make_mut(&mut self.nations)[i]);
        self.emit(tick, id, nation, Fact::AdministrationPaid { amount_minor });
        self.raze(tick, id, i, &[gone]);
        // The ground may be cut otherwise now, and for another zone.
        let (scenario, n) = (&self.scenario, &self.nations[i]);
        let built = |c| scenario.stands(i, n, c);
        for cell in self.land_use.free(&scenario.map, cell, built) {
            self.refresh_candidate(cell);
        }
        Ok(())
    }
}

impl Snapshot {
    /// What pulling down the structure on a cell would do now, and what the
    /// order costs besides the price of the structure.
    pub fn plan_demolition(&self, nation: NationId, cell: Cell) -> Result<(Razed, u64), Rejection> {
        let zoning = self.scenario.zoning.as_ref();
        let fee = zoning.ok_or(Rejection::Unauthorized)?.zone_minor;
        if self.scenario.map.land(cell).owner != nation {
            return Err(Rejection::NoEligibleSite);
        }
        let gone = self.razed(nation, cell).ok_or(Rejection::Unchanged)?;
        let n = self.nation(nation).ok_or(Rejection::Unauthorized)?;
        if n.treasury_minor < gone.paid_minor.saturating_add(fee) {
            return Err(Rejection::InsufficientFunds);
        }
        Ok((gone, fee))
    }
}
