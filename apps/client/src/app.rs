//! The game in its window: what it holds, and which part answers to an event.
//! Each part below adds the methods of one concern to [`App`].
mod building;
mod frame;
mod keys;
mod movement;
mod pointer;
mod session;
#[cfg(test)]
mod tests;

use crate::{
    atlas::MapLayer,
    camera::Camera,
    drafting::{Draft, Drawing, Order},
    focus::{LAND_HALF_HEIGHT, focus_cell, focus_point},
    host::{FeeChange, Live},
    menu::Menu,
    newgame,
    palette::Palette,
    panel_data::home_nation,
    review::Review,
    sky::{Place, Sky},
    tools::{Brush, Tool},
    ui,
    window::Gfx,
};
use game_core::commands::Command;
use movement::MOVEMENT_KEYS;
use pointer::Press;
use session::{any_seed, wait_for_town};
use std::{collections::HashSet, time::Instant};
use winit::{
    application::ApplicationHandler,
    event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::ActiveEventLoop,
    keyboard::{KeyCode, PhysicalKey},
    window::WindowId,
};

const CONTROLS: &str = "WASD or arrows move | Q E rotate | PgUp PgDn tilt | + - or wheel zoom | \
drag left to pan, middle or right to rotate and tilt | click selects";

pub struct App {
    review: Review,
    camera: Camera,
    palette: Palette,
    gfx: Option<Gfx>,
    cursor: (f32, f32),
    press: Option<Press>,
    pub error: Option<String>,
    live: Option<Live>,
    /// Wall time of the previous live frame. Host pacing only.
    last_frame: Option<Instant>,
    /// Keep the selected parcel at the centre of the view.
    follow: bool,
    panel: ui::Panel,
    debug: ui::DebugStats,
    /// Wall time of the previous drawn frame, for the debug frame time.
    last_draw: Option<Instant>,
    /// Active map tool. A left drag then plans an area instead of panning.
    tool: Option<Tool>,
    /// How roads are drawn, and the points of one that is.
    drawing: Drawing,
    brush: Brush,
    /// Where the pointer went while it paints zones square by square.
    stroke: Vec<[f32; 2]>,
    draft: Draft,
    /// A ring that was ordered. The roads inside it go once it is there, unless
    /// that takes longer than until this tick.
    ring: Option<(Order, u64)>,
    /// Present in the game frame. Without a live session the start screen shows.
    menu: Option<Menu>,
    /// Set by the Quit button; the event loop exits after the frame.
    quit: bool,
    /// Movement keys held down.
    held: HashSet<KeyCode>,
    /// A held middle or right button rotates and tilts.
    orbit: Option<Press>,
    /// Wall time of the previous camera step while the view moves.
    last_move: Option<Instant>,
    /// Edge scrolling needs the pointer over a focused window.
    pointer_inside: bool,
    focused: bool,
    /// Presentation seconds of people and traffic. They run on the start
    /// screen and in unpaused play.
    clock: f32,
    /// Those of wind and water, which run whenever a frame is drawn, and the
    /// wall time that both last advanced.
    weather: f32,
    sky: Sky,
    last_clock: Option<Instant>,
}

impl App {
    pub fn new(
        review: Review,
        camera: Camera,
        palette: Palette,
        mut live: Option<Live>,
        menu: Option<Menu>,
    ) -> Self {
        if let Some(live) = &mut live {
            wait_for_town(live);
        }
        let place = Place::at(review.snapshot(), focus_cell(&camera));
        let sky = match menu {
            Some(_) => Sky::evening(place),
            None => Sky::new(place),
        };
        Self {
            review,
            camera,
            palette,
            gfx: None,
            cursor: (0.0, 0.0),
            press: None,
            error: None,
            live,
            last_frame: None,
            follow: false,
            panel: ui::Panel::default(),
            debug: ui::DebugStats::default(),
            last_draw: None,
            tool: None,
            drawing: Drawing::default(),
            brush: Brush::default(),
            stroke: Vec::new(),
            draft: Draft::default(),
            ring: None,
            menu,
            quit: false,
            held: HashSet::new(),
            orbit: None,
            last_move: None,
            pointer_inside: false,
            focused: true,
            clock: 0.0,
            weather: 0.0,
            sky,
            last_clock: None,
        }
    }

    /// Whether anything in the picture moves by itself. A review of held
    /// snapshots stays still.
    fn ambient(&self) -> bool {
        self.live.is_some() || self.menu.is_some()
    }

    /// `scene` is true when the snapshot or selection changed. Camera moves
    /// rebuild only when the visible chunks, detail or outline width change.
    fn changed(&mut self, scene: bool) {
        self.refresh(scene, scene);
    }

    fn set_layer(&mut self, layer: Option<MapLayer>) {
        self.review.set_layer(layer);
        self.changed(true);
    }

    /// Show the last map layer again, or the plain land.
    fn toggle_layer(&mut self) {
        let layer = match self.review.layer() {
            Some(_) => None,
            None => Some(self.panel.last_layer),
        };
        self.set_layer(layer);
    }

    /// Follow the selected parcel, or the home nation's newest project.
    fn toggle_follow(&mut self) {
        if self.follow {
            self.follow = false;
        } else {
            if self.review.selected().is_none() {
                let snapshot = self.review.snapshot();
                let site = home_nation(snapshot, self.live.as_ref())
                    .and_then(|home| snapshot.nation(home))
                    .and_then(|n| n.projects.last())
                    .map(|p| p.cell);
                self.review.select(site);
            }
            self.follow = self.review.selected().is_some();
        }
        self.changed(true);
    }

    fn apply(&mut self, actions: Vec<ui::Action>) {
        for action in actions {
            match action {
                ui::Action::TogglePause => self.toggle_pause(),
                ui::Action::SubmitTax(tax, rate_ppm) => {
                    self.submit_governor(|nation| Command::SetTaxRate {
                        nation,
                        tax,
                        rate_ppm,
                    })
                }
                ui::Action::SubmitGrant(grant_minor) => {
                    self.submit_governor(|nation| Command::SetRelocationGrant {
                        nation,
                        grant_minor,
                    })
                }
                ui::Action::Borrow(amount_minor) => {
                    self.submit_governor(|nation| Command::Borrow {
                        nation,
                        amount_minor,
                    })
                }
                ui::Action::Repay(amount_minor) => self.submit_governor(|nation| Command::Repay {
                    nation,
                    amount_minor,
                }),
                ui::Action::SetTool(tool) => {
                    self.take(tool);
                    self.changed(false);
                }
                ui::Action::SetDrawing(drawing) => self.draw_as(drawing),
                ui::Action::SetBrush(brush) => {
                    self.brush = brush;
                    self.show_plan();
                    self.changed(false);
                }
                ui::Action::ToggleFollow => self.toggle_follow(),
                ui::Action::SetLayer(layer) => self.set_layer(layer),
                ui::Action::SetSpeed(speed) => self.set_speed(speed),
                ui::Action::Save(slot) => self.save(slot),
                ui::Action::Plan => self.set_up(|menu| menu.plan(any_seed())),
                ui::Action::BrowseSaves => self.set_up(Menu::browse_saves),
                ui::Action::Settings => self.set_up(Menu::settings),
                ui::Action::Leave => self.set_up(Menu::leave),
                ui::Action::Change(change) => self.set_up(|menu| menu.change(change)),
                ui::Action::AnotherMap => {
                    self.set_up(|menu| menu.change(newgame::Change::Seed(any_seed())));
                }
                ui::Action::NewGame => {
                    if let Some(live) = self.menu.as_mut().and_then(Menu::start) {
                        self.begin(live);
                    }
                    self.changed(false);
                }
                ui::Action::Load(slot) => {
                    let Some(menu) = &mut self.menu else { continue };
                    match menu.load(slot) {
                        Some(live) => self.begin(live),
                        None => {
                            eprintln!("client: {}", menu.fault().unwrap_or("load failed"));
                            self.changed(false);
                        }
                    }
                }
                ui::Action::SetSky(wish) => {
                    self.sky.wish(wish);
                    self.changed(false);
                }
                ui::Action::ShowSite => {
                    let snapshot = self.review.snapshot();
                    let player = self.live.as_ref().map(Live::player);
                    let Some(at) = player.and_then(|p| snapshot.promising_site(p)) else {
                        continue;
                    };
                    self.camera
                        .fly_home(focus_point(at), LAND_HALF_HEIGHT / 2.0);
                    self.changed(false);
                }
                ui::Action::Deselect => {
                    self.follow = false;
                    self.review.select(None);
                    self.changed(true);
                }
                ui::Action::Speak(lang) => {
                    let Some(menu) = &self.menu else { continue };
                    if let Err(e) = menu.speak(lang) {
                        eprintln!("client: the language was not stored: {e}");
                    }
                    self.changed(false);
                }
                ui::Action::Resize(size) => {
                    if let Some(gfx) = &mut self.gfx {
                        gfx.ui.set_size(size);
                    }
                    let Some(menu) = &self.menu else { continue };
                    if let Err(e) = menu.resize(size) {
                        eprintln!("client: the size was not stored: {e}");
                    }
                    self.changed(false);
                }
                ui::Action::OpenMenu => self.open_menu(),
                ui::Action::MainMenu => self.main_menu(),
                ui::Action::Quit => self.quit = true,
                ui::Action::SubmitFee(fee_minor) => {
                    let Some(live) = &mut self.live else { continue };
                    let nation = live.player();
                    match live.submit_fee(FeeChange { nation, fee_minor }) {
                        Ok(status) => println!("Fee request {fee_minor}: {status:?}"),
                        Err(e) => eprintln!("client: {e}"),
                    }
                    self.changed(false);
                }
            }
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gfx.is_some() {
            return;
        }
        match Gfx::new(event_loop, self.camera.viewport()) {
            Ok(mut gfx) => {
                let own = self.menu.as_ref().map(Menu::size);
                gfx.ui.set_size(own.unwrap_or_default());
                let size = gfx.window.inner_size();
                self.camera.resize(size.width, size.height);
                self.gfx = Some(gfx);
                self.review.look_ahead();
                self.review.open_workshop(&self.palette);
                let mode = if self.menu.is_some() {
                    "Start screen picks a nation | in play Space pauses, Esc opens the game menu, \
                     1 2 3 set 1× 2× 4× | F follows the site"
                        .to_string()
                } else if self.live.is_some() {
                    "Space pauses | 1 2 3 set 1× 2× 4× | F follows the site | Tools along the bottom"
                        .to_string()
                } else {
                    format!("1-{} or [ ] switch snapshot", self.review.len())
                };
                println!(
                    "Controls: {CONTROLS} | {mode} | R resets | M shows the map | \
                     H hides the interface | F3 stats | Esc clears selection"
                );
                self.changed(true);
            }
            Err(e) => {
                self.error = Some(format!("cannot open a GPU window: {e}"));
                event_loop.exit();
            }
        }
    }

    /// A running live session and the start screen redraw continuously,
    /// paced by vsync.
    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if self.ambient()
            && let Some(gfx) = &self.gfx
        {
            gfx.window.request_redraw();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        // Releases always count, so a key never sticks behind the interface.
        if let WindowEvent::KeyboardInput {
            event:
                KeyEvent {
                    physical_key: PhysicalKey::Code(code),
                    state: ElementState::Released,
                    ..
                },
            ..
        } = event
        {
            self.held.remove(&code);
        }
        if let Some(gfx) = &mut self.gfx {
            let taken = gfx.ui.event(&event);
            if matches!(
                event,
                WindowEvent::CursorMoved { .. }
                    | WindowEvent::CursorLeft { .. }
                    | WindowEvent::MouseInput { .. }
                    | WindowEvent::MouseWheel { .. }
                    | WindowEvent::KeyboardInput { .. }
            ) {
                gfx.window.request_redraw();
            }
            // The pointer position is always followed, for zooming and edges.
            if taken && !matches!(event, WindowEvent::CursorMoved { .. }) {
                return;
            }
        }
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(gfx) = &mut self.gfx {
                    gfx.resize(size);
                }
                self.camera.resize(size.width, size.height);
                self.changed(false);
            }
            WindowEvent::Focused(focused) => {
                self.focused = focused;
                if !focused {
                    self.held.clear();
                    self.orbit = None;
                }
            }
            WindowEvent::CursorEntered { .. } => self.pointer_inside = true,
            WindowEvent::CursorLeft { .. } => {
                self.pointer_inside = false;
                self.show_plan();
            }
            WindowEvent::RedrawRequested => {
                self.follow_setup();
                self.move_camera();
                self.advance_clock();
                if let Err(e) = self.step_live() {
                    self.error = Some(e);
                    event_loop.exit();
                    return;
                }
                let actions = self.draw();
                self.apply(actions);
                if self.quit {
                    event_loop.exit();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.moved((position.x as f32, position.y as f32));
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let pressed = state == ElementState::Pressed;
                match button {
                    MouseButton::Left if pressed => self.left_down(),
                    MouseButton::Left => self.left_up(),
                    MouseButton::Middle | MouseButton::Right if pressed => {
                        self.orbit = Some(Press::new(self.cursor));
                    }
                    MouseButton::Middle => self.orbit = None,
                    MouseButton::Right => self.right_up(),
                    _ => {}
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let lines = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 40.0,
                };
                let (x, y) = self.cursor;
                self.camera.zoom_at(x, y, 0.88_f32.powf(lines));
                self.changed(false);
            }
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        physical_key: PhysicalKey::Code(code),
                        state: ElementState::Pressed,
                        repeat,
                        ..
                    },
                ..
            } => {
                let raised = matches!(self.tool, Some(Tool::Road(_)));
                if raised && matches!(code, KeyCode::PageUp | KeyCode::PageDown) {
                    let mut drawing = self.drawing;
                    drawing.raise(code == KeyCode::PageUp);
                    self.draw_as(drawing);
                } else if MOVEMENT_KEYS.contains(&code) {
                    self.held.insert(code);
                    self.changed(false);
                } else if !repeat {
                    self.key(code);
                }
            }
            _ => {}
        }
    }
}
