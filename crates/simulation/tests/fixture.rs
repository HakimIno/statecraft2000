use game_core::Tick;
use simulation::{Simulation, TICKS_PER_SECOND};

#[test]
fn initial_view_is_stable_after_stepping() {
    let mut session = Simulation::new(42);
    let initial = session.snapshot();
    assert_eq!(session.step().unwrap().get(), 1);
    assert_eq!(initial.tick(), Tick::ZERO);
    assert_eq!(initial.seed(), 42);
    let ids: Vec<_> = initial.nations().iter().map(|id| id.get()).collect();
    assert_eq!(ids, [1, 2, 3, 4]);
    assert_eq!(session.snapshot().nations(), initial.nations());
}

#[test]
fn repeated_runs_match_at_every_tick_for_ten_simulated_seconds() {
    assert_eq!(TICKS_PER_SECOND, 20);
    let mut first = Simulation::new(42);
    let mut replay = Simulation::new(42);
    for expected in 1..=200 {
        let completed = first.step().unwrap();
        assert_eq!(completed.get(), expected);
        assert_eq!(first.snapshot().tick(), completed);
        assert_eq!(replay.step().unwrap(), completed);
        assert_eq!(first.snapshot(), replay.snapshot());
    }
    assert_eq!(first.snapshot().tick().get(), 10 * TICKS_PER_SECOND);
}

#[test]
fn seed_is_session_local_and_independent_of_nation_ids() {
    let mut a = Simulation::new(0);
    let b = Simulation::new(u64::MAX);
    a.step().unwrap();
    assert_eq!(a.snapshot().seed(), 0);
    assert_eq!(b.snapshot().seed(), u64::MAX);
    assert_eq!(b.snapshot().tick(), Tick::ZERO);
    assert_eq!(a.snapshot().nations(), b.snapshot().nations());
}
