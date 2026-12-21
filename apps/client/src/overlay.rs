//! egui layer painted over the scene, for the window and for captures.
use crate::ui::{Action, Panel, PanelInput};

pub struct Overlay {
    pub ctx: egui::Context,
    renderer: egui_wgpu::Renderer,
}

pub struct Painted {
    pub actions: Vec<Action>,
    /// Width covered by the panel, in physical pixels.
    pub panel_pixels: f32,
    pub platform: egui::PlatformOutput,
    pub repaint: bool,
    /// One draw per clipped egui primitive.
    pub draw_calls: u32,
}

impl Overlay {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let renderer = egui_wgpu::Renderer::new(
            device,
            format,
            egui_wgpu::RendererOptions {
                msaa_samples: 1,
                depth_stencil_format: None,
                dithering: true,
                predictable_texture_filtering: false,
            },
        );
        Self {
            ctx: egui::Context::default(),
            renderer,
        }
    }

    /// Run the panel `passes` times (captures need a layout pass) and paint
    /// the last result over `view`.
    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        view: &wgpu::TextureView,
        size: [u32; 2],
        mut input: impl FnMut() -> egui::RawInput,
        passes: usize,
        panel: &mut Panel,
        panel_input: &PanelInput,
    ) -> Painted {
        let mut actions = Vec::new();
        let mut width = 0.0;
        let mut output = None;
        let mut freed = Vec::new();
        for _ in 0..passes.max(1) {
            let mut full = self
                .ctx
                .run_ui(input(), |ui| (actions, width) = panel.show(ui, panel_input));
            for (id, deltas) in &full.textures_delta.set {
                for delta in deltas {
                    self.renderer.update_texture(device, queue, *id, delta);
                }
            }
            // Free only after this frame's draw, which may still sample them.
            freed.extend(full.textures_delta.free.iter().copied());
            full.textures_delta.clear();
            output = Some(full);
        }
        let output = output.expect("at least one pass");
        let jobs = self.ctx.tessellate(output.shapes, output.pixels_per_point);
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: size,
            pixels_per_point: output.pixels_per_point,
        };
        let mut encoder = device.create_command_encoder(&Default::default());
        let uploads = self
            .renderer
            .update_buffers(device, queue, &mut encoder, &jobs, &screen);
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("overlay"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            self.renderer
                .render(&mut pass.forget_lifetime(), &jobs, &screen);
        }
        queue.submit(uploads.into_iter().chain([encoder.finish()]));
        for id in &freed {
            self.renderer.free_texture(id);
        }
        let repaint = output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .is_some_and(|v| v.repaint_delay.is_zero());
        Painted {
            draw_calls: jobs.len() as u32,
            actions,
            panel_pixels: width * output.pixels_per_point,
            platform: output.platform_output,
            repaint,
        }
    }
}

/// Input for an offscreen frame of the given pixel size.
pub fn headless_input(size: [u32; 2], pixels_per_point: f32) -> egui::RawInput {
    let points = egui::vec2(size[0] as f32, size[1] as f32) / pixels_per_point;
    let mut raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, points)),
        ..Default::default()
    };
    raw.viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .native_pixels_per_point = Some(pixels_per_point);
    raw
}
