//! In-process host for the review client. Submits through the same path as the sandbox.
use game_core::{
    NationId, Tick,
    commands::{ActorId, Command, Request},
};
use simulation::{Simulation, Snapshot};

/// A governor request issued by the local player before the first step.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FeeChange {
    pub nation: NationId,
    pub fee_minor: u64,
}

/// Run the session to the last requested tick and keep a snapshot at each one.
/// The player governs the first nation, as in the sandbox.
pub fn run_review(
    mut session: Simulation,
    change: Option<FeeChange>,
    holds: &[u64],
) -> Result<Vec<Snapshot>, String> {
    let mut holds = holds.to_vec();
    holds.sort_unstable();
    holds.dedup();
    let start = session.snapshot();
    if holds.first().is_some_and(|&t| t < start.tick().get()) {
        return Err("cannot hold a tick before the session start".into());
    }
    let mut pending = None;
    if let Some(FeeChange { nation, fee_minor }) = change {
        let home = start.nations()[0];
        let governor = start
            .nation(home)
            .and_then(|n| n.governor)
            .ok_or("scenario has no governor")?;
        let actor = ActorId(governor);
        let sequence = session.next_sequence(actor).ok_or("sequence exhausted")?;
        let execute_at = start.tick().next().ok_or("tick count overflow")?;
        let request = Request {
            sequence,
            execute_at,
            command: Command::SetPermitFee { nation, fee_minor },
        };
        pending = Some(
            session
                .submit(actor, request)
                .map_err(|r| format!("command rejected: {r:?}"))?,
        );
    }

    let mut held = Vec::with_capacity(holds.len());
    let mut next = holds.iter().copied().peekable();
    while next
        .peek()
        .is_some_and(|&t| t == session.snapshot().tick().get())
    {
        held.push(session.snapshot());
        next.next();
    }
    while let Some(&target) = next.peek() {
        let tick: Tick = session.step().map_err(|e| e.to_string())?;
        if let Some(id) = pending
            && let Some(receipt) = session.receipt(id.actor, id.sequence)
        {
            receipt
                .outcome
                .map_err(|r| format!("tick {}: command rejected: {r:?}", tick.get()))?;
            pending = None;
        }
        if tick.get() == target {
            held.push(session.snapshot());
            next.next();
        }
    }
    Ok(held)
}
