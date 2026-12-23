//! Start screen state for the term scenario: nation choice, save slots and
//! the sessions they start. No window or GPU state, so tests drive it directly.
use crate::{
    host::{AiSeats, Live},
    lang::{self, Lang, t},
    saves, settings,
    ui::Size,
};
use game_core::{NationId, grid::Cell};
use simulation::{Simulation, Snapshot};
use std::path::PathBuf;

/// How many cities the start screen offers. The engine and the look are being
/// built on one before the others open again. Rival governors still hold those,
/// and saved games in them still load.
const OFFERED: usize = 1;

/// What the start screen shows for one nation at tick zero.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NationCard {
    pub id: NationId,
    pub residents: u32,
    pub treasury_minor: u64,
    /// Centre of the opening town, where the camera opens.
    pub town: Cell,
}

pub struct Menu {
    scenario: String,
    saves: PathBuf,
    opening: Snapshot,
    cards: Vec<NationCard>,
    chosen: NationId,
    slots: Vec<saves::Slot>,
    /// The last refused load or failed save. The menu stays usable.
    fault: Option<Fault>,
}

/// A slot that could not be used, and the technical reason for logs.
struct Fault {
    slot: usize,
    saving: bool,
    reason: String,
}

impl Menu {
    /// Validates the scenario once, so starting a game cannot fail later.
    pub fn new(scenario: &str, saves: PathBuf) -> Result<Self, String> {
        Self::offering(scenario, saves, OFFERED)
    }

    /// With every city, as before and after the work on one.
    #[cfg(test)]
    pub fn whole(scenario: &str, saves: PathBuf) -> Result<Self, String> {
        Self::offering(scenario, saves, usize::MAX)
    }

    fn offering(scenario: &str, saves: PathBuf, count: usize) -> Result<Self, String> {
        let opening = Simulation::from_toml(scenario, None)?.snapshot();
        let cards: Vec<NationCard> = opening
            .nations()
            .iter()
            .filter_map(|&id| {
                let n = opening.nation(id)?;
                n.governor?;
                Some(NationCard {
                    id,
                    residents: n.residents,
                    treasury_minor: n.treasury_minor,
                    town: town_centre(&opening, id),
                })
            })
            .take(count)
            .collect();
        let chosen = cards.first().ok_or("scenario has no governed nation")?.id;
        let mut menu = Self {
            scenario: scenario.to_owned(),
            saves,
            opening,
            cards,
            chosen,
            slots: Vec::new(),
            fault: None,
        };
        menu.refresh();
        Ok(menu)
    }

    /// The scenario at tick zero, drawn behind the start screen.
    pub fn opening(&self) -> &Snapshot {
        &self.opening
    }

    pub fn cards(&self) -> &[NationCard] {
        &self.cards
    }

    pub fn chosen(&self) -> NationId {
        self.chosen
    }

    /// Only governed nations can be chosen.
    pub fn choose(&mut self, nation: NationId) {
        if self.cards.iter().any(|c| c.id == nation) {
            self.chosen = nation;
        }
    }

    /// Where the camera opens for `nation`.
    pub fn town(&self, nation: NationId) -> Cell {
        self.cards
            .iter()
            .find(|c| c.id == nation)
            .map_or_else(|| town_centre(&self.opening, nation), |c| c.town)
    }

    pub fn slots(&self) -> &[saves::Slot] {
        &self.slots
    }

    /// What the player reads about the last failure.
    pub fn message(&self) -> Option<String> {
        self.fault.as_ref().map(|f| match f.saving {
            true => t!("slot.save_failed", number = f.slot),
            false => t!("slot.load_failed", number = f.slot),
        })
    }

    /// Why it failed, for logs.
    pub fn fault(&self) -> Option<&str> {
        self.fault.as_ref().map(|f| f.reason.as_str())
    }

    /// Change the language now and for later games.
    pub fn speak(&self, lang: Lang) -> std::io::Result<()> {
        lang::set(lang);
        lang::store(&self.saves, lang)
    }

    /// How large the player wants the interface.
    pub fn size(&self) -> Size {
        let stored = settings::get(&self.saves, "size");
        stored.and_then(|s| Size::from_code(&s)).unwrap_or_default()
    }

    /// Keep how large the interface is for the next start.
    pub fn resize(&self, size: Size) -> std::io::Result<()> {
        settings::set(&self.saves, "size", size.code())
    }

    /// Read the slot files again.
    pub fn refresh(&mut self) {
        // A loaded game may be in a city that is not offered.
        if !self.cards.iter().any(|c| c.id == self.chosen) {
            self.chosen = self.cards[0].id;
        }
        self.slots = saves::list(&self.saves);
    }

    /// The chosen nation's governor plays; AI governors hold the other seats,
    /// in the played session and in its baseline.
    pub fn new_game(&mut self) -> Live {
        let make = || Simulation::from_toml(&self.scenario, None).expect("validated scenario");
        self.fault = None;
        Live::start(make(), make(), self.chosen, AiSeats::Rivals)
    }

    /// A refused slot leaves a message and no session.
    pub fn load(&mut self, slot: usize) -> Option<Live> {
        let path = saves::slot_path(&self.saves, slot);
        match Live::load(&self.scenario, &path, AiSeats::Rivals) {
            Ok(live) => {
                self.fault = None;
                self.chosen = live.player();
                Some(live)
            }
            Err(e) => {
                self.fault = Some(Fault {
                    slot,
                    saving: false,
                    reason: e,
                });
                None
            }
        }
    }

    pub fn save(&mut self, live: &Live, slot: usize) -> Result<(), String> {
        let result = live.save(&saves::slot_path(&self.saves, slot));
        self.fault = result.as_ref().err().map(|e| Fault {
            slot,
            saving: true,
            reason: e.clone(),
        });
        self.refresh();
        result
    }
}

/// The mean cell of the opening town, or the territory's first cell
/// for a scenario without one.
pub fn town_centre(snapshot: &Snapshot, nation: NationId) -> Cell {
    let town = snapshot.town(nation).filter(|t| !t.is_empty());
    let (x, z) = town.map_or((0, 0), |t| t.centre());
    Cell::new(x as u32, z as u32).unwrap_or(Cell::new(0, 0).expect("on map"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::saves::Slot;
    use std::time::Duration;

    fn menu(dir: &std::path::Path) -> Menu {
        Menu::whole(simulation::TERM_SCENARIO, dir.to_path_buf()).unwrap()
    }

    #[test]
    fn players_start_in_one_city_and_other_saves_still_load() {
        let dir = tempfile::tempdir().unwrap();
        let mut whole = menu(dir.path());
        whole.choose(NationId::new(3).unwrap());
        let live = whole.new_game();
        whole.save(&live, 1).unwrap();
        let mut menu = Menu::new(simulation::TERM_SCENARIO, dir.path().to_path_buf()).unwrap();
        assert_eq!(menu.cards(), &whole.cards()[..1]);
        menu.choose(NationId::new(3).unwrap());
        assert_eq!(menu.chosen().get(), 1);
        assert_eq!(menu.new_game().player().get(), 1);
        let live = menu.load(1).unwrap();
        assert_eq!((live.player().get(), menu.chosen().get()), (3, 3));
        assert_eq!(menu.town(live.player()), whole.cards()[2].town);
        // Back at the start screen the offered city is chosen.
        menu.refresh();
        assert_eq!(menu.chosen().get(), 1);
    }

    #[test]
    fn the_start_screen_lists_four_nations_and_three_empty_slots() {
        let dir = tempfile::tempdir().unwrap();
        let menu = menu(dir.path());
        let ids: Vec<u32> = menu.cards().iter().map(|c| c.id.get()).collect();
        assert_eq!(ids, [1, 2, 3, 4]);
        let first = menu.cards()[0];
        assert_eq!((first.residents, first.treasury_minor), (12_000, 5_000_000));
        // Each town lies inside its district from the scenario.
        let (x, z) = first.town.coordinates();
        assert!((60..100).contains(&x) && (80..120).contains(&z), "{x}, {z}");
        let (x, z) = menu.cards()[3].town.coordinates();
        assert!(
            (560..600).contains(&x) && (580..620).contains(&z),
            "{x}, {z}"
        );
        assert_eq!(menu.slots(), [Slot::Empty, Slot::Empty, Slot::Empty]);
        assert_eq!(menu.chosen().get(), 1);
    }

    #[test]
    fn a_bad_slot_leaves_a_message_and_the_menu_usable() {
        let dir = tempfile::tempdir().unwrap();
        let mut menu = menu(dir.path());
        assert!(menu.load(2).is_none(), "an empty slot");
        assert!(menu.message().is_some_and(|m| m.contains("Slot 2")));
        assert!(menu.fault().is_some_and(|r| r.contains("slot-2")));
        std::fs::write(saves::slot_path(dir.path(), 1), b"not a save").unwrap();
        menu.refresh();
        assert!(matches!(menu.slots()[0], Slot::Unreadable(_)));
        assert!(menu.load(1).is_none());
        menu.choose(NationId::new(9).unwrap());
        assert_eq!(menu.chosen().get(), 1, "only listed nations");
        menu.choose(NationId::new(4).unwrap());
        let live = menu.new_game();
        assert_eq!(live.player().get(), 4);
        assert!(menu.message().is_none());
    }

    /// The exit check of step 15, driven through the menu instead of a window:
    /// choose a nation, play at several speeds, save, return to the menu, load
    /// and play to the end of the term and its report.
    #[test]
    fn a_whole_term_through_the_start_screen() {
        let dir = tempfile::tempdir().unwrap();
        let mut menu = menu(dir.path());
        menu.choose(NationId::new(3).unwrap());
        let mut live = menu.new_game();
        let player = live.player();
        assert_eq!(player.get(), 3);
        assert_eq!(menu.town(player), menu.cards()[2].town);
        live.set_speed(2);
        let frame = Duration::from_millis(50);
        while live.snapshot().tick().get() < 20_000 {
            live.frame(frame).unwrap();
        }
        menu.save(&live, 2).unwrap();
        let saved = live.snapshot();
        assert!(matches!(&menu.slots()[1], Slot::Saved { nation, .. } if *nation == player));
        drop(live);

        // Back at the start screen, another nation is highlighted, then the slot is loaded.
        menu.choose(NationId::new(1).unwrap());
        let mut live = menu.load(2).unwrap();
        assert_eq!((live.player(), menu.chosen()), (player, player));
        assert_eq!(live.snapshot(), saved);
        live.set_speed(4);
        while !live.finished() {
            live.frame(Duration::from_secs(1)).unwrap();
        }
        let report = simulation::TermReport::new(&live.snapshot()).unwrap();
        assert_eq!(report.nations.len(), 4);
        assert!(report.nations.iter().any(|r| r.id == player));
        assert_eq!(live.snapshot().tick(), game_core::calendar::TERM_END);
    }
}
