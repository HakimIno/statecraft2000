//! Drawing a frame: clocks, the scene and the interface on top.
use super::App;
use crate::{
    focus::{focus_cell, focus_point},
    host::Live,
    panel_data::{PanelData, brush_rim, map_overlay, menu_input},
    scene::{self, ViewParams},
    sky::Place,
    ui,
};
use std::time::Instant;

impl App {
    /// Traffic and people stop with the game. Wind and water go on.
    pub(super) fn bustling(&self) -> bool {
        self.live.as_ref().is_none_or(|live| !live.paused())
    }

    pub(super) fn advance_clock(&mut self) {
        let now = Instant::now();
        if self.ambient() {
            let seconds = self
                .last_clock
                .map_or(0.0, |t| (now - t).as_secs_f32().min(0.1));
            self.weather = (self.weather + seconds) % 3600.0;
            // The hour goes as fast as the game, and stands still on the start
            // screen.
            let mut pace = 0.0;
            if self.bustling() {
                self.clock = (self.clock + seconds) % 3600.0;
                pace = self.live.as_ref().map_or(0.0, |live| live.speed() as f32);
            }
            let place = Place::at(self.review.snapshot(), focus_cell(&self.camera));
            self.sky.advance(place, seconds, pace);
            self.last_clock = Some(now);
        } else {
            self.last_clock = None;
        }
        if let Some(gfx) = &mut self.gfx {
            gfx.renderer.set_clocks(self.clock, self.weather);
            gfx.renderer.set_sky(Some(&self.sky), self.weather);
        }
    }

    /// `announce` prints the inspection line. Live ticks refresh silently.
    pub(super) fn refresh(&mut self, scene: bool, announce: bool) {
        if self.follow
            && let Some(cell) = self.review.selected()
        {
            self.camera.look_at(focus_point(cell));
        }
        // Zones show while the player plans with a map tool.
        let tinted = self.review.set_zones(self.tool.is_some());
        let rebuilt = self.review.set_view(ViewParams::from_camera(&self.camera)) || tinted;
        let Some(gfx) = &mut self.gfx else { return };
        if scene || rebuilt {
            let player = self.live.as_ref().map(Live::player);
            gfx.deliver(&mut self.review, player, &self.palette);
            let text = self.review.describe().unwrap_or_else(|| {
                format!(
                    "Tick {} | no selection",
                    self.review.snapshot().tick().get()
                )
            });
            if announce {
                println!("{text}");
            }
            let params = self.review.params();
            if self.menu.is_some() && self.live.is_none() {
                gfx.window.set_title("Eastopia");
                gfx.window.request_redraw();
                return;
            }
            let mode = match &self.live {
                Some(live) if live.paused() => "paused".to_string(),
                Some(_) if self.follow => "live, following".to_string(),
                Some(_) => "live".to_string(),
                None => format!("snapshot {}/{}", self.review.index() + 1, self.review.len()),
            };
            gfx.window.set_title(&format!(
                "Eastopia — {mode} | {} chunks, {} boxes, {:?} detail | {text}",
                params.chunks.len(),
                self.review.scene().instances.len(),
                params.detail,
            ));
        }
        gfx.window.request_redraw();
    }

    /// Draw the scene, then the interface on top. Returns the player's intents.
    pub(super) fn draw(&mut self) -> Vec<ui::Action> {
        let Self {
            gfx,
            review,
            live,
            panel,
            follow,
            camera,
            debug,
            last_draw,
            tool,
            drawing,
            brush,
            cursor,
            menu,
            sky,
            palette,
            ..
        } = self;
        let Some(gfx) = gfx else { return Vec::new() };
        review.receive();
        gfx.deliver(review, live.as_ref().map(Live::player), palette);
        let frame = match gfx.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f)
            | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                gfx.surface.configure(&gfx.device, &gfx.config);
                gfx.window.request_redraw();
                return Vec::new();
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Vec::new();
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                eprintln!("client: surface validation error");
                return Vec::new();
            }
        };
        let view = frame.texture.create_view(&Default::default());
        let data = PanelData::new(review.snapshot(), live.as_ref());
        let start = menu.as_ref().filter(|_| live.is_none()).map(menu_input);
        if start.is_some() {
            // Menu screens draw the full-screen city illustration.
            let mut encoder = gfx.device.create_command_encoder(&Default::default());
            encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("menu clear"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            gfx.queue.submit([encoder.finish()]);
        } else {
            gfx.renderer.render(&gfx.device, &gfx.queue, &view, camera);
        }

        let now = Instant::now();
        let mut seconds = 0.0;
        if let Some(previous) = last_draw.replace(now) {
            seconds = (now - previous).as_secs_f32();
            let ms = seconds * 1000.0;
            debug.frame_ms = if debug.frame_ms == 0.0 {
                ms
            } else {
                debug.frame_ms * 0.9 + ms * 0.1
            };
        }
        debug.instances = gfx.renderer.instances();
        debug.chunks = review.params().chunks.len();
        debug.far_detail = review.params().detail == scene::Detail::Far;
        debug.gpu_bytes = gfx.renderer.gpu_bytes();
        let overlay_data = ui::MapOverlay {
            brush: brush_rim(camera, (*tool, *brush), *cursor),
            ..map_overlay(review, camera, data.home)
        };
        let input = data.input(
            review,
            live.as_ref(),
            *follow,
            (*tool, *drawing, *brush),
            *cursor,
            *debug,
            menu.as_ref(),
            Some(sky.report()),
            &overlay_data,
        );
        let size = [gfx.config.width, gfx.config.height];
        let scale = gfx.window.scale_factor() as f32;
        gfx.ui.begin(size, scale, seconds);
        let actions = match &start {
            Some(start) => ui::start_screen(&mut gfx.ui, start),
            None => panel.show(&mut gfx.ui, &input),
        };
        let moving = gfx.ui.end();
        let draws = gfx
            .painter
            .paint(&gfx.device, &gfx.queue, &frame.texture, &mut gfx.ui);
        gfx.window.pre_present_notify();
        gfx.queue.present(frame);
        debug.draw_calls = if start.is_some() {
            draws
        } else {
            gfx.renderer.draw_calls(camera) + draws
        };
        // The start screen covers the left of the map. The town stays centred
        // in the rest.
        let cover = start.map_or(0.0, |_| ui::start_cover(size, scale, gfx.ui.size()));
        let shifted = (cover - camera.left_inset()).abs() > 0.5;
        if shifted {
            camera.set_left_inset(cover);
        }
        // A scene that is on its way wants a frame of its own.
        let late = review.is_busy() || gfx.sent != Some(review.revision());
        if moving || shifted || late {
            gfx.window.request_redraw();
        }
        actions
    }
}
