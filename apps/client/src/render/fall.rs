//! Falling rain and snow. The shader places every drop from its number, so all
//! that is sent is how many there are.
use super::{
    DEPTH_FORMAT,
    frame::{LIGHT, Quality, SAMPLES},
};
use crate::sky::Look;
use std::ops::Range;

/// Snow is drawn with instances from this number on. Matches `fall.wgsl`.
const FLAKES: u32 = 1 << 20;
/// Drops and flakes when it falls hardest.
const MOST: [f32; 2] = [15_000.0, 13_000.0];

pub(super) struct Fall {
    pipeline: wgpu::RenderPipeline,
    share: f32,
}

/// Instances of drops and of flakes.
fn falling(look: &Look, share: f32) -> [Range<u32>; 2] {
    let [_, _, rain, snow] = look.fall;
    let count = |much: f32, most: f32| (much.clamp(0.0, 1.0) * most * share) as u32;
    let drops = count(rain, MOST[0]);
    let flakes = count(snow, MOST[1]);
    [0..drops, FLAKES..FLAKES + flakes]
}

impl Fall {
    pub(super) fn new(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        layout: &wgpu::PipelineLayout,
        quality: Quality,
    ) -> Self {
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("rain and snow"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("vs_fall"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Greater),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: SAMPLES,
                ..Default::default()
            },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some("fs_fall"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: LIGHT,
                    // Alpha above one marks what moves by itself.
                    blend: Some(wgpu::BlendState {
                        alpha: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::One,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                        ..wgpu::BlendState::ALPHA_BLENDING
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let share = match quality {
            Quality::High => 1.0,
            Quality::Light => 0.5,
        };
        Self { pipeline, share }
    }

    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass<'_>, look: &Look) {
        for drops in falling(look, self.share) {
            if !drops.is_empty() {
                pass.set_pipeline(&self.pipeline);
                pass.draw(0..4, drops);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_falls_from_a_dry_sky_and_flakes_have_numbers_of_their_own() {
        let mut look = Look::studio();
        assert!(falling(&look, 1.0).iter().all(|r| r.is_empty()));
        look.fall = [0.0, 0.0, 1.0, 0.5];
        let [drops, flakes] = falling(&look, 1.0);
        assert!(drops.end <= FLAKES && flakes.start == FLAKES);
        assert!(drops.len() > 5_000 && flakes.len() > 3_000);
        assert!(falling(&look, 0.5)[0].len() < drops.len());
    }
}
