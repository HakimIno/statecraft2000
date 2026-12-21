use game_core::{
    NationId, Tick,
    commands::{ActorId, Command, Rejection, Request},
};
use simulation::{Checkpoint, DEFAULT_SCENARIO, Simulation};
use std::{fs, process::Command as Process};

fn governor() -> ActorId {
    ActorId(101.try_into().unwrap())
}

fn fee(seq: u64, at: u64, amount: u64) -> Request {
    Request {
        sequence: seq,
        execute_at: Tick::ZERO.checked_add(at).unwrap(),
        command: Command::SetPermitFee {
            nation: NationId::new(1).unwrap(),
            fee_minor: amount,
        },
    }
}

#[test]
fn disk_round_trip_keeps_pending_inputs_receipts_and_future_building_ids() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("session.sc2k");
    let mut control = Simulation::new(u64::MAX);
    let mut resumed = Simulation::new(u64::MAX);
    for sim in [&mut control, &mut resumed] {
        sim.submit(governor(), fee(2, 2, 4000)).unwrap();
        sim.submit(governor(), fee(1, 1, 2000)).unwrap();
    }
    let developer = ActorId(201.try_into().unwrap());
    for t in 0..=400 {
        if t == 50 {
            // Admitted well after tick zero, still pending at the mid-build save.
            for sim in [&mut control, &mut resumed] {
                sim.submit(governor(), fee(3, 150, 1000)).unwrap();
            }
        }
        if [0, 1, 2, 40, 41, 60, 61, 100, 140, 141, 150, 220, 301].contains(&t) {
            persistence::save(&file, &resumed.checkpoint().unwrap()).unwrap();
            let decoded: Checkpoint = persistence::load(&file).unwrap();
            assert_eq!(decoded.tick().get(), t);
            resumed = Simulation::new(99);
            resumed.restore(&decoded).unwrap();
            assert_eq!(resumed.checkpoint().unwrap(), control.checkpoint().unwrap());
            assert_eq!(
                resumed.submit(governor(), fee(2, t + 1, 0)),
                Err(Rejection::Duplicate)
            );
        }
        assert_eq!(resumed.events(), control.events(), "events at {t}");
        assert_eq!(resumed.snapshot(), control.snapshot(), "snapshot at {t}");
        for sequence in 1..=3 {
            assert_eq!(
                resumed.receipt(governor(), sequence),
                control.receipt(governor(), sequence)
            );
        }
        for sequence in [60, 220] {
            assert_eq!(
                resumed.receipt(developer, sequence),
                control.receipt(developer, sequence)
            );
        }
        if t < 400 {
            resumed.step().unwrap();
            control.step().unwrap();
        }
    }
    assert_eq!(
        resumed.receipt(governor(), 2).unwrap().outcome,
        Err(Rejection::AlreadyPending)
    );
    assert_eq!(resumed.next_sequence(governor()), Some(4));
    let view = resumed.snapshot();
    let buildings = &view.nation(view.nations()[0]).unwrap().buildings;
    assert_eq!(buildings.len(), 2);
    assert_eq!(buildings[1].id.sequence, 220);
    assert_eq!(view.seed(), u64::MAX);
}

#[test]
fn cli_resume_matches_an_uninterrupted_run_and_allows_a_new_request() {
    let dir = tempfile::tempdir().unwrap();
    let run = |args: &[&str]| {
        Process::new(env!("CARGO_BIN_EXE_sandbox"))
            .current_dir(dir.path())
            .args(args)
            .output()
            .unwrap()
    };
    let first = run(&[
        "--permit-fee",
        "1",
        "2000",
        "--ticks",
        "100",
        "--save",
        "split.sc2k",
    ]);
    assert!(first.status.success(), "{:?}", first.stderr);
    let resumed = run(&[
        "--load",
        "split.sc2k",
        "--ticks",
        "100",
        "--save",
        "split.sc2k",
    ]);
    assert!(resumed.status.success(), "{:?}", resumed.stderr);
    let report = String::from_utf8(resumed.stdout).unwrap();
    assert!(report.contains("[Tick 0100] World restored"));
    assert!(report.contains("construction 39/80 ticks"));
    assert!(!report.contains("Treasury paid"));
    assert_eq!(report.matches("completed housing").count(), 1);
    assert!(report.contains("[Tick 0141]"));
    assert!(
        run(&["--permit-fee", "1", "2000", "--save", "full.sc2k"])
            .status
            .success()
    );
    let read = |name: &str| fs::read(dir.path().join(name)).unwrap();
    assert_eq!(read("split.sc2k"), read("full.sc2k"));
    let followup = run(&[
        "--load",
        "split.sc2k",
        "--permit-fee",
        "1",
        "9000",
        "--ticks",
        "41",
    ]);
    assert!(followup.status.success());
    assert!(
        String::from_utf8(followup.stdout)
            .unwrap()
            .contains("[Tick 0241] Permit fee active: 9000")
    );
    assert!(!run(&["9", "--load", "split.sc2k"]).status.success());
}

#[test]
fn custom_content_must_match_exactly() {
    let input = DEFAULT_SCENARIO.replace("duration_ticks = 80", "duration_ticks = 99");
    let sim = Simulation::from_toml(&input, None).unwrap();
    let saved = sim.checkpoint().unwrap();
    assert!(Simulation::from_checkpoint(DEFAULT_SCENARIO, &saved).is_err());
    assert_eq!(
        Simulation::from_checkpoint(&input, &saved)
            .unwrap()
            .snapshot(),
        sim.snapshot()
    );
}
