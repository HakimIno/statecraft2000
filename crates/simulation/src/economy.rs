use crate::Nation;
use game_core::commands::Rejection;

#[derive(Debug, Eq, PartialEq, Copy, Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Escrow {
    pub material_units: u32,
    pub wages_minor: u64,
}

pub(crate) struct Funding {
    pub fee: u64,
    pub materials: u64,
    pub escrow: Escrow,
    pub total: u64,
    pub quote: crate::trade::MaterialQuote,
}

impl Funding {
    pub fn plan(
        n: &Nation,
        rules: &crate::developer::HousingRules,
        building: &crate::HousingType,
        quote: crate::trade::MaterialQuote,
    ) -> Result<Self, Rejection> {
        let fee = n.permit_fee.ok_or(Rejection::Unauthorized)?.active_minor;
        let fee = rules.share(fee, building.slots);
        // Bounded at load by the highest price the rules allow.
        let materials = quote.total;
        let wages_minor = rules.wage_per_worker_minor * u64::from(building.workers);
        let total = (materials + wages_minor)
            .checked_add(fee)
            .ok_or(Rejection::Overflow)?;
        if n.developer_minor < total {
            return Err(Rejection::InsufficientFunds);
        }
        Ok(Self {
            fee,
            materials,
            total,
            quote,
            escrow: Escrow {
                material_units: building.material_units,
                wages_minor,
            },
        })
    }

    /// Material moves separately, through `Simulation::commit_material`.
    pub fn commit(&self, n: &mut Nation) {
        // The validated global cash total bounds every recipient. No new cash is issued.
        n.developer_minor -= self.total;
        n.treasury_minor += self.fee;
    }
}

impl Escrow {
    pub(crate) fn settle(self, n: &mut Nation) {
        n.households_minor += self.wages_minor;
    }
}

/// Preflight both account balances before either can be committed.
pub(crate) struct AdministrationPayment {
    treasury: u64,
    administration: u64,
}

impl AdministrationPayment {
    pub fn plan(nation: &Nation, amount: u64) -> Result<Self, Rejection> {
        Ok(Self {
            treasury: nation
                .treasury_minor
                .checked_sub(amount)
                .ok_or(Rejection::InsufficientFunds)?,
            administration: nation
                .administration_minor
                .checked_add(amount)
                .ok_or(Rejection::Overflow)?,
        })
    }

    pub fn commit(self, nation: &mut Nation) {
        nation.treasury_minor = self.treasury;
        nation.administration_minor = self.administration;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credit_overflow_prevents_the_debit() {
        let view = crate::Simulation::new(42).snapshot();
        let mut nation = view.nation(view.nations()[0]).unwrap().clone();
        nation.administration_minor = u64::MAX;
        let opening = nation.treasury_minor;
        assert!(matches!(
            AdministrationPayment::plan(&nation, 1),
            Err(Rejection::Overflow)
        ));
        assert_eq!(nation.treasury_minor, opening);
    }
}
