//! Playing: starting a game, founding the town, time, saves and the way back.
use super::App;
use crate::{
    focus::{LAND_HALF_HEIGHT, TOWN_HALF_HEIGHT, focus_cell, focus_point, menu_view},
    host::Live,
    menu::{self, Menu},
    review::Plan,
    sky::{Place, Sky},
    tools,
};
use game_core::commands::Command;
use simulation::Snapshot;
use std::time::{Duration, Instant};

/// Degrees from the way out to sea to the eye over a town that was just founded.
const BEHIND_TOWN: f32 = 245.0;

/// A number for a map. Only the player's choice depends on the hour: the game
/// keeps the number.
pub(super) fn any_seed() -> u64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let nanos = now.map_or(0, |d| d.as_nanos() as u64);
    (nanos / 1000).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 40
}

/// Time stands still until the player's nation has a town.
pub(super) fn wait_for_town(live: &mut Live) {
    if live.founding() {
        live.set_paused(true);
    }
}

impl App {
    /// Advance the live session by the wall time since the previous frame.
    pub(super) fn step_live(&mut self) -> Result<(), String> {
        let Some(live) = &mut self.live else {
            return Ok(());
        };
        let now = Instant::now();
        let elapsed = self
            .last_frame
            .map_or(Duration::ZERO, |previous| now - previous);
        self.last_frame = Some(now);
        if let Some((snapshot, first)) = live.frame(elapsed)? {
            self.advanced(snapshot, first);
        }
        Ok(())
    }

    /// The live session went on, with new events from `first`.
    pub(super) fn advanced(&mut self, snapshot: Snapshot, first: usize) {
        let events = self.live.as_ref().map_or(&[][..], Live::events);
        for event in &events[first..] {
            println!(
                "[Tick {:04}] nation {} {:?}",
                event.tick.get(),
                event.nation.get(),
                event.fact
            );
        }
        self.review.replace_current(snapshot);
        self.refresh(true, false);
        self.clear_ring();
    }

    /// The player looks for a place to found a town. Time waits for it.
    pub(super) fn founding(&self) -> bool {
        self.live.as_ref().is_some_and(Live::founding)
    }

    /// Found the town where the pointer is, fly down to it and let time run.
    pub(super) fn found(&mut self) {
        let Some(&Plan::Town(nation, at)) = self.review.plan() else {
            return;
        };
        let refused = self.review.survey().and_then(|s| s.outcome.err());
        if let Some(reason) = refused {
            self.panel
                .refuse(&Command::FoundTown { nation, at }, reason);
            return;
        }
        self.submit_plan(vec![Command::FoundTown { nation, at }]);
        if self.founding() {
            return;
        }
        self.show_plan();
        // One road leaves the harbour. The player takes it further.
        self.panel.section = tools::Section::Roads;
        self.camera.fly_home(focus_point(at), TOWN_HALF_HEIGHT);
        // Over the land, with the ships behind the town.
        if let Some(town) = self
            .review
            .snapshot()
            .nation(nation)
            .and_then(|n| n.founded)
        {
            let sea = town.harbour.facing.radians();
            self.camera.look_from(sea + BEHIND_TOWN.to_radians());
        }
        if let Some(live) = &mut self.live {
            live.set_paused(false);
        }
        self.last_frame = None;
        self.changed(true);
    }

    pub(super) fn toggle_pause(&mut self) {
        if self.founding() {
            self.panel.menu = false;
            self.changed(false);
            return;
        }
        let Some(live) = &mut self.live else { return };
        let paused = !live.paused();
        live.set_paused(paused);
        self.panel.menu &= paused;
        // A resumed session measures from the next frame, not from the pause.
        self.last_frame = None;
        println!("{}", if paused { "Paused" } else { "Resumed" });
        self.changed(true);
    }

    /// Pacing changes only how many steps run. A speed also resumes.
    pub(super) fn set_speed(&mut self, speed: u32) {
        if self.founding() {
            return;
        }
        let Some(live) = &mut self.live else { return };
        live.set_speed(speed);
        self.panel.menu = false;
        if live.paused() {
            live.set_paused(false);
            self.last_frame = None;
        }
        println!("Speed {}×", live.speed());
        self.changed(false);
    }

    /// Pause and open the game menu, in a game from the start screen.
    pub(super) fn open_menu(&mut self) {
        let Some(live) = self.live.as_ref().filter(|_| self.menu.is_some()) else {
            return;
        };
        // The term report offers the same choices.
        if live.finished() {
            return;
        }
        if !live.paused() {
            self.toggle_pause();
        }
        self.panel.menu = true;
        self.changed(false);
    }

    /// Start playing `live`, opening on its player's town.
    pub(super) fn begin(&mut self, mut live: Live) {
        if self.menu.is_some() {
            let town = focus_point(menu::town(&live.snapshot(), live.player()));
            let half_height = if live.founding() {
                LAND_HALF_HEIGHT
            } else {
                TOWN_HALF_HEIGHT
            };
            self.camera.go_home(town, half_height);
        }
        wait_for_town(&mut live);
        println!(
            "Playing nation {} from {}",
            live.player().get(),
            game_core::calendar::Date::of(live.snapshot().tick())
        );
        self.review.replace_current(live.snapshot());
        self.review.select(None);
        self.take(None);
        self.live = Some(live);
        self.sky = Sky::new(Place::at(self.review.snapshot(), focus_cell(&self.camera)));
        self.panel.restart();
        self.last_frame = None;
        self.follow = false;
        self.changed(true);
    }

    pub(super) fn set_up(&mut self, change: impl FnOnce(&mut Menu)) {
        if let Some(menu) = &mut self.menu {
            change(menu);
        }
        self.changed(false);
    }

    /// Show the map of a new game once it is made, and start if the player waits
    /// for it.
    pub(super) fn follow_setup(&mut self) {
        let Some(menu) = self.menu.as_mut().filter(|m| m.game().is_some()) else {
            return;
        };
        if self.live.is_some() {
            return;
        }
        if menu.poll() {
            if let (Some(gfx), Some(made)) = (&self.gfx, menu.made()) {
                gfx.renderer.show_map(&gfx.queue, &made.picture);
            }
            if menu.eager()
                && let Some(live) = menu.start()
            {
                self.begin(live);
            }
        }
    }

    /// Leave the played term for the start screen. Unsaved progress is dropped.
    pub(super) fn main_menu(&mut self) {
        let Some(menu) = &mut self.menu else { return };
        menu.leave();
        let (town, half_height) = menu_view(menu);
        self.review.replace_current(menu.opening().clone());
        self.camera.go_home(town, half_height);
        self.review.select(None);
        self.take(None);
        self.live = None;
        let place = Place::at(self.review.snapshot(), focus_cell(&self.camera));
        self.sky = Sky::evening(place);
        self.panel.restart();
        self.follow = false;
        self.changed(true);
    }

    pub(super) fn save(&mut self, slot: usize) {
        let (Some(menu), Some(live)) = (&mut self.menu, &self.live) else {
            return;
        };
        match menu.save(live, slot) {
            Ok(()) => println!("Saved slot {slot}"),
            Err(e) => eprintln!("client: {e}"),
        }
        self.changed(false);
    }
}
