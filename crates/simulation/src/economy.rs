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
