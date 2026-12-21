use std::process::Command;

#[test]
fn target_cannot_select_the_governor() {
    let run = |target| {
        Command::new(env!("CARGO_BIN_EXE_sandbox"))
            .args(["--permit-fee", target, "2000"])
            .output()
            .unwrap()
    };
    let allowed = run("1");
    assert!(allowed.status.success());
    let report = String::from_utf8(allowed.stdout).unwrap();
    assert!(report.contains("[Tick 0001] Fee remains 10000 until tick 41"));
    assert!(report.contains("[Tick 0041] Permit fee active: 2000"));
    assert!(report.contains("[Tick 0061] Nation 1 started housing"));
    assert!(report.contains("[Tick 0141] Nation 1 completed housing"));
    assert!(report.contains("buildings completed 1 | slots 3810 | unmet 190"));
    assert!(report.contains("Treasury 149997000 | administration 5000"));
    let refused = run("2");
    assert!(!refused.status.success());
    assert!(
        String::from_utf8(refused.stderr)
            .unwrap()
            .contains("Unauthorized")
    );
    assert!(
        !String::from_utf8(refused.stdout)
            .unwrap()
            .contains("Treasury paid")
    );
}

#[test]
fn sandbox_reports_simulated_time_and_selected_seed() {
    let run = Command::new(env!("CARGO_BIN_EXE_sandbox"))
        .arg("123")
        .output()
        .unwrap();
    assert!(run.status.success());
    let report = String::from_utf8(run.stdout).unwrap();
    for expected in [
        "World Seed: 123",
        "Nations: 4",
        "Map: 16000 x 16000 m, 16 m cells, 1000000 cells, 625 chunks",
        "245000/250000 cells buildable",
        "Developer waiting: BelowMargin",
        "buildings completed 0 | slots 3800 | unmet 200",
        "Tick Rate: 20 Hz",
        "[Tick 0200] Simulation completed",
        "Simulated Time: 10 seconds",
    ] {
        assert!(report.contains(expected), "{report}");
    }
}

#[test]
fn loads_scenario_from_disk_and_honors_seed_override() {
    let run = Command::new(env!("CARGO_BIN_EXE_sandbox"))
        .args([
            "--scenario",
            "../../content/scenarios/four_nations.toml",
            "7",
        ])
        .output()
        .unwrap();
    assert!(run.status.success());
    assert!(
        String::from_utf8(run.stdout)
            .unwrap()
            .contains("World Seed: 7")
    );
}

#[test]
fn invalid_arguments_fail_before_simulation_starts() {
    for args in [&["-1"][..], &["42", "43"], &["18446744073709551616"]] {
        let run = Command::new(env!("CARGO_BIN_EXE_sandbox"))
            .args(args)
            .output()
            .unwrap();
        assert!(!run.status.success());
        assert!(run.stdout.is_empty());
    }
}
