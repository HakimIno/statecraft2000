//! A blurred copy of the scene, which the interface shows through its panels.
//! Four small passes: two shrink the copy to an eighth, two blur it.

/// Textures that fit one target size.
struct Fitted {
    size: wgpu::Extent3d,
    scene: wgpu::Texture,
    /// What each pass draws into and reads from.
    passes: [(wgpu::TextureView, wgpu::BindGroup); 4],
}

pub struct Blur {
    format: wgpu::TextureFormat,
    layout: wgpu::BindGroupLayout,
    /// For each pass in turn.
    pipelines: [wgpu::RenderPipeline; 4],
    pub sampler: wgpu::Sampler,
    fitted: Option<Fitted>,
}

pub const TEXTURE: wgpu::BindingType = wgpu::BindingType::Texture {
    sample_type: wgpu::TextureSampleType::Float { filterable: true },
    view_dimension: wgpu::TextureViewDimension::D2,
    multisampled: false,
};
pub const SAMPLER: wgpu::BindingType =
    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);

impl Blur {
    /// `format` is the target's, without conversion: blurring works in sRGB
    /// like the rest of the interface.
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("blur.wgsl"));
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scene blur"),
            entries: &[entry(0, TEXTURE), entry(1, SAMPLER)],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scene blur"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipelines = ["shrink", "shrink", "across", "down"].map(|entry_point| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("scene blur"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry_point),
                    compilation_options: Default::default(),
                    targets: &[Some(format.into())],
                }),
                multiview_mask: None,
                cache: None,
            })
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("scene blur"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            format,
            layout,
            pipelines,
            sampler,
            fitted: None,
        }
    }

    /// A texture that passes draw into and shaders read.
    pub fn texture(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        [width, height]: [u32; 2],
    ) -> wgpu::Texture {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("scene blur"),
            size: wgpu::Extent3d {
                width: width.max(1),
                height: height.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        })
    }

    /// Make room for a target of `size`. Returns the view that will hold the
    /// blurred scene when it is a new one.
    pub fn fit(
        &mut self,
        device: &wgpu::Device,
        size: wgpu::Extent3d,
    ) -> Option<wgpu::TextureView> {
        if self.fitted.as_ref().is_some_and(|f| f.size == size) {
            return None;
        }
        let make = |by: u32| {
            Self::texture(
                device,
                self.format,
                [size.width.div_ceil(by), size.height.div_ceil(by)],
            )
        };
        let scene = make(1);
        let view = |t: &wgpu::Texture| t.create_view(&Default::default());
        let [quarter, eighth, swap] = [4, 8, 8].map(|by| view(&make(by)));
        let read = |from: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("scene blur"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(from),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            })
        };
        let passes = [
            (quarter.clone(), read(&view(&scene))),
            (eighth.clone(), read(&quarter)),
            (swap.clone(), read(&eighth)),
            (eighth.clone(), read(&swap)),
        ];
        self.fitted = Some(Fitted {
            size,
            scene,
            passes,
        });
        Some(eighth)
    }

    /// Copy the scene from `target` and blur it. Returns the draw calls.
    pub fn run(&self, encoder: &mut wgpu::CommandEncoder, target: &wgpu::Texture) -> u32 {
        let Some(f) = &self.fitted else { return 0 };
        encoder.copy_texture_to_texture(
            target.as_image_copy(),
            f.scene.as_image_copy(),
            target.size(),
        );
        for ((view, source), pipeline) in f.passes.iter().zip(&self.pipelines) {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene blur"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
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
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, source, &[]);
            pass.draw(0..3, 0..1);
        }
        f.passes.len() as u32
    }
}
