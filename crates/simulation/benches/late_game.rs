//! Exercise normal admission, funding and construction. No world editing hooks.
use simulation::{DEFAULT_SCENARIO, Simulation};
use std::{fmt::Write, hint::black_box, time::Instant};

const SITES: usize = 1024;
const TICKS: usize = SITES * 20 + 1000;

fn city(origin: usize, spacing: usize) -> String {
    let mut input = String::new();
    let mut nation = 0;
    for line in DEFAULT_SCENARIO.lines() {
        match line.split_once(" = ").map(|(key, _)| key) {
            Some("sites") => {
                input.push_str("sites = [");
                for i in (0..SITES).rev() {
                    let x = nation % 2 * origin + (i % 32) * spacing;
                    let z = nation / 2 * origin + (i / 32) * spacing;
                    write!(input, "{{cell=[{x},{z}],risk_minor=1000}},").unwrap();
                }
                input.push_str("]\n");
                nation += 1;
            }
            Some("initial_minor") => input.push_str("initial_minor = 2000\n"),
            Some("duration_ticks") => input.push_str("duration_ticks = 1\n"),
            Some("cooldown_ticks") if line.ends_with("= 80") => {
                input.push_str("cooldown_ticks = 1\n")
            }
            Some("residents") => input.push_str("residents = 60000\n"),
            Some("households") => input.push_str("households = 20000\n"),
            Some("developer_minor") => input.push_str("developer_minor = 50000000\n"),
            Some("stock") => {
                input.push_str("stock = {material='construction_material', units=20000}\n")
            }
            _ => writeln!(input, "{line}").unwrap(),
        }
    }
    assert_eq!(nation, 4);
    // Opening towns move to a strip that neither site grid uses, so the
    // workload and site count match the Phase 6.5 measurements.
    for (from, to) in [
        ([60, 80, 100, 120], [440, 0, 490, 40]),
        ([560, 80, 600, 120], [940, 0, 990, 40]),
        ([60, 580, 100, 620], [440, 500, 490, 540]),
        ([560, 580, 600, 620], [940, 500, 990, 540]),
    ] {
        let district =
            |[x0, z0, x1, z1]: [u32; 4]| format!("min = [{x0}, {z0}]\nend = [{x1}, {z1}]");
        assert!(input.contains(&district(from)));
        input = input.replace(&district(from), &district(to));
    }
    input
}

fn run(input: &str, sample: usize, origin: u32) {
    let mut sim = Simulation::from_toml(input, Some(42)).unwrap();
    let mut ticks = Vec::with_capacity(TICKS);
    let mut decisions = Vec::new();
    let mut completions = Vec::new();
    let start = Instant::now();
    for t in 1..=TICKS {
        // A consumer holds the previous view through a write.
        let previous = sim.snapshot();
        let step = Instant::now();
        sim.step().unwrap();
        let ns = step.elapsed().as_nanos();
        ticks.push(ns);
        if t > SITES * 10 {
            if t % 20 == 0 {
                decisions.push(ns);
            }
            if t % 20 == 2 && t <= SITES * 20 + 2 {
                completions.push(ns);
            }
        }
        black_box(previous);
    }
    let elapsed = start.elapsed();
    let view = sim.snapshot();
    for &id in view.nations() {
        let n = view.nation(id).unwrap();
        assert_eq!(n.buildings.len(), SITES);
        assert_eq!(n.developer_minor, 50000000 - SITES as u64 * 34000);
        assert_eq!(n.stock.units, 20000 - SITES as u32 * 16);
        assert_eq!(
            n.buildings[0].cell.coordinates(),
            ((id.get() - 1) % 2 * origin, (id.get() - 1) / 2 * origin)
        );
    }
    let begin = Instant::now();
    for _ in 0..10000 {
        black_box(sim.snapshot());
    }
    let snapshot_ns = begin.elapsed().as_nanos() / 10000;
    let saved = sim.checkpoint().unwrap();
    let begin = Instant::now();
    let restored = Simulation::from_checkpoint(input, &saved).unwrap();
    let restore = begin.elapsed();
    assert_eq!(restored.checkpoint().unwrap(), saved);
    ticks.sort_unstable();
    decisions.sort_unstable();
    completions.sort_unstable();
    println!(
        "sample={sample} run_ms={:.2} restore_ms={:.2} snapshot_ns={snapshot_ns} step_p95_ns={} p99_ns={} max_ns={} misses={} late_decision_p95_ns={} late_completion_p95_ns={}",
        elapsed.as_secs_f64() * 1000.,
        restore.as_secs_f64() * 1000.,
        ticks[ticks.len() * 95 / 100],
        ticks[ticks.len() * 99 / 100],
        ticks.last().unwrap(),
        ticks.iter().filter(|&&ns| ns > 50_000_000).count(),
        decisions[decisions.len() * 95 / 100],
        completions[completions.len() * 95 / 100]
    );
}

fn main() {
    // Force every completion in a nation to write the same shared chunk.
    let dense = std::env::args().any(|arg| arg == "--dense");
    let (origin, spacing) = if dense { (520, 1) } else { (500, 14) };
    let input = city(origin, spacing);
    println!(
        "seed=42 nations=4 sites_per_nation={SITES} ticks={TICKS} dense={dense} sample 0 is warm-up"
    );
    for sample in 0..=3 {
        run(&input, sample, origin as u32);
    }
}
