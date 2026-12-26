//! Keys that do one thing when they go down.
use super::App;
use crate::{
    menu::{Menu, MenuPage},
    pacer,
};
use winit::keyboard::KeyCode;

impl App {
    pub(super) fn key(&mut self, key: KeyCode) {
        let digit = [
            KeyCode::Digit1,
            KeyCode::Digit2,
            KeyCode::Digit3,
            KeyCode::Digit4,
            KeyCode::Digit5,
            KeyCode::Digit6,
            KeyCode::Digit7,
            KeyCode::Digit8,
            KeyCode::Digit9,
        ]
        .iter()
        .position(|&k| k == key);
        if let Some(n) = digit {
            if self.live.is_some() {
                // 1, 2 and 3 choose 1×, 2× and 4×.
                if let Some(&speed) = pacer::SPEEDS.get(n) {
                    self.set_speed(speed);
                }
            } else if self.review.show(n) {
                self.changed(true);
            }
            return;
        }
        match key {
            KeyCode::BracketLeft => {
                if self.review.index() > 0 && self.review.show(self.review.index() - 1) {
                    self.changed(true);
                }
            }
            KeyCode::BracketRight => {
                if self.review.show(self.review.index() + 1) {
                    self.changed(true);
                }
            }
            KeyCode::KeyR | KeyCode::Home => {
                self.follow = false;
                self.camera.reset();
                self.changed(false);
            }
            KeyCode::F3 => {
                self.panel.show_debug = !self.panel.show_debug;
                self.changed(false);
            }
            KeyCode::KeyH => {
                self.panel.hidden = !self.panel.hidden;
                self.take(None);
                self.changed(true);
            }
            KeyCode::Space => self.toggle_pause(),
            KeyCode::KeyF => self.toggle_follow(),
            KeyCode::KeyV => self.toggle_layer(),
            KeyCode::KeyB => {
                // A tool in hand keeps the tray open, so it goes too.
                self.panel.folded = !self.panel.folded || self.tool.is_some();
                self.take(None);
                self.changed(false);
            }
            KeyCode::KeyM => {
                self.follow = false;
                self.camera.overview();
                self.changed(false);
            }
            KeyCode::Enter | KeyCode::NumpadEnter => {
                self.draft.clear();
                self.show_plan();
                self.changed(false);
            }
            KeyCode::Backspace => {
                self.draft.undo();
                self.show_plan();
            }
            KeyCode::Escape
                if self.live.is_none()
                    && self
                        .menu
                        .as_ref()
                        .is_some_and(|m| m.page() != MenuPage::Main) =>
            {
                self.set_up(Menu::leave);
            }
            KeyCode::Escape if self.panel.menu => self.toggle_pause(),
            KeyCode::Escape if !self.draft.is_empty() => {
                self.draft.clear();
                self.show_plan();
            }
            KeyCode::Escape if std::mem::take(&mut self.panel.sky) => self.changed(false),
            KeyCode::Escape if self.panel.page.take().is_some() => self.changed(false),
            KeyCode::Escape
                if self.menu.is_some()
                    && self.tool.is_none()
                    && self.review.selected().is_none() =>
            {
                self.open_menu();
            }
            KeyCode::Escape => {
                self.follow = false;
                self.take(None);
                self.review.select(None);
                self.changed(true);
            }
            _ => {}
        }
    }
}
