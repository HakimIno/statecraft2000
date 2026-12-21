//! In-process host. Submits through the same path as the sandbox and owns pacing.
use crate::pacer::Pacer;
use game_core::{
    NationId, Tick,
    commands::{ActorId, Command, Event, Request, RequestId},
};
use simulation::{Simulation, Snapshot};
use std::time::Duration;

/// A governor request issued by the local player before the first step.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FeeChange {
    pub nation: NationId,
    pub fee_minor: u64,
}

/// A session plus the one request the local player is waiting on.
pub struct Host {
    session: Simulation,
    pending: Option<RequestId>,
}

impl Host {
    /// The player governs the first nation, as in the sandbox.
    pub fn new(mut session: Simulation, change: Option<FeeChange>) -> Result<Self, String> {
        let mut pending = None;
        if let Some(FeeChange { nation, fee_minor }) = change {
            let start = session.snapshot();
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
        Ok(Self { session, pending })
    }

    pub fn snapshot(&self) -> Snapshot {
        self.session.snapshot()
    }

    /// One fixed step. A rejected player request stops the host.
    pub fn step(&mut self, events: &mut Vec<Event>) -> Result<Tick, String> {
        let tick = self.session.step().map_err(|e| e.to_string())?;
        if let Some(id) = self.pending
            && let Some(receipt) = self.session.receipt(id.actor, id.sequence)
        {
            receipt
                .outcome
                .map_err(|r| format!("tick {}: command rejected: {r:?}", tick.get()))?;
            self.pending = None;
        }
        events.extend_from_slice(self.session.events());
        Ok(tick)
    }
}

/// Run to the last requested tick and keep a snapshot at each one.
pub fn run_review(
    session: Simulation,
    change: Option<FeeChange>,
    holds: &[u64],
) -> Result<Vec<Snapshot>, String> {
    let mut holds = holds.to_vec();
    holds.sort_unstable();
    holds.dedup();
    let mut host = Host::new(session, change)?;
    if holds
        .first()
        .is_some_and(|&t| t < host.snapshot().tick().get())
    {
        return Err("cannot hold a tick before the session start".into());
    }
    let mut held = Vec::with_capacity(holds.len());
    let mut events = Vec::new();
    for target in holds {
        while host.snapshot().tick().get() < target {
            host.step(&mut events)?;
        }
        held.push(host.snapshot());
    }
    Ok(held)
}

/// A paced session for the live view.
pub struct Live {
    host: Host,
    pacer: Pacer,
    /// Every committed fact since the start, in commit order. Presentation cues only.
    events: Vec<Event>,
}

impl Live {
    pub fn new(session: Simulation, change: Option<FeeChange>) -> Result<Self, String> {
        Ok(Self {
            host: Host::new(session, change)?,
            pacer: Pacer::default(),
            events: Vec::new(),
        })
    }

    pub fn paused(&self) -> bool {
        self.pacer.paused()
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.pacer.set_paused(paused);
    }

    pub fn snapshot(&self) -> Snapshot {
        self.host.snapshot()
    }

    pub fn events(&self) -> &[Event] {
        &self.events
    }

    /// Step whatever the pacer allows. Returns a snapshot when the tick advanced,
    /// with the index of the first new event.
    pub fn frame(&mut self, elapsed: Duration) -> Result<Option<(Snapshot, usize)>, String> {
        let steps = self.pacer.advance(elapsed);
        let first = self.events.len();
        for _ in 0..steps {
            self.host.step(&mut self.events)?;
        }
        Ok((steps > 0).then(|| (self.host.snapshot(), first)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene;
    use simulation::StructureState;

    fn change() -> Option<FeeChange> {
        Some(FeeChange {
            nation: NationId::new(1).unwrap(),
            fee_minor: 2000,
        })
    }

    /// One snapshot for every tick 0..=last, stepped without pacing.
    fn reference(last: u64) -> (Vec<Snapshot>, Vec<Event>) {
        let mut host = Host::new(Simulation::new(42), change()).unwrap();
        let mut events = Vec::new();
        let mut snapshots = vec![host.snapshot()];
        for _ in 0..last {
            host.step(&mut events).unwrap();
            snapshots.push(host.snapshot());
        }
        (snapshots, events)
    }

    #[test]
    fn project_progress_is_independent_of_rendering_rate() {
        let (reference, reference_events) = reference(160);
        // Steady rates and an irregular pattern with hitches, all as integer microseconds.
        let patterns: [&[u64]; 5] = [
            &[41_667],
            &[16_667],
            &[6_944],
            &[100_000],
            &[3_000, 70_000, 16_000, 250_000, 9_000, 33_000],
        ];
        for pattern in patterns {
            let mut live = Live::new(Simulation::new(42), change()).unwrap();
            let mut frame = 0;
            let mut seen = Vec::new();
            while live.snapshot().tick().get() < 160 {
                let elapsed = Duration::from_micros(pattern[frame % pattern.len()]);
                frame += 1;
                if let Some((snapshot, _)) = live.frame(elapsed).unwrap() {
                    let t = snapshot.tick().get() as usize;
                    if t <= 160 {
                        assert_eq!(snapshot, reference[t], "pattern {pattern:?} tick {t}");
                        seen.push(t);
                    }
                }
            }
            assert!(seen.windows(2).all(|w| w[0] < w[1]));
            let n = reference_events.len();
            assert_eq!(&live.events()[..n], &reference_events[..], "{pattern:?}");
        }
    }

    #[test]
    fn construction_appearance_depends_only_on_the_tick() {
        let (reference, _) = reference(141);
        let cell = game_core::grid::Cell::new(100, 100).unwrap();
        let mut last_floors = 0;
        for snapshot in &reference[61..141] {
            let occupant = snapshot.world_view().parcel(cell).occupant.unwrap();
            let StructureState::UnderConstruction {
                started_at,
                finish_at,
                ..
            } = occupant.state
            else {
                panic!("expected construction before tick 141");
            };
            let floors = scene::floors_built(snapshot.tick(), started_at, finish_at);
            assert!(floors >= last_floors, "progress never moves backwards");
            last_floors = floors;
        }
        assert!(matches!(
            reference[141]
                .world_view()
                .parcel(cell)
                .occupant
                .unwrap()
                .state,
            StructureState::Completed { .. }
        ));
    }

    #[test]
    fn paused_session_does_not_advance() {
        let mut live = Live::new(Simulation::new(42), change()).unwrap();
        live.frame(Duration::from_millis(100)).unwrap();
        let before = live.snapshot();
        live.set_paused(true);
        for _ in 0..10 {
            assert!(live.frame(Duration::from_secs(1)).unwrap().is_none());
        }
        assert_eq!(live.snapshot(), before);
        live.set_paused(false);
        let (after, _) = live.frame(Duration::from_millis(50)).unwrap().unwrap();
        assert_eq!(after.tick().get(), before.tick().get() + 1);
    }

    #[test]
    fn rejected_request_stops_the_host() {
        let other = Some(FeeChange {
            nation: NationId::new(2).unwrap(),
            fee_minor: 2000,
        });
        let result = Host::new(Simulation::new(42), other).and_then(|mut h| {
            let mut events = Vec::new();
            h.step(&mut events).map(|_| ())
        });
        assert!(result.unwrap_err().contains("Unauthorized"));
    }
}
