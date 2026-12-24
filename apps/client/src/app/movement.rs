//! Keys that are held and window edges, which move the camera.
use super::App;
use crate::scene;
use std::time::Instant;
use winit::keyboard::KeyCode;

/// The pointer this close to a window edge scrolls the view.
const EDGE_PIXELS: f32 = 6.0;

/// Radians per second for the rotate and tilt keys, and per pixel of drag.
const TURN_SPEED: f32 = 1.6;

const TILT_SPEED: f32 = 0.8;

/// Zoom keys scale the view by e^this per second.
const ZOOM_SPEED: f32 = 1.8;

/// Keys held for continuous movement, matched by position so any layout works.
pub(super) const MOVEMENT_KEYS: [KeyCode; 16] = [
    KeyCode::KeyW,
    KeyCode::KeyA,
    KeyCode::KeyS,
    KeyCode::KeyD,
    KeyCode::ArrowUp,
    KeyCode::ArrowLeft,
    KeyCode::ArrowDown,
    KeyCode::ArrowRight,
    KeyCode::KeyQ,
    KeyCode::KeyE,
    KeyCode::PageUp,
    KeyCode::PageDown,
    KeyCode::Equal,
    KeyCode::Minus,
    KeyCode::NumpadAdd,
    KeyCode::NumpadSubtract,
];

impl App {
    pub(super) fn holding(&self, keys: &[KeyCode]) -> f32 {
        f32::from(u8::from(keys.iter().any(|k| self.held.contains(k))))
    }

    /// Edge scrolling as forward and right, outside the interface.
    pub(super) fn edge(&self) -> (f32, f32) {
        let (w, h) = self.camera.viewport();
        let (x, y) = self.cursor;
        let inset = self.camera.left_inset();
        if !self.focused
            || !self.pointer_inside
            || self.press.is_some()
            || self.orbit.is_some()
            || x < inset
            || self.gfx.as_ref().is_some_and(|g| g.ui.covers_pointer())
        {
            return (0.0, 0.0);
        }
        let near = |v: f32| f32::from(u8::from(v < EDGE_PIXELS));
        let forward = near(y) - near(h as f32 - 1.0 - y);
        let right = near(w as f32 - 1.0 - x) - if inset < 1.0 { near(x) } else { 0.0 };
        (forward, right)
    }

    /// Apply held keys and edge scrolling, then ease the camera. Keeps
    /// requesting frames while the view moves.
    pub(super) fn move_camera(&mut self) {
        let now = Instant::now();
        let seconds = self
            .last_move
            .map_or(0.0, |t| (now - t).as_secs_f32())
            .min(0.1);
        let (edge_forward, edge_right) = self.edge();
        let forward = self.holding(&[KeyCode::KeyW, KeyCode::ArrowUp])
            - self.holding(&[KeyCode::KeyS, KeyCode::ArrowDown])
            + edge_forward;
        let right = self.holding(&[KeyCode::KeyD, KeyCode::ArrowRight])
            - self.holding(&[KeyCode::KeyA, KeyCode::ArrowLeft])
            + edge_right;
        let turn = self.holding(&[KeyCode::KeyQ]) - self.holding(&[KeyCode::KeyE]);
        let tilt = self.holding(&[KeyCode::PageDown]) - self.holding(&[KeyCode::PageUp]);
        let zoom = self.holding(&[KeyCode::Minus, KeyCode::NumpadSubtract])
            - self.holding(&[KeyCode::Equal, KeyCode::NumpadAdd]);
        let input = [forward, right, turn, tilt, zoom].iter().any(|v| *v != 0.0);
        if forward != 0.0 || right != 0.0 {
            self.follow = false;
        }
        if input {
            self.camera.drive(
                forward.clamp(-1.0, 1.0),
                right.clamp(-1.0, 1.0),
                turn * TURN_SPEED,
                tilt * TILT_SPEED,
                seconds,
            );
            if zoom != 0.0 {
                let (w, h) = self.camera.viewport();
                let x = (self.camera.left_inset() + w as f32) * 0.5;
                self.camera
                    .zoom_at(x, h as f32 * 0.5, (zoom * ZOOM_SPEED * seconds).exp());
            }
        }
        let moving = self.camera.animate(seconds);
        if input || moving {
            let pickables = &self.review.scene().pickables;
            self.camera.clear_of(|x, z| scene::roof_at(pickables, x, z));
            self.last_move = Some(now);
            self.refresh(false, false);
            // Another place lies under the pointer now.
            if self.tool.is_some() || self.founding() {
                self.show_plan();
            }
        } else {
            self.last_move = None;
        }
    }
}
