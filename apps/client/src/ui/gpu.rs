//! Paints the interface over the scene in one instanced draw, for the window
//! and for captures. Owns the GPU copy of the atlas and the blurred scene,
//! and holds the pictures that the scene renderer took.
use super::{
    blur::{self, Blur},
    icons::{self, Icon},
    kit::{Shape, Ui},
    text::ATLAS_SIDE,
};
use wgpu::util::DeviceExt;

const MENU_BG_PNG: &[u8] = include_bytes!("../../../../assets/runtime/ui/menu_bg.png");
const MENU_BG_MIPS: u32 = 5;

pub struct Painter {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    screen: wgpu::Buffer,
    atlas: wgpu::Texture,
    portraits: wgpu::TextureView,
    icons: wgpu::TextureView,
    icon_sampler: wgpu::Sampler,
    menu_bg: wgpu::TextureView,
    blur: Blur,
    bind_group: wgpu::BindGroup,
    shapes: wgpu::Buffer,
    capacity: usize,
}

fn shape_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("interface shapes"),
        size: (capacity * size_of::<Shape>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// The interface blends in sRGB, so it draws through a view of the target
/// that skips the automatic conversion.
pub fn view_format(target: wgpu::TextureFormat) -> wgpu::TextureFormat {
    target.remove_srgb_suffix()
}

fn target_view(texture: &wgpu::Texture) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        label: Some("interface target"),
        format: Some(view_format(texture.format())),
        ..Default::default()
    })
}

#[allow(clippy::too_many_arguments)]
fn bind(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    screen: &wgpu::Buffer,
    atlas: &wgpu::Texture,
    behind: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
    portraits: &wgpu::TextureView,
    icons: &wgpu::TextureView,
    icon_sampler: &wgpu::Sampler,
    menu_bg: &wgpu::TextureView,
) -> wgpu::BindGroup {
    let atlas = atlas.create_view(&Default::default());
    let resources = [
        screen.as_entire_binding(),
        wgpu::BindingResource::TextureView(&atlas),
        wgpu::BindingResource::TextureView(behind),
        wgpu::BindingResource::Sampler(sampler),
        wgpu::BindingResource::TextureView(portraits),
        wgpu::BindingResource::TextureView(icons),
        wgpu::BindingResource::Sampler(icon_sampler),
        wgpu::BindingResource::TextureView(menu_bg),
    ];
    let mut entries = Vec::new();
    for (binding, resource) in (0..).zip(resources) {
        entries.push(wgpu::BindGroupEntry { binding, resource });
    }
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("interface"),
        layout,
        entries: &entries,
    })
}

fn downsample_rect(src: &[u8], w: u32, h: u32) -> (Vec<u8>, u32, u32) {
    let nw = (w / 2).max(1);
    let nh = (h / 2).max(1);
    let mut out = vec![0u8; (nw * nh * 4) as usize];
    for y in 0..nh {
        let sy0 = (y * 2).min(h - 1);
        let sy1 = (y * 2 + 1).min(h - 1);
        for x in 0..nw {
            let sx0 = (x * 2).min(w - 1);
            let sx1 = (x * 2 + 1).min(w - 1);
            let idx = |px: u32, py: u32| ((py * w + px) * 4) as usize;
            let p = [idx(sx0, sy0), idx(sx1, sy0), idx(sx0, sy1), idx(sx1, sy1)];
            let dst = ((y * nw + x) * 4) as usize;
            for c in 0..4 {
                let sum = p.iter().map(|&i| u16::from(src[i + c])).sum::<u16>();
                out[dst + c] = ((sum + 2) / 4) as u8;
            }
        }
    }
    (out, nw, nh)
}

fn upload_menu_bg(device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::TextureView {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(MENU_BG_PNG));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder
        .read_info()
        .expect("embedded menu background header");
    let info = reader.info();
    let (mut w, mut h) = (info.width, info.height);
    let mut pixels = vec![0u8; reader.output_buffer_size().expect("menu bg size")];
    let frame = reader.next_frame(&mut pixels).expect("decode menu bg");
    pixels.truncate(frame.buffer_size());

    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("menu background"),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: MENU_BG_MIPS,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for mip in 0..MENU_BG_MIPS {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: mip,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * 4),
                rows_per_image: Some(h),
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        if mip + 1 < MENU_BG_MIPS {
            (pixels, w, h) = downsample_rect(&pixels, w, h);
        }
    }
    texture.create_view(&Default::default())
}

fn upload_icons(device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("interface icons"),
        size: wgpu::Extent3d {
            width: icons::SIDE,
            height: icons::SIDE,
            depth_or_array_layers: Icon::COUNT,
        },
        mip_level_count: icons::MIP_LEVELS,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (layer, mut pixels) in icons::decode_layers().into_iter().enumerate() {
        let mut side = icons::SIDE;
        for mip in 0..icons::MIP_LEVELS {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: mip,
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: 0,
                        z: layer as u32,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                &pixels,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(side * 4),
                    rows_per_image: Some(side),
                },
                wgpu::Extent3d {
                    width: side,
                    height: side,
                    depth_or_array_layers: 1,
                },
            );
            if mip + 1 < icons::MIP_LEVELS {
                pixels = icons::downsample(&pixels, side);
                side /= 2;
            }
        }
    }
    texture.create_view(&Default::default())
}

impl Painter {
    /// `target` is the format of the texture, not of its view.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: wgpu::TextureFormat,
        portraits: &wgpu::Texture,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("ui.wgsl"));
        let screen = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("interface size"),
            contents: &[0; 16],
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let atlas = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("interface atlas"),
            size: wgpu::Extent3d {
                width: ATLAS_SIDE,
                height: ATLAS_SIDE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("interface"),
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
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: blur::TEXTURE,
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: blur::SAMPLER,
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 6,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: blur::SAMPLER,
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 7,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: blur::TEXTURE,
                    count: None,
                },
            ],
        });
        let blur = Blur::new(device, view_format(target));
        // Until a scene is blurred, or where its target cannot be copied,
        // panels lie on black and stay readable.
        let empty = Blur::texture(device, view_format(target), [1, 1]);
        let behind = empty.create_view(&Default::default());
        let portraits = portraits.create_view(&Default::default());
        let icons = upload_icons(device, queue);
        let menu_bg = upload_menu_bg(device, queue);
        let icon_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("interface icons"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let bind_group = bind(
            device,
            &layout,
            &screen,
            &atlas,
            &behind,
            &blur.sampler,
            &portraits,
            &icons,
            &icon_sampler,
            &menu_bg,
        );
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("interface"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let attributes = wgpu::vertex_attr_array![
            0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Uint32x4
        ];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("interface"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Shape>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &attributes,
                })],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: view_format(target),
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let capacity = 4096;
        Self {
            pipeline,
            layout,
            screen,
            atlas,
            portraits,
            icons,
            icon_sampler,
            menu_bg,
            blur,
            bind_group,
            shapes: shape_buffer(device, capacity),
            capacity,
        }
    }

    /// Draw the shapes of the last finished frame over the scene in `target`.
    /// Returns the draw calls.
    pub fn paint(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: &wgpu::Texture,
        ui: &mut Ui,
    ) -> u32 {
        let atlas = &mut ui.text.atlas;
        if let Some((from, to)) = atlas.dirty.take() {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.atlas,
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: from,
                        z: 0,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                &atlas.pixels[(from * ATLAS_SIDE) as usize..(to * ATLAS_SIDE) as usize],
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(ATLAS_SIDE),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width: ATLAS_SIDE,
                    height: to - from,
                    depth_or_array_layers: 1,
                },
            );
        }
        let shapes = ui.shapes();
        if shapes.is_empty() {
            return 0;
        }
        if shapes.len() > self.capacity {
            self.capacity = shapes.len().next_power_of_two();
            self.shapes = shape_buffer(device, self.capacity);
        }
        queue.write_buffer(&self.shapes, 0, bytemuck::cast_slice(shapes));
        let [w, h] = ui.pixels();
        queue.write_buffer(&self.screen, 0, bytemuck::cast_slice(&[w, h, 0.0, 0.0]));
        let mut encoder = device.create_command_encoder(&Default::default());
        let mut draws = 1;
        let copies = target.usage().contains(wgpu::TextureUsages::COPY_SRC);
        if copies && shapes.iter().any(Shape::is_panel) {
            if let Some(behind) = self.blur.fit(device, target.size()) {
                self.bind_group = bind(
                    device,
                    &self.layout,
                    &self.screen,
                    &self.atlas,
                    &behind,
                    &self.blur.sampler,
                    &self.portraits,
                    &self.icons,
                    &self.icon_sampler,
                    &self.menu_bg,
                );
            }
            draws += self.blur.run(&mut encoder, target);
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("interface"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target_view(target),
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
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_vertex_buffer(0, self.shapes.slice(..));
            pass.draw(0..4, 0..shapes.len() as u32);
        }
        queue.submit([encoder.finish()]);
        draws
    }
}
