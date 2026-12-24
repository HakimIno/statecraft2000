//! A new game as a player sets it up, and the session that comes of it.
use crate::{Form, Order, carve, make};
use game_core::NationId;
use simulation::{NEW_CITY_SCENARIO, Relief, Riches, Simulation, Snapshot, Strength};
use std::sync::Arc;

/// A country that takes part.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Country {
    pub id: NationId,
    pub strength: Strength,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Setup {
    /// None for the drawn map, on which every country has its own place.
    pub form: Option<Form>,
    pub riches: Riches,
    /// By number, each once. The drawn map takes all four.
    pub countries: Vec<Country>,
    pub seed: u64,
}

/// A session at its start, and what a save or another one needs to begin it.
pub struct World {
    pub scenario: String,
    /// Only a map that was made for it.
    pub map: Option<Arc<Relief>>,
    pub opening: Snapshot,
}

/// Whether the game itself writes such a scenario. A save brings its own, and one
/// that says anything else would play by other rules.
pub fn is_own(scenario: &str) -> bool {
    let value = |part: &str, key: &str| {
        part.lines().find_map(|line| {
            let (name, value) = line.split_once(" = ")?;
            (name == key).then(|| value.trim_matches('"').to_owned())
        })
    };
    let country = |part: &str| {
        let own = value(part, "strength")?;
        Some(Country {
            id: value(part, "id")?.parse().ok().and_then(NationId::new)?,
            strength: Strength::ALL.into_iter().find(|&s| strength(s) == own)?,
        })
    };
    let read = || {
        let nations = tables(scenario).filter(|part| part.starts_with("[[nations]]"));
        let own = value(scenario, "riches")?;
        let mut all = Riches::CHOICES.into_iter();
        let setup = Setup {
            // All kinds of map read the same.
            form: (value(scenario, "map")? == "own").then_some(Form::Continent),
            riches: all.find(|&r| riches(r) == own)?,
            countries: nations.map(country).collect::<Option<_>>()?,
            seed: 0,
        };
        Some(setup.scenario() == scenario)
    };
    read().unwrap_or(false)
}

/// Cells on which one can build that a country needs at least, 2.5 km².
const ROOM: u32 = 9_800;
/// Maps that are tried before giving up. The first is nearly always good.
const TRIES: u64 = 8;

impl Setup {
    /// The scenario of a new city for the countries that take part. Tables of the
    /// others go, and so does the name of the map.
    pub fn scenario(&self) -> String {
        let mut out = String::with_capacity(NEW_CITY_SCENARIO.len());
        for part in tables(NEW_CITY_SCENARIO) {
            let head = part.lines().next().unwrap_or_default().trim_end();
            let key = match head {
                "[[nations]]" => "id",
                "[[housing.developers]]" | "[[business.developers]]" => "nation_id",
                _ => {
                    out.push_str(part);
                    continue;
                }
            };
            let id = part.lines().find_map(|line| {
                let (name, value) = line.split_once('=')?;
                (name.trim() == key).then(|| value.trim().parse::<u32>().ok())?
            });
            let Some(own) = self.countries.iter().find(|c| Some(c.id.get()) == id) else {
                continue;
            };
            out.push_str(head);
            if key == "id" {
                out.push_str(&format!("\nstrength = \"{}\"", strength(own.strength)));
            }
            out.push_str(&part[head.len()..]);
        }
        let map = if self.form.is_some() {
            "own"
        } else {
            "four_seas"
        };
        let named = "map = \"four_seas\"";
        out.replacen(
            named,
            &format!("map = \"{map}\"\nriches = \"{}\"", riches(self.riches)),
            1,
        )
    }

    /// Make the map and open the session. `say` hears of every step and answers
    /// whether to go on.
    pub fn build(&self, say: &dyn Fn(&str) -> bool) -> Result<World, String> {
        let scenario = self.scenario();
        let Some(form) = self.form else {
            let opening = Simulation::on(&scenario, None, Some(self.seed))?.snapshot();
            return Ok(World {
                scenario,
                map: None,
                opening,
            });
        };
        let mut fault = String::new();
        for turn in 0..TRIES {
            let order = Order {
                form,
                countries: self.countries.iter().map(|c| c.strength).collect(),
                seed: self
                    .seed
                    .wrapping_add(turn.wrapping_mul(0x5851_f42d_4c95_7f2d)),
            };
            let mut raw = make(&order, say).ok_or("stopped")?;
            for own in &mut raw.owner {
                let id = self.countries[usize::from(*own) - 1].id;
                *own = u8::try_from(id.get()).map_err(|_| "a country's number is too high")?;
            }
            let map = Relief::read(&carve::bytes(&raw.ground, &raw.owner));
            let map = Arc::new(map.ok_or("a map of the wrong size")?);
            let opened = Simulation::on(&scenario, Some(map.clone()), Some(self.seed));
            let checked = opened.and_then(|sim| {
                let opening = sim.snapshot();
                self.check(&opening).map(|()| opening)
            });
            match checked {
                Ok(opening) => {
                    say("checked");
                    return Ok(World {
                        scenario,
                        map: Some(map),
                        opening,
                    });
                }
                Err(reason) => fault = reason,
            }
            say("again");
        }
        Err(fault)
    }

    /// Everybody finds a place for a harbour, and enough land around it.
    fn check(&self, opening: &Snapshot) -> Result<(), String> {
        for country in &self.countries {
            let id = country.id;
            let room = opening.map().counts(id).map_or(0, |c| c.buildable);
            if room < ROOM {
                return Err(format!("nation {}: room for {room} cells only", id.get()));
            }
            if opening.promising_site(id).is_none() {
                return Err(format!("nation {}: no place for a harbour", id.get()));
            }
        }
        Ok(())
    }
}

/// A document in parts that each begin with a table's head, comments above it with
/// the part before.
fn tables(text: &str) -> impl Iterator<Item = &str> {
    let mut starts = vec![0];
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        if line.starts_with('[') {
            starts.push(at);
        }
        at += line.len();
    }
    starts.push(text.len());
    let ends: Vec<[usize; 2]> = starts.windows(2).map(|w| [w[0], w[1]]).collect();
    ends.into_iter().map(|[a, b]| &text[a..b])
}

fn strength(own: Strength) -> &'static str {
    match own {
        Strength::Mixed => "mixed",
        Strength::Mines => "mines",
        Strength::Farms => "farms",
        Strength::Fishing => "fishing",
        Strength::Woods => "woods",
    }
}

fn riches(own: Riches) -> &'static str {
    match own {
        Riches::Natural => "natural",
        Riches::Balanced => "balanced",
        Riches::Uneven => "uneven",
        Riches::Scarce => "scarce",
        Riches::Plenty => "plenty",
    }
}
