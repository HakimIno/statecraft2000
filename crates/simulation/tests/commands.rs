use game_core::{
    NationId, Tick,
    commands::{ActorId, Command, Fact, Rejection, Request},
};
use simulation::{COMMAND_WINDOW, DEFAULT_SCENARIO, Simulation};

fn actor(id: u32) -> ActorId {
    ActorId(id.try_into().unwrap())
}

fn nation(id: u32) -> NationId {
    NationId::new(id).unwrap()
}

fn tick(t: u64) -> Tick {
    Tick::ZERO.checked_add(t).unwrap()
}

fn change(sequence: u64, at: u64, target: u32, fee_minor: u64) -> Request {
    Request {
        sequence,
        execute_at: tick(at),
        command: Command::SetPermitFee {
            nation: nation(target),
            fee_minor,
        },
    }
}

fn advance(sim: &mut Simulation, to: u64) {
    while sim.snapshot().tick() < tick(to) {
        sim.step().unwrap();
    }
}

#[test]
fn admission_rejects_spoofing_stale_input_and_duplicate_sequences() {
    let mut sim = Simulation::new(42);
    let before = sim.snapshot();
    let home = actor(101);
    for (issuer, request, reason) in [
        (actor(999), change(1, 1, 1, 0), Rejection::Unauthorized),
        (home, change(1, 1, 2, 0), Rejection::Unauthorized),
        (home, change(1, 1, 99, 0), Rejection::Unauthorized),
        (home, change(0, 1, 1, 0), Rejection::InvalidSequence),
        (home, change(1, 0, 1, 0), Rejection::Expired),
        (
            home,
            change(1, COMMAND_WINDOW + 1, 1, 0),
            Rejection::TooFarAhead,
        ),
    ] {
        assert_eq!(sim.submit(issuer, request), Err(reason));
    }
    let id = sim.submit(home, change(1, COMMAND_WINDOW, 1, 0)).unwrap();
    assert_eq!(
        sim.submit(home, change(1, 1, 1, 50)),
        Err(Rejection::Duplicate)
    );
    assert_eq!(sim.snapshot(), before);
    advance(&mut sim, COMMAND_WINDOW - 1);
    assert!(sim.receipt(home, 1).is_none());
    assert!(sim.events().is_empty());
    sim.step().unwrap();
    assert_eq!(sim.receipt(home, 1).unwrap().id, id);
    assert!(sim.receipt(actor(102), 1).is_none());
    assert_eq!(
        sim.submit(home, change(1, COMMAND_WINDOW + 1, 1, 50)),
        Err(Rejection::Duplicate)
    );
    assert_eq!(
        sim.submit(home, change(2, COMMAND_WINDOW, 1, 50)),
        Err(Rejection::Expired)
    );
}

#[test]
fn payment_is_balanced_once_and_activation_precedes_commands() {
    let mut sim = Simulation::new(42);
    let before = sim.snapshot();
    let home = actor(101);
    let id = sim.submit(home, change(1, 1, 1, 2000)).unwrap();
    for (seq, at) in [(2, 40), (3, 41), (4, 140), (5, 141)] {
        sim.submit(home, change(seq, at, 1, 50000)).unwrap();
    }
    sim.step().unwrap();
    let scheduled = sim.snapshot();
    assert_eq!(sim.receipt(home, 1).unwrap().outcome, Ok(()));
    let n = scheduled.nation(nation(1)).unwrap();
    assert_eq!(
        (n.treasury_minor, n.administration_minor),
        (149995000, 5000)
    );
    let fee = n.permit_fee.unwrap();
    assert_eq!(fee.active_minor, 10000);
    assert_eq!(fee.pending.unwrap().effective_at, tick(41));
    assert_eq!(fee.next_change_at, tick(141));
    assert_eq!(sim.events().len(), 2);
    assert_eq!(
        sim.events()[0].fact,
        Fact::AdministrationPaid { amount_minor: 5000 }
    );
    assert_eq!(
        sim.events()[1].fact,
        Fact::PermitFeeScheduled {
            old_minor: 10000,
            new_minor: 2000,
            effective_at: tick(41)
        }
    );
    for (i, event) in sim.events().iter().enumerate() {
        assert_eq!(
            (event.tick, event.ordinal, event.request, event.nation),
            (tick(1), i as u64, id, nation(1))
        );
    }

    advance(&mut sim, 40);
    assert_eq!(
        sim.receipt(home, 2).unwrap().outcome,
        Err(Rejection::AlreadyPending)
    );
    assert_eq!(sim.snapshot().nation(nation(1)), Some(n));
    assert!(sim.events().is_empty());
    sim.step().unwrap();
    assert_eq!(sim.events().len(), 1);
    assert_eq!(sim.events()[0].request, id);
    assert_eq!(
        sim.events()[0].fact,
        Fact::PermitFeeActivated {
            old_minor: 10000,
            new_minor: 2000
        }
    );
    assert_eq!(
        sim.receipt(home, 3).unwrap().outcome,
        Err(Rejection::Cooldown)
    );
    let active = sim.snapshot();
    let current = active.nation(nation(1)).unwrap();
    assert_eq!(current.permit_fee.unwrap().active_minor, 2000);
    assert!(current.permit_fee.unwrap().pending.is_none());
    assert_eq!(current.treasury_minor, n.treasury_minor);
    advance(&mut sim, 140);
    assert_eq!(
        sim.receipt(home, 4).unwrap().outcome,
        Err(Rejection::Cooldown)
    );
    sim.step().unwrap();
    assert_eq!(sim.receipt(home, 5).unwrap().outcome, Ok(()));
    advance(&mut sim, 181);
    let after = sim.snapshot();
    let last = after.nation(nation(1)).unwrap();
    assert_eq!(last.permit_fee.unwrap().active_minor, 50000);
    assert_eq!(last.administration_minor, 10000);
    // The developer paid the active fee before the second rate took effect.
    assert_eq!(
        last.treasury_minor + last.administration_minor,
        150000000 + 2000
    );
    assert_eq!(last.developer_minor, 5000000 - 2000 - 24000 - 8000);
    assert_eq!(before.nation(nation(1)).unwrap().treasury_minor, 150000000);
    assert!(std::ptr::eq(before.map(), after.map()));
    for &other in &before.nations()[1..] {
        assert_eq!(after.nation(other), before.nation(other));
    }
}

#[test]
fn batch_order_is_actor_then_sequence_even_when_submitted_in_reverse() {
    let requests = [
        (actor(101), change(1, 2, 1, 0)),
        (actor(101), change(2, 2, 1, 2000)),
        (actor(102), change(1, 2, 2, 3000)),
    ];
    let mut a = Simulation::new(42);
    let mut b = Simulation::new(42);
    for (issuer, request) in requests {
        a.submit(issuer, request).unwrap();
    }
    for (issuer, request) in requests.into_iter().rev() {
        b.submit(issuer, request).unwrap();
    }
    for t in 1..=42 {
        a.step().unwrap();
        b.step().unwrap();
        assert_eq!(a.snapshot(), b.snapshot());
        assert_eq!(a.events(), b.events());
        if t == 2 {
            assert_eq!(a.events().len(), 4);
            assert_eq!(a.events()[0].request.actor, actor(101));
            assert_eq!(a.events()[2].request.actor, actor(102));
            assert_eq!(a.events()[2].ordinal, 2);
        }
    }
    assert_eq!(
        a.receipt(actor(101), 2).unwrap().outcome,
        Err(Rejection::AlreadyPending)
    );
    assert_eq!(
        a.snapshot()
            .nation(nation(1))
            .unwrap()
            .permit_fee
            .unwrap()
            .active_minor,
        0
    );
    for (issuer, request) in requests {
        assert_eq!(
            a.receipt(issuer, request.sequence),
            b.receipt(issuer, request.sequence)
        );
    }
}

#[test]
fn failed_execution_preserves_state_and_exact_funds_are_sufficient() {
    for (cash, fee, expected) in [
        (4999, 0, Err(Rejection::InsufficientFunds)),
        (5000, 50001, Err(Rejection::FeeOutOfRange)),
        (5000, 10000, Err(Rejection::Unchanged)),
        (5000, 0, Ok(())),
    ] {
        let text = DEFAULT_SCENARIO.replace(
            "treasury_minor = 150000000",
            &format!("treasury_minor = {cash}"),
        );
        let mut sim = Simulation::from_toml(&text, None).unwrap();
        let before = sim.snapshot();
        sim.submit(actor(101), change(1, 1, 1, fee)).unwrap();
        sim.step().unwrap();
        assert_eq!(sim.receipt(actor(101), 1).unwrap().outcome, expected);
        let after = sim.snapshot();
        if expected.is_err() {
            assert!(sim.events().is_empty());
            assert_eq!(after.nation(nation(1)), before.nation(nation(1)));
            assert_eq!(
                sim.submit(actor(101), change(1, 2, 1, 1)),
                Err(Rejection::Duplicate)
            );
        } else {
            assert_eq!(after.nation(nation(1)).unwrap().treasury_minor, 0);
        }
    }
}

#[test]
fn grant_and_policy_validation_is_fail_closed() {
    for (from, to) in [
        ("governor = 102", "governor = 101"),
        ("governor = 101", "governor = 0"),
        ("governor = 101", ""),
        ("delay_ticks = 40", "delay_ticks = 0"),
        ("cooldown_ticks = 100", "cooldown_ticks = 0"),
        ("administration_minor = 5000", "administration_minor = 0"),
        ("max_minor = 50000", "max_minor = 500"),
    ] {
        assert!(
            Simulation::from_toml(&DEFAULT_SCENARIO.replace(from, to), None).is_err(),
            "{from}"
        );
    }
    let (prefix, rest) = DEFAULT_SCENARIO.split_once("[permit_fee]").unwrap();
    let (_, suffix) = rest.split_once("[material]").unwrap();
    let original = format!("{prefix}[material]{suffix}")
        .lines()
        .filter(|line| !line.starts_with("governor"))
        .collect::<Vec<_>>()
        .join("\n");
    let mut sim = Simulation::from_toml(&original, None).unwrap();
    assert_eq!(
        sim.submit(actor(101), change(1, 1, 1, 0)),
        Err(Rejection::Unauthorized)
    );
}
