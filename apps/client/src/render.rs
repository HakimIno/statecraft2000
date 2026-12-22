//! Instanced terrain patches, trees, structures and overlays. Owns no gameplay state.
mod foliage;
mod materials;
mod traffic;
use crate::{
    camera::Camera,
    models::{CATALOG, Model, ModelMesh, ModelVertex},
    palette::{FALLBACK, Palette, srgb},
    portraits::{self, Picture},
    scene::{Face, Layer, SUN, Scene, VisualKey},
    shadows::{self, Shadows},
    terrain,
};
use bytemuck::{Pod, Zeroable};
use traffic::Traffic;
use wgpu::util::DeviceExt;

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// Behind the sky, which covers every pixel.
const CLEAR: wgpu::Color = wgpu::Color {
    r: 0.5,
    g: 0.6,
    b: 0.72,
    a: 1.0,
};
/// Reversed depth: zero is infinitely far.
const FAR_DEPTH: f32 = 0.0;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vertex {
    position: [f32; 3],
    normal: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct GpuBox {
    pub center: [f32; 3],
    pub contact: f32,
    pub half: [f32; 3],
    pub color: [f32; 4],
    pub kind: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    view_proj: [[f32; 4]; 4],
    sun: [f32; 4],
    /// Ambient sky, and metres per pixel for each metre from the eye.
    sky: [f32; 4],
    ground: [f32; 4],
    focus: [f32; 4],
    /// Eye position and haze distance.
    eye: [f32; 4],
    /// Scaled view axes for rebuilding rays, the focus's clip-space x,
    /// the view distance and the animation clock in seconds.
    right: [f32; 4],
    up: [f32; 4],
    forward: [f32; 4],
}

// Boundaries between the fixed batches. Material numbers are shared with WGSL.
#[derive(Debug, Default, PartialEq)]
pub struct Batches {
    /// The end of one batch per building mesh, before the boxes. Each is a
    /// design and the place of the mesh in it.
    models: Vec<(Model, u8, u32)>,
    solid: u32,
    trees: u32,
    palms: u32,
    terrain: u32,
    overlays: u32,
}

impl Batches {
    fn model_ranges(&self) -> impl Iterator<Item = (Model, u8, std::ops::Range<u32>)> {
        let mut start = 0;
        self.models.iter().map(move |&(model, piece, end)| {
            let range = start..end;
            start = end;
            (model, piece, range)
        })
    }

    /// Where the boxes begin.
    fn boxes(&self) -> u32 {
        self.models.last().map_or(0, |m| m.2)
    }

    /// The sky, six colour batches and one per building mesh, plus three
    /// box caster batches and one per mesh at district scale.
    pub fn draw_calls(&self, camera: &Camera) -> u32 {
        let models = self.models.len() as u32;
        if Renderer::casts_shadows(camera) {
            10 + 2 * models
        } else {
            7 + models
        }
    }
}

pub fn gpu_instances(scene: &Scene, palette: &Palette) -> (Vec<GpuBox>, Batches) {
    let convert = |i: &crate::scene::Instance| GpuBox {
        center: i.center,
        contact: match i.key {
            // Movers carry their gap here instead of a contact flag, and
            // buildings the number of floors below the mesh.
            VisualKey::Building { floor, .. } => f32::from(floor),
            VisualKey::Foundation
            | VisualKey::Frame
            | VisualKey::Scaffold
            | VisualKey::Apartment => 1.0,
            key => key.motion().map_or(0.0, |(_, spacing)| f32::from(spacing)),
        },
        half: i.half,
        color: match (palette.resolve(i.key), i.key) {
            (FALLBACK, _) => FALLBACK,
            // Three colours of 24 bits, which a float holds exactly.
            (_, VisualKey::Building { paint, .. }) => [
                paint.wall as f32,
                paint.roof as f32,
                paint.accent as f32,
                1.0,
            ],
            (_, VisualKey::Distant { colour, .. }) => srgb(colour, 1.0),
            (colour, _) => colour,
        },
        kind: match i.key {
            VisualKey::Walker { hop, .. } => 41 | hop.bits() << 8,
            VisualKey::WalkerHead { hop, .. } => 43 | hop.bits() << 8,
            VisualKey::Land {
                buildable: true, ..
            } => 1,
            VisualKey::Land {
                buildable: false, ..
            } => 2,
            VisualKey::Palm => 12,
            VisualKey::Paving => 7,
            VisualKey::Lawn => 14,
            VisualKey::Brace { up, east } => 8 + u32::from(up) + 2 * u32::from(east),
            VisualKey::Road(shape) => 64 + shape.bits(),
            VisualKey::RoadWorks(shape) => 192 + (shape.bits() & 63),
            VisualKey::TreeShadow => 4,
            VisualKey::ContactShadow => 13,
            VisualKey::Apartment => 5,
            VisualKey::Workplace => 6,
            VisualKey::Distant { face, .. } => match face {
                Face::Homes => 5,
                Face::Work => 6,
                Face::Plain => 0,
                Face::Roof => 16,
            },
            // Quarter turns for the model shader.
            VisualKey::Building { facing, .. } => u32::from(facing.0 % 4),
            _ => 0,
        },
    };
    let group = |i: &crate::scene::Instance| match i.key {
        VisualKey::Building { .. } => MODELS,
        VisualKey::Tree => 1,
        VisualKey::Palm => 5,
        VisualKey::Land { .. } | VisualKey::Selection => 2,
        VisualKey::Lawn => 4,
        VisualKey::Paving => 6,
        VisualKey::Road(_) | VisualKey::RoadWorks(_) => 8,
        VisualKey::ContactShadow | VisualKey::TreeShadow | VisualKey::Preview => 9,
        _ if i.layer == Layer::Overlay => 3,
        _ => 0,
    };
    const MODELS: u8 = 20;
    let groups: Vec<u8> = scene.instances.iter().map(group).collect();
    let mut out = Vec::with_capacity(scene.instances.len());
    // Every mesh is a batch of its own.
    let mut meshes = std::collections::BTreeMap::<(Model, u8), Vec<GpuBox>>::new();
    for i in &scene.instances {
        if let VisualKey::Building { model, piece, .. } = i.key {
            meshes.entry((model, piece)).or_default().push(convert(i));
        }
    }
    let models = meshes
        .into_iter()
        .map(|((model, piece), own)| {
            out.extend(own);
            (model, piece, out.len() as u32)
        })
        .collect();
    let mut batch = |id| {
        let own = scene
            .instances
            .iter()
            .zip(&groups)
            .filter(|(_, g)| **g == id);
        out.extend(own.map(|(i, _)| convert(i)));
        out.len() as u32
    };
    let ends = Batches {
        models,
        solid: batch(0),
        trees: batch(1),
        palms: batch(5),
        terrain: batch(2),
        overlays: batch(3),
    };
    // Patches of a few cells, laid over each other in this order: they blend
    // at their edges and write no depth.
    for layer in [4, 6, 7, 8, 9] {
        batch(layer);
    }
    (out, ends)
}

fn cube() -> (Vec<Vertex>, Vec<u16>) {
    let faces: [([f32; 3], [f32; 3], [f32; 3]); 6] = [
        ([1., 0., 0.], [0., 1., 0.], [0., 0., 1.]),
        ([-1., 0., 0.], [0., 0., 1.], [0., 1., 0.]),
        ([0., 1., 0.], [0., 0., 1.], [1., 0., 0.]),
        ([0., -1., 0.], [1., 0., 0.], [0., 0., 1.]),
        ([0., 0., 1.], [1., 0., 0.], [0., 1., 0.]),
        ([0., 0., -1.], [0., 1., 0.], [1., 0., 0.]),
    ];
    let mut vertices = Vec::with_capacity(24);
    let mut indices = Vec::with_capacity(36);
    for (n, u, v) in faces {
        let base = vertices.len() as u16;
        for (su, sv) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] {
            let position = [0, 1, 2].map(|a| n[a] + u[a] * su + v[a] * sv);
            vertices.push(Vertex {
                position,
                normal: n,
            });
        }
        indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
    }
    (vertices, indices)
}

/// The first 3 × 3 cells also drape roads, lots and small shadows.
fn grid() -> (Vec<Vertex>, Vec<u16>) {
    let n = game_core::grid::CHUNK_SIDE as u16;
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for z in 0..=n {
        for x in 0..=n {
            vertices.push(Vertex {
                position: [f32::from(x), 0.0, f32::from(z)],
                normal: [0.0, 1.0, 0.0],
            });
        }
    }
    for small in [true, false] {
        for z in 0..n {
            for x in 0..n {
                if (x < 3 && z < 3) == small {
                    let a = z * (n + 1) + x;
                    let c = a + n + 1;
                    indices.extend([a, c, a + 1, a + 1, c, c + 1]);
                }
            }
        }
    }
    (vertices, indices)
}

struct Mesh {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
}

impl Mesh {
    fn new<V: Pod>(device: &wgpu::Device, (v, i): (Vec<V>, Vec<u16>)) -> Self {
        let buffer = |label, contents, usage| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents,
                usage,
            })
        };
        Self {
            vertices: buffer(
                "vertices",
                bytemuck::cast_slice(&v),
                wgpu::BufferUsages::VERTEX,
            ),
            indices: buffer(
                "indices",
                bytemuck::cast_slice(&i),
                wgpu::BufferUsages::INDEX,
            ),
            count: i.len() as u32,
        }
    }

    fn bytes(&self) -> u64 {
        self.vertices.size() + self.indices.size()
    }
}

pub fn sample_count(adapter: &wgpu::Adapter, format: wgpu::TextureFormat) -> u32 {
    let flags = adapter.get_texture_format_features(format).flags;
    let depth = adapter.get_texture_format_features(DEPTH_FORMAT).flags;
    if flags.sample_count_supported(4) && depth.sample_count_supported(4) {
        4
    } else {
        1
    }
}

struct Targets {
    size: (u32, u32),
    msaa: Option<wgpu::TextureView>,
    depth: wgpu::TextureView,
}

pub struct Renderer {
    format: wgpu::TextureFormat,
    samples: u32,
    shadows: Shadows,
    materials: wgpu::BindGroup,
    shadow_solid: wgpu::RenderPipeline,
    shadow_tree: wgpu::RenderPipeline,
    sky_pipeline: wgpu::RenderPipeline,
    opaque_pipeline: wgpu::RenderPipeline,
    overlay_pipeline: wgpu::RenderPipeline,
    terrain_pipeline: wgpu::RenderPipeline,
    tree_pipeline: wgpu::RenderPipeline,
    model_pipeline: wgpu::RenderPipeline,
    shadow_model: wgpu::RenderPipeline,
    vehicle_pipeline: wgpu::RenderPipeline,
    shadow_vehicle: wgpu::RenderPipeline,
    traffic: Traffic,
    /// The meshes of each design, in `Model::ALL` order. Empty if they failed
    /// to load.
    models: Vec<Vec<Mesh>>,
    cube: Mesh,
    grid: Mesh,
    tree: Mesh,
    canopy: Mesh,
    palm: Mesh,
    globals: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    instances: wgpu::Buffer,
    capacity: usize,
    batches: Batches,
    total: u32,
    targets: Option<Targets>,
    /// Seconds of presentation time for ambient animation. Never gameplay.
    clock: f32,
}

impl Renderer {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        samples: u32,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("boxes"),
            source: wgpu::ShaderSource::Wgsl(include_str!("boxes.wgsl").into()),
        });
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let heights = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("valley heights"),
            contents: bytemuck::cast_slice(&terrain::GRID),
            usage: wgpu::BufferUsages::STORAGE,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("globals"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("globals"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: globals.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: heights.as_entire_binding(),
                },
            ],
        });
        let shadows = Shadows::new(device);
        let (surface_layout, materials) = materials::upload(device, queue);
        let depth_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("caster"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("lit scene"),
            bind_group_layouts: &[Some(&layout), Some(&shadows.layout), Some(&surface_layout)],
            immediate_size: 0,
        });
        let vertex_attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3];
        let model_attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 7 => Unorm8x4, 8 => Float32x2, 9 => Uint8x4];
        let instance_attrs = wgpu::vertex_attr_array![2 => Float32x3, 3 => Float32, 4 => Float32x3, 5 => Float32x4, 6 => Uint32];
        let pipeline = |vs: &str, fs: Option<&str>, overlay: bool| {
            let boxes = size_of::<GpuBox>() as u64;
            // Bytes and attributes of a vertex and of an instance.
            let ([vertex, instance], [own, each]): (_, [&[_]; 2]) = if vs.starts_with("vs_vehicle")
            {
                (Traffic::STRIDES, [&Traffic::VERTEX, &Traffic::INSTANCE])
            } else if vs.starts_with("vs_model") {
                let vertex = size_of::<ModelVertex>() as u64;
                ([vertex, boxes], [&model_attrs, &instance_attrs])
            } else {
                let vertex = size_of::<Vertex>() as u64;
                ([vertex, boxes], [&vertex_attrs, &instance_attrs])
            };
            let buffers = [
                Some(wgpu::VertexBufferLayout {
                    array_stride: vertex,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: own,
                }),
                Some(wgpu::VertexBufferLayout {
                    array_stride: instance,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: each,
                }),
            ];
            let targets = &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(if overlay {
                    wgpu::BlendState::ALPHA_BLENDING
                } else {
                    wgpu::BlendState::REPLACE
                }),
                write_mask: wgpu::ColorWrites::ALL,
            })];
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(if overlay { "overlay" } else { "opaque" }),
                layout: Some(if fs.is_none() {
                    &depth_layout
                } else {
                    &pipeline_layout
                }),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers: &buffers,
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(!overlay),
                    // The sun's depth pass keeps ordinary depth. The view
                    // uses reversed depth, so nearer is greater.
                    depth_compare: Some(match (fs.is_none(), overlay) {
                        (true, _) => wgpu::CompareFunction::Less,
                        (false, true) => wgpu::CompareFunction::GreaterEqual,
                        (false, false) => wgpu::CompareFunction::Greater,
                    }),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: if fs.is_none() { 1 } else { samples },
                    ..Default::default()
                },
                fragment: fs.map(|fs| wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets,
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let sky_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sky"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_sky"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                // Drawn after opaque geometry: only uncovered pixels shade.
                depth_compare: Some(wgpu::CompareFunction::Equal),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: samples,
                ..Default::default()
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_sky"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let capacity = 1024;
        Self {
            format,
            samples,
            sky_pipeline,
            opaque_pipeline: pipeline("vs_main", Some("fs_main"), false),
            overlay_pipeline: pipeline("vs_ground", Some("fs_ground"), true),
            terrain_pipeline: pipeline("vs_ground", Some("fs_ground"), false),
            tree_pipeline: pipeline("vs_tree", Some("fs_tree"), false),
            shadow_solid: pipeline("vs_caster", None, false),
            shadow_tree: pipeline("vs_canopy", None, false),
            model_pipeline: pipeline("vs_model", Some("fs_model"), false),
            shadow_model: pipeline("vs_model_caster", None, false),
            vehicle_pipeline: pipeline("vs_vehicle", Some("fs_vehicle"), false),
            shadow_vehicle: pipeline("vs_vehicle_caster", None, false),
            traffic: Traffic::new(device),
            models: CATALOG.as_ref().map_or_else(Vec::new, |catalog| {
                Model::ALL
                    .iter()
                    .map(|&m| {
                        let load = |mesh: &ModelMesh| {
                            Mesh::new(device, (mesh.vertices.clone(), mesh.indices.clone()))
                        };
                        catalog.design(m).meshes.iter().map(load).collect()
                    })
                    .collect()
            }),
            shadows,
            materials,
            cube: Mesh::new(device, cube()),
            grid: Mesh::new(device, grid()),
            tree: Mesh::new(device, foliage::tree(false)),
            canopy: Mesh::new(device, foliage::tree(true)),
            palm: Mesh::new(device, foliage::palm()),
            globals,
            bind_group,
            instances: Self::instance_buffer(device, capacity),
            capacity,
            batches: Batches::default(),
            total: 0,
            targets: None,
            clock: 0.0,
        }
    }

    /// Presentation seconds for ambient motion. Captures keep zero.
    pub fn set_clock(&mut self, seconds: f32) {
        self.clock = seconds;
    }

    fn casts_shadows(camera: &Camera) -> bool {
        camera.half_height() < 620.0
    }

    pub fn draw_calls(&self, camera: &Camera) -> u32 {
        self.batches.draw_calls(camera) + self.traffic.draw_calls(Self::casts_shadows(camera))
    }

    pub fn instances(&self) -> u32 {
        self.total + self.traffic.vehicles()
    }

    /// Estimated GPU memory owned by the scene renderer, in bytes.
    pub fn gpu_bytes(&self) -> u64 {
        let instances = (self.capacity * size_of::<GpuBox>()) as u64;
        let mesh = self.cube.bytes()
            + self.grid.bytes()
            + self.palm.bytes()
            + self.canopy.bytes()
            + self.tree.bytes()
            + self.models.iter().flatten().map(Mesh::bytes).sum::<u64>()
            + self.traffic.bytes()
            + (size_of::<Globals>() + terrain::GRID.len() * size_of::<f32>()) as u64;
        let targets = self.targets.as_ref().map_or(0, |t| {
            let pixels = u64::from(t.size.0) * u64::from(t.size.1) * u64::from(self.samples);
            // Depth32Float plus an optional multisampled colour target, 4 bytes each.
            pixels * 4 * if t.msaa.is_some() { 2 } else { 1 }
        });
        instances + mesh + targets + shadows::BYTES + materials::BYTES
    }

    fn instance_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("instances"),
            size: (capacity * size_of::<GpuBox>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// Replace all instances. The scene is rebuilt from a snapshot, never patched.
    pub fn upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &Scene,
        palette: &Palette,
    ) {
        let (boxes, batches) = gpu_instances(scene, palette);
        if boxes.len() > self.capacity {
            self.capacity = boxes.len().next_power_of_two();
            self.instances = Self::instance_buffer(device, self.capacity);
        }
        queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(&boxes));
        self.batches = batches;
        self.total = boxes.len() as u32;
        let painted = palette.resolve(VisualKey::Vehicle) != FALLBACK;
        self.traffic.upload(&scene.traffic, painted);
    }

    fn targets(&mut self, device: &wgpu::Device, size: (u32, u32)) -> &Targets {
        if self.targets.as_ref().is_none_or(|t| t.size != size) {
            let texture = |format, label| {
                device
                    .create_texture(&wgpu::TextureDescriptor {
                        label: Some(label),
                        size: wgpu::Extent3d {
                            width: size.0,
                            height: size.1,
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count: self.samples,
                        dimension: wgpu::TextureDimension::D2,
                        format,
                        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                        view_formats: &[],
                    })
                    .create_view(&Default::default())
            };
            self.targets = Some(Targets {
                size,
                msaa: (self.samples > 1).then(|| texture(self.format, "msaa colour")),
                depth: texture(DEPTH_FORMAT, "depth"),
            });
        }
        self.targets.as_ref().expect("targets created")
    }

    /// A picture of each subject, in the layers of one texture. What a picture
    /// does not cover stays transparent. Call it before the first upload: it
    /// uses the same buffers. Without building models the pictures stay empty.
    pub fn portraits(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::Texture {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("portraits"),
            size: wgpu::Extent3d {
                width: portraits::SIDE,
                height: portraits::SIDE,
                depth_or_array_layers: Picture::COUNT,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let Some(catalog) = CATALOG.as_ref() else {
            return texture;
        };
        for picture in Picture::all() {
            let (scene, camera) = picture.compose(catalog);
            self.upload(device, queue, &scene, &Palette::placeholder());
            let view = texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_array_layer: picture.layer(),
                array_layer_count: Some(1),
                ..Default::default()
            });
            self.draw(device, queue, &view, &camera, false);
        }
        self.batches = Batches::default();
        self.total = 0;
        self.traffic.upload(&[], true);
        texture
    }

    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: &wgpu::TextureView,
        camera: &Camera,
    ) {
        self.draw(device, queue, target, camera, true);
    }

    /// Without a sky, uncovered pixels stay transparent.
    fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: &wgpu::TextureView,
        camera: &Camera,
        sky: bool,
    ) {
        let sun = crate::camera::normalize(SUN);
        let view = camera.shader_view();
        let focus = camera.focus();
        let globals = Globals {
            view_proj: camera.view_proj(),
            sun: [sun[0], sun[1], sun[2], 1.08],
            sky: [0.47, 0.51, 0.57, camera.pixel_angle()],
            ground: [0.34, 0.32, 0.28, shadows::SIZE as f32],
            focus: [focus[0], focus[1], focus[2], camera.half_height()],
            eye: [
                view.eye[0],
                view.eye[1],
                view.eye[2],
                camera.haze_distance(),
            ],
            right: [view.right[0], view.right[1], view.right[2], view.centre_ndc],
            up: [view.up[0], view.up[1], view.up[2], camera.view_distance()],
            forward: [
                view.forward[0],
                view.forward[1],
                view.forward[2],
                self.clock,
            ],
        };
        queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&globals));
        self.traffic.drive(device, queue, camera, self.clock);
        let mut encoder = device.create_command_encoder(&Default::default());
        let detailed = camera.half_height() < 160.0;
        if Self::casts_shadows(camera) {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("sun depth"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.shadows.view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_vertex_buffer(1, self.instances.slice(..));
            for (model, piece, range) in self.batches.model_ranges() {
                let mesh = &self.models[model as usize][usize::from(piece)];
                pass.set_pipeline(&self.shadow_model);
                pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint16);
                pass.draw_indexed(0..mesh.count, 0, range);
            }
            let boxes = self.batches.boxes();
            for (mesh, pipeline, range) in [
                (&self.cube, &self.shadow_solid, boxes..self.batches.solid),
                (
                    if detailed { &self.canopy } else { &self.tree },
                    &self.shadow_tree,
                    self.batches.solid..self.batches.trees,
                ),
                (
                    &self.palm,
                    &self.shadow_tree,
                    self.batches.trees..self.batches.palms,
                ),
            ] {
                pass.set_pipeline(pipeline);
                pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint16);
                pass.draw_indexed(0..mesh.count, 0, range);
            }
            self.traffic.draw(&mut pass, &self.shadow_vehicle);
        }
        let targets = self.targets(device, camera.viewport());
        let (view, resolve) = match &targets.msaa {
            Some(msaa) => (msaa, Some(target)),
            None => (target, None),
        };
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: resolve,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(if sky {
                            CLEAR
                        } else {
                            wgpu::Color::TRANSPARENT
                        }),
                        store: if resolve.is_some() {
                            wgpu::StoreOp::Discard
                        } else {
                            wgpu::StoreOp::Store
                        },
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &targets.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(FAR_DEPTH),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_bind_group(1, &self.shadows.textures, &[]);
            pass.set_bind_group(2, &self.materials, &[]);
            self.traffic.draw(&mut pass, &self.vehicle_pipeline);
            pass.set_vertex_buffer(1, self.instances.slice(..));
            let b = &self.batches;
            let draw = |pass: &mut wgpu::RenderPass<'_>,
                        mesh: &Mesh,
                        pipeline: &wgpu::RenderPipeline,
                        range,
                        count| {
                pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint16);
                pass.set_pipeline(pipeline);
                pass.draw_indexed(0..count, 0, range);
            };
            for (model, piece, range) in b.model_ranges() {
                let mesh = &self.models[model as usize][usize::from(piece)];
                draw(&mut pass, mesh, &self.model_pipeline, range, mesh.count);
            }
            let boxes = b.boxes();
            draw(
                &mut pass,
                &self.cube,
                &self.opaque_pipeline,
                boxes..b.solid,
                self.cube.count,
            );
            let canopy = if detailed { &self.canopy } else { &self.tree };
            draw(
                &mut pass,
                canopy,
                &self.tree_pipeline,
                b.solid..b.trees,
                canopy.count,
            );
            draw(
                &mut pass,
                &self.palm,
                &self.tree_pipeline,
                b.trees..b.palms,
                self.palm.count,
            );
            draw(
                &mut pass,
                &self.grid,
                &self.terrain_pipeline,
                b.palms..b.terrain,
                self.grid.count,
            );
            if sky {
                pass.set_pipeline(&self.sky_pipeline);
                pass.draw(0..3, 0..1);
            }
            draw(
                &mut pass,
                &self.grid,
                &self.overlay_pipeline,
                b.terrain..b.overlays,
                self.grid.count,
            );
            draw(
                &mut pass,
                &self.grid,
                &self.overlay_pipeline,
                b.overlays..self.total,
                3 * 3 * 6,
            );
        }
        queue.submit([encoder.finish()]);
    }
}

pub fn headless_device() -> Result<(wgpu::Adapter, wgpu::Device, wgpu::Queue), String> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))
        .map_err(|e| format!("no GPU adapter: {e}"))?;
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))
        .map_err(|e| format!("no GPU device: {e}"))?;
    Ok((adapter, device, queue))
}

pub const CAPTURE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// Render one frame offscreen and return tightly packed RGBA rows. `overlay`
/// may draw over the scene, also through a view without sRGB conversion.
pub fn capture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &mut Renderer,
    camera: &Camera,
    overlay: impl FnOnce(&wgpu::Texture),
) -> Result<Vec<u8>, String> {
    let (width, height) = camera.viewport();
    let extent = wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("capture"),
        size: extent,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: CAPTURE_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[CAPTURE_FORMAT.remove_srgb_suffix()],
    });
    let view = texture.create_view(&Default::default());
    renderer.render(device, queue, &view, camera);
    overlay(&texture);
    let row = width * 4;
    let padded =
        row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("capture readback"),
        size: u64::from(padded) * u64::from(height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(height),
            },
        },
        extent,
    );
    queue.submit([encoder.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    buffer.map_async(wgpu::MapMode::Read, .., move |r| {
        let _ = tx.send(r);
    });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|e| format!("GPU poll failed: {e}"))?;
    rx.recv()
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("readback failed: {e}"))?;
    let mapped = buffer
        .get_mapped_range(..)
        .map_err(|e| format!("readback failed: {e:?}"))?;
    let mut pixels = Vec::with_capacity((row * height) as usize);
    for line in mapped.chunks(padded as usize) {
        pixels.extend_from_slice(&line[..row as usize]);
    }
    Ok(pixels)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{Instance, Scene};
    use game_core::Tick;

    #[test]
    fn terrain_indices_use_the_picking_diagonal_and_cover_each_cell() {
        let (vertices, indices) = grid();
        let n = game_core::grid::CHUNK_SIDE as usize;
        assert_eq!(vertices.len(), (n + 1) * (n + 1));
        let mut covered = vec![false; n * n];
        for &[a, c, b, b2, c2, d] in indices.as_chunks::<6>().0 {
            assert_eq!((b, c), (b2, c2));
            assert_eq!((b, c, d), (a + 1, a + n as u16 + 1, c + 1));
            let (x, z) = (a as usize % (n + 1), a as usize / (n + 1));
            assert!(!covered[z * n + x]);
            covered[z * n + x] = true;
        }
        assert!(covered.iter().all(|v| *v));
        assert!(
            indices[..54]
                .iter()
                .all(|&v| v as usize % (n + 1) <= 3 && v as usize / (n + 1) <= 3)
        );
    }

    #[test]
    fn cube_has_outward_normals_and_unit_extent() {
        let (v, i) = cube();
        assert_eq!((v.len(), i.len()), (24, 36));
        for vertex in &v {
            assert!(vertex.position.iter().all(|c| c.abs() == 1.0));
            assert_eq!(
                super::super::camera::dot(vertex.position, vertex.normal),
                1.0
            );
        }
    }

    #[test]
    fn overlays_draw_after_opaque_and_missing_assets_keep_geometry() {
        let boxed = |key, layer| Instance {
            center: [1.0, 2.0, 3.0],
            half: [0.5, 0.5, 0.5],
            key,
            layer,
        };
        let scene = Scene {
            tick: Tick::ZERO,
            traffic: vec![],
            instances: vec![
                boxed(VisualKey::ContactShadow, Layer::Overlay),
                boxed(VisualKey::Apartment, Layer::Opaque),
            ],
            pickables: vec![],
        };
        let (full, opaque) = gpu_instances(&scene, &Palette::placeholder());
        let (bare, bare_opaque) = gpu_instances(&scene, &Palette::empty());
        assert_eq!(opaque, bare_opaque);
        assert_eq!(opaque.solid, 1);
        assert_eq!(full[0].contact, 1.0);
        assert_eq!(full[1].contact, 0.0);
        for (a, b) in full.iter().zip(&bare) {
            assert_eq!((a.center, a.half), (b.center, b.half));
            assert_eq!(b.color, crate::palette::FALLBACK);
        }
    }
}
