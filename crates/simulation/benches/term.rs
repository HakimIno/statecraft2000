//! The 20-year term with population dynamics, at release speed.
//! Nation 1 lowers its fee at tick 1. A consumer holds the previous snapshot.
use game_core::{
    Tick,
    calendar::TERM_END,
    commands::{ActorId, Command, Request},
};
use simulation::{POPULATION_INTERVAL, Simulation, TERM_SCENARIO};
use std::{hint::black_box, time::Instant};

fn run(sample: usize) {
    let mut sim = Simulation::from_toml(TERM_SCENARIO, None).unwrap();
    let snapshot = sim.snapshot();
    let home = snapshot.nations()[0];
    let governor = snapshot.nation(home).unwrap().governor.unwrap();
    let request = Request {
        sequence: 1,
        execute_at: Tick::ZERO.next().unwrap(),
        command: Command::SetPermitFee {
            nation: home,
            fee_minor: 2000,
        },
    };
    sim.submit(ActorId(governor), request).unwrap();
    let ticks = TERM_END.get() as usize;
    let (mut all, mut monthly) = (Vec::with_capacity(ticks), Vec::new());
    let start = Instant::now();
    for _ in 0..ticks {
        let previous = sim.snapshot();
        let step = Instant::now();
        let tick = sim.step().unwrap();
        let ns = step.elapsed().as_nanos();
        all.push(ns);
        if tick.is_due(POPULATION_INTERVAL) {
            monthly.push(ns);
        }
        black_box(previous);
    }
    let run_ms = start.elapsed().as_secs_f64() * 1000.0;
    let end = sim.snapshot();
    let n = end.nation(home).unwrap();
    assert!(
        n.buildings.len() > 10,
        "the lowered fee builds through the term"
    );
    let saved = sim.checkpoint().unwrap();
    let restore = Instant::now();
    let resumed = Simulation::from_checkpoint(TERM_SCENARIO, &saved).unwrap();
    let restore_ms = restore.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(resumed.snapshot(), end);
    all.sort_unstable();
    monthly.sort_unstable();
    let pct = |v: &[u128], p: usize| v[(v.len() - 1) * p / 100];
    println!(
        "sample={sample} run_ms={run_ms:.2} restore_ms={restore_ms:.2} step_p95_ns={} p99_ns={} max_ns={} misses={} monthly_p95_ns={} residents={} buildings={}",
        pct(&all, 95),
        pct(&all, 99),
        all.last().unwrap(),
        all.iter().filter(|&&ns| ns > 50_000_000).count(),
        pct(&monthly, 95),
        n.residents,
        n.buildings.len(),
    );
}

fn main() {
    println!("term ticks={} sample 0 is warm-up", TERM_END.get());
    for sample in 0..=3 {
        run(sample);
    }
}
