//! wgpu resources for instanced placeholder boxes. Owns no gameplay state.
use crate::{
    camera::Camera,
    palette::Palette,
    scene::{Layer, SUN, Scene, VisualKey},
};
use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// Linear clear colour, a hazy afternoon sky.
const CLEAR: wgpu::Color = wgpu::Color {
    r: 0.36,
    g: 0.43,
    b: 0.50,
    a: 1.0,
};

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
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    view_proj: [[f32; 4]; 4],
    sun: [f32; 4],
    sky: [f32; 4],
    ground: [f32; 4],
}

/// Opaque boxes first, then overlays. Returns the instances and the opaque count.
pub fn gpu_instances(scene: &Scene, palette: &Palette) -> (Vec<GpuBox>, u32) {
    let convert = |i: &crate::scene::Instance| GpuBox {
        center: i.center,
        contact: f32::from(matches!(
            i.key,
            VisualKey::Foundation | VisualKey::Frame | VisualKey::Scaffold | VisualKey::Apartment
        )),
        half: i.half,
        color: palette.resolve(i.key),
    };
    let layer = |l| scene.instances.iter().filter(move |i| i.layer == l);
    let mut out: Vec<_> = layer(Layer::Opaque).map(convert).collect();
    let opaque = out.len() as u32;
    out.extend(layer(Layer::Overlay).map(convert));
    (out, opaque)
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
    opaque_pipeline: wgpu::RenderPipeline,
    overlay_pipeline: wgpu::RenderPipeline,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    index_count: u32,
    globals: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    instances: wgpu::Buffer,
    capacity: usize,
    opaque: u32,
    total: u32,
    targets: Option<Targets>,
}

impl Renderer {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, samples: u32) -> Self {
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
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("globals"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("globals"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: globals.as_entire_binding(),
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("boxes"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let vertex_attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3];
        let instance_attrs =
            wgpu::vertex_attr_array![2 => Float32x3, 3 => Float32, 4 => Float32x3, 5 => Float32x4];
        let pipeline = |overlay: bool| {
            let buffers = [
                Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &vertex_attrs,
                }),
                Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<GpuBox>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &instance_attrs,
                }),
            ];
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(if overlay { "overlay" } else { "opaque" }),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &buffers,
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(!overlay),
                    depth_compare: Some(if overlay {
                        wgpu::CompareFunction::LessEqual
                    } else {
                        wgpu::CompareFunction::Less
                    }),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: samples,
                    ..Default::default()
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(if overlay {
                            wgpu::BlendState::ALPHA_BLENDING
                        } else {
                            wgpu::BlendState::REPLACE
                        }),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let (opaque_pipeline, overlay_pipeline) = (pipeline(false), pipeline(true));
        let (cube_vertices, cube_indices) = cube();
        let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("cube vertices"),
            contents: bytemuck::cast_slice(&cube_vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("cube indices"),
            contents: bytemuck::cast_slice(&cube_indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        let capacity = 1024;
        Self {
            format,
            samples,
            opaque_pipeline,
            overlay_pipeline,
            vertices,
            indices,
            index_count: cube_indices.len() as u32,
            globals,
            bind_group,
            instances: Self::instance_buffer(device, capacity),
            capacity,
            opaque: 0,
            total: 0,
            targets: None,
        }
    }

    /// Scene draw calls per frame: opaque boxes, then blended overlays.
    pub const DRAW_CALLS: u32 = 2;

    pub fn instances(&self) -> u32 {
        self.total
    }

    /// Estimated GPU memory owned by the scene renderer, in bytes.
    pub fn gpu_bytes(&self) -> u64 {
        let instances = (self.capacity * size_of::<GpuBox>()) as u64;
        let mesh = (24 * size_of::<Vertex>() + 36 * 2 + size_of::<Globals>()) as u64;
        let targets = self.targets.as_ref().map_or(0, |t| {
            let pixels = u64::from(t.size.0) * u64::from(t.size.1) * u64::from(self.samples);
            // Depth32Float plus an optional multisampled colour target, 4 bytes each.
            pixels * 4 * if t.msaa.is_some() { 2 } else { 1 }
        });
        instances + mesh + targets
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
        let (boxes, opaque) = gpu_instances(scene, palette);
        if boxes.len() > self.capacity {
            self.capacity = boxes.len().next_power_of_two();
            self.instances = Self::instance_buffer(device, self.capacity);
        }
        queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(&boxes));
        self.opaque = opaque;
        self.total = boxes.len() as u32;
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

    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: &wgpu::TextureView,
        camera: &Camera,
    ) {
        let sun = crate::camera::normalize(SUN);
        let globals = Globals {
            view_proj: camera.view_proj(),
            sun: [sun[0], sun[1], sun[2], 0.85],
            sky: [0.42, 0.47, 0.56, 1.0],
            ground: [0.24, 0.22, 0.20, 1.0],
        };
        queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&globals));
        let mut encoder = device.create_command_encoder(&Default::default());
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
                        load: wgpu::LoadOp::Clear(CLEAR),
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
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            pass.set_vertex_buffer(1, self.instances.slice(..));
            pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
            pass.set_pipeline(&self.opaque_pipeline);
            pass.draw_indexed(0..self.index_count, 0, 0..self.opaque);
            pass.set_pipeline(&self.overlay_pipeline);
            pass.draw_indexed(0..self.index_count, 0, self.opaque..self.total);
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

/// Render one frame offscreen and return tightly packed RGBA rows.
pub fn capture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &mut Renderer,
    camera: &Camera,
    overlay: impl FnOnce(&wgpu::TextureView),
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
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    renderer.render(device, queue, &view, camera);
    overlay(&view);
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
            instances: vec![
                boxed(VisualKey::ContactShadow, Layer::Overlay),
                boxed(VisualKey::Apartment, Layer::Opaque),
            ],
            pickables: vec![],
        };
        let (full, opaque) = gpu_instances(&scene, &Palette::placeholder());
        let (bare, bare_opaque) = gpu_instances(&scene, &Palette::empty());
        assert_eq!((opaque, bare_opaque), (1, 1));
        assert_eq!(full[0].contact, 1.0);
        assert_eq!(full[1].contact, 0.0);
        for (a, b) in full.iter().zip(&bare) {
            assert_eq!((a.center, a.half), (b.center, b.half));
            assert_eq!(b.color, crate::palette::FALLBACK);
        }
    }
}
