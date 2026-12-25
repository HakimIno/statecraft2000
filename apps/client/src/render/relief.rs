//! The town as seen from straight above, and the light in its air. Two squares
//! around the view, a fine one and a wide one, hold how high everything stands and
//! the colours of its roofs and fronts. Glass follows rays over them to show what
//! stands across the street, and two grids of places above the ground gather the
//! light that comes from the sky, from sunny fronts and from video walls.
//! [ADR 0071](../../../../docs/adr/0071-the-town-in-its-glass.md) tells why.
use super::{
    Quality,
    cull::{Draw, Shown, Solids},
    frame::LIGHT,
    timing::Timing,
};
use crate::{camera::Camera, shadows::Cascade};
use bytemuck::{Pod, Zeroable};

/// Matches `globals.wgsl`.
pub const SQUARES: usize = 2;
/// Texels along a side of each square. Matches `RELIEF_SIDE` in `relief.wgsl`.
const SIDE: u32 = 1280;
/// Metres per texel of each square.
const TEXELS: [f32; SQUARES] = [0.75, 3.0];
/// Pictures of the heights, each half as large as the one before. Matches
/// `RELIEF_TOP`.
const MIPS: u32 = 7;
/// Heights, fronts and roofs of each square.
const LAYERS: u32 = 3 * SQUARES as u32;
/// The squares move by this many texels at a time, so they are seldom drawn anew.
const STRIDE: f32 = 64.0;
/// How far they lie ahead of the focus, in shares of half their side.
const FORWARD: f32 = 0.25;

/// Places along a side of each grid, and above each other. Matches `light.wgsl`.
const AIR_SIDE: u32 = 96;
const AIR_LAYERS: u32 = 20;
/// Metres from place to place, across and up. Matches `AIR_STEPS`.
const AIR_STEPS: [[f32; 2]; SQUARES] = [[8.0, 5.0], [32.0, 9.0]];
/// Layers of a grid that lie below the ground at the focus.
const SUNK: f32 = 3.0;
/// Every place is looked at again once in so many frames.
const TURNS: u32 = 32;
/// Half heights of the view between which all of this fades out. From higher up no
/// pixel shows a street.
const FADE: [f32; 2] = [420.0, 700.0];
/// How far the sun may move, as the length of the way between, before shades are
/// found again.
const MOVED: f32 = 0.004;

/// Tells the shaders whether there is anything of this. Code that a card never runs
/// still takes registers from the rest, so `Light` is compiled without it.
pub fn switch(quality: Quality) -> &'static str {
    match quality {
        Quality::High => "const BOUNCES: bool = true;\n",
        Quality::Light => "const BOUNCES: bool = false;\n",
    }
}

const HEIGHTS: wgpu::TextureFormat = wgpu::TextureFormat::R32Uint;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// What the shaders know about both. Matches the end of `Globals`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Laid {
    pub squares: [Cascade; SQUARES],
    /// The lowest place of each grid by number, and how much it counts.
    pub air: [[f32; 4]; SQUARES],
}

/// Where the squares and grids lie for a view.
pub fn lay(camera: &Camera) -> Laid {
    let focus = camera.focus();
    let forward = camera.shader_view().forward;
    let long = forward[0].hypot(forward[2]).max(1e-3);
    let share = (FADE[1] - camera.half_height()) / (FADE[1] - FADE[0]);
    if share <= 0.0 {
        return Laid::default();
    }
    let mut out = Laid::default();
    for (k, texel) in TEXELS.into_iter().enumerate() {
        let radius = texel * SIDE as f32 * 0.5;
        let ahead = [0, 2].map(|a| focus[a] + forward[a] / long * radius * FORWARD);
        let stride = texel * STRIDE;
        out.squares[k] = Cascade {
            middle: ahead.map(|v| (v / stride).round() * stride),
            radius,
            texel,
        };
        let [across, up] = AIR_STEPS[k];
        let low = ahead.map(|v| (v / across).round() - AIR_SIDE as f32 * 0.5);
        let ground = (focus[1] / up).floor() - SUNK;
        out.air[k] = [low[0], ground, low[1], share.min(1.0)];
    }
    out
}

/// Matches `Task` in `bounce.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Task {
    level: u32,
    turn: u32,
    turns: u32,
    all: u32,
    held: [f32; 4],
}

/// Pipelines that draw the town from above.
struct Lift {
    land: wgpu::RenderPipeline,
    model: wgpu::RenderPipeline,
    cube: wgpu::RenderPipeline,
    road: wgpu::RenderPipeline,
}

/// One square: what it is drawn into, and the groups that work on it.
struct Square {
    targets: [wgpu::TextureView; 3],
    place: wgpu::Buffer,
    placed: wgpu::BindGroup,
    /// From each picture of the heights to the next smaller one.
    shrink: Vec<wgpu::BindGroup>,
    shade: wgpu::BindGroup,
    task: wgpu::Buffer,
    bounce: wgpu::BindGroup,
}

/// Everything that only a strong card does.
struct Busy {
    lift: Lift,
    shrink: wgpu::ComputePipeline,
    shades: [wgpu::ComputePipeline; SQUARES],
    /// Look out from a share of all places, and from those that are new.
    turn: wgpu::ComputePipeline,
    fresh: wgpu::ComputePipeline,
    depth: wgpu::TextureView,
    squares: [Square; SQUARES],
    /// What the compute shaders read of the first grid while they fill it.
    around: wgpu::BindGroup,
}

pub struct Relief {
    pub heights: wgpu::TextureView,
    pub air: wgpu::TextureView,
    pub filter: wgpu::Sampler,
    busy: Option<Busy>,
    /// What stands in each square.
    shown: Shown,
    boxes: wgpu::Buffer,
    room: usize,
    laid: Laid,
    /// Toward the sun when shades were found last.
    sun: [f32; 3],
    /// Another scene has come since the squares were drawn.
    stale: bool,
    turn: u32,
}

/// What the passes of a frame need from the renderer.
pub struct Tools<'a> {
    pub globals: &'a wgpu::BindGroup,
    pub materials: &'a wgpu::BindGroup,
    /// The grid of the land with the instances of the roads.
    pub grid: (&'a wgpu::Buffer, &'a wgpu::Buffer, u32),
    pub land: &'a wgpu::Buffer,
    pub roads: std::ops::Range<u32>,
    pub solids: &'a Solids,
}

fn texture(
    device: &wgpu::Device,
    label: &str,
    size: [u32; 3],
    (dimension, format): (wgpu::TextureDimension, wgpu::TextureFormat),
    (mips, usage): (u32, wgpu::TextureUsages),
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: size[2],
        },
        mip_level_count: mips,
        sample_count: 1,
        dimension,
        format,
        usage,
        view_formats: &[],
    })
}

/// One layer of one picture of the heights.
fn flat(texture: &wgpu::Texture, layer: u32, mip: u32) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2),
        base_array_layer: layer,
        array_layer_count: Some(1),
        base_mip_level: mip,
        mip_level_count: Some(1),
        ..Default::default()
    })
}

fn view(binding: u32, view: &wgpu::TextureView) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry {
        binding,
        resource: wgpu::BindingResource::TextureView(view),
    }
}

/// Entries of the group that the scene reads, for its layout.
pub fn read_by(visibility: wgpu::ShaderStages) -> [wgpu::BindGroupLayoutEntry; 3] {
    let texture = |binding, sample_type, view_dimension| wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Texture {
            sample_type,
            view_dimension,
            multisampled: false,
        },
        count: None,
    };
    [
        texture(
            6,
            wgpu::TextureSampleType::Uint,
            wgpu::TextureViewDimension::D2Array,
        ),
        texture(
            7,
            wgpu::TextureSampleType::Float { filterable: true },
            wgpu::TextureViewDimension::D3,
        ),
        wgpu::BindGroupLayoutEntry {
            binding: 8,
            visibility,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        },
    ]
}

impl Relief {
    /// `layouts` are those of the globals, of a square of the sun and of the
    /// materials, and `buffers` the corners of a cube-like mesh, of a model and of
    /// an instance.
    pub fn new(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        layouts: [&wgpu::BindGroupLayout; 3],
        lamps: (&wgpu::TextureView, &wgpu::Sampler),
        buffers: [wgpu::VertexBufferLayout<'_>; 3],
        quality: Quality,
    ) -> Self {
        use wgpu::{TextureDimension as D, TextureUsages as U};
        let on = quality == Quality::High;
        let (side, mips) = if on { (SIDE, MIPS) } else { (1, 1) };
        let used = U::TEXTURE_BINDING | U::STORAGE_BINDING;
        let heights = texture(
            device,
            "the town from above",
            [side, side, LAYERS],
            (D::D2, HEIGHTS),
            (mips, used | U::RENDER_ATTACHMENT),
        );
        let [wide, high] = if on {
            [AIR_SIDE, AIR_LAYERS * 4 * SQUARES as u32]
        } else {
            [1, 1]
        };
        let air = texture(
            device,
            "light in the air",
            [wide, wide, high],
            (D::D3, LIGHT),
            (1, used),
        );
        let filter = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("light in the air"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let all = heights.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let air_view = air.create_view(&Default::default());
        let busy = on.then(|| Busy::new(device, shader, layouts, lamps, buffers, &heights, &air));
        Self {
            heights: all,
            air: air_view,
            filter,
            busy,
            shown: Shown::default(),
            boxes: super::Renderer::instance_buffer(device, 1024),
            room: 1024,
            laid: Laid::default(),
            sun: [0.0; 3],
            stale: true,
            turn: 0,
        }
    }

    /// Draw the squares anew before they are read again.
    pub fn refresh(&mut self) {
        self.stale = true;
    }

    /// Where everything lies for this view, or nothing on a card that shares its
    /// work with the processor.
    pub fn lay(&self, camera: &Camera) -> Laid {
        match self.busy {
            Some(_) => lay(camera),
            None => Laid::default(),
        }
    }

    /// Bring both up to date for a frame that lies as `lay` said. `cut` forgets
    /// what the air held.
    pub fn work(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        encoder: &mut wgpu::CommandEncoder,
        by: &Tools<'_>,
        (laid, toward, cut): (Laid, [f32; 3], bool),
        draw: impl Fn(&mut wgpu::RenderPass<'_>, &[Draw], [&wgpu::RenderPipeline; 2]),
        timing: &Timing,
    ) {
        let Some(busy) = &self.busy else { return };
        if laid.air[0][3] <= 0.0 {
            // From high above nothing reads it. What it holds grows old.
            self.laid = laid;
            return;
        }
        let redrawn = self.stale || self.laid.squares != laid.squares;
        if redrawn {
            self.shown.find_above(by.solids, &laid.squares);
            if self.shown.boxes.len() > self.room {
                self.room = self.shown.boxes.len().next_power_of_two();
                self.boxes = super::Renderer::instance_buffer(device, self.room);
            }
            queue.write_buffer(&self.boxes, 0, bytemuck::cast_slice(&self.shown.boxes));
            for (k, square) in busy.squares.iter().enumerate() {
                queue.write_buffer(&square.place, 0, bytemuck::bytes_of(&laid.squares[k]));
                let mut pass = busy.look_down(encoder, square, timing);
                pass.set_bind_group(0, by.globals, &[]);
                pass.set_bind_group(1, &square.placed, &[]);
                pass.set_bind_group(2, by.materials, &[]);
                pass.set_pipeline(&busy.lift.land);
                pass.draw(0..3, 0..1);
                let (vertices, indices, count) = by.grid;
                pass.set_pipeline(&busy.lift.road);
                pass.set_vertex_buffer(0, vertices.slice(..));
                pass.set_vertex_buffer(1, by.land.slice(..));
                pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint16);
                pass.draw_indexed(0..count, 0, by.roads.clone());
                pass.set_vertex_buffer(1, self.boxes.slice(..));
                let lift = [&busy.lift.model, &busy.lift.cube];
                draw(&mut pass, &self.shown.views[k], lift);
            }
        }
        let gap = |a: usize| (self.sun[a] - toward[a]).powi(2);
        let moved = (gap(0) + gap(1) + gap(2)).sqrt() > MOVED;
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("light in the air"),
            timestamp_writes: timing.stamp_work("bounce"),
        });
        pass.set_bind_group(0, by.globals, &[]);
        let groups = |texels: u32| texels.div_ceil(8);
        for (k, square) in busy.squares.iter().enumerate() {
            if redrawn {
                pass.set_pipeline(&busy.shrink);
                for (mip, group) in (1..).zip(&square.shrink) {
                    pass.set_bind_group(2, group, &[]);
                    pass.dispatch_workgroups(groups(SIDE >> mip), groups(SIDE >> mip), 1);
                }
            }
            if redrawn || moved || cut {
                pass.set_pipeline(&busy.shades[k]);
                pass.set_bind_group(2, &square.shade, &[]);
                pass.dispatch_workgroups(groups(SIDE / 2), groups(SIDE / 2), 1);
            }
        }
        if redrawn || moved || cut {
            self.sun = toward;
        }
        let all = cut || self.laid.air[0][3] <= 0.0;
        pass.set_bind_group(1, &busy.around, &[]);
        for (k, square) in busy.squares.iter().enumerate() {
            let [held, now] = [self.laid.air[k], laid.air[k]];
            // Another height of the lowest places moves all of them.
            let all = all || held[1] != now[1];
            let task = Task {
                level: k as u32,
                turn: self.turn % TURNS,
                turns: TURNS,
                all: u32::from(all),
                held,
            };
            queue.write_buffer(&square.task, 0, bytemuck::bytes_of(&task));
            pass.set_bind_group(2, &square.bounce, &[]);
            if all || held[..3] != now[..3] {
                pass.set_pipeline(&busy.fresh);
                let across = AIR_SIDE.div_ceil(4);
                pass.dispatch_workgroups(across, across, AIR_LAYERS.div_ceil(4));
            }
            if !all {
                pass.set_pipeline(&busy.turn);
                let places = AIR_SIDE * AIR_SIDE * AIR_LAYERS;
                pass.dispatch_workgroups(places.div_ceil(TURNS * 64), 1, 1);
            }
        }
        drop(pass);
        self.turn = self.turn.wrapping_add(1);
        self.stale = false;
        self.laid = laid;
    }

    pub fn bytes(&self) -> u64 {
        if self.busy.is_none() {
            return 0;
        }
        let layer = u64::from(SIDE) * u64::from(SIDE) * 4;
        // Smaller pictures add a third. Then a depth, and the air.
        let air = u64::from(AIR_SIDE * AIR_SIDE * AIR_LAYERS) * 4 * SQUARES as u64 * 8;
        layer * u64::from(LAYERS) * 4 / 3 + layer + air + self.boxes.size()
    }
}

impl Busy {
    /// Start a pass that sees one square from above.
    fn look_down<'a>(
        &self,
        encoder: &'a mut wgpu::CommandEncoder,
        square: &Square,
        timing: &Timing,
    ) -> wgpu::RenderPass<'a> {
        let target = |view| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })
        };
        let [heights, fronts, roofs] = &square.targets;
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("the town from above"),
            color_attachments: &[target(heights), target(fronts), target(roofs)],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: timing.stamp("from above"),
            occlusion_query_set: None,
            multiview_mask: None,
        })
    }

    fn new(
        device: &wgpu::Device,
        shader: &wgpu::ShaderModule,
        [globals, square, materials]: [&wgpu::BindGroupLayout; 3],
        lamps: (&wgpu::TextureView, &wgpu::Sampler),
        [box_corner, model_corner, instance]: [wgpu::VertexBufferLayout<'_>; 3],
        heights: &wgpu::Texture,
        air: &wgpu::Texture,
    ) -> Self {
        let lay_out = |label, groups: &[Option<&wgpu::BindGroupLayout>]| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: groups,
                immediate_size: 0,
            })
        };
        let drawn = lay_out(
            "the town from above",
            &[Some(globals), Some(square), Some(materials)],
        );
        let lift = |vs: &str, fs: &str, corner: Option<&wgpu::VertexBufferLayout<'_>>| {
            let buffers = corner.map(|c| [Some(c.clone()), Some(instance.clone())]);
            let target = Some(wgpu::ColorTargetState {
                format: HEIGHTS,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(vs),
                layout: Some(&drawn),
                vertex: wgpu::VertexState {
                    module: shader,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers: buffers.as_ref().map_or(&[][..], |b| &b[..]),
                },
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(corner.is_some()),
                    // Whatever is higher hides what lies below it.
                    depth_compare: Some(if corner.is_some() {
                        wgpu::CompareFunction::Greater
                    } else {
                        wgpu::CompareFunction::Always
                    }),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: shader,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[target.clone(), target.clone(), target],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let lift = Lift {
            land: lift("vs_land_uplift", "fs_land_uplift", None),
            model: lift("vs_model_uplift", "fs_model_uplift", Some(&model_corner)),
            cube: lift("vs_box_uplift", "fs_box_uplift", Some(&box_corner)),
            road: lift("vs_road_uplift", "fs_road_uplift", Some(&box_corner)),
        };

        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("light in the air"),
            source: wgpu::ShaderSource::Wgsl(
                [
                    switch(Quality::High),
                    include_str!("globals.wgsl"),
                    include_str!("light.wgsl"),
                    include_str!("relief.wgsl"),
                    include_str!("bounce.wgsl"),
                ]
                .concat()
                .into(),
            ),
        });
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty,
            count: None,
        };
        let whole = wgpu::TextureSampleType::Uint;
        let read = |sample_type, view_dimension| wgpu::BindingType::Texture {
            sample_type,
            view_dimension,
            multisampled: false,
        };
        let write = |format, view_dimension| wgpu::BindingType::StorageTexture {
            access: wgpu::StorageTextureAccess::WriteOnly,
            format,
            view_dimension,
        };
        let group_layout = |label, entries: &[_]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries,
            })
        };
        use wgpu::TextureViewDimension as V;
        let shrink_layout = group_layout(
            "smaller heights",
            &[
                entry(0, read(whole, V::D2)),
                entry(1, write(HEIGHTS, V::D2)),
            ],
        );
        let shade_layout = group_layout(
            "shades",
            &[
                entry(1, write(HEIGHTS, V::D2)),
                entry(2, read(whole, V::D2Array)),
            ],
        );
        let uniform = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let bounce_layout = group_layout(
            "light in the air",
            &[entry(3, uniform), entry(4, write(LIGHT, V::D3))],
        );
        let smooth = wgpu::TextureSampleType::Float { filterable: true };
        let around_layout = group_layout(
            "around the air",
            &[
                entry(4, read(smooth, V::D2Array)),
                entry(
                    5,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
                entry(6, read(whole, V::D2Array)),
            ],
        );
        let group = |layout: &wgpu::BindGroupLayout, entries: &[wgpu::BindGroupEntry<'_>]| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("the town from above"),
                layout,
                entries,
            })
        };
        let work = |entry_point, around, own: &_, constants: &[(&str, f64)]| {
            let layout = lay_out(entry_point, &[Some(globals), around, Some(own)]);
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry_point),
                layout: Some(&layout),
                module: &module,
                entry_point: Some(entry_point),
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants,
                    ..Default::default()
                },
                cache: None,
            })
        };
        let whole_heights = heights.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(V::D2Array),
            base_array_layer: 0,
            array_layer_count: Some(SQUARES as u32),
            ..Default::default()
        });
        let air = air.create_view(&Default::default());
        let uniform = |label, size: usize| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: size as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let squares = std::array::from_fn(|k| {
            let layer = k as u32;
            let [fronts, roofs] = [1, 2].map(|part| layer + part * SQUARES as u32);
            let place = uniform("a square from above", size_of::<Cascade>());
            let task = uniform("places to look from", size_of::<Task>());
            Square {
                targets: [layer, fronts, roofs].map(|l| flat(heights, l, 0)),
                placed: group(
                    square,
                    &[wgpu::BindGroupEntry {
                        binding: 3,
                        resource: place.as_entire_binding(),
                    }],
                ),
                place,
                shrink: (1..MIPS)
                    .map(|mip| {
                        let [from, to] = [mip - 1, mip].map(|m| flat(heights, layer, m));
                        group(&shrink_layout, &[view(0, &from), view(1, &to)])
                    })
                    .collect(),
                shade: group(
                    &shade_layout,
                    &[view(1, &flat(heights, fronts, 1)), view(2, &whole_heights)],
                ),
                bounce: group(
                    &bounce_layout,
                    &[
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: task.as_entire_binding(),
                        },
                        view(4, &air),
                    ],
                ),
                task,
            }
        });
        let depth = texture(
            device,
            "the town from above",
            [SIDE, SIDE, 1],
            (wgpu::TextureDimension::D2, DEPTH),
            (1, wgpu::TextureUsages::RENDER_ATTACHMENT),
        );
        let all = heights.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(V::D2Array),
            ..Default::default()
        });
        Self {
            lift,
            // The first two write what the last one reads around it.
            shrink: work("cs_shrink", None, &shrink_layout, &[]),
            shades: [0.0, 1.0].map(|k| work("cs_shade", None, &shade_layout, &[("SQUARE", k)])),
            turn: work("cs_turn", Some(&around_layout), &bounce_layout, &[]),
            fresh: work("cs_fresh", Some(&around_layout), &bounce_layout, &[]),
            depth: depth.create_view(&Default::default()),
            squares,
            around: group(
                &around_layout,
                &[
                    view(4, lamps.0),
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: wgpu::BindingResource::Sampler(lamps.1),
                    },
                    view(6, &all),
                ],
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain;

    fn camera(half_height: f32, x: f32) -> Camera {
        Camera::new(terrain::point(x, 1500.0), half_height, 1600, 900)
    }

    #[test]
    fn the_shaders_know_the_same_sizes() {
        let number = |text: &str, name: &str| {
            let rest = text.split(&format!("const {name}: ")).nth(1).unwrap();
            let value = rest.split(" = ").nth(1).unwrap().split(';').next().unwrap();
            value.trim_end_matches(['.', 'u']).parse::<u32>().unwrap()
        };
        let (relief, light) = (include_str!("relief.wgsl"), include_str!("light.wgsl"));
        assert_eq!(number(relief, "RELIEF_SIDE"), SIDE);
        assert_eq!(number(relief, "RELIEF_TOP"), MIPS - 1);
        assert_eq!(number(relief, "FRONTS"), SQUARES as u32);
        assert_eq!(number(relief, "ROOFS"), 2 * SQUARES as u32);
        assert_eq!(number(light, "AIR_SIDE"), AIR_SIDE);
        assert_eq!(number(light, "AIR_LAYERS"), AIR_LAYERS);
        let steps = AIR_STEPS.map(|[across, up]| format!("vec2({across}., {up}.)"));
        assert!(light.contains(&steps.join(", ")), "{steps:?}");
    }

    #[test]
    fn squares_move_seldom_and_hold_all_places_of_their_grid() {
        let mut seen = Vec::new();
        for step in 0..200 {
            let x = 1300.0 + step as f32;
            let laid = lay(&camera(40.0, x));
            for (k, square) in laid.squares.iter().enumerate() {
                let [across, up] = AIR_STEPS[k];
                let [lowest_x, lowest_y, lowest_z, share] = laid.air[k];
                assert_eq!(share, 1.0);
                // A shader follows rays only a little within the edge.
                for (a, low) in [lowest_x, lowest_z].into_iter().enumerate() {
                    let ends = [low, low + AIR_SIDE as f32].map(|v| v * across - square.middle[a]);
                    assert!(
                        ends.iter().all(|e| e.abs() < 0.94 * square.radius),
                        "{ends:?}"
                    );
                }
                assert!(lowest_y * up < terrain::height(x, 1500.0));
            }
            if seen.last() != Some(&laid.squares[0].middle) {
                seen.push(laid.squares[0].middle);
            }
        }
        // 200 m in steps of 48 m.
        assert!((4..=6).contains(&seen.len()), "{} places", seen.len());
    }

    #[test]
    fn nothing_is_laid_for_a_view_from_high_above() {
        assert_eq!(lay(&camera(FADE[1] + 1.0, 1300.0)), Laid::default());
        let share = lay(&camera((FADE[0] + FADE[1]) * 0.5, 1300.0)).air[0][3];
        assert!((share - 0.5).abs() < 0.01);
    }

    #[test]
    fn each_place_has_its_turn_once() {
        let places = AIR_SIDE * AIR_SIDE * AIR_LAYERS;
        assert!(include_str!("bounce.wgsl").contains("(own*7919u) % count"));
        let mut seen = vec![false; places as usize];
        for own in 0..places {
            let k = own.checked_mul(7919).expect("fits 32 bits") % places;
            assert!(!std::mem::replace(&mut seen[k as usize], true));
        }
        // The last turn has as many as the others.
        assert_eq!(places % (TURNS * 64), 0);
    }
}
