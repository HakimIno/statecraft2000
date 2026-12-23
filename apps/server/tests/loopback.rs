//! One host and two loopback governors through the existing command path.
use game_core::{
    NationId, Tick,
    commands::{ActorId, Command, Rejection, Request},
};
use network::{Outcome, Refusal, encode};
use server::{Host, Remote, governor_credentials, pump};
use simulation::{DEFAULT_SCENARIO, GRID_SCENARIO, Simulation, TERM_SCENARIO};

fn nation(id: u32) -> NationId {
    NationId::new(id).unwrap()
}

fn tick(n: u64) -> Tick {
    Tick::ZERO.checked_add(n).unwrap()
}

fn fee(nation_id: u32, fee_minor: u64) -> Command {
    Command::SetPermitFee {
        nation: nation(nation_id),
        fee_minor,
    }
}

struct Net {
    host: Host,
    remotes: Vec<Remote>,
}

impl Net {
    fn new(credentials: &[&str]) -> Self {
        Self::with(DEFAULT_SCENARIO, credentials)
    }

    fn with(scenario: &str, credentials: &[&str]) -> Self {
        let session = Simulation::from_toml(scenario, None).unwrap();
        let grants = governor_credentials(&session.snapshot());
        let mut host = Host::new(session, scenario, grants);
        let remotes = credentials
            .iter()
            .map(|c| Remote::join(&mut host, c))
            .collect();
        let mut net = Self { host, remotes };
        net.pump();
        net
    }

    fn pump(&mut self) {
        pump(&mut self.host, &mut self.remotes);
    }

    fn submit(&mut self, who: usize, command: Command) -> u64 {
        let (sequence, frame) = self.remotes[who].client.submit(command);
        self.remotes[who].link.send_to_host(frame);
        self.pump();
        sequence
    }

    fn run_to(&mut self, target: u64) {
        while self.host.tick().get() < target {
            self.host.step().unwrap();
            self.pump();
        }
    }

    fn outcome(&self, who: usize, sequence: u64) -> Outcome {
        self.remotes[who].client.outcome(sequence).unwrap()
    }

    fn view_matches_host(&self, who: usize) -> bool {
        let client = &self.remotes[who].client;
        client.view() == Some(&self.host.snapshot().view_for(client.actor()))
    }
}

#[test]
fn remote_governors_match_local_hosting_and_cannot_cross_nations() {
    let mut net = Net::new(&["nation-1", "nation-2"]);
    assert_eq!(
        net.remotes[0].client.actor(),
        Some(ActorId(101.try_into().unwrap()))
    );
    assert_eq!(net.remotes[0].client.scenario(), Some(DEFAULT_SCENARIO));
    let own = net.submit(0, fee(1, 2000));
    let foreign = net.submit(0, fee(2, 2000));
    let other = net.submit(1, fee(2, 3000));
    assert_eq!(net.outcome(0, own), Outcome::Admitted);
    assert_eq!(
        net.outcome(0, foreign),
        Outcome::Rejected(Rejection::Unauthorized)
    );
    net.run_to(141);
    assert!(
        matches!(net.outcome(0, own), Outcome::Executed(r) if r.outcome.is_ok() && r.tick == tick(1))
    );
    assert!(matches!(net.outcome(1, other), Outcome::Executed(r) if r.outcome.is_ok()));

    // The same admitted requests hosted locally give the same session.
    let mut local = Simulation::new(42);
    for (actor, sequence, command) in [(101, own, fee(1, 2000)), (102, other, fee(2, 3000))] {
        let request = Request {
            sequence,
            execute_at: tick(1),
            command,
        };
        local
            .submit(ActorId(actor.try_into().unwrap()), request)
            .unwrap();
    }
    for _ in 0..141 {
        local.step().unwrap();
    }
    assert_eq!(local.snapshot(), net.host.snapshot());
    let home = &net.remotes[0].client.view().unwrap().nations[0];
    assert_eq!((home.housing_slots, home.buildings), (3810, 1));
    assert!(net.view_matches_host(0) && net.view_matches_host(1));
}

#[test]
fn private_accounts_and_receipts_reach_only_their_governor() {
    let mut net = Net::new(&["nation-1", "nation-2"]);
    let sequence = net.submit(0, fee(1, 2000));
    net.run_to(5);
    for (who, own) in [(0, 0), (1, 1)] {
        let view = net.remotes[who].client.view().unwrap();
        for (i, n) in view.nations.iter().enumerate() {
            assert_eq!(n.private.is_some(), i == own, "client {who} nation {i}");
        }
    }
    assert!(net.remotes[1].client.outcome(sequence).is_none());
    assert!(matches!(net.outcome(0, sequence), Outcome::Executed(_)));
}

#[test]
fn identity_comes_from_the_host_credential_only() {
    let mut net = Net::new(&["nation-1", "forged"]);
    let forged = &net.remotes[1];
    assert_eq!(forged.client.actor(), None);
    assert_eq!(forged.client.refusals(), [Refusal::UnknownCredential]);
    assert!(forged.client.view().is_none());

    // Requests before identification are refused, not queued.
    let (_, frame) = net.remotes[1].client.submit(fee(2, 2000));
    net.remotes[1].link.send_to_host(frame);
    let hello = net.remotes[0].client.hello();
    net.remotes[0].link.send_to_host(hello);
    net.remotes[1].link.send_to_host(b"not a frame".to_vec());
    net.pump();
    assert_eq!(
        net.remotes[1].client.refusals(),
        [
            Refusal::UnknownCredential,
            Refusal::NotIdentified,
            Refusal::Malformed
        ]
    );
    assert_eq!(
        net.remotes[0].client.refusals(),
        [Refusal::AlreadyIdentified]
    );
    net.run_to(2);
    let snapshot = net.host.snapshot();
    assert_eq!(snapshot.nation(nation(2)).unwrap().administration_minor, 0);
}

#[test]
fn duplicate_and_late_requests_are_rejected_without_reapplying() {
    let mut net = Net::new(&["nation-1"]);
    let (sequence, frame) = net.remotes[0].client.submit(fee(1, 2000));
    net.remotes[0].link.send_to_host(frame.clone());
    net.remotes[0].link.send_to_host(frame);
    net.pump();
    assert_eq!(
        net.outcome(0, sequence),
        Outcome::Admitted,
        "retry keeps the original"
    );
    net.run_to(3);
    let n = net.host.snapshot();
    assert_eq!(
        n.nation(nation(1)).unwrap().administration_minor,
        5000,
        "charged once"
    );

    let (late, frame) = net.remotes[0].client.submit_at(fee(1, 3000), tick(3));
    net.remotes[0].link.send_to_host(frame);
    let request = Request {
        sequence: 99,
        execute_at: tick(3 + 201),
        command: fee(1, 3000),
    };
    net.remotes[0]
        .link
        .send_to_host(encode(&network::ToHost::Submit(request)));
    net.pump();
    assert_eq!(net.outcome(0, late), Outcome::Rejected(Rejection::Expired));
    assert_eq!(
        net.outcome(0, 99),
        Outcome::Rejected(Rejection::TooFarAhead)
    );
}

#[test]
fn lost_baseline_and_stale_views_resynchronize() {
    let mut net = Net::new(&[]);
    let mut late = Remote::join(&mut net.host, "nation-2");
    // The welcome and baseline are lost in flight.
    net.host
        .receive(late.id, &late.link.host_inbox().next().unwrap());
    assert_eq!(net.host.outgoing(late.id).len(), 2);
    net.remotes.push(late);
    net.run_to(3);
    let remote = &net.remotes[0].client;
    assert_eq!(
        remote.resyncs(),
        1,
        "first delta without a baseline asks again"
    );
    assert_eq!(remote.scenario(), Some(DEFAULT_SCENARIO), "welcome resent");
    assert!(net.view_matches_host(0));

    // A stalled client misses many deltas and recovers on the next one.
    net.run_to(40);
    for _ in 0..30 {
        net.host.step().unwrap();
        net.host.outgoing(net.remotes[0].id);
    }
    assert_eq!(net.remotes[0].client.view().unwrap().tick, tick(40));
    net.run_to(80);
    assert_eq!(net.remotes[0].client.resyncs(), 2);
    assert!(net.view_matches_host(0));
}

#[test]
fn deltas_stay_small_after_the_baseline() {
    let mut net = Net::new(&["nation-1"]);
    let joined = net.remotes[0].link.bytes_to_client();
    net.submit(0, fee(1, 2000));
    net.run_to(200);
    let link = &net.remotes[0].link;
    let per_tick = (link.bytes_to_client() - joined) / 200;
    assert!(joined < 8 * 1024, "welcome and baseline: {joined} bytes");
    assert!(per_tick < 200, "average change message: {per_tick} bytes");
    assert!(net.view_matches_host(0));
}

#[test]
fn a_remote_road_and_what_it_pulls_down_reach_every_view() {
    use game_core::{
        grid::{Cell, CellUse},
        lots::Lots,
        net::middle,
        road::{Course, RoadKind},
    };
    let mut net = Net::with(GRID_SCENARIO, &["nation-1", "nation-2"]);
    assert_eq!(net.remotes[1].client.view().unwrap().land, []);
    let road = |a: (u32, u32), b: (u32, u32)| {
        let [a, b] = [a, b].map(|(x, z)| middle(Cell::new(x, z).unwrap()));
        Command::BuildRoad {
            nation: nation(1),
            course: Course::straight(a, b).unwrap(),
            kind: RoadKind::Street,
        }
    };
    let road_ahead = road((70, 119), (70, 124));
    let sequence = net.submit(0, road_ahead);
    net.run_to(3);
    assert!(matches!(net.outcome(0, sequence), Outcome::Executed(r) if r.outcome.is_ok()));
    for who in 0..2 {
        assert!(net.view_matches_host(who));
        let land = &net.remotes[who].client.view().unwrap().land;
        assert_eq!(land.len(), 5);
        let street = CellUse::Road(RoadKind::Street);
        assert!(land.iter().all(|r| r.runs[0].kind == street));
        // The road, and the two parts of the one that it left.
        let view = net.remotes[who].client.view().unwrap();
        assert_eq!((view.roads.len(), view.roads_gone.len()), (3, 1));
        assert!(view.lots.len() >= 8);
    }
    // Through a block of homes.
    let sequence = net.submit(0, road((64, 82), (69, 86)));
    net.run_to(5);
    assert!(matches!(net.outcome(0, sequence), Outcome::Executed(r) if r.outcome.is_ok()));
    for who in 0..2 {
        assert!(net.view_matches_host(who));
        assert!(!net.remotes[who].client.view().unwrap().cleared.is_empty());
    }
    // A governor cannot plan another nation's land.
    let foreign = Command::SetZone {
        nation: nation(1),
        lots: Lots::of([Cell::new(70, 130).unwrap()]).unwrap(),
        zone: game_core::commands::Zone::Commercial,
    };
    let refused = net.submit(1, foreign);
    assert_eq!(
        net.outcome(1, refused),
        Outcome::Rejected(Rejection::Unauthorized)
    );
}

#[test]
fn a_claimed_seat_stops_its_ai_and_the_other_seats_keep_deciding() {
    let session = Simulation::from_toml(TERM_SCENARIO, None).unwrap();
    let grants = governor_credentials(&session.snapshot());
    let host = Host::with_ai(session, TERM_SCENARIO, grants);
    assert_eq!(host.ai_seats(), [1, 2, 3, 4].map(nation));
    let mut net = Net {
        host,
        remotes: Vec::new(),
    };
    net.remotes.push(Remote::join(&mut net.host, "nation-2"));
    net.pump();
    assert_eq!(net.host.ai_seats(), [1, 3, 4].map(nation));
    net.run_to(3_601);
    let s = net.host.snapshot();
    let active = |id: u32| {
        s.nation(nation(id))
            .unwrap()
            .permit_fee
            .unwrap()
            .active_minor
    };
    assert_eq!(active(2), 10_000, "the claimed seat made no decision");
    assert!([1, 3, 4].iter().all(|&id| active(id) != 10_000));
    assert!(net.view_matches_host(0));

    // A late claim numbers after the requests its AI governor already made.
    net.remotes.push(Remote::join(&mut net.host, "nation-3"));
    net.pump();
    assert_eq!(net.host.ai_seats(), [1, 4].map(nation));
    let sequence = net.submit(1, fee(3, 4_000));
    assert!(sequence > 1, "the AI used the first sequences");
    assert_eq!(net.outcome(1, sequence), Outcome::Admitted);
    net.run_to(3_603);
    assert!(matches!(net.outcome(1, sequence), Outcome::Executed(_)));
}
