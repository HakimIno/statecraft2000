//! Local command and fact contracts. The host supplies the authenticated actor.
use crate::{NationId, Tick};
use std::num::NonZeroU32;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ActorId(pub NonZeroU32);

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct RequestId {
    pub actor: ActorId,
    pub sequence: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Request {
    pub sequence: u64,
    pub execute_at: Tick,
    pub command: Command,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Command {
    SetPermitFee { nation: NationId, fee_minor: u64 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Rejection {
    Unauthorized,
    InvalidSequence,
    Duplicate,
    Expired,
    TooFarAhead,
    FeeOutOfRange,
    Unchanged,
    AlreadyPending,
    Cooldown,
    InsufficientFunds,
    Overflow,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Receipt {
    pub id: RequestId,
    pub tick: Tick,
    pub outcome: Result<(), Rejection>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Event {
    pub tick: Tick,
    pub ordinal: u64,
    pub request: RequestId,
    pub nation: NationId,
    pub fact: Fact,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Fact {
    AdministrationPaid {
        amount_minor: u64,
    },
    PermitFeeScheduled {
        old_minor: u64,
        new_minor: u64,
        effective_at: Tick,
    },
    PermitFeeActivated {
        old_minor: u64,
        new_minor: u64,
    },
}
