//! The window, the graphics card and what draws on it.
use crate::{
    palette::Palette,
    panel_data::pictures,
    render::{self, Quality, Renderer},
    review::Review,
    ui::{self, Painter, Ui},
    workshop,
};
use game_core::NationId;
use std::{error::Error, sync::Arc};
use winit::{
    dpi::{LogicalSize, PhysicalSize},
    event_loop::ActiveEventLoop,
    window::Window,
};

pub struct Gfx {
    pub window: Arc<Window>,
    pub surface: wgpu::Surface<'static>,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub config: wgpu::SurfaceConfiguration,
    pub renderer: Renderer,
    pub ui: Ui,
    pub painter: Painter,
    /// The scene that the renderer holds.
    pub sent: Option<u64>,
}

impl Gfx {
    pub fn new(event_loop: &ActiveEventLoop, size: (u32, u32)) -> Result<Self, Box<dyn Error>> {
        let attributes = Window::default_attributes()
            .with_title("Statecraft 2000")
            .with_inner_size(LogicalSize::new(size.0 as f64 / 1.25, size.1 as f64 / 1.25));
        let window = Arc::new(event_loop.create_window(attributes)?);
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = instance.create_surface(window.clone())?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: render::power(),
            compatible_surface: Some(&surface),
            ..Default::default()
        }))?;
        let quality = Quality::of(&adapter);
        println!("Drawing with {}, {quality:?}", adapter.get_info().name);
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))?;
        let PhysicalSize { width, height } = window.inner_size();
        let mut config = surface
            .get_default_config(&adapter, width.max(1), height.max(1))
            .ok_or("surface not supported by adapter")?;
        let caps = surface.get_capabilities(&adapter);
        if let Some(format) = caps.formats.iter().copied().find(|f| f.is_srgb()) {
            config.format = format;
        }
        // The interface blurs a copy of the scene where the surface allows one.
        config.usage |= caps.usages & wgpu::TextureUsages::COPY_SRC;
        config.view_formats = vec![ui::view_format(config.format)];
        surface.configure(&device, &config);
        let mut renderer = Renderer::new(&device, &queue, config.format, quality);
        let portraits = renderer.portraits(&device, &queue);
        let painter = Painter::new(&device, &queue, config.format, &portraits);
        Ok(Self {
            window,
            surface,
            device,
            queue,
            config,
            renderer,
            ui: Ui::default(),
            painter,
            sent: None,
        })
    }

    /// Show the scene of the review, once it is ready, and take the pictures that the
    /// interface of the player's nation needs.
    pub fn deliver(&mut self, review: &mut Review, player: Option<NationId>, palette: &Palette) {
        let card = (&self.device, &self.queue);
        let packed = review.packed();
        // A picture uses the buffers of the scene, which has to follow at once.
        if packed.is_none_or(|p| self.renderer.approach(card.0, card.1, p)) {
            for picture in pictures(review, player) {
                if self.renderer.portray(card.0, card.1, picture) {
                    self.sent = None;
                }
            }
        }
        workshop::deliver(review, &mut self.renderer, card, palette, &mut self.sent);
    }

    pub fn resize(&mut self, size: PhysicalSize<u32>) {
        self.config.width = size.width.max(1);
        self.config.height = size.height.max(1);
        self.surface.configure(&self.device, &self.config);
    }
}
