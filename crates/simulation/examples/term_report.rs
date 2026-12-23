//! Yearly population and housing report for the 20-year term.
//! `cargo run --release -p simulation --example term_report [FEE]` lowers
//! nation 1's permit fee to FEE at tick 1 when given. With `ZONE=1`, nation 1
//! also zones the empty blocks south of its shops and industry at tick 1. `TAX=PPM` sets
//! nation 1's income tax and `BORROW=AMOUNT` borrows at tick 1.
use game_core::{
    Tick,
    calendar::{Date, TERM_END},
    commands::{ActorId, Command, Request, Service, Tax, Zone},
    grid::{Cell, Density},
    lots::Lots,
};
use simulation::{Simulation, TERM_SCENARIO};

fn main() {
    let mut sim = Simulation::from_toml(TERM_SCENARIO, None).expect("term scenario");
    let snapshot = sim.snapshot();
    let home = snapshot.nations()[0];
    if let Some(fee) = std::env::args().nth(1) {
        let governor = snapshot.nation(home).unwrap().governor.unwrap();
        let request = Request {
            sequence: 1,
            execute_at: Tick::ZERO.next().unwrap(),
            command: Command::SetPermitFee {
                nation: home,
                fee_minor: fee.parse().expect("fee in minor units"),
            },
        };
        sim.submit(ActorId(governor), request).expect("admitted");
    }
    if std::env::var("ZONE").is_ok_and(|z| z == "1") {
        let governor = snapshot.nation(home).unwrap().governor.unwrap();
        let request = Request {
            sequence: 2,
            execute_at: Tick::ZERO.next().unwrap(),
            command: Command::SetZone {
                nation: home,
                lots: Lots::between(Cell::new(60, 105).unwrap(), Cell::new(91, 119).unwrap())
                    .unwrap(),
                zone: Zone::Residential(Density::High),
            },
        };
        sim.submit(ActorId(governor), request).expect("admitted");
    }
    let governor = ActorId(snapshot.nation(home).unwrap().governor.unwrap());
    let env = |key: &str| std::env::var(key).ok().and_then(|v| v.parse::<u64>().ok());
    for (sequence, command) in [
        (
            3,
            env("TAX").map(|rate_ppm| Command::SetTaxRate {
                nation: home,
                tax: Tax::Income,
                rate_ppm,
            }),
        ),
        (
            4,
            env("BORROW").map(|amount_minor| Command::Borrow {
                nation: home,
                amount_minor,
            }),
        ),
    ] {
        if let Some(command) = command {
            let execute_at = Tick::ZERO.next().unwrap();
            let request = Request {
                sequence,
                execute_at,
                command,
            };
            sim.submit(governor, request).expect("admitted");
        }
    }
    // CLINICS=N: nation 1 builds N clinics one after another beside the town.
    let clinics = env("CLINICS").unwrap_or(0) as u32;
    let mut ordered = 0;
    println!(
        "date        nation residents children adults seniors households slots unmet workers jobs avail buildings births deaths in out   treasury     debt crisis ended clinics cover firms stock price"
    );
    let mut printed = 0;
    loop {
        let s = sim.snapshot();
        let date = Date::of(s.tick());
        let every = std::env::var("YEARS")
            .ok()
            .and_then(|y| y.parse().ok())
            .unwrap_or(1);
        if (date.year - 2000).is_multiple_of(every) && date.year >= printed {
            printed = date.year + 1;
            for &id in s.nations() {
                let n = s.nation(id).unwrap();
                let v = n.demography.unwrap_or_default().vital;
                let b = n.budget;
                let fiscal = b.map_or(String::new(), |b| {
                    format!(
                        " {:>10} {:>8} {:>6} {:>5} {:>7} {:>4}% {:>5} {:>5} {:>5}",
                        n.treasury_minor,
                        b.debt_minor,
                        b.crisis_months,
                        b.ended_at.map_or("-".into(), |t| Date::of(t).to_string()),
                        n.clinics.len(),
                        n.coverage_ppm() / 10_000,
                        n.workplaces.len(),
                        n.stock.units,
                        s.material_price(id)
                    )
                });
                println!(
                    "{date} {:>6} {:>9} {:>8} {:>6} {:>7} {:>10} {:>5} {:>5} {:>7} {:>4} {:>5} {:>9} {:>6} {:>6} {:>3} {:>3}{fiscal}",
                    id.get(),
                    n.residents,
                    n.children,
                    n.adults(),
                    n.seniors,
                    n.households,
                    n.housing_slots,
                    n.unmet_households(),
                    n.workers,
                    n.jobs,
                    n.employment().available,
                    n.buildings.len(),
                    v.births,
                    v.deaths,
                    v.arrived_from_nations + v.arrived_from_abroad,
                    v.left_for_nations + v.left_the_map,
                );
            }
        }
        if s.tick() >= TERM_END {
            print!("{}", simulation::TermReport::new(&s).expect("budget"));
            break;
        }
        let n = s.nation(home).unwrap();
        if ordered < clinics && n.public_projects.is_empty() && n.clinics.len() == ordered as usize
        {
            let request = Request {
                sequence: sim.next_sequence(governor).unwrap(),
                execute_at: s.tick().next().unwrap(),
                command: Command::BuildService {
                    nation: home,
                    service: Service::Clinic,
                    cell: game_core::grid::Cell::new(71 + ordered, 120).unwrap(),
                },
            };
            sim.submit(governor, request).expect("admitted");
            ordered += 1;
        }
        sim.step().unwrap();
    }
}
