//! A new game while the player sets it up: who plays, on what kind of map and with
//! what in the ground. Its map is made on a thread of its own and shows as soon as
//! it is there.
use crate::{atlas, palette, portraits, terrain};
use game_core::{NationId, grid::CELLS_PER_SIDE};
use simulation::{Riches, Strength, Wealth};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering},
        mpsc::{Receiver, TryRecvError, channel},
    },
    time::{Duration, Instant},
};
use worldgen::{Country, Form, Setup, World, picture};

/// Who governs a country.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Seat {
    You,
    Ai,
    /// It is not on the map.
    Out,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Place {
    pub id: NationId,
    pub seat: Seat,
    pub strength: Strength,
}

/// One wish of the player.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Change {
    /// None is the drawn map.
    Form(Option<Form>),
    Riches(Riches),
    Seat(NationId, Seat),
    Strength(NationId, Strength),
    Seed(u64),
}

/// Map numbers have at most six digits, so that people can tell each other.
pub const LAST_SEED: u64 = 999_999;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NewGame {
    pub form: Option<Form>,
    pub riches: Riches,
    /// All countries by number, also those that are not on the map.
    pub places: Vec<Place>,
    pub seed: u64,
}

impl NewGame {
    pub fn new(seed: u64) -> Self {
        let place = |number: u32| Place {
            id: NationId::new(number).expect("from 1 on"),
            seat: if number == 1 { Seat::You } else { Seat::Ai },
            strength: Strength::Mixed,
        };
        Self {
            form: Some(Form::Continent),
            riches: Riches::Balanced,
            places: (1..=simulation::MAX_NATIONS as u32).map(place).collect(),
            seed: seed % (LAST_SEED + 1),
        }
    }

    pub fn player(&self) -> NationId {
        let own = self.places.iter().find(|p| p.seat == Seat::You);
        own.expect("somebody plays").id
    }

    /// Whether a country may take a seat. The player always sits somewhere, and
    /// moves by taking another one.
    pub fn may(&self, id: NationId, seat: Seat) -> bool {
        match seat {
            Seat::You => true,
            Seat::Ai => self.player() != id,
            // The drawn map has a place for each of four.
            Seat::Out => self.player() != id && self.form.is_some(),
        }
    }

    pub fn change(&mut self, change: Change) {
        match change {
            Change::Form(form) => {
                self.form = form;
                if form.is_none() {
                    let out = self.places.iter_mut().filter(|p| p.seat == Seat::Out);
                    out.for_each(|p| p.seat = Seat::Ai);
                }
            }
            Change::Riches(riches) => self.riches = riches,
            Change::Seat(id, seat) => {
                let own = self.player();
                if !self.may(id, seat) || id == own {
                    return;
                }
                for place in &mut self.places {
                    if place.id == id {
                        place.seat = seat;
                    } else if place.id == own && seat == Seat::You {
                        place.seat = Seat::Ai;
                    }
                }
            }
            Change::Strength(id, strength) => {
                let own = self.places.iter_mut().find(|p| p.id == id);
                own.expect("a listed country").strength = strength;
            }
            Change::Seed(seed) => self.seed = seed.min(LAST_SEED),
        }
    }

    /// A game from the command line: the map, what it holds, who sits in each
    /// country and the number, such as `islands:plenty:you-fishing,ai,off,ai-mines:42`.
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split(':');
        let mut next = || parts.next();
        let form = match next()? {
            "continent" => Some(Form::Continent),
            "islands" => Some(Form::Islands),
            "inland" => Some(Form::InlandSea),
            "peninsulas" => Some(Form::Peninsulas),
            "drawn" => None,
            _ => return None,
        };
        let riches = match next()? {
            "balanced" => Riches::Balanced,
            "uneven" => Riches::Uneven,
            "scarce" => Riches::Scarce,
            "plenty" => Riches::Plenty,
            _ => return None,
        };
        let seats: Vec<&str> = next()?.split(',').collect();
        let mut game = Self::new(next()?.parse().ok()?);
        (game.form, game.riches) = (form, riches);
        if seats.len() != game.places.len() || next().is_some() {
            return None;
        }
        for (place, text) in game.places.iter_mut().zip(seats) {
            let (seat, strength) = text.split_once('-').unwrap_or((text, "mixed"));
            place.seat = match seat {
                "you" => Seat::You,
                "ai" => Seat::Ai,
                "off" if form.is_some() => Seat::Out,
                _ => return None,
            };
            place.strength = match strength {
                "mixed" => Strength::Mixed,
                "mines" => Strength::Mines,
                "farms" => Strength::Farms,
                "fishing" => Strength::Fishing,
                "woods" => Strength::Woods,
                _ => return None,
            };
        }
        let players = game.places.iter().filter(|p| p.seat == Seat::You);
        (players.count() == 1).then_some(game)
    }

    /// Make its map now, and wait for it.
    pub fn make(&self) -> Result<Made, String> {
        self.setup().build(&|_| true).map(Made::of)
    }

    fn setup(&self) -> Setup {
        let present = self.places.iter().filter(|p| p.seat != Seat::Out);
        Setup {
            form: self.form,
            riches: self.riches,
            countries: present
                .map(|p| Country {
                    id: p.id,
                    strength: p.strength,
                })
                .collect(),
            seed: self.seed,
        }
    }
}

/// What the page tells of a country on the map that was made.
#[derive(Clone, Debug, PartialEq)]
pub struct Facts {
    pub id: NationId,
    /// Hundredths of a square kilometre.
    pub land: u32,
    /// A good place for its harbour, in parts of the map's sides.
    pub at: [f32; 2],
    pub rich: Vec<Wealth>,
    pub lacks: Vec<Wealth>,
}

/// A map that a game can begin on.
pub struct Made {
    pub world: World,
    /// From above, with [`portraits::MAP_SIDE`] points a side.
    pub picture: Vec<[u8; 3]>,
    pub facts: Vec<Facts>,
}

impl Made {
    fn of(world: World) -> Self {
        let view = &world.opening;
        // What the first picture of the game needs, so that it does not wait.
        terrain::prepare(view.relief());
        let tint = |number: u8| {
            let [_, r, g, b] = palette::COUNTRIES
                .get(usize::from(number).checked_sub(1)?)?
                .to_be_bytes();
            Some([r, g, b].map(f32::from))
        };
        let picture = picture::pixels(view.relief(), portraits::MAP_SIDE, &tint);
        let facts = view.nations().iter().zip(atlas::known(view));
        let facts = facts.map(|(&id, [rich, lacks])| {
            let at = view.promising_site(id).map_or((0, 0), |c| c.coordinates());
            Facts {
                id,
                land: (view.map().counts(id)).map_or(0, |c| atlas::hundredths(c.total)),
                at: [at.0, at.1].map(|v| v as f32 / CELLS_PER_SIDE as f32),
                rich,
                lacks,
            }
        });
        Self {
            picture,
            facts: facts.collect(),
            world,
        }
    }
}

/// How far a map is when each of its steps is done, in parts of a hundred. They
/// come in the order in which the maker names them.
const DONE: [u32; 7] = [16, 24, 34, 50, 74, 92, 97];

/// A map in the making.
struct Work {
    setup: Setup,
    stop: Arc<AtomicBool>,
    steps: Arc<AtomicU32>,
    result: Receiver<Result<Made, String>>,
}

impl Work {
    fn start(setup: Setup) -> Self {
        let (send, result) = channel();
        let (stop, steps) = (
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicU32::new(0)),
        );
        let own = (setup.clone(), stop.clone(), steps.clone());
        std::thread::spawn(move || {
            let (setup, stop, steps) = own;
            let say = |step: &str| {
                if step == "again" {
                    steps.store(0, Ordering::Relaxed);
                } else {
                    steps.fetch_add(1, Ordering::Relaxed);
                }
                !stop.load(Ordering::Relaxed)
            };
            let made = setup.build(&say).map(Made::of);
            // Nobody may be waiting any more.
            let _ = send.send(made);
        });
        Self {
            setup,
            stop,
            steps,
            result,
        }
    }
}

/// Makes the map that the player wants, and drops what they no longer want.
#[derive(Default)]
pub struct Maker {
    work: Option<Work>,
    /// What is wanted, and since when.
    wanted: Option<(Setup, Instant)>,
    /// What the last map was made for.
    made: Option<Setup>,
}

/// The player may still be clicking.
const PATIENCE: Duration = Duration::from_millis(350);

impl Maker {
    pub fn want(&mut self, game: &NewGame, now: Instant) {
        let setup = game.setup();
        if self.made.as_ref() == Some(&setup) {
            // The player came back to what is there.
            return self.stop();
        }
        if let Some(work) = &self.work {
            let same = work.setup == setup;
            work.stop.store(!same, Ordering::Relaxed);
        }
        self.wanted = Some((setup, now));
    }

    /// Nothing is wanted any more.
    pub fn stop(&mut self) {
        self.wanted = None;
        if let Some(work) = &self.work {
            work.stop.store(true, Ordering::Relaxed);
        }
    }

    /// Whether a map is still to come.
    pub fn busy(&self) -> bool {
        self.wanted.is_some()
    }

    /// Hundredths of the wanted map that are done.
    pub fn progress(&self) -> u32 {
        let wanted = self.wanted.as_ref().map(|w| &w.0);
        let work = self.work.as_ref().filter(|w| Some(&w.setup) == wanted);
        let steps = work.map_or(0, |w| w.steps.load(Ordering::Relaxed));
        let done = (steps as usize).checked_sub(1);
        done.map_or(0, |k| DONE[k.min(DONE.len() - 1)])
    }

    /// The wanted map, once. Call it with every frame.
    pub fn poll(&mut self, now: Instant) -> Option<Result<Made, String>> {
        if let Some(work) = &self.work {
            let result = match work.result.try_recv() {
                Err(TryRecvError::Empty) => return None,
                Err(TryRecvError::Disconnected) => Err("the map could not be made".into()),
                Ok(result) => result,
            };
            let work = self.work.take().expect("looked at above");
            let stopped = work.stop.load(Ordering::Relaxed);
            if !stopped && self.wanted.as_ref().is_some_and(|w| w.0 == work.setup) {
                self.wanted = None;
                self.made = result.is_ok().then_some(work.setup);
                return Some(result);
            }
        }
        if let Some((setup, since)) = &self.wanted
            && now.saturating_duration_since(*since) >= PATIENCE
        {
            self.work = Some(Work::start(setup.clone()));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u32) -> NationId {
        NationId::new(n).unwrap()
    }

    #[test]
    fn one_seat_is_the_players_and_the_drawn_map_takes_all() {
        let mut game = NewGame::new(7);
        assert_eq!(game.player(), id(1));
        // Taking another seat leaves the old one to an AI.
        game.change(Change::Seat(id(3), Seat::You));
        assert_eq!(game.player(), id(3));
        assert_eq!(game.places[0].seat, Seat::Ai);
        // The player cannot leave, and others can.
        game.change(Change::Seat(id(3), Seat::Out));
        game.change(Change::Seat(id(3), Seat::Ai));
        assert_eq!(game.player(), id(3));
        for other in [1, 2, 4] {
            game.change(Change::Seat(id(other), Seat::Out));
        }
        let alone = game.setup();
        assert_eq!(alone.countries.len(), 1);
        assert_eq!(alone.countries[0].id, id(3));
        game.change(Change::Form(None));
        assert_eq!(game.setup().countries.len(), 4);
        game.change(Change::Seat(id(1), Seat::Out));
        assert_eq!(game.setup().countries.len(), 4);
        game.change(Change::Seed(12_345_678));
        assert_eq!(game.seed, LAST_SEED);
    }

    #[test]
    fn a_game_reads_from_the_command_line() {
        let game = NewGame::parse("islands:plenty:ai-farms,off,you-fishing,ai:42").unwrap();
        assert_eq!((game.player(), game.seed), (id(3), 42));
        assert_eq!(game.places[1].seat, Seat::Out);
        assert_eq!(game.places[0].strength, Strength::Farms);
        for bad in [
            "islands:plenty:ai,ai,ai,ai:1",
            "islands:plenty:you,you,ai,ai:1",
            "drawn:plenty:you,off,ai,ai:1",
            "islands:plenty:you,ai:1",
            "moon:plenty:you,ai,ai,ai:1",
            "islands:plenty:you,ai,ai,ai:x",
        ] {
            assert_eq!(NewGame::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn only_the_last_wish_is_made() {
        let mut maker = Maker::default();
        let mut game = NewGame::new(5);
        game.change(Change::Form(None));
        let start = Instant::now();
        maker.want(&game, start);
        // Too early: the player may still be choosing.
        assert!(maker.poll(start).is_none() && maker.work.is_none());
        assert!(maker.poll(start + PATIENCE).is_none() && maker.work.is_some());
        // Another wish while the first is made.
        game.change(Change::Riches(Riches::Plenty));
        maker.want(&game, start);
        let end = Instant::now() + Duration::from_secs(60);
        let made = loop {
            if let Some(made) = maker.poll(start + PATIENCE) {
                break made.unwrap();
            }
            assert!(Instant::now() < end, "no map came");
            std::thread::sleep(Duration::from_millis(5));
        };
        assert!(made.world.scenario.contains("riches = \"plenty\""));
        assert_eq!(made.picture.len(), portraits::MAP_SIDE.pow(2));
        assert_eq!(made.facts.len(), 4);
        assert!(!maker.busy() && maker.poll(start + PATIENCE).is_none());
    }
}
