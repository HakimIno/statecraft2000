//! Makes maps. It works with fractions, so what it makes is data for a session,
//! never something that two machines work out for themselves.
//!
//! See `docs/systems/worldgen.md`.
mod borders;
pub mod carve;
mod draw;
pub mod picture;
mod setup;
pub mod tools;

pub use draw::Form;
pub use setup::{Country, Setup, World, is_own};

use carve::{Coasts, Ground, Stage};
use simulation::Strength;
use tools::{Grid, N, V2};

/// What a map is made for.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Order {
    pub form: Form,
    /// One entry for each country, which is nation 1, 2 and so on.
    pub countries: Vec<Strength>,
    pub seed: u64,
}

/// A map, not yet checked by the rules.
pub struct Raw {
    pub ground: Ground,
    pub owner: Vec<u8>,
}

/// Water looks for its way anew only now and then, as nobody will see the
/// difference and a player waits for it.
const PACE: [Stage; 3] = [
    Stage {
        side: 251,
        steps: 120,
        speed: 12.0,
        keep: 5,
    },
    Stage {
        side: 501,
        steps: 40,
        speed: 9.0,
        keep: 5,
    },
    Stage {
        side: N,
        steps: 16,
        speed: 6.0,
        keep: 8,
    },
];

/// Make one map. `say` hears of every step that is done, and answers whether to
/// go on. None if not.
pub fn make(order: &Order, say: &dyn Fn(&str) -> bool) -> Option<Raw> {
    let plan = draw::draw(order.form, &order.countries, order.seed);
    let coasts = carve::coasts(&plan.drawing, None);
    if !say("coasts") {
        return None;
    }
    let mut towns = vec![false; N * N];
    let mut cores = plan.cores;
    for (i, &shore) in plan.shores.iter().enumerate() {
        if let Some(town) = harbour_side(&coasts, shore) {
            level(&mut towns, town);
            cores.push((i as u8 + 1, town));
        }
    }
    let town = Grid::distance(N, |i| towns[i]);
    let ground = carve::carve(&plan.drawing, &coasts, &town, PACE, say)?;
    let shares: Vec<f32> = order.countries.iter().map(|&c| draw::size(c)).collect();
    let mut owner = borders::divide(&coasts, &ground, &cores, &shares);
    if order.form == Form::Islands {
        // An island is one country's, whole.
        for (own, &drawn) in owner.iter_mut().zip(&coasts.drawn) {
            *own = if drawn > 0 { drawn } else { *own };
        }
    }
    carve::share_sea(&mut owner, &coasts.land);
    say("borders").then_some(Raw { ground, owner })
}

/// Mark the ground of a town: a disc that stays level.
fn level(towns: &mut [bool], [x, z]: V2) {
    const WIDE: f32 = 17.0;
    for (i, town) in towns.iter_mut().enumerate() {
        let (dx, dz) = ((i % N) as f32 - x, (i / N) as f32 - z);
        *town |= dx.hypot(dz) < WIDE;
    }
}

/// The middle of a town by the open sea with land behind it, as near to a place
/// as there is.
fn harbour_side(coasts: &Coasts, near: V2) -> Option<V2> {
    /// Cells from the coast to the middle of the town, and out to deep sea.
    const INLAND: f32 = 25.0;
    const OUT: f32 = 12.0;
    let height = |[x, z]: V2| {
        let inside = (0.0..(N - 1) as f32).contains(&x) && (0.0..(N - 1) as f32).contains(&z);
        inside.then(|| coasts.land_in.at([x, z]) - coasts.sea_off.at([x, z]))
    };
    let mut best: Option<(f32, V2)> = None;
    for i in 0..N * N {
        let p = [(i % N) as f32, (i / N) as f32];
        let away = (p[0] - near[0]).hypot(p[1] - near[1]);
        if !coasts.land[i] || coasts.land_in.v[i] > 1.5 || best.is_some_and(|b| b.0 <= away) {
            continue;
        }
        let slope = |dx: f32, dz: f32| {
            let [a, b] = [1.0, -1.0].map(|s| height([p[0] + s * dx, p[1] + s * dz]));
            Some(a? - b?)
        };
        let (Some(dx), Some(dz)) = (slope(5.0, 0.0), slope(0.0, 5.0)) else {
            continue;
        };
        let long = dx.hypot(dz);
        if long < 6.0 {
            continue;
        }
        let along = |far: f32| [p[0] + dx / long * far, p[1] + dz / long * far];
        let (Some(land), Some(sea)) = (height(along(INLAND)), height(along(-OUT))) else {
            continue;
        };
        if land > 0.7 * INLAND && sea < -0.75 * OUT {
            best = Some((away, along(INLAND)));
        }
    }
    best.map(|b| b.1)
}
