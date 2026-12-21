use game_core::{
    Tick,
    commands::{Rejection, RequestId},
};
use serde::Deserialize;

#[derive(Debug, Eq, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PermitRules {
    pub initial_minor: u64,
    pub min_minor: u64,
    pub max_minor: u64,
    pub administration_minor: u64,
    pub delay_ticks: u64,
    pub cooldown_ticks: u64,
}

impl PermitRules {
    pub(crate) fn validate(&self) -> Result<(), String> {
        if self.min_minor >= self.max_minor
            || !(self.min_minor..=self.max_minor).contains(&self.initial_minor)
        {
            return Err("permit_fee: invalid range or initial_minor".into());
        }
        if self.administration_minor == 0 || self.delay_ticks == 0 || self.cooldown_ticks == 0 {
            return Err("permit_fee: cost, delay and cooldown must be positive".into());
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PendingFee {
    pub request: RequestId,
    pub fee_minor: u64,
    pub effective_at: Tick,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PermitFee {
    pub active_minor: u64,
    pub pending: Option<PendingFee>,
    pub next_change_at: Tick,
}

impl PermitFee {
    pub(crate) fn initial(rules: &PermitRules) -> Self {
        Self {
            active_minor: rules.initial_minor,
            pending: None,
            next_change_at: Tick::ZERO,
        }
    }

    pub(crate) fn plan(
        &self,
        rules: &PermitRules,
        request: RequestId,
        tick: Tick,
        fee_minor: u64,
    ) -> Result<(PendingFee, Tick), Rejection> {
        if !(rules.min_minor..=rules.max_minor).contains(&fee_minor) {
            return Err(Rejection::FeeOutOfRange);
        }
        if self.pending.is_some() {
            return Err(Rejection::AlreadyPending);
        }
        if tick < self.next_change_at {
            return Err(Rejection::Cooldown);
        }
        if self.active_minor == fee_minor {
            return Err(Rejection::Unchanged);
        }
        let effective_at = tick
            .checked_add(rules.delay_ticks)
            .ok_or(Rejection::Overflow)?;
        let next_change = effective_at
            .checked_add(rules.cooldown_ticks)
            .ok_or(Rejection::Overflow)?;
        Ok((
            PendingFee {
                request,
                fee_minor,
                effective_at,
            },
            next_change,
        ))
    }

    pub(crate) fn schedule(&mut self, pending: PendingFee, next_change_at: Tick) {
        self.pending = Some(pending);
        self.next_change_at = next_change_at;
    }

    pub(crate) fn activate(&mut self, tick: Tick) -> Option<(RequestId, u64)> {
        let pending = self.pending.filter(|p| p.effective_at == tick)?;
        self.pending = None;
        let old = std::mem::replace(&mut self.active_minor, pending.fee_minor);
        Some((pending.request, old))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::commands::ActorId;

    #[test]
    fn neither_activation_nor_cooldown_can_wrap() {
        let rules = PermitRules {
            initial_minor: 5,
            min_minor: 0,
            max_minor: 10,
            administration_minor: 1,
            delay_ticks: 2,
            cooldown_ticks: 3,
        };
        let request = RequestId {
            actor: ActorId(1.try_into().unwrap()),
            sequence: 1,
        };
        let fee = PermitFee::initial(&rules);
        for remaining in [1, 4] {
            let tick = Tick::ZERO.checked_add(u64::MAX - remaining).unwrap();
            assert_eq!(fee.plan(&rules, request, tick, 0), Err(Rejection::Overflow));
        }
    }
}
