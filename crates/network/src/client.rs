//! A remote client's copy of its authorized state. It never predicts outcomes.
use crate::{Refusal, ToClient, ToHost, decode, encode};
use game_core::{
    Tick,
    commands::{ActorId, Command, Receipt, Rejection, Request},
    view::View,
};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcome {
    Sent,
    Admitted,
    Rejected(Rejection),
    Executed(Receipt),
}

#[derive(Default)]
pub struct Client {
    credential: String,
    actor: Option<ActorId>,
    scenario: Option<String>,
    view: Option<View>,
    /// A delta did not match the held view. Further deltas are ignored until a baseline.
    awaiting_baseline: bool,
    requests: BTreeMap<u64, Outcome>,
    next_sequence: u64,
    refusals: Vec<Refusal>,
    bytes_received: usize,
    resyncs: u32,
}

impl Client {
    pub fn new(credential: impl Into<String>) -> Self {
        Self {
            credential: credential.into(),
            next_sequence: 1,
            ..Self::default()
        }
    }

    pub fn hello(&self) -> Vec<u8> {
        encode(&ToHost::Hello {
            credential: self.credential.clone(),
        })
    }

    pub fn actor(&self) -> Option<ActorId> {
        self.actor
    }

    pub fn scenario(&self) -> Option<&str> {
        self.scenario.as_deref()
    }

    pub fn view(&self) -> Option<&View> {
        self.view.as_ref()
    }

    pub fn outcome(&self, sequence: u64) -> Option<Outcome> {
        self.requests.get(&sequence).copied()
    }

    pub fn refusals(&self) -> &[Refusal] {
        &self.refusals
    }

    pub fn bytes_received(&self) -> usize {
        self.bytes_received
    }

    pub fn resyncs(&self) -> u32 {
        self.resyncs
    }

    /// Schedule for the tick after the newest view. Returns the sequence and frame.
    pub fn submit(&mut self, command: Command) -> (u64, Vec<u8>) {
        let tick = self.view.as_ref().map_or(Tick::ZERO, |v| v.tick);
        let execute_at = tick.next().expect("view tick below the limit");
        self.submit_at(command, execute_at)
    }

    pub fn submit_at(&mut self, command: Command, execute_at: Tick) -> (u64, Vec<u8>) {
        let sequence = self.next_sequence;
        self.next_sequence += 1;
        self.requests.insert(sequence, Outcome::Sent);
        let request = Request {
            sequence,
            execute_at,
            command,
        };
        (sequence, encode(&ToHost::Submit(request)))
    }

    /// Resend an exact earlier request, as a retrying client would.
    pub fn resend(&self, request: Request) -> Vec<u8> {
        encode(&ToHost::Submit(request))
    }

    fn resync(&self) -> Vec<u8> {
        encode(&ToHost::Resync {
            welcome: self.scenario.is_none(),
        })
    }

    /// Returns frames to send back, such as a resync request.
    pub fn receive(&mut self, frame: &[u8]) -> Vec<Vec<u8>> {
        self.bytes_received += frame.len();
        let Ok(message) = decode::<ToClient>(frame) else {
            return vec![self.resync()];
        };
        match message {
            ToClient::Welcome {
                actor,
                scenario,
                next_sequence,
            } => {
                self.actor = Some(actor);
                self.scenario = Some(scenario);
                // Never reuse a sequence this client has already sent.
                self.next_sequence = self.next_sequence.max(next_sequence);
            }
            ToClient::Refused(r) => self.refusals.push(r),
            ToClient::Admission { sequence, outcome } => {
                // A retried sequence is a duplicate of a request already admitted.
                let known = !matches!(self.requests.get(&sequence), None | Some(Outcome::Sent));
                if !(known && outcome == Err(Rejection::Duplicate)) {
                    self.requests.insert(
                        sequence,
                        match outcome {
                            Ok(()) => Outcome::Admitted,
                            Err(r) => Outcome::Rejected(r),
                        },
                    );
                }
            }
            ToClient::Receipt(receipt) => {
                self.requests
                    .insert(receipt.id.sequence, Outcome::Executed(receipt));
            }
            ToClient::Baseline(view) => {
                self.view = Some(view);
                self.awaiting_baseline = false;
            }
            ToClient::Delta(delta) => {
                if self.awaiting_baseline {
                    return Vec::new();
                }
                let applied = self.view.as_mut().map(|v| delta.apply(v));
                if !matches!(applied, Some(Ok(()))) {
                    self.awaiting_baseline = true;
                    self.resyncs += 1;
                    return vec![self.resync()];
                }
            }
        }
        Vec::new()
    }
}
