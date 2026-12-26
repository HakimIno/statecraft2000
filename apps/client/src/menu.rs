//! Start screen state: a new game that is being set up, save slots and the
//! sessions they start. No window or GPU state, so tests drive it directly.
use crate::{
    host::{AiSeats, Live},
    lang::{self, Lang, t},
    newgame::{Change, Made, Maker, NewGame},
    saves, settings,
    ui::Size,
};
use game_core::{NationId, grid::Cell};
use simulation::{Simulation, Snapshot};
use std::{path::PathBuf, time::Instant};
use worldgen::World;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MenuPage {
    Main,
    Setup,
    Load,
    Settings,
}

pub struct Menu {
    saves: PathBuf,
    /// The scenario at tick zero, drawn behind the start screen.
    home: World,
    /// The map of a new game, once it is made. The one before stays until then.
    made: Option<Made>,
    chosen: NationId,
    /// What the player set up last. It stays when they leave the page.
    game: Option<NewGame>,
    page: MenuPage,
    maker: Maker,
    /// The player wants to start as soon as the map is there.
    eager: bool,
    slots: Vec<saves::Slot>,
    /// The last refused load or failed save. The menu stays usable.
    fault: Option<Fault>,
    /// Why there is no map for what the player wants.
    no_map: Option<String>,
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
        let opening = Simulation::from_toml(scenario, None)?.snapshot();
        let chosen = first_governed(&opening).ok_or("scenario has no governed nation")?;
        let mut menu = Self {
            saves,
            home: World {
                scenario: scenario.to_owned(),
                map: None,
                opening,
            },
            made: None,
            chosen,
            game: None,
            page: MenuPage::Main,
            maker: Maker::default(),
            eager: false,
            slots: Vec::new(),
            fault: None,
            no_map: None,
        };
        menu.refresh();
        Ok(menu)
    }

    /// What a new game would begin on.
    fn world(&self) -> &World {
        let made = self.made.as_ref().filter(|_| self.page == MenuPage::Setup);
        made.map_or(&self.home, |m| &m.world)
    }

    /// The world at tick zero that lies behind the start screen.
    pub fn opening(&self) -> &Snapshot {
        &self.home.opening
    }

    /// The last map that was made for a new game.
    pub fn made(&self) -> Option<&Made> {
        self.made.as_ref()
    }

    pub fn chosen(&self) -> NationId {
        self.chosen
    }

    /// Only governed nations can be chosen.
    pub fn choose(&mut self, nation: NationId) {
        let own = self.world().opening.nation(nation);
        if own.is_some_and(|n| n.governor.is_some()) {
            self.chosen = nation;
        }
    }

    /// Where the camera opens for `nation`.
    pub fn town(&self, nation: NationId) -> Cell {
        town(self.opening(), nation)
    }

    pub fn page(&self) -> MenuPage {
        self.page
    }

    pub fn browse_saves(&mut self) {
        self.refresh();
        self.fault = None;
        self.page = MenuPage::Load;
    }

    pub fn settings(&mut self) {
        self.page = MenuPage::Settings;
    }

    /// The game that is being set up, while its page is open.
    pub fn game(&self) -> Option<&NewGame> {
        self.game.as_ref().filter(|_| self.page == MenuPage::Setup)
    }

    /// Open the page of a new game. The first map has this number.
    pub fn plan(&mut self, seed: u64) {
        let game = self.game.get_or_insert_with(|| NewGame::new(seed));
        self.page = MenuPage::Setup;
        self.fault = None;
        self.maker.want(game, Instant::now());
        self.settle();
    }

    /// Open the page with a game from the command line, and wait for its map.
    pub fn plan_as(&mut self, game: NewGame) -> Result<(), String> {
        self.made = Some(game.make()?);
        self.game = Some(game);
        self.page = MenuPage::Setup;
        self.settle();
        Ok(())
    }

    /// Back to the start screen, which always looks at the same country.
    pub fn leave(&mut self) {
        if let Some(first) = first_governed(&self.home.opening) {
            self.chosen = first;
        }
        self.page = MenuPage::Main;
        self.fault = None;
        self.eager = false;
        self.maker.stop();
        self.refresh();
    }

    pub fn change(&mut self, change: Change) {
        let Some(game) = &mut self.game else { return };
        game.change(change);
        self.eager = false;
        self.no_map = None;
        self.maker.want(game, Instant::now());
        self.settle();
    }

    /// The player sits in the country that they took, if it is on the map.
    fn settle(&mut self) {
        if let Some(own) = self.game().map(NewGame::player) {
            self.choose(own);
        }
    }

    /// Hundredths of the map that are done, while one is made.
    pub fn progress(&self) -> Option<u32> {
        self.maker.busy().then(|| self.maker.progress())
    }

    pub fn eager(&self) -> bool {
        self.eager
    }

    pub fn no_map(&self) -> Option<&str> {
        self.no_map.as_deref()
    }

    /// Whether another map is there. Call it with every frame.
    pub fn poll(&mut self) -> bool {
        match self.maker.poll(Instant::now()) {
            None => false,
            Some(Ok(made)) => {
                self.made = Some(made);
                self.settle();
                true
            }
            Some(Err(reason)) => {
                eprintln!("client: no map: {reason}");
                self.eager = false;
                self.no_map = Some(reason);
                false
            }
        }
    }

    /// Start the game that was set up. It waits for its map: then call this
    /// again.
    pub fn start(&mut self) -> Option<Live> {
        self.eager = self.maker.busy();
        let ready = !self.eager && self.no_map.is_none();
        ready.then(|| self.new_game())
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
        self.slots = saves::list(&self.saves);
    }

    /// The chosen nation's governor plays; AI governors hold the other seats,
    /// in the played session and in its baseline.
    pub fn new_game(&mut self) -> Live {
        self.fault = None;
        Live::open(self.world(), self.chosen, AiSeats::Rivals)
    }

    /// A refused slot leaves a message and no session.
    pub fn load(&mut self, slot: usize) -> Option<Live> {
        let path = saves::slot_path(&self.saves, slot);
        match Live::load(&self.home.scenario, &path, AiSeats::Rivals) {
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

fn first_governed(opening: &Snapshot) -> Option<NationId> {
    let governed = |&id: &NationId| opening.nation(id).is_some_and(|n| n.governor.is_some());
    opening.nations().iter().copied().find(governed)
}

/// The middle of the nation's town, or a good place for the one that it will
/// found. The first cell of the map for a scenario without towns.
pub fn town(snapshot: &Snapshot, nation: NationId) -> Cell {
    snapshot
        .town_centre(nation)
        .or_else(|| snapshot.promising_site(nation))
        .unwrap_or(Cell::new(0, 0).expect("on map"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::saves::Slot;
    use std::time::Duration;

    fn menu(dir: &std::path::Path) -> Menu {
        Menu::new(simulation::TERM_SCENARIO, dir.to_path_buf()).unwrap()
    }

    #[test]
    fn a_new_menu_has_a_home_town_and_three_empty_slots() {
        let dir = tempfile::tempdir().unwrap();
        let menu = menu(dir.path());
        // Each town lies inside its district from the scenario.
        let (x, z) = menu.town(menu.chosen()).coordinates();
        assert!((60..100).contains(&x) && (80..120).contains(&z), "{x}, {z}");
        let (x, z) = menu.town(NationId::new(4).unwrap()).coordinates();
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
        assert_eq!(menu.town(player), town(menu.opening(), player));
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
