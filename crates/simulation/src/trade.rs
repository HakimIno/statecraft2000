//! Posted material prices and cross-border purchases. Runs only when the
//! scenario has a `[trade]` table.
use crate::{MAX_NATIONS, Nation, Simulation, scenario::Scenario};
use game_core::{
    NationId, Tick,
    commands::{Fact, Rejection, RequestId},
};
use serde::Deserialize;
use std::sync::Arc;

const PPM: u64 = 1_000_000;

#[derive(Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TradeRules {
    /// Monthly price change while stock is short or in glut.
    pub price_step_ppm: u64,
    pub min_price_minor: u64,
    pub max_price_minor: u64,
    /// A seller keeps this many months of its own use.
    pub reserve_months: u64,
}

impl TradeRules {
    pub(crate) fn validate(&self, price: u64) -> Result<(), String> {
        if self.price_step_ppm == 0 || self.price_step_ppm > PPM {
            return Err("trade: price_step_ppm must be between 1 and 1000000".into());
        }
        if self.min_price_minor == 0 || self.min_price_minor > price || price > self.max_price_minor
        {
            return Err(
                "trade: expected 0 < min_price_minor <= material price <= max_price_minor".into(),
            );
        }
        Ok(())
    }
}

/// Units and their price, home stock first, then each seller by slot.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct MaterialQuote {
    pub total: u64,
    home: (u32, u64),
    imports: [(u32, u64); MAX_NATIONS],
}

/// The nation's posted price, or the scenario price without trade.
pub(crate) fn material_price(scenario: &Scenario, nations: &[Nation], i: usize) -> u64 {
    nations[i]
        .budget
        .and_then(|b| b.posted_price_minor)
        .unwrap_or(scenario.material.price_minor)
}

/// Stock a nation keeps for its own use before it sells abroad.
fn reserve(n: &Nation, months: u64) -> u64 {
    let used: u64 = n.budget.map_or(0, |b| b.material_use.iter().sum());
    (u128::from(used) * u128::from(months))
        .div_ceil(12)
        .try_into()
        .unwrap_or(u64::MAX)
}

/// Home stock at the home price, then the cheapest sellers' surplus.
pub(crate) fn quote(
    scenario: &Scenario,
    nations: &[Nation],
    i: usize,
    units: u32,
) -> Result<MaterialQuote, Rejection> {
    let price = |j| material_price(scenario, nations, j);
    let mut q = MaterialQuote::default();
    let home = nations[i].stock.units.min(units);
    q.home = (home, price_of(price(i), home)?);
    q.total = q.home.1;
    let mut rest = units - home;
    if rest > 0
        && let Some(rules) = &scenario.trade
    {
        let mut sellers: Vec<usize> = (0..nations.len()).filter(|&j| j != i).collect();
        sellers.sort_by_key(|&j| (price(j), nations[j].id));
        for j in sellers {
            let reserve = reserve(&nations[j], rules.reserve_months);
            let surplus = u64::from(nations[j].stock.units).saturating_sub(reserve);
            let take = u32::try_from(surplus.min(u64::from(rest))).expect("at most rest");
            if take == 0 {
                continue;
            }
            let amount = price_of(price(j), take)?;
            q.imports[j] = (take, amount);
            q.total = q.total.checked_add(amount).ok_or(Rejection::Overflow)?;
            rest -= take;
            if rest == 0 {
                break;
            }
        }
    }
    if rest > 0 {
        return Err(Rejection::InsufficientMaterials);
    }
    Ok(q)
}

impl Simulation {
    pub(crate) fn quote_material(&self, i: usize, units: u32) -> Result<MaterialQuote, Rejection> {
        quote(&self.scenario, &self.nations, i, units)
    }

    /// Move the quoted units and pay each industry. The payer was debited.
    pub(crate) fn commit_material(&mut self, i: usize, q: &MaterialQuote) {
        let nations = Arc::make_mut(&mut self.nations);
        nations[i].sell_material(q.home.0, q.home.1);
        let imported: u32 = q.imports.iter().map(|&(u, _)| u).sum();
        if let Some(b) = &mut nations[i].budget {
            b.used_this_month += u64::from(imported);
            b.imported_this_month += u64::from(imported);
        }
        for (j, &(units, amount)) in q.imports.iter().enumerate() {
            if units == 0 {
                continue;
            }
            let seller = &mut nations[j];
            seller.stock.units -= units;
            // The validated map total bounds every recipient.
            seller.supplier_minor += amount;
            if let Some(b) = &mut seller.budget {
                b.sales_this_month += amount;
                b.exported_this_month += u64::from(units);
            }
        }
    }

    /// One fact per seller, after the project's start fact.
    pub(crate) fn emit_imports(
        &mut self,
        tick: Tick,
        id: RequestId,
        nation: NationId,
        q: &MaterialQuote,
    ) {
        for (j, &(units, amount_minor)) in q.imports.iter().enumerate() {
            if units > 0 {
                let from = self.nations[j].id;
                self.emit(
                    tick,
                    id,
                    nation,
                    Fact::MaterialImported {
                        from,
                        units,
                        amount_minor,
                    },
                );
            }
        }
    }

    /// Monthly, after the budget: prices rise while stock is short and fall
    /// while it covers more than twice the target. Stock nobody has used for
    /// a year is a glut too: a price held there would keep builders away for good.
    pub(super) fn post_prices(&mut self) {
        let (Some(rules), Some(business)) = (&self.scenario.trade, &self.scenario.business) else {
            return;
        };
        let target = u128::from(business.target_cover_months);
        let nations = Arc::make_mut(&mut self.nations);
        for n in nations.iter_mut() {
            let stock = u128::from(n.stock.units) * 12;
            let Some(b) = &mut n.budget else { continue };
            let Some(price) = b.posted_price_minor else {
                continue;
            };
            let used = u128::from(b.material_use.iter().sum::<u64>());
            let step = (u128::from(price) * u128::from(rules.price_step_ppm) / u128::from(PPM))
                .max(1) as u64;
            let next = if stock < target * used {
                price.saturating_add(step)
            } else if stock > 2 * target * used {
                price.saturating_sub(step)
            } else {
                price
            };
            b.posted_price_minor = Some(next.clamp(rules.min_price_minor, rules.max_price_minor));
        }
    }
}

fn price_of(price: u64, units: u32) -> Result<u64, Rejection> {
    price
        .checked_mul(u64::from(units))
        .ok_or(Rejection::Overflow)
}
