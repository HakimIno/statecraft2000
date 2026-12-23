//! Yearly report of a term with every nation AI governed.
//! `cargo run --release -p ai --example ai_term [SEED] [grown]`
//! `grown` starts from the ready towns of the older term.
use ai::Driver;
use game_core::calendar::{Date, TERM_END};
use simulation::{NEW_CITY_SCENARIO, Simulation, TERM_SCENARIO};

fn main() {
    let grown = std::env::args().any(|a| a == "grown");
    let seed = std::env::args().skip(1).find_map(|a| a.parse().ok());
    let scenario = if grown {
        TERM_SCENARIO
    } else {
        NEW_CITY_SCENARIO
    };
    let mut sim = Simulation::from_toml(scenario, seed).expect("bundled scenario");
    let mut driver = Driver::all(&sim);
    println!(
        "date        nation residents unmet avail buildings firms clinics cover   treasury     debt crisis ended tax‰ fee   price"
    );
    let mut printed = 0;
    let mut scored = 2000;
    // Wall time is measured for the report only; it never reaches a decision.
    let (mut worst, started) = (std::time::Duration::ZERO, std::time::Instant::now());
    loop {
        let s = sim.snapshot();
        let date = Date::of(s.tick());
        if date.year >= printed {
            printed = date.year + 1;
            for &id in s.nations() {
                let n = s.nation(id).unwrap();
                let b = n.budget.unwrap();
                println!(
                    "{date} {:>6} {:>9} {:>5} {:>5} {:>9} {:>5} {:>7} {:>4}% {:>10} {:>8} {:>6} {:>5} {:>4} {:>5} {:>5}",
                    id.get(),
                    n.residents,
                    n.unmet_households(),
                    n.employment().available,
                    n.buildings.len(),
                    n.workplaces.len(),
                    n.clinics.len(),
                    n.coverage_ppm() / 10_000,
                    n.treasury_minor,
                    b.debt_minor,
                    b.crisis_months,
                    b.ended_at.map_or("-".into(), |t| Date::of(t).to_string()),
                    b.income_tax.active_minor / 1_000,
                    n.permit_fee.map_or(0, |f| f.active_minor),
                    s.material_price(id),
                );
            }
        }
        if date.year > scored {
            scored = date.year;
            let line: Vec<_> = s
                .scores()
                .unwrap()
                .iter()
                .map(|v| format!("{}#{}", simulation::points(v.index_ppm), v.rank))
                .collect();
            println!("{date} score {}", line.join("  "));
        }
        if s.tick() >= TERM_END {
            break;
        }
        sim.step().expect("step");
        let at = std::time::Instant::now();
        driver.after_step(&mut sim);
        worst = worst.max(at.elapsed());
    }
    print!(
        "{}",
        simulation::TermReport::new(&sim.snapshot()).expect("budget")
    );
    println!(
        "refused at admission: {}; term {:?}; slowest monthly decision {:?}",
        driver.refused(),
        started.elapsed(),
        worst
    );
}
