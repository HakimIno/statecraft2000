//! Authoritative host for remote clients. It binds each connection to an actor
//! from a host-side credential, forwards requests through `Simulation::submit`,
//! routes receipts only to their issuer and sends each client its own view.
use game_core::{Tick, commands::ActorId, view::View};
use network::{Client, Delta, Refusal, ToClient, ToHost, decode, encode, loopback::Link};
use simulation::{Simulation, Snapshot, TickOverflow};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ConnectionId(usize);

#[derive(Default)]
struct Connection {
    actor: Option<ActorId>,
    /// The last view sent. Deltas are computed against it.
    sent: Option<View>,
    /// Admitted sequences still waiting for execution.
    pending: BTreeSet<u64>,
    outbox: Vec<Vec<u8>>,
}

pub struct Host {
    session: Simulation,
    scenario: String,
    credentials: BTreeMap<String, ActorId>,
    connections: Vec<Connection>,
}

impl Host {
    pub fn new(
        session: Simulation,
        scenario: impl Into<String>,
        credentials: BTreeMap<String, ActorId>,
    ) -> Self {
        Self {
            session,
            scenario: scenario.into(),
            credentials,
            connections: Vec::new(),
        }
    }

    pub fn connect(&mut self) -> ConnectionId {
        self.connections.push(Connection::default());
        ConnectionId(self.connections.len() - 1)
    }

    pub fn snapshot(&self) -> Snapshot {
        self.session.snapshot()
    }

    pub fn tick(&self) -> Tick {
        self.session.snapshot().tick()
    }

    /// Frames queued for one connection since the last call.
    pub fn outgoing(&mut self, id: ConnectionId) -> Vec<Vec<u8>> {
        std::mem::take(&mut self.connections[id.0].outbox)
    }

    /// Handle one frame now. Admission is immediate; execution waits for its tick.
    pub fn receive(&mut self, id: ConnectionId, frame: &[u8]) {
        let actor = self.connections[id.0].actor;
        let reply = match (decode::<ToHost>(frame), actor) {
            (Err(_), _) => Some(ToClient::Refused(Refusal::Malformed)),
            (Ok(ToHost::Hello { .. }), Some(_)) => {
                Some(ToClient::Refused(Refusal::AlreadyIdentified))
            }
            (Ok(ToHost::Hello { credential }), None) => match self.credentials.get(&credential) {
                None => Some(ToClient::Refused(Refusal::UnknownCredential)),
                Some(&actor) => {
                    self.connections[id.0].actor = Some(actor);
                    self.send(
                        id,
                        &ToClient::Welcome {
                            actor,
                            scenario: self.scenario.clone(),
                        },
                    );
                    self.send_baseline(id);
                    None
                }
            },
            (Ok(_), None) => Some(ToClient::Refused(Refusal::NotIdentified)),
            (Ok(ToHost::Resync { welcome }), Some(actor)) => {
                if welcome {
                    self.send(
                        id,
                        &ToClient::Welcome {
                            actor,
                            scenario: self.scenario.clone(),
                        },
                    );
                }
                self.send_baseline(id);
                None
            }
            (Ok(ToHost::Submit(request)), Some(actor)) => {
                let outcome = self.session.submit(actor, request).map(|_| ());
                if outcome.is_ok() {
                    self.connections[id.0].pending.insert(request.sequence);
                }
                Some(ToClient::Admission {
                    sequence: request.sequence,
                    outcome,
                })
            }
        };
        if let Some(reply) = reply {
            self.send(id, &reply);
        }
    }

    /// Advance one tick, then send receipts and each client's view changes.
    pub fn step(&mut self) -> Result<Tick, TickOverflow> {
        let tick = self.session.step()?;
        let snapshot = self.session.snapshot();
        for i in 0..self.connections.len() {
            let Some(actor) = self.connections[i].actor else {
                continue;
            };
            let pending = std::mem::take(&mut self.connections[i].pending);
            for sequence in pending {
                match self.session.receipt(actor, sequence) {
                    Some(receipt) => self.send(ConnectionId(i), &ToClient::Receipt(receipt)),
                    None => {
                        self.connections[i].pending.insert(sequence);
                    }
                }
            }
            let view = snapshot.view_for(Some(actor));
            let delta = self.connections[i]
                .sent
                .as_ref()
                .map(|sent| Delta::between(sent, &view));
            match delta {
                Some(delta) => {
                    self.send(ConnectionId(i), &ToClient::Delta(delta));
                    self.connections[i].sent = Some(view);
                }
                None => self.send_baseline(ConnectionId(i)),
            }
        }
        Ok(tick)
    }

    fn send_baseline(&mut self, id: ConnectionId) {
        let actor = self.connections[id.0].actor;
        let view = self.session.snapshot().view_for(actor);
        self.send(id, &ToClient::Baseline(view.clone()));
        self.connections[id.0].sent = Some(view);
    }

    fn send(&mut self, id: ConnectionId, message: &ToClient) {
        self.connections[id.0].outbox.push(encode(message));
    }
}

/// One credential per governor, named after the nation: `nation-1` and so on.
pub fn governor_credentials(snapshot: &Snapshot) -> BTreeMap<String, ActorId> {
    snapshot
        .nations()
        .iter()
        .filter_map(|&id| {
            let governor = snapshot.nation(id)?.governor?;
            Some((format!("nation-{}", id.get()), ActorId(governor)))
        })
        .collect()
}

/// A remote client joined to a host over an in-process link.
pub struct Remote {
    pub id: ConnectionId,
    pub client: Client,
    pub link: Link,
}

impl Remote {
    /// Connect and queue the hello frame. Call `pump` to deliver it.
    pub fn join(host: &mut Host, credential: &str) -> Self {
        let mut remote = Self {
            id: host.connect(),
            client: Client::new(credential),
            link: Link::default(),
        };
        remote.link.send_to_host(remote.client.hello());
        remote
    }
}

/// Move frames both ways until every queue is empty.
pub fn pump(host: &mut Host, remotes: &mut [Remote]) {
    loop {
        let mut moved = false;
        for r in remotes.iter_mut() {
            for frame in host.outgoing(r.id) {
                r.link.send_to_client(frame);
            }
            let inbound: Vec<_> = r.link.client_inbox().collect();
            for frame in inbound {
                moved = true;
                for reply in r.client.receive(&frame) {
                    r.link.send_to_host(reply);
                }
            }
            let outbound: Vec<_> = r.link.host_inbox().collect();
            for frame in outbound {
                moved = true;
                host.receive(r.id, &frame);
            }
        }
        if !moved {
            return;
        }
    }
}
