//! Makes the maps of new games and draws them, to look at.
//!
//! ```sh
//! cargo run --release -p worldgen --example maps -- FOLDER FORM RICHES COUNTRIES SEED..
//! ```
//!
//! FORM is 0 to 3 and RICHES too. COUNTRIES has a letter for the strength of each:
//! x for none, m for mines, f for farms, s for the sea and w for woods.
use game_core::NationId;
use simulation::{Riches, Simulation, Strength, Wealth};
use worldgen::{Country, Form, Setup, picture};

fn main() {
    let mut args = std::env::args().skip(1);
    let folder = args.next().expect("a folder");
    let mut number = || {
        args.next()
            .and_then(|n| n.parse::<usize>().ok())
            .expect("0 to 3")
    };
    let (form, riches) = (Form::ALL[number()], Riches::CHOICES[number()]);
    let kinds = args.next().expect("a letter for each country: x m f s w");
    let strength = |c| match c {
        'm' => Strength::Mines,
        'f' => Strength::Farms,
        's' => Strength::Fishing,
        'w' => Strength::Woods,
        _ => Strength::Mixed,
    };
    let countries: Vec<Country> = (1..)
        .zip(kinds.chars())
        .map(|(id, c)| Country {
            id: NationId::new(id).expect("from 1 on"),
            strength: strength(c),
        })
        .collect();
    for seed in args {
        let start = std::time::Instant::now();
        let say = |what: &str| {
            eprintln!("{:5.1} s  {what}", start.elapsed().as_secs_f32());
            true
        };
        let setup = Setup {
            form: Some(form),
            riches,
            countries: countries.clone(),
            seed: seed.parse().expect("a number"),
        };
        let world = setup.build(&say).expect("a map");
        let map = world.map.expect("made for it");
        let path = format!("{folder}/{form:?}-{riches:?}-{kinds}-{seed}.ppm");
        std::fs::write(&path, picture::ppm(&map)).expect("the picture");
        let took = start.elapsed().as_secs_f32();
        let sim = Simulation::on(&world.scenario, Some(map), Some(setup.seed)).expect("a game");
        let save = serde_json::to_string(&sim.checkpoint().expect("a save")).expect("text");
        println!("{path} in {took:.1} s, {} KB in a save", save.len() / 1_000);
        let nature = world.opening.nature();
        for (slot, c) in countries.iter().enumerate() {
            let counts = world.opening.map().counts(c.id).expect("a country");
            let km = |cells: u32| f64::from(cells) * 0.000_256;
            let shares = nature.wealth().map(|w| {
                let name = match w {
                    Wealth::Deposit(id) => simulation::RESOURCES
                        .get(id)
                        .map_or(String::new(), |r| r.key.clone()),
                    other => format!("{other:?}"),
                };
                format!("{name} {}%", nature.shares(w)[slot] / 10_000)
            });
            let shares: Vec<String> = shares.collect();
            println!(
                "  {} {:?}: {:.1} km2, {:.1} to build on, {}",
                c.id.get(),
                c.strength,
                km(counts.total),
                km(counts.buildable),
                shares.join(", ")
            );
        }
    }
}
