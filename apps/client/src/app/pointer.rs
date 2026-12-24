//! The mouse on the map: presses, drags and clicks.
use super::App;
use crate::{
    scene,
    tools::{Brush, Tool},
};

const DRAG_THRESHOLD: f32 = 4.0;

const DRAG_TURN: f32 = 0.006;

const DRAG_TILT: f32 = 0.004;

/// The ground under a button that went down. The view may move before it comes
/// up again, and what began there stays.
#[derive(Clone, Copy)]
pub(super) struct Anchor {
    pub(super) at: [f32; 2],
    /// Metres that a pixel covered there.
    pub(super) pixel: f32,
}

/// A held button: where it went down, the last pointer position and
/// whether it has moved far enough to count as a drag instead of a click.
#[derive(Clone, Copy)]
pub(super) struct Press {
    pub(super) start: (f32, f32),
    pub(super) last: (f32, f32),
    pub(super) dragging: bool,
    /// None over the sky, and for buttons that only turn the view.
    pub(super) anchor: Option<Anchor>,
}

impl Press {
    pub(super) fn new(at: (f32, f32)) -> Self {
        Self {
            start: at,
            last: at,
            dragging: false,
            anchor: None,
        }
    }

    pub(super) fn to(self, now: (f32, f32)) -> Self {
        let far = (now.0 - self.start.0).hypot(now.1 - self.start.1);
        Self {
            last: now,
            dragging: self.dragging || far > DRAG_THRESHOLD,
            ..self
        }
    }
}

impl App {
    pub(super) fn moved(&mut self, now: (f32, f32)) {
        self.cursor = now;
        self.pointer_inside = true;
        if let Some(press) = self.orbit {
            let (last, press) = (press.last, press.to(now));
            self.orbit = Some(press);
            if press.dragging {
                self.follow = false;
                self.camera
                    .orbit(-(now.0 - last.0) * DRAG_TURN, (now.1 - last.1) * DRAG_TILT);
                self.changed(false);
            }
        } else if self.edge() != (0.0, 0.0) && self.last_move.is_none() {
            self.changed(false);
        }
        let last = self.press.map(|p| p.last);
        self.press = self.press.map(|p| p.to(now));
        if let Some(tool) = self.tool {
            if tool.is_road() && self.sweeps(tool) && self.press.is_some_and(|p| p.dragging) {
                let under = self.aimed(&self.draft, tool, now);
                self.draft.sweep(under.and_then(|a| a.over));
            }
            let paints = matches!(tool, Tool::Zone(_)) && self.brush == Brush::Square;
            if let Some(press) = self.press.filter(|p| paints && p.dragging) {
                if self.stroke.is_empty() {
                    self.stroke.extend(press.anchor.map(|a| a.at));
                }
                // A hand at rest adds nothing.
                let last = self.stroke.last().copied();
                let moved =
                    |p: &[f32; 2]| last.is_none_or(|l| (p[0] - l[0]).hypot(p[1] - l[1]) > 1.0);
                self.stroke.extend(self.ground(now).filter(moved));
            }
            self.show_plan();
        } else if let (Some(press), Some(last)) = (self.press, last)
            && press.dragging
        {
            self.follow = false;
            self.camera.pan(last, now);
            self.changed(false);
        }
        if self.founding() {
            self.show_plan();
        }
    }

    pub(super) fn left_down(&mut self) {
        let (x, y) = self.cursor;
        let anchor = self.ground((x, y)).map(|at| Anchor {
            at,
            pixel: self.camera.pixel_on_ground(x, y),
        });
        self.press = Some(Press {
            anchor,
            ..Press::new((x, y))
        });
    }

    /// The left button came up: a tool does its work, or a click selects.
    pub(super) fn left_up(&mut self) {
        let press = self.press.take();
        if let (Some(press), Some(tool)) = (press, self.tool) {
            if tool.is_road() {
                self.draw_road(tool, press);
            } else if let Some(plan) = self.placed(tool, Some(press)) {
                self.carry_out(plan);
            }
            self.stroke.clear();
            self.show_plan();
            self.refresh(true, false);
        } else if press.is_some_and(|p| !p.dragging) && self.founding() {
            self.show_plan();
            self.found();
        } else if press.is_some_and(|p| !p.dragging) {
            let (x, y) = self.cursor;
            let ray = self.camera.ray(x, y);
            let ground = self.camera.ground_point(x, y);
            let cell = scene::pick(self.review.scene(), self.review.roads(), &ray, ground);
            self.review.select(cell);
            self.changed(true);
        }
    }

    /// A right click that turned nothing takes back a point, then the tool.
    pub(super) fn right_up(&mut self) {
        let clicked = self.orbit.take().is_some_and(|p| !p.dragging);
        if !clicked || self.tool.is_none() {
            return;
        }
        if self.draft.is_empty() {
            self.take(None);
        } else {
            self.draft.undo();
            self.show_plan();
        }
        self.changed(false);
    }

    /// The pointer is on the map, not on the interface.
    pub(super) fn over_map(&self) -> bool {
        let covered = self.gfx.as_ref().is_some_and(|g| g.ui.covers_pointer());
        self.pointer_inside && !covered
    }

    /// The ground that is seen at a window position.
    pub(super) fn ground(&self, (x, y): (f32, f32)) -> Option<[f32; 2]> {
        let [x, _, z] = self.camera.ground_point(x, y)?;
        Some([x, z])
    }
}
