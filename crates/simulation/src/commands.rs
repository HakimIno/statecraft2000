use crate::{Simulation, economy::AdministrationPayment};
use game_core::{
    NationId, Tick,
    commands::{ActorId, Command, Event, Fact, Receipt, Rejection, Request, RequestId},
};
use std::{collections::BTreeMap, sync::Arc};

/// Ten simulated seconds of input buffering at the current tick rate.
pub const COMMAND_WINDOW: u64 = 10 * crate::TICKS_PER_SECOND;

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Record {
    pub actor: ActorId,
    pub admitted_at: Tick,
    pub request: Request,
    receipt: Option<Receipt>,
}

impl Commands {
    pub(super) fn history(&self) -> Vec<Record> {
        self.records.values().copied().collect()
    }
}

#[derive(Default)]
pub(super) struct Commands {
    records: BTreeMap<RequestId, Record>,
    due: BTreeMap<Tick, Vec<RequestId>>,
    events: Vec<Event>,
}

impl Simulation {
    /// Trusted host entry point. Bind the actor from the session, never from the payload.
    /// Success means queued. Check the issuer's receipt after execution.
    pub fn submit(&mut self, actor: ActorId, request: Request) -> Result<RequestId, Rejection> {
        if matches!(request.command, Command::ProposeHousing { .. }) {
            return Err(Rejection::Unauthorized);
        }
        self.enqueue(actor, request)
    }

    /// A developer's own request. Its sequence is the deciding tick.
    pub(super) fn queue_command(
        &mut self,
        actor: ActorId,
        at: Tick,
        command: Command,
    ) -> Result<RequestId, Rejection> {
        self.enqueue(
            actor,
            Request {
                sequence: self.tick.get(),
                execute_at: at,
                command,
            },
        )
    }

    fn enqueue(&mut self, actor: ActorId, request: Request) -> Result<RequestId, Rejection> {
        let id = RequestId {
            actor,
            sequence: request.sequence,
        };
        if id.sequence == 0 {
            return Err(Rejection::InvalidSequence);
        }
        if self.commands.records.contains_key(&id) {
            return Err(Rejection::Duplicate);
        }
        if request.execute_at <= self.tick {
            return Err(Rejection::Expired);
        }
        if request.execute_at.get() - self.tick.get() > COMMAND_WINDOW {
            return Err(Rejection::TooFarAhead);
        }
        match request.command {
            Command::SetPermitFee { nation, .. }
            | Command::FoundTown { nation, .. }
            | Command::BuildRoad { nation, .. }
            | Command::ChangeRoad { nation, .. }
            | Command::RemoveRoad { nation, .. }
            | Command::Demolish { nation, .. }
            | Command::SetZone { nation, .. }
            | Command::SetTaxRate { nation, .. }
            | Command::Borrow { nation, .. }
            | Command::Repay { nation, .. }
            | Command::BuildService { nation, .. }
            | Command::BuildStore { nation, .. }
            | Command::SetRelocationGrant { nation, .. } => self.governor_slot(actor, nation)?,
            Command::ProposeHousing { nation, .. } => self.developer_slot(actor, nation)?,
            Command::ProposeWorkplace { nation, .. } => self.business_slot(actor, nation)?,
        };
        self.commands.records.insert(
            id,
            Record {
                actor,
                admitted_at: self.tick,
                request,
                receipt: None,
            },
        );
        self.commands
            .due
            .entry(request.execute_at)
            .or_default()
            .push(id);
        Ok(id)
    }

    pub fn receipt(&self, actor: ActorId, sequence: u64) -> Option<Receipt> {
        self.commands
            .records
            .get(&RequestId { actor, sequence })?
            .receipt
    }

    /// Includes pending and rejected requests. A resumed host must not reuse their IDs.
    pub fn next_sequence(&self, actor: ActorId) -> Option<u64> {
        let mut sequence = 1_u64;
        let first = RequestId { actor, sequence: 1 };
        let last = RequestId {
            actor,
            sequence: u64::MAX,
        };
        for (id, _) in self.commands.records.range(first..=last) {
            if id.sequence != sequence {
                break;
            }
            sequence = sequence.checked_add(1)?;
        }
        Some(sequence)
    }

    /// Trusted host stream for the last completed tick. Filter before replication.
    pub fn events(&self) -> &[Event] {
        &self.commands.events
    }

    pub(super) fn governor_slot(
        &self,
        actor: ActorId,
        nation: NationId,
    ) -> Result<usize, Rejection> {
        let i = self
            .nations
            .iter()
            .position(|n| n.id == nation && n.governor == Some(actor.0))
            .ok_or(Rejection::Unauthorized)?;
        // A nation whose term ended keeps no governor powers.
        if self.nations[i].term_ended() {
            return Err(Rejection::TermEnded);
        }
        Ok(i)
    }

    pub(super) fn begin_tick(&mut self, tick: Tick) {
        self.commands.events.clear();
        // Nations are sorted by stable ID. Only copy shared state on an actual write.
        for i in 0..self.nations.len() {
            let Some(mut fee) = self.nations[i].permit_fee else {
                continue;
            };
            if let Some((id, old_minor)) = fee.activate(tick) {
                Arc::make_mut(&mut self.nations)[i].permit_fee = Some(fee);
                self.emit(
                    tick,
                    id,
                    self.nations[i].id,
                    Fact::PermitFeeActivated {
                        old_minor,
                        new_minor: fee.active_minor,
                    },
                );
            }
        }
    }

    pub(super) fn process_commands(&mut self, tick: Tick) {
        let Some(mut batch) = self.commands.due.remove(&tick) else {
            return;
        };
        batch.sort_unstable();
        for id in batch {
            let command = self.commands.records[&id].request.command;
            let outcome = match command {
                Command::SetPermitFee { nation, fee_minor } => {
                    self.change_fee(tick, id, nation, fee_minor)
                }
                Command::ProposeHousing { nation, cell } => {
                    self.start_housing(tick, id, nation, cell)
                }
                Command::ProposeWorkplace {
                    nation,
                    cell,
                    sector,
                } => self.start_workplace(tick, id, nation, cell, sector),
                Command::FoundTown { nation, at } => self.found_town(tick, id, nation, at),
                Command::BuildRoad {
                    nation,
                    course,
                    kind,
                } => self.build_road(tick, id, nation, &course, kind),
                Command::ChangeRoad {
                    nation,
                    roads,
                    kind,
                    turn,
                } => self.change_road(tick, id, nation, &roads, (kind, turn)),
                Command::RemoveRoad { nation, roads } => self.remove_road(tick, id, nation, &roads),
                Command::Demolish { nation, cell } => self.demolish(tick, id, nation, cell),
                Command::SetZone { nation, lots, zone } => {
                    self.set_zone(tick, id, nation, lots, zone)
                }
                Command::SetTaxRate {
                    nation,
                    tax,
                    rate_ppm,
                } => self.set_tax_rate(tick, id, nation, tax, rate_ppm),
                Command::Borrow {
                    nation,
                    amount_minor,
                } => self.borrow(tick, id, nation, amount_minor),
                Command::Repay {
                    nation,
                    amount_minor,
                } => self.repay(tick, id, nation, amount_minor),
                Command::BuildService {
                    nation,
                    service,
                    cell,
                } => self.build_service(tick, id, nation, service, cell),
                Command::BuildStore { nation, store, at } => {
                    self.build_store(tick, id, nation, store, at)
                }
                Command::SetRelocationGrant {
                    nation,
                    grant_minor,
                } => self.set_relocation_grant(tick, id, nation, grant_minor),
            };
            self.commands
                .records
                .get_mut(&id)
                .expect("queued request")
                .receipt = Some(Receipt { id, tick, outcome });
        }
    }

    fn change_fee(
        &mut self,
        tick: Tick,
        id: RequestId,
        nation: NationId,
        fee_minor: u64,
    ) -> Result<(), Rejection> {
        let i = self.governor_slot(id.actor, nation)?;
        let rules = self
            .scenario
            .permit_fee
            .as_ref()
            .ok_or(Rejection::Unauthorized)?;
        let current = &self.nations[i];
        let mut fee = current.permit_fee.ok_or(Rejection::Unauthorized)?;
        let (pending, next_change) = fee.plan(rules, id, tick, fee_minor)?;
        let amount_minor = rules.administration_minor;
        let payment = AdministrationPayment::plan(current, amount_minor)?;

        // Everything below is infallible after preflight.
        let target = &mut Arc::make_mut(&mut self.nations)[i];
        payment.commit(target);
        fee.schedule(pending, next_change);
        target.permit_fee = Some(fee);
        self.emit(tick, id, nation, Fact::AdministrationPaid { amount_minor });
        self.emit(
            tick,
            id,
            nation,
            Fact::PermitFeeScheduled {
                old_minor: fee.active_minor,
                new_minor: fee_minor,
                effective_at: pending.effective_at,
            },
        );
        Ok(())
    }

    pub(super) fn emit(&mut self, tick: Tick, request: RequestId, nation: NationId, fact: Fact) {
        self.commands.events.push(Event {
            tick,
            ordinal: self.commands.events.len() as u64,
            request,
            nation,
            fact,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sequence_gaps_are_actor_local_and_include_refused_and_pending_requests() {
        let mut sim = Simulation::new(42);
        let actor = ActorId(sim.nations[0].governor.unwrap());
        let other = ActorId(sim.nations[1].governor.unwrap());
        for (issuer, slot, sequence, due) in [(actor, 0, 3, 2), (other, 1, 2, 2), (actor, 0, 1, 1)]
        {
            let command = Command::SetPermitFee {
                nation: sim.nations[slot].id,
                fee_minor: u64::MAX,
            };
            sim.submit(
                issuer,
                Request {
                    sequence,
                    execute_at: Tick::ZERO.checked_add(due).unwrap(),
                    command,
                },
            )
            .unwrap();
        }
        sim.step().unwrap();
        assert_eq!(
            sim.receipt(actor, 1).unwrap().outcome,
            Err(Rejection::FeeOutOfRange)
        );
        assert_eq!(sim.next_sequence(actor), Some(2));
        assert_eq!(sim.next_sequence(other), Some(1));
        let command = Command::SetPermitFee {
            nation: sim.nations[0].id,
            fee_minor: 0,
        };
        sim.submit(
            actor,
            Request {
                sequence: 2,
                execute_at: Tick::ZERO.checked_add(2).unwrap(),
                command,
            },
        )
        .unwrap();
        assert_eq!(sim.next_sequence(actor), Some(4));
    }

    #[test]
    fn competing_proposals_reserve_one_parcel_and_one_workforce() {
        let text = crate::DEFAULT_SCENARIO.replace("initial_minor = 10000", "initial_minor = 2000");
        let mut sim = Simulation::from_toml(&text, None).unwrap();
        let actor = ActorId(201.try_into().unwrap());
        let nation = sim.nations[0].id;
        let cell = game_core::grid::Cell::new(100, 100).unwrap();
        let command = Command::ProposeHousing { nation, cell };
        for sequence in [2, 1] {
            sim.enqueue(
                actor,
                Request {
                    sequence,
                    execute_at: Tick::ZERO.next().unwrap(),
                    command,
                },
            )
            .unwrap();
        }
        sim.step().unwrap();
        assert_eq!(sim.receipt(actor, 1).unwrap().outcome, Ok(()));
        assert_eq!(
            sim.receipt(actor, 2).unwrap().outcome,
            Err(Rejection::AlreadyPending)
        );
        let n = &sim.nations[0];
        assert_eq!(n.projects[0].cell, cell);
        assert_eq!(n.stock.units, 1584);
        assert_eq!(n.developer_minor, 4966000);
        assert_eq!(n.employment().construction, 8);
        assert_eq!(sim.events().len(), 1);
    }

    #[test]
    fn revoked_grant_blocks_a_previously_admitted_request() {
        let mut sim = Simulation::new(42);
        let actor = ActorId(sim.nations[0].governor.unwrap());
        let command = Command::SetPermitFee {
            nation: sim.nations[0].id,
            fee_minor: 0,
        };
        sim.submit(
            actor,
            Request {
                sequence: 1,
                execute_at: Tick::ZERO.next().unwrap(),
                command,
            },
        )
        .unwrap();
        // Simulate a host grant change between admission and execution.
        Arc::make_mut(&mut sim.nations)[0].governor = None;
        let before = sim.snapshot();
        sim.step().unwrap();
        assert_eq!(
            sim.receipt(actor, 1).unwrap().outcome,
            Err(Rejection::Unauthorized)
        );
        assert_eq!(sim.nations, before.nations);
        assert!(sim.events().is_empty());
    }
}
