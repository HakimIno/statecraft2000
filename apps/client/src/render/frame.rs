//! The passes of a frame around the scene itself. Depth comes first, then how
//! open each pixel is to the sky. The scene is drawn as light without an upper
//! limit, and the last passes turn that light into a picture.
use super::{
    DEPTH_FORMAT,
    lamps::Lamps,
    relief::{self, Relief},
    timing::Timing,
};

/// Samples per pixel. Every device can draw both formats with four.
pub const SAMPLES: u32 = 4;
pub const LIGHT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const OPENNESS: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;
/// Metres ahead of the eye.
const AHEAD: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;
const EXPOSURE: wgpu::TextureFormat = wgpu::TextureFormat::R16Float;
/// Sizes of the glow around bright spots, each half the one before.
const GLOWS: usize = 6;

/// What a graphics card is asked to do.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Quality {
    High,
    /// For cards that share the memory and power of the processor.
    Light,
}

impl Quality {
    pub fn of(adapter: &wgpu::Adapter) -> Self {
        match adapter.get_info().device_type {
            wgpu::DeviceType::DiscreteGpu | wgpu::DeviceType::VirtualGpu => Self::High,
            _ => Self::Light,
        }
    }

    /// Texels along a side of each square of the sun's view.
    pub fn shadow_size(self) -> u32 {
        match self {
            Self::High => 3072,
            Self::Light => 2048,
        }
    }

    /// Pixels of the frame along a side of each pixel searched for openness.
    fn coarse(self) -> u32 {
        match self {
            Self::High => 1,
            Self::Light => 2,
        }
    }
}

/// Textures that fit one target size, and the groups that read them.
struct Fitted {
    size: (u32, u32),
    depth: wgpu::TextureView,
    samples: wgpu::TextureView,
    light: wgpu::TextureView,
    /// The light of this frame, made steady by that of the last. The two change
    /// places with every frame, as do those of the exposure.
    steady: [wgpu::TextureView; 2],
    exposure: [wgpu::TextureView; 2],
    /// One depth for each pixel. Searching all samples takes far longer.
    ahead: wgpu::TextureView,
    /// Searched and smoothed.
    openness: [wgpu::TextureView; 2],
    glows: [wgpu::TextureView; GLOWS],
    /// For the scene: shadows, the smoothed openness, the light of lamps, and the
    /// town from above with the light in its air.
    surroundings: wgpu::BindGroup,
    measure: wgpu::BindGroup,
    search: wgpu::BindGroup,
    smooth: wgpu::BindGroup,
    resolve: wgpu::BindGroup,
    /// By which of the two is new.
    remember: [wgpu::BindGroup; 2],
    first: [wgpu::BindGroup; 2],
    /// Reads each glow.
    shrink: [wgpu::BindGroup; GLOWS],
    grow: [wgpu::BindGroup; GLOWS],
    finish: [wgpu::BindGroup; 2],
    cutout: wgpu::BindGroup,
}

pub struct Frame {
    quality: Quality,
    /// The second group of every pipeline that draws the scene.
    pub scene_layout: wgpu::BindGroupLayout,
    depth_layout: wgpu::BindGroupLayout,
    ahead_layout: wgpu::BindGroupLayout,
    post_layout: wgpu::BindGroupLayout,
    steady_layout: wgpu::BindGroupLayout,
    measure: wgpu::RenderPipeline,
    search: wgpu::RenderPipeline,
    smooth: wgpu::RenderPipeline,
    resolve: wgpu::RenderPipeline,
    steady: wgpu::RenderPipeline,
    expose: wgpu::RenderPipeline,
    first: wgpu::RenderPipeline,
    shrink: wgpu::RenderPipeline,
    grow: wgpu::RenderPipeline,
    finish: wgpu::RenderPipeline,
    cutout: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    fitted: Option<Fitted>,
    /// Which of the two memories the last frame wrote.
    newest: usize,
}

fn texture(
    binding: u32,
    sample_type: wgpu::TextureSampleType,
    layers: bool,
    multisampled: bool,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type,
            view_dimension: if layers {
                wgpu::TextureViewDimension::D2Array
            } else {
                wgpu::TextureViewDimension::D2
            },
            multisampled,
        },
        count: None,
    }
}

fn sampler(binding: u32, kind: wgpu::SamplerBindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(kind),
        count: None,
    }
}

fn seen_by_corners(entry: wgpu::BindGroupLayoutEntry) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ..entry
    }
}

fn view(binding: u32, view: &wgpu::TextureView) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry {
        binding,
        resource: wgpu::BindingResource::TextureView(view),
    }
}

const SMOOTH: wgpu::TextureSampleType = wgpu::TextureSampleType::Float { filterable: true };
const PLAIN: wgpu::TextureSampleType = wgpu::TextureSampleType::Float { filterable: false };

impl Frame {
    /// `globals` is the layout of the first group, and `format` the target's.
    pub fn new(
        device: &wgpu::Device,
        globals: &wgpu::BindGroupLayout,
        format: wgpu::TextureFormat,
        quality: Quality,
    ) -> Self {
        let layout = |label, entries: &[_]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries,
            })
        };
        let [heights, air, air_filter] = relief::read_by(wgpu::ShaderStages::FRAGMENT);
        let scene_layout = layout(
            "surroundings",
            &[
                texture(0, wgpu::TextureSampleType::Depth, true, false),
                sampler(1, wgpu::SamplerBindingType::Comparison),
                texture(2, SMOOTH, false, false),
                seen_by_corners(texture(4, SMOOTH, true, false)),
                seen_by_corners(sampler(5, wgpu::SamplerBindingType::Filtering)),
                heights,
                air,
                air_filter,
            ],
        );
        let depth_layout = layout(
            "depth",
            &[texture(2, wgpu::TextureSampleType::Depth, false, true)],
        );
        let ahead_layout = layout(
            "openness",
            &[
                texture(0, PLAIN, false, false),
                texture(1, SMOOTH, false, false),
            ],
        );
        let post_layout = layout(
            "picture",
            &[
                texture(0, PLAIN, false, true),
                texture(1, SMOOTH, false, false),
                texture(2, SMOOTH, false, false),
                sampler(3, wgpu::SamplerBindingType::Filtering),
                seen_by_corners(texture(4, PLAIN, false, false)),
            ],
        );
        let steady_layout = layout(
            "steady",
            &[
                texture(0, SMOOTH, false, false),
                texture(1, SMOOTH, false, false),
                texture(2, PLAIN, false, false),
                sampler(3, wgpu::SamplerBindingType::Filtering),
                texture(4, SMOOTH, false, false),
                texture(5, PLAIN, false, false),
            ],
        );
        let module = |label, text: &'static str| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(text.into()),
            })
        };
        let occlusion = module(
            "openness",
            concat!(include_str!("globals.wgsl"), include_str!("occlusion.wgsl")),
        );
        let post = module("picture", include_str!("post.wgsl"));
        let memory = module(
            "steady",
            concat!(include_str!("globals.wgsl"), include_str!("steady.wgsl")),
        );
        let pipeline_layout = |groups: &[Option<&wgpu::BindGroupLayout>]| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("whole screen"),
                bind_group_layouts: groups,
                immediate_size: 0,
            })
        };
        let measure_layout = pipeline_layout(&[Some(globals), Some(&depth_layout)]);
        let search_layout = pipeline_layout(&[Some(globals), Some(&ahead_layout)]);
        let picture_layout = pipeline_layout(&[Some(&post_layout)]);
        let memory_layout = pipeline_layout(&[Some(globals), Some(&steady_layout)]);
        let searched = match quality {
            Quality::High => [("LINES", 3.0), ("STEPS", 5.0), ("COARSE", 1.0)],
            Quality::Light => [("LINES", 2.0), ("STEPS", 4.0), ("COARSE", 2.0)],
        };
        let used = |entry_point| match entry_point {
            "fs_search" => &searched[..],
            "fs_smooth" => &searched[2..],
            _ => &[],
        };
        let pipeline = |entry_point: &'static str, format, added: bool| {
            let (module, layout) = match format {
                AHEAD => (&occlusion, &measure_layout),
                OPENNESS => (&occlusion, &search_layout),
                _ if matches!(entry_point, "fs_steady" | "fs_expose") => (&memory, &memory_layout),
                _ => (&post, &picture_layout),
            };
            // Wider glows are added to the finer ones, which keep most weight.
            let blend = added.then_some(wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::Constant,
                    dst_factor: wgpu::BlendFactor::OneMinusConstant,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent::REPLACE,
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry_point),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some(if entry_point == "fs_finish" {
                        "vs_finish"
                    } else {
                        "vs"
                    }),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module,
                    entry_point: Some(entry_point),
                    compilation_options: wgpu::PipelineCompilationOptions {
                        constants: used(entry_point),
                        ..Default::default()
                    },
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        Self {
            quality,
            measure: pipeline("fs_measure", AHEAD, false),
            search: pipeline("fs_search", OPENNESS, false),
            smooth: pipeline("fs_smooth", OPENNESS, false),
            resolve: pipeline("fs_resolve", LIGHT, false),
            steady: pipeline("fs_steady", LIGHT, false),
            expose: pipeline("fs_expose", EXPOSURE, false),
            first: pipeline("fs_first", LIGHT, false),
            shrink: pipeline("fs_shrink", LIGHT, false),
            grow: pipeline("fs_grow", LIGHT, true),
            finish: pipeline("fs_finish", format, false),
            cutout: pipeline("fs_cutout", format, false),
            scene_layout,
            depth_layout,
            ahead_layout,
            post_layout,
            steady_layout,
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("picture"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            fitted: None,
            newest: 0,
        }
    }

    /// Bytes of the textures for the current target size.
    pub fn bytes(&self) -> u64 {
        self.fitted.as_ref().map_or(0, |f| {
            let pixels = u64::from(f.size.0) * u64::from(f.size.1);
            // Depth and light per sample, resolved light and depth, two bytes
            // of openness, two lights to remember, and glows that sum to a third
            // of the light.
            pixels * (u64::from(SAMPLES) * (4 + 8) + 8 + 4 + 2 + 2 * 8 + 8 / 3)
        })
    }

    /// Whether it had to make them anew, and knows no last frame.
    pub fn fit(
        &mut self,
        device: &wgpu::Device,
        size: (u32, u32),
        shadows: &crate::shadows::Shadows,
        lamps: &Lamps,
        relief: &Relief,
    ) -> bool {
        if self.fitted.as_ref().is_some_and(|f| f.size == size) {
            return false;
        }
        let make = |label, format, by: u32, sample_count| {
            let side = |n: u32| (n / by).max(1);
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: side(size.0),
                        height: side(size.1),
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let depth = make("depth", DEPTH_FORMAT, 1, SAMPLES);
        let samples = make("light samples", LIGHT, 1, SAMPLES);
        let light = make("light", LIGHT, 1, 1);
        let steady = [(); 2].map(|()| make("steady light", LIGHT, 1, 1));
        let exposure = [(); 2].map(|()| make("exposure", EXPOSURE, u32::MAX, 1));
        let ahead = make("metres ahead", AHEAD, 1, 1);
        let openness = [self.quality.coarse(), 1].map(|by| make("openness", OPENNESS, by, 1));
        let glows: [_; GLOWS] = std::array::from_fn(|i| make("glow", LIGHT, 2 << i, 1));
        let group =
            |label, layout: &wgpu::BindGroupLayout, entries: &[wgpu::BindGroupEntry<'_>]| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some(label),
                    layout,
                    entries,
                })
            };
        let filter = |binding, s| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::Sampler(s),
        };
        // A pass never reads what it draws, so unused places hold a spare.
        let post = |source, glow, exposure| {
            group(
                "picture",
                &self.post_layout,
                &[
                    view(0, &samples),
                    view(1, source),
                    view(2, glow),
                    filter(3, &self.sampler),
                    view(4, exposure),
                ],
            )
        };
        let [first, second] = &exposure;
        let plain = |source| post(source, source, first);
        self.fitted = Some(Fitted {
            size,
            surroundings: group(
                "surroundings",
                &self.scene_layout,
                &[
                    view(0, &shadows.view),
                    filter(1, &shadows.sampler),
                    view(2, &openness[1]),
                    view(4, &lamps.view),
                    filter(5, &lamps.sampler),
                    view(6, &relief.heights),
                    view(7, &relief.air),
                    filter(8, &relief.filter),
                ],
            ),
            measure: group("depth", &self.depth_layout, &[view(2, &depth)]),
            search: group(
                "openness",
                &self.ahead_layout,
                &[view(0, &ahead), view(1, &openness[1])],
            ),
            smooth: group(
                "openness",
                &self.ahead_layout,
                &[view(0, &ahead), view(1, &openness[0])],
            ),
            resolve: plain(&glows[0]),
            remember: [1, 0].map(|old: usize| {
                group(
                    "steady",
                    &self.steady_layout,
                    &[
                        view(0, &light),
                        view(1, &steady[old]),
                        view(2, &ahead),
                        filter(3, &self.sampler),
                        view(4, &glows[0]),
                        view(5, &exposure[old]),
                    ],
                )
            }),
            first: [plain(&steady[0]), plain(&steady[1])],
            shrink: std::array::from_fn(|i| plain(&glows[i])),
            grow: std::array::from_fn(|i| plain(&glows[i])),
            finish: [
                post(&steady[0], &glows[0], first),
                post(&steady[1], &glows[0], second),
            ],
            cutout: plain(&light),
            depth,
            samples,
            light,
            steady,
            exposure,
            ahead,
            openness,
            glows,
        });
        true
    }

    fn fitted(&self) -> &Fitted {
        self.fitted.as_ref().expect("fitted to the target")
    }

    pub fn depth(&self) -> &wgpu::TextureView {
        &self.fitted().depth
    }

    pub fn samples(&self) -> &wgpu::TextureView {
        &self.fitted().samples
    }

    pub fn surroundings(&self) -> &wgpu::BindGroup {
        &self.fitted().surroundings
    }

    /// One pass over the whole target.
    fn pass(
        encoder: &mut wgpu::CommandEncoder,
        time: Option<wgpu::RenderPassTimestampWrites<'_>>,
        target: &wgpu::TextureView,
        pipeline: &wgpu::RenderPipeline,
        groups: &[&wgpu::BindGroup],
        added: Option<f64>,
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("whole screen"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: if added.is_some() {
                        wgpu::LoadOp::Load
                    } else {
                        wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
                    },
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: time,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        if let Some(share) = added {
            pass.set_blend_constant(wgpu::Color {
                r: share,
                g: share,
                b: share,
                a: 1.0,
            });
        }
        for (i, group) in groups.iter().enumerate() {
            pass.set_bind_group(i as u32, *group, &[]);
        }
        pass.draw(0..3, 0..1);
    }

    /// From the depth just drawn.
    pub fn find_openness(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        globals: &wgpu::BindGroup,
        timing: &Timing,
    ) {
        let f = self.fitted();
        for (target, pipeline, group) in [
            (&f.ahead, &self.measure, &f.measure),
            (&f.openness[0], &self.search, &f.search),
            (&f.openness[1], &self.smooth, &f.smooth),
        ] {
            let time = timing.stamp("openness");
            Self::pass(encoder, time, target, pipeline, &[globals, group], None);
        }
    }

    /// From the light just drawn to `target`. A cutout has no glow and keeps
    /// what nothing covers transparent.
    pub fn finish(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        globals: &wgpu::BindGroup,
        target: &wgpu::TextureView,
        cutout: bool,
        timing: &Timing,
    ) {
        self.newest = 1 - self.newest;
        let new = self.newest;
        let f = self.fitted();
        let mut pass = |target, pipeline, groups: &[&wgpu::BindGroup], added| {
            let time = timing.stamp("picture");
            Self::pass(encoder, time, target, pipeline, groups, added);
        };
        pass(&f.light, &self.resolve, &[&f.resolve], None);
        if cutout {
            pass(target, &self.cutout, &[&f.cutout], None);
            return;
        }
        let known = [globals, &f.remember[new]];
        pass(&f.steady[new], &self.steady, &known, None);
        pass(&f.glows[0], &self.first, &[&f.first[new]], None);
        for i in 1..GLOWS {
            pass(&f.glows[i], &self.shrink, &[&f.shrink[i - 1]], None);
        }
        for i in (0..GLOWS - 1).rev() {
            pass(&f.glows[i], &self.grow, &[&f.grow[i + 1]], Some(0.55));
        }
        pass(&f.exposure[new], &self.expose, &known, None);
        pass(target, &self.finish, &[&f.finish[new]], None);
    }
}
