//! What the land of every nation holds, and a picture of it.
//!
//! ```sh
//! cargo run --release -p simulation --example land_report -- [SEED] [FOLDER]
//! ```
//!
//! With a folder it draws each kind of wealth as a PPM of the whole map.
use game_core::grid::{CELLS_PER_SIDE, Cell};
use simulation::{Ground, NEW_CITY_SCENARIO, RESOURCES, Simulation, Wealth};
use std::{error::Error, path::Path, time::Instant};

fn name(wealth: Wealth) -> String {
    match wealth {
        Wealth::Deposit(id) => RESOURCES.get(id).expect("a known good").key.clone(),
        other => format!("{other:?}").to_lowercase(),
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let seed = args.next().map(|s| s.parse()).transpose()?;
    let view = Simulation::from_toml(NEW_CITY_SCENARIO, seed)?.snapshot();
    let start = Instant::now();
    let nature = view.nature();
    println!("seed {}, surveyed in {:?}", view.seed(), start.elapsed());
    let row = |name: &str, own: Vec<String>| {
        let own: Vec<String> = own.iter().map(|v| format!("{v:>7}")).collect();
        println!("{name:>12} {}", own.join(" "));
    };
    let nations = view.nations().iter().map(|n| n.get().to_string());
    row("% of the map", nations.collect());
    for wealth in nature.wealth() {
        let shares = nature.shares(wealth);
        let part = |ppm: &u32| format!("{:.1}", f64::from(*ppm) / 10_000.0);
        row(&name(wealth), shares.iter().map(part).collect());
    }
    println!(
        "\n{:>10} {:>10} nation {:>9} quality access cells",
        "deposit", "cell", "units"
    );
    for d in nature.deposits() {
        let (x, z) = d.at.coordinates();
        println!(
            "{:>10} {:>10} {:>6} {:>9} {:>6}% {:>5}% {:>5}",
            name(Wealth::Deposit(d.resource)),
            format!("{x},{z}"),
            view.map().land(d.at).owner.get(),
            d.units,
            d.quality,
            d.access,
            d.cells,
        );
    }
    let Some(folder) = args.next() else {
        return Ok(());
    };
    for wealth in nature.wealth() {
        let mut picture = format!("P6 {CELLS_PER_SIDE} {CELLS_PER_SIDE} 255\n").into_bytes();
        for i in 0..CELLS_PER_SIDE * CELLS_PER_SIDE {
            let cell = Cell::new(i % CELLS_PER_SIDE, i / CELLS_PER_SIDE).expect("inside");
            let much = u32::from(nature.at(wealth, cell));
            let base = match view.map().ground(cell) {
                Ground::Water => [40, 70, 110],
                Ground::Steep => [95, 90, 80],
                _ => [120, 120, 105],
            };
            let full = [250, 215, 60];
            picture.extend((0..3).map(|k| ((base[k] * (255 - much) + full[k] * much) / 255) as u8));
        }
        std::fs::write(
            Path::new(&folder).join(format!("{}.ppm", name(wealth))),
            picture,
        )?;
    }
    Ok(())
}
