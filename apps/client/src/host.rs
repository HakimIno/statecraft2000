//! In-process host. Submits through the same path as the sandbox and owns pacing.
use crate::pacer::Pacer;
use game_core::{
    NationId, Tick,
    calendar::TERM_END,
    commands::{ActorId, Command, Event, Rejection, Request},
};
use simulation::{Simulation, Snapshot};
use std::time::Duration;

/// A governor request issued by the local player.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FeeChange {
    pub nation: NationId,
    pub fee_minor: u64,
}

impl FeeChange {
    pub fn command(self) -> Command {
        Command::SetPermitFee {
            nation: self.nation,
            fee_minor: self.fee_minor,
        }
    }
}

/// Where a player request stands. Only the simulation decides the outcome.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Status {
    /// Refused at submission. Nothing was queued.
    Refused(Rejection),
    Queued,
    Applied,
    /// Admitted, then rejected when it executed.
    Rejected(Rejection),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PlayerRequest {
    pub sequence: u64,
    pub command: Command,
    pub submitted_at: Tick,
    pub execute_at: Tick,
    pub status: Status,
    /// Tick of the receipt once executed.
    pub resolved_at: Option<Tick>,
}

/// Which nations rule-based governors run in a live session.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AiSeats {
    Off,
    /// Every nation but the player's.
    Rivals,
    /// Every nation. The player watches.
    All,
}

/// A session, the local player's governor identity and their requests.
pub struct Host {
    session: Simulation,
    actor: Option<ActorId>,
    requests: Vec<PlayerRequest>,
    ai: Option<ai::Driver>,
}

impl Host {
    /// The local player is the governor of the first nation, as in the sandbox.
    pub fn new(session: Simulation) -> Self {
        Self::with_ai(session, AiSeats::Off)
    }

    /// The first nation's governor plays; AI governors take the given seats.
    pub fn with_ai(session: Simulation, seats: AiSeats) -> Self {
        let first = session.snapshot().nations().first().copied();
        match first {
            Some(player) => Self::seated(session, player, seats),
            None => Self {
                session,
                actor: None,
                requests: Vec::new(),
                ai: None,
            },
        }
    }

    /// `player`'s governor is the local player. AI governors decide after each step.
    pub fn seated(session: Simulation, player: NationId, seats: AiSeats) -> Self {
        let snapshot = session.snapshot();
        let actor = snapshot
            .nation(player)
            .and_then(|n| n.governor)
            .map(ActorId);
        let nations: Vec<NationId> = match seats {
            AiSeats::Off => Vec::new(),
            AiSeats::Rivals => snapshot
                .nations()
                .iter()
                .copied()
                .filter(|&n| n != player)
                .collect(),
            AiSeats::All => snapshot.nations().to_vec(),
        };
        let ai =
            (!nations.is_empty()).then(|| ai::Driver::new(ai::Static::new(&snapshot), &nations));
        Self {
            session,
            actor,
            requests: Vec::new(),
            ai,
        }
    }

    pub fn checkpoint(&self) -> Result<simulation::Checkpoint, String> {
        self.session.checkpoint()
    }

    pub fn snapshot(&self) -> Snapshot {
        self.session.snapshot()
    }

    pub fn requests(&self) -> &[PlayerRequest] {
        &self.requests
    }

    pub fn submit_fee(&mut self, change: FeeChange) -> Result<Status, String> {
        self.submit(change.command())
    }

    /// Submit for the next tick through `Simulation::submit`.
    pub fn submit(&mut self, command: Command) -> Result<Status, String> {
        let actor = self.actor.ok_or("scenario has no governor")?;
        let tick = self.session.snapshot().tick();
        let sequence = self
            .session
            .next_sequence(actor)
            .ok_or("sequence exhausted")?;
        let execute_at = tick.next().ok_or("tick count overflow")?;
        let request = Request {
            sequence,
            execute_at,
            command,
        };
        let status = match self.session.submit(actor, request) {
            Ok(_) => Status::Queued,
            Err(reason) => Status::Refused(reason),
        };
        self.requests.push(PlayerRequest {
            sequence,
            command,
            submitted_at: tick,
            execute_at,
            status,
            resolved_at: None,
        });
        Ok(status)
    }

    /// One fixed step, then collect receipts for queued requests.
    pub fn step(&mut self, events: &mut Vec<Event>) -> Result<Tick, String> {
        let tick = self.session.step().map_err(|e| e.to_string())?;
        if let Some(driver) = &mut self.ai {
            driver.after_step(&mut self.session);
        }
        if let Some(actor) = self.actor {
            for r in self
                .requests
                .iter_mut()
                .filter(|r| r.status == Status::Queued)
            {
                if let Some(receipt) = self.session.receipt(actor, r.sequence) {
                    r.status = match receipt.outcome {
                        Ok(()) => Status::Applied,
                        Err(reason) => Status::Rejected(reason),
                    };
                    r.resolved_at = Some(receipt.tick);
                }
            }
        }
        events.extend_from_slice(self.session.events());
        Ok(tick)
    }
}

fn require_accepted(status: Status) -> Result<(), String> {
    match status {
        Status::Refused(reason) | Status::Rejected(reason) => {
            Err(format!("command rejected: {reason:?}"))
        }
        Status::Queued | Status::Applied => Ok(()),
    }
}

/// Run to the last requested tick and keep a snapshot at each one.
/// A refused or rejected command-line request stops the run.
pub fn run_review(
    session: Simulation,
    change: Option<FeeChange>,
    holds: &[u64],
) -> Result<Vec<Snapshot>, String> {
    let mut holds = holds.to_vec();
    holds.sort_unstable();
    holds.dedup();
    let mut host = Host::new(session);
    if let Some(change) = change {
        require_accepted(host.submit_fee(change)?)?;
    }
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
            let tick = host.step(&mut events)?;
            for r in host.requests() {
                require_accepted(r.status).map_err(|e| format!("tick {}: {e}", tick.get()))?;
            }
        }
        held.push(host.snapshot());
    }
    Ok(held)
}

/// A paced session for the live view, with an unchanged-policy baseline
/// stepped in lockstep for comparison.
pub struct Live {
    host: Host,
    baseline: Host,
    player: NationId,
    pacer: Pacer,
    /// Every committed fact of the played session, in commit order. Presentation cues only.
    events: Vec<Event>,
}

impl Live {
    /// `make` builds identical sessions. A refused command-line request is an error.
    pub fn new(make: impl Fn() -> Simulation, change: Option<FeeChange>) -> Result<Self, String> {
        Self::with_ai(make, change, AiSeats::Off)
    }

    /// The baseline seats the same AI governors, so only the player's policy differs.
    pub fn with_ai(
        make: impl Fn() -> Simulation,
        change: Option<FeeChange>,
        seats: AiSeats,
    ) -> Result<Self, String> {
        let session = make();
        let player = *session
            .snapshot()
            .nations()
            .first()
            .ok_or("scenario has no nations")?;
        let mut live = Self::start(session, make(), player, seats);
        if let Some(change) = change {
            require_accepted(live.host.submit_fee(change)?)?;
        }
        Ok(live)
    }

    /// Two identical sessions at tick zero: the played one and the baseline,
    /// where the player's nation receives no requests.
    pub fn start(
        session: Simulation,
        baseline: Simulation,
        player: NationId,
        seats: AiSeats,
    ) -> Self {
        Self {
            host: Host::seated(session, player, seats),
            baseline: Host::seated(baseline, player, seats),
            player,
            pacer: Pacer::default(),
            events: Vec::new(),
        }
    }

    /// Write the played session to a save slot.
    pub fn save(&self, path: &std::path::Path) -> Result<(), String> {
        let save = crate::saves::SaveGame::new(self.player, self.host.checkpoint()?);
        crate::saves::write(path, &save)
    }

    /// Resume a save against the client's own scenario. The baseline is
    /// rebuilt by stepping a fresh session to the saved tick.
    pub fn load(scenario: &str, path: &std::path::Path, seats: AiSeats) -> Result<Self, String> {
        let save = crate::saves::read(path)?;
        let session = Simulation::from_checkpoint(scenario, &save.checkpoint)?;
        let seed = session.snapshot().seed();
        let baseline = Simulation::from_toml(scenario, Some(seed))?;
        let mut live = Self::start(session, baseline, save.player, seats);
        let mut ignored = Vec::new();
        while live.baseline.snapshot().tick() < save.checkpoint.tick() {
            live.baseline.step(&mut ignored)?;
            ignored.clear();
        }
        Ok(live)
    }

    pub fn player(&self) -> NationId {
        self.player
    }

    pub fn speed(&self) -> u32 {
        self.pacer.speed()
    }

    pub fn set_speed(&mut self, speed: u32) {
        self.pacer.set_speed(speed);
    }

    pub fn paused(&self) -> bool {
        self.pacer.paused()
    }

    /// The live session stops at the end of the term.
    pub fn finished(&self) -> bool {
        self.host.snapshot().tick() >= TERM_END
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.pacer.set_paused(paused);
    }

    pub fn snapshot(&self) -> Snapshot {
        self.host.snapshot()
    }

    pub fn baseline(&self) -> Snapshot {
        self.baseline.snapshot()
    }

    pub fn events(&self) -> &[Event] {
        &self.events
    }

    pub fn requests(&self) -> &[PlayerRequest] {
        self.host.requests()
    }

    /// The player's request. Refusals and rejections are reported, not fatal.
    pub fn submit(&mut self, command: Command) -> Result<Status, String> {
        self.host.submit(command)
    }

    pub fn submit_fee(&mut self, change: FeeChange) -> Result<Status, String> {
        self.host.submit_fee(change)
    }

    /// Step whatever the pacer allows. Returns a snapshot when the tick advanced,
    /// with the index of the first new event.
    pub fn frame(&mut self, elapsed: Duration) -> Result<Option<(Snapshot, usize)>, String> {
        let left = TERM_END
            .get()
            .saturating_sub(self.host.snapshot().tick().get());
        let steps = u64::from(self.pacer.advance(elapsed)).min(left);
        self.advance(steps)
    }

    /// One tick, if the session is paused. An order on the map then shows at
    /// once, and the next one can build on it.
    pub fn nudge(&mut self) -> Result<Option<(Snapshot, usize)>, String> {
        self.advance(u64::from(self.paused() && !self.finished()))
    }

    fn advance(&mut self, steps: u64) -> Result<Option<(Snapshot, usize)>, String> {
        let first = self.events.len();
        let mut ignored = Vec::new();
        for _ in 0..steps {
            self.host.step(&mut self.events)?;
            self.baseline.step(&mut ignored)?;
            ignored.clear();
        }
        Ok((steps > 0).then(|| (self.host.snapshot(), first)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene;
    use game_core::road::{RoadKind, RoadPath};
    use simulation::{DeveloperDecision, StructureState};

    fn change() -> Option<FeeChange> {
        Some(FeeChange {
            nation: NationId::new(1).unwrap(),
            fee_minor: 2000,
        })
    }

    fn live(change: Option<FeeChange>) -> Live {
        Live::new(|| Simulation::new(42), change).unwrap()
    }

    /// One snapshot for every tick 0..=last, stepped without pacing.
    fn reference(last: u64) -> (Vec<Snapshot>, Vec<Event>) {
        let mut host = Host::new(Simulation::new(42));
        host.submit_fee(change().unwrap()).unwrap();
        let mut events = Vec::new();
        let mut snapshots = vec![host.snapshot()];
        for _ in 0..last {
            host.step(&mut events).unwrap();
            snapshots.push(host.snapshot());
        }
        (snapshots, events)
    }

    fn run_to(live: &mut Live, tick: u64) {
        while live.snapshot().tick().get() < tick {
            live.frame(Duration::from_millis(50)).unwrap();
        }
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
            let mut live = live(change());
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
            let floors = scene::floors_built(snapshot.tick(), started_at, finish_at, 5);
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
        let mut live = live(change());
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
    fn command_line_request_for_another_nation_is_refused() {
        let other = Some(FeeChange {
            nation: NationId::new(2).unwrap(),
            fee_minor: 2000,
        });
        let err = run_review(Simulation::new(42), other, &[10]).unwrap_err();
        assert!(err.contains("Unauthorized"), "{err}");
        assert!(Live::new(|| Simulation::new(42), other).is_err());
    }

    #[test]
    fn fee_reduction_from_the_panel_beats_the_unchanged_baseline() {
        let mut live = live(None);
        let home = live.snapshot().nations()[0];
        let status = live
            .submit_fee(FeeChange {
                nation: home,
                fee_minor: 2000,
            })
            .unwrap();
        assert_eq!(status, Status::Queued);
        run_to(&mut live, 141);
        let (played, base) = (live.snapshot(), live.baseline());
        assert_eq!(played.tick(), base.tick());
        let (p, b) = (played.nation(home).unwrap(), base.nation(home).unwrap());
        assert_eq!((p.unmet_households(), b.unmet_households()), (190, 200));
        assert_eq!((p.buildings.len(), b.buildings.len()), (1, 0));
        assert_eq!(b.permit_fee.unwrap().active_minor, 10_000);
        assert_eq!(p.permit_fee.unwrap().active_minor, 2_000);
        assert_eq!(p.administration_minor, 5_000);
        assert!(matches!(
            base.developer_decision(home),
            Some(DeveloperDecision::Wait(Rejection::BelowMargin))
        ));
        let r = live.requests()[0];
        assert_eq!(
            (r.status, r.resolved_at.map(Tick::get)),
            (Status::Applied, Some(1))
        );
        // The panel and the command-line flag share one command path.
        let flag = run_review(Simulation::new(42), change(), &[141]).unwrap();
        assert_eq!(played, flag[0]);
    }

    #[test]
    fn panel_requests_report_refusals_and_rejections_without_stopping() {
        let mut live = live(None);
        let home = live.snapshot().nations()[0];
        let other = live.snapshot().nations()[1];
        let refused = live
            .submit_fee(FeeChange {
                nation: other,
                fee_minor: 2000,
            })
            .unwrap();
        assert_eq!(refused, Status::Refused(Rejection::Unauthorized));
        live.submit(
            FeeChange {
                nation: home,
                fee_minor: 10_000,
            }
            .command(),
        )
        .unwrap();
        live.submit(
            FeeChange {
                nation: home,
                fee_minor: 60_000,
            }
            .command(),
        )
        .unwrap();
        run_to(&mut live, 3);
        let statuses: Vec<_> = live.requests().iter().map(|r| r.status).collect();
        assert_eq!(statuses[0], Status::Refused(Rejection::Unauthorized));
        assert!(matches!(statuses[1], Status::Rejected(_)), "{statuses:?}");
        assert!(matches!(statuses[2], Status::Rejected(_)), "{statuses:?}");
        let sequences: Vec<_> = live.requests().iter().map(|r| r.sequence).collect();
        assert_eq!(
            sequences,
            [1, 1, 2],
            "a refusal does not consume a sequence"
        );
        assert_eq!(
            live.snapshot()
                .nation(home)
                .unwrap()
                .permit_fee
                .unwrap()
                .active_minor,
            10_000
        );
    }

    #[test]
    fn map_tools_submit_governor_commands_and_report_receipts() {
        use crate::tools::Tool;
        use game_core::grid::{Cell, CellUse};
        let make = || Simulation::from_toml(simulation::GRID_SCENARIO, None).unwrap();
        let mut live = Live::new(make, None).unwrap();
        let home = live.snapshot().nations()[0];
        let c = |x, z| Cell::new(x, z).unwrap();
        let road = |a, b| Command::BuildRoad {
            nation: home,
            path: RoadPath::straight(a, b).unwrap(),
            kind: RoadKind::Lane,
        };
        live.submit(road(c(70, 120), c(70, 126))).unwrap();
        live.submit(road(c(70, 140), c(70, 141))).unwrap();
        let shops = Tool::ZoneShops.area(c(90, 100), c(93, 103));
        live.submit(Tool::ZoneShops.command(home, shops).unwrap())
            .unwrap();
        run_to(&mut live, 2);
        let statuses: Vec<_> = live.requests().iter().map(|r| r.status).collect();
        assert_eq!(
            statuses,
            [
                Status::Applied,
                Status::Rejected(Rejection::NotConnected),
                Status::Applied
            ]
        );
        // Public works: 7 cells at 10 ticks each.
        assert_eq!(
            live.snapshot().land_use().at(c(70, 126)),
            CellUse::RoadWorks(RoadKind::Lane)
        );
        run_to(&mut live, 72);
        let s = live.snapshot();
        assert_eq!(s.land_use().at(c(70, 126)), CellUse::Road(RoadKind::Lane));
        assert_eq!(live.baseline().land_use().at(c(70, 126)), CellUse::Unzoned);
    }

    #[test]
    fn an_order_while_paused_shows_at_once() {
        use game_core::grid::{Cell, CellUse};
        let make = || Simulation::from_toml(simulation::GRID_SCENARIO, None).unwrap();
        let mut live = Live::new(make, None).unwrap();
        assert!(live.nudge().unwrap().is_none(), "time runs already");
        live.set_paused(true);
        let c = |x, z| Cell::new(x, z).unwrap();
        // The second road starts where the first will end.
        for (a, b) in [(c(70, 120), c(70, 126)), (c(71, 126), c(75, 126))] {
            let command = Command::BuildRoad {
                nation: live.player(),
                path: RoadPath::straight(a, b).unwrap(),
                kind: RoadKind::Street,
            };
            live.submit(command).unwrap();
            let (s, _) = live.nudge().unwrap().expect("one tick");
            assert_eq!(
                s.land_use().at(b),
                CellUse::RoadWorks(RoadKind::Street),
                "{b:?}"
            );
        }
        assert_eq!(live.snapshot().tick().get(), 2);
        assert_eq!(live.baseline().tick(), live.snapshot().tick());
        assert!(live.paused());
    }

    #[test]
    fn budget_actions_reach_the_simulation_and_report_receipts() {
        use game_core::commands::Tax;
        let make = || Simulation::from_toml(simulation::TERM_SCENARIO, None).unwrap();
        let mut live = Live::new(make, None).unwrap();
        let nation = live.snapshot().nations()[0];
        for command in [
            Command::Borrow {
                nation,
                amount_minor: 1_000_000,
            },
            Command::SetTaxRate {
                nation,
                tax: Tax::Income,
                rate_ppm: 120_000,
            },
            Command::Repay {
                nation,
                amount_minor: 0,
            },
        ] {
            live.submit(command).unwrap();
        }
        run_to(&mut live, 2);
        let statuses: Vec<_> = live.requests().iter().map(|r| r.status).collect();
        assert_eq!(
            statuses,
            [
                Status::Applied,
                Status::Applied,
                Status::Rejected(Rejection::Unchanged)
            ]
        );
        let b = live.snapshot().nation(nation).unwrap().budget.unwrap();
        assert_eq!(b.debt_minor, 1_000_000);
        assert!(b.income_tax.pending.is_some());
        assert_eq!(
            live.baseline()
                .nation(nation)
                .unwrap()
                .budget
                .unwrap()
                .debt_minor,
            0
        );
    }

    #[test]
    fn the_clinic_tool_starts_public_works_on_one_cell() {
        use crate::tools::Tool;
        use game_core::grid::Cell;
        let make = || Simulation::from_toml(simulation::GRID_SCENARIO, None).unwrap();
        let mut live = Live::new(make, None).unwrap();
        let home = live.snapshot().nations()[0];
        let c = |x, z| Cell::new(x, z).unwrap();
        // A drag still means the cell where it started.
        let area = Tool::Clinic.area(c(71, 120), c(75, 128));
        assert_eq!(area.cells_len(), 1);
        live.submit(Tool::Clinic.command(home, area).unwrap())
            .unwrap();
        run_to(&mut live, 2);
        assert_eq!(live.requests()[0].status, Status::Applied);
        let s = live.snapshot();
        let n = s.nation(home).unwrap();
        assert!(n.clinic_works().any(|(_, cell)| cell == c(71, 120)));
        let baseline = live.baseline();
        assert!(baseline.nation(home).unwrap().public_projects.is_empty());
    }

    #[test]
    fn a_locked_hospital_and_grant_are_rejected_with_a_reason() {
        use crate::tools::Tool;
        use game_core::grid::Cell;
        let make = || Simulation::from_toml(simulation::TERM_SCENARIO, None).unwrap();
        let mut live = Live::new(make, None).unwrap();
        let nation = live.snapshot().nations()[0];
        let cell = Cell::new(71, 120).unwrap();
        let hospital = Tool::Hospital.command(nation, Tool::Hospital.area(cell, cell));
        live.submit(hospital.unwrap()).unwrap();
        live.submit(Command::SetRelocationGrant {
            nation,
            grant_minor: 1_000,
        })
        .unwrap();
        run_to(&mut live, 2);
        for r in live.requests() {
            assert_eq!(r.status, Status::Rejected(Rejection::Locked));
        }
        let after = live.snapshot();
        assert!(after.nation(nation).unwrap().public_projects.is_empty());
    }

    #[test]
    fn zone_tools_plan_shops_and_industry() {
        use crate::tools::Tool;
        use game_core::grid::{Cell, CellUse};
        let make = || Simulation::from_toml(simulation::GRID_SCENARIO, None).unwrap();
        let mut live = Live::new(make, None).unwrap();
        let home = live.snapshot().nations()[0];
        let c = |x, z| Cell::new(x, z).unwrap();
        for (tool, x) in [(Tool::ZoneShops, 90), (Tool::ZoneIndustry, 95)] {
            let area = tool.area(c(x, 100), c(x + 3, 103));
            live.submit(tool.command(home, area).unwrap()).unwrap();
        }
        run_to(&mut live, 2);
        assert!(live.requests().iter().all(|r| r.status == Status::Applied));
        let s = live.snapshot();
        assert_eq!(s.land_use().at(c(91, 101)), CellUse::Commercial);
        assert_eq!(s.land_use().at(c(96, 101)), CellUse::Industrial);
    }

    #[test]
    fn rival_ai_governors_act_in_both_sessions_and_leave_the_player_alone() {
        let make = || Simulation::from_toml(simulation::TERM_SCENARIO, None).unwrap();
        let mut live = Live::with_ai(make, None, AiSeats::Rivals).unwrap();
        run_to(&mut live, 3_601);
        let s = live.snapshot();
        let fee = |id: NationId| s.nation(id).unwrap().permit_fee.unwrap().active_minor;
        let rate = |id: NationId| {
            s.nation(id)
                .unwrap()
                .budget
                .unwrap()
                .income_tax
                .active_minor
        };
        let (home, rivals) = s.nations().split_first().unwrap();
        assert_eq!((fee(*home), rate(*home)), (10_000, 100_000));
        assert!(rivals.iter().any(|&r| fee(r) != 10_000));
        assert!(
            rivals
                .iter()
                .all(|&r| !s.nation(r).unwrap().clinics.is_empty())
        );
        // Without player requests the baseline runs the same governors.
        assert_eq!(live.baseline(), s);
        assert!(live.requests().is_empty());
        let off = Live::with_ai(make, None, AiSeats::Off).unwrap();
        assert!(off.host.ai.is_none());
    }

    #[test]
    fn a_live_term_stops_at_its_end_with_a_report() {
        let make = || Simulation::from_toml(simulation::TERM_SCENARIO, None).unwrap();
        let mut live = Live::with_ai(make, None, AiSeats::Rivals).unwrap();
        while !live.finished() {
            live.frame(Duration::from_secs(1)).unwrap();
        }
        assert_eq!(live.snapshot().tick(), TERM_END);
        assert_eq!(live.frame(Duration::from_secs(1)).unwrap(), None);
        assert_eq!(live.snapshot().tick(), TERM_END);
        let report = simulation::TermReport::new(&live.snapshot()).unwrap();
        assert_eq!(report.nations.len(), 4);
        assert!(report.nations.iter().all(|r| r.ended_at.is_none()));
    }

    fn term(player: u32) -> Live {
        let make = || Simulation::from_toml(simulation::TERM_SCENARIO, None).unwrap();
        let player = NationId::new(player).unwrap();
        Live::start(make(), make(), player, AiSeats::Rivals)
    }

    fn step_live_to(live: &mut Live, tick: u64) {
        while live.snapshot().tick().get() < tick {
            live.frame(Duration::from_millis(50)).unwrap();
        }
    }

    #[test]
    fn the_chosen_nation_is_played_and_the_others_are_ai() {
        let mut live = term(3);
        assert_eq!(live.player(), NationId::new(3).unwrap());
        let home = live.player();
        live.submit_fee(FeeChange {
            nation: home,
            fee_minor: 4_000,
        })
        .unwrap();
        step_live_to(&mut live, 3_601);
        let s = live.snapshot();
        let fee = |id: NationId| s.nation(id).unwrap().permit_fee.unwrap().active_minor;
        assert_eq!(fee(home), 4_000);
        assert_eq!(live.requests()[0].status, Status::Applied);
        // Nation 1 is an AI rival now, so its fee moved like the others.
        assert!(
            s.nations()
                .iter()
                .filter(|&&n| n != home)
                .all(|&n| fee(n) != 10_000)
        );
        // The baseline's nation 3 got no request.
        let b = live.baseline();
        assert_eq!(
            b.nation(home).unwrap().permit_fee.unwrap().active_minor,
            10_000
        );
    }

    #[test]
    fn speed_changes_how_fast_ticks_come_not_what_they_do() {
        let (mut slow, mut fast) = (term(1), term(1));
        fast.set_speed(4);
        assert_eq!(fast.speed(), 4);
        let mut frames = 0;
        while fast.snapshot().tick().get() < 2_000 {
            fast.frame(Duration::from_millis(50)).unwrap();
            frames += 1;
        }
        assert!(frames <= 500, "{frames} frames");
        step_live_to(&mut slow, fast.snapshot().tick().get());
        assert_eq!(slow.snapshot(), fast.snapshot());
        assert_eq!(slow.baseline(), fast.baseline());
    }

    #[test]
    fn a_save_on_a_budget_tick_resumes_exactly() {
        let dir = tempfile::tempdir().unwrap();
        let path = crate::saves::slot_path(dir.path(), 1);
        let mut live = term(2);
        live.submit_fee(FeeChange {
            nation: live.player(),
            fee_minor: 6_000,
        })
        .unwrap();
        // AI rivals have just submitted for the next tick.
        step_live_to(&mut live, 3_000);
        live.save(&path).unwrap();
        let mut resumed = Live::load(simulation::TERM_SCENARIO, &path, AiSeats::Rivals).unwrap();
        assert_eq!(resumed.player(), live.player());
        assert_eq!(resumed.snapshot(), live.snapshot());
        assert_eq!(resumed.baseline(), live.baseline());
        step_live_to(&mut live, 9_100);
        step_live_to(&mut resumed, 9_100);
        assert_eq!(resumed.snapshot(), live.snapshot());
        assert_eq!(resumed.baseline(), live.baseline());
        assert_eq!(
            crate::saves::list(dir.path()),
            [
                crate::saves::Slot::Saved {
                    nation: live.player(),
                    at: game_core::Tick::ZERO.checked_add_const(3_000)
                },
                crate::saves::Slot::Empty,
                crate::saves::Slot::Empty
            ]
        );
    }

    #[test]
    fn damaged_foreign_and_newer_saves_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = crate::saves::slot_path(dir.path(), 2);
        let live = term(1);
        live.save(&path).unwrap();
        // Another scenario.
        let other = simulation::TERM_SCENARIO.replacen("seed = 42", "seed = 43", 1);
        assert!(Live::load(&other, &path, AiSeats::Rivals).is_err());
        // A newer format.
        let mut save = crate::saves::read(&path).unwrap();
        save.format = crate::saves::FORMAT + 1;
        persistence::save(&path, &save).unwrap();
        let err = Live::load(simulation::TERM_SCENARIO, &path, AiSeats::Rivals)
            .err()
            .unwrap();
        assert!(err.contains("format"), "{err}");
        // Damage.
        let mut bytes = std::fs::read(&path).unwrap();
        let last = bytes.len() - 10;
        bytes[last] ^= 0x20;
        std::fs::write(&path, bytes).unwrap();
        assert!(Live::load(simulation::TERM_SCENARIO, &path, AiSeats::Rivals).is_err());
        assert!(matches!(
            crate::saves::list(dir.path())[1],
            crate::saves::Slot::Unreadable(_)
        ));
    }
}
