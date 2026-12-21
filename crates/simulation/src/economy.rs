use crate::Nation;
use game_core::commands::Rejection;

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
