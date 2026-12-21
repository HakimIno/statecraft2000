//! Phase 7A review client: an in-process host and a fixed isometric view of held snapshots.
mod camera;
mod host;
mod inspect;
mod land;
mod palette;
mod png;
mod render;
mod review;
mod scene;

use camera::Camera;
use game_core::{NationId, grid::Cell};
use host::FeeChange;
use palette::Palette;
use render::Renderer;
use review::Review;
use scene::ViewParams;
use simulation::Simulation;
use std::{error::Error, path::PathBuf, process::ExitCode, sync::Arc};
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalSize, PhysicalSize},
    event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{Key, NamedKey},
    window::{Window, WindowId},
};

const USAGE: &str = "usage: client [--permit-fee NATION AMOUNT] [--hold T1,T2,..] \
[--focus X Z] [--zoom METRES] [--capture DIR] [--size WxH]";
const HOME_HALF_HEIGHT: f32 = 28.0;
const DRAG_THRESHOLD: f32 = 4.0;

struct Options {
    change: Option<FeeChange>,
    holds: Vec<u64>,
    focus: Cell,
    half_height: f32,
    capture: Option<PathBuf>,
    size: (u32, u32),
}

fn parse() -> Result<Options, Box<dyn Error>> {
    let mut options = Options {
        change: None,
        holds: vec![60, 100, 141],
        focus: Cell::new(100, 100).expect("on map"),
        half_height: HOME_HALF_HEIGHT,
        capture: None,
        size: (1600, 900),
    };
    let mut args = std::env::args().skip(1);
    let mut next = |what: &str| {
        args.next()
            .ok_or_else(|| format!("missing {what}\n{USAGE}"))
    };
    while let Ok(arg) = next("option") {
        match arg.as_str() {
            "--permit-fee" => {
                let nation =
                    NationId::new(next("nation ID")?.parse()?).ok_or("invalid nation ID")?;
                let fee_minor = next("permit fee")?.parse()?;
                options.change = Some(FeeChange { nation, fee_minor });
            }
            "--hold" => {
                options.holds = next("tick list")?
                    .split(',')
                    .map(str::parse)
                    .collect::<Result<_, _>>()?;
            }
            "--focus" => {
                let (x, z) = (next("focus X")?.parse()?, next("focus Z")?.parse()?);
                options.focus = Cell::new(x, z).ok_or("focus cell outside map")?;
            }
            "--zoom" => options.half_height = next("half view height in metres")?.parse()?,
            "--capture" => options.capture = Some(next("capture directory")?.into()),
            "--size" => {
                let text = next("size")?;
                let (w, h) = text.split_once('x').ok_or("size must be WxH")?;
                options.size = (w.parse()?, h.parse()?);
            }
            _ => return Err(USAGE.into()),
        }
    }
    if options.holds.is_empty() {
        return Err("--hold needs at least one tick".into());
    }
    Ok(options)
}

fn focus_point(cell: Cell) -> camera::Vec3 {
    let (x, z) = cell.origin().centimetres();
    let half = game_core::grid::CELL_METRES as f32 / 2.0;
    [x as f32 / 100.0 + half, 0.0, z as f32 / 100.0 + half]
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("client: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let options = parse()?;
    let snapshots = host::run_review(Simulation::new(42), options.change, &options.holds)?;
    let (w, h) = options.size;
    let camera = Camera::new(focus_point(options.focus), options.half_height, w, h);
    let review = Review::new(
        snapshots,
        ViewParams::from_camera(&camera),
        Some(options.focus),
    );
    match options.capture {
        Some(dir) => capture_all(review, camera, &dir),
        None => {
            let event_loop = EventLoop::new()?;
            event_loop.set_control_flow(ControlFlow::Wait);
            let mut app = App {
                review,
                camera,
                palette: Palette::placeholder(),
                gfx: None,
                cursor: (0.0, 0.0),
                press: None,
                error: None,
            };
            event_loop.run_app(&mut app)?;
            app.error.map_or(Ok(()), |e| Err(e.into()))
        }
    }
}

/// Same camera, selection, lighting and scale for every held snapshot.
fn capture_all(
    mut review: Review,
    camera: Camera,
    dir: &std::path::Path,
) -> Result<(), Box<dyn Error>> {
    let (adapter, device, queue) = render::headless_device()?;
    let samples = render::sample_count(&adapter, render::CAPTURE_FORMAT);
    let mut renderer = Renderer::new(&device, render::CAPTURE_FORMAT, samples);
    let palette = Palette::placeholder();
    std::fs::create_dir_all(dir)?;
    let (w, h) = camera.viewport();
    for i in 0..review.len() {
        review.show(i);
        renderer.upload(&device, &queue, review.scene(), &palette);
        let pixels = render::capture(&device, &queue, &mut renderer, &camera)?;
        let path = dir.join(format!("tick-{:04}.png", review.snapshot().tick().get()));
        std::fs::write(&path, png::encode_rgba(w, h, &pixels))?;
        println!("{}", path.display());
        if let Some(text) = review.describe() {
            println!("  {text}");
        }
    }
    Ok(())
}

struct Gfx {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    renderer: Renderer,
}

impl Gfx {
    fn new(event_loop: &ActiveEventLoop, size: (u32, u32)) -> Result<Self, Box<dyn Error>> {
        let attributes = Window::default_attributes()
            .with_title("Statecraft 2000")
            .with_inner_size(LogicalSize::new(size.0 as f64 / 1.25, size.1 as f64 / 1.25));
        let window = Arc::new(event_loop.create_window(attributes)?);
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = instance.create_surface(window.clone())?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: Some(&surface),
            ..Default::default()
        }))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))?;
        let PhysicalSize { width, height } = window.inner_size();
        let mut config = surface
            .get_default_config(&adapter, width.max(1), height.max(1))
            .ok_or("surface not supported by adapter")?;
        let caps = surface.get_capabilities(&adapter);
        if let Some(format) = caps.formats.iter().copied().find(|f| f.has_srgb_suffix()) {
            config.format = format;
        }
        surface.configure(&device, &config);
        let samples = render::sample_count(&adapter, config.format);
        let renderer = Renderer::new(&device, config.format, samples);
        Ok(Self {
            window,
            surface,
            device,
            queue,
            config,
            renderer,
        })
    }

    fn resize(&mut self, size: PhysicalSize<u32>) {
        self.config.width = size.width.max(1);
        self.config.height = size.height.max(1);
        self.surface.configure(&self.device, &self.config);
    }
}

/// A held left button: where it went down, the last pointer position and
/// whether it has moved far enough to count as a drag instead of a click.
#[derive(Clone, Copy)]
struct Press {
    start: (f32, f32),
    last: (f32, f32),
    dragging: bool,
}

struct App {
    review: Review,
    camera: Camera,
    palette: Palette,
    gfx: Option<Gfx>,
    cursor: (f32, f32),
    press: Option<Press>,
    error: Option<String>,
}

impl App {
    /// `scene` is true when the snapshot or selection changed. Camera moves
    /// rebuild only when the visible chunks, detail or outline width change.
    fn changed(&mut self, scene: bool) {
        let rebuilt = self.review.set_view(ViewParams::from_camera(&self.camera));
        let Some(gfx) = &mut self.gfx else { return };
        if scene || rebuilt {
            gfx.renderer
                .upload(&gfx.device, &gfx.queue, self.review.scene(), &self.palette);
            let text = self.review.describe().unwrap_or_else(|| {
                format!(
                    "Tick {} | no selection",
                    self.review.snapshot().tick().get()
                )
            });
            if scene {
                println!("{text}");
            }
            let params = self.review.params();
            gfx.window.set_title(&format!(
                "Statecraft 2000 — snapshot {}/{} | {} chunks, {} boxes, {:?} detail | {text}",
                self.review.index() + 1,
                self.review.len(),
                params.chunks.len(),
                self.review.scene().instances.len(),
                params.detail,
            ));
        }
        gfx.window.request_redraw();
    }

    fn draw(&mut self) {
        let Some(gfx) = &mut self.gfx else { return };
        let frame = match gfx.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f)
            | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                gfx.surface.configure(&gfx.device, &gfx.config);
                gfx.window.request_redraw();
                return;
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => return,
            wgpu::CurrentSurfaceTexture::Validation => {
                eprintln!("client: surface validation error");
                return;
            }
        };
        let view = frame.texture.create_view(&Default::default());
        gfx.renderer
            .render(&gfx.device, &gfx.queue, &view, &self.camera);
        gfx.window.pre_present_notify();
        gfx.queue.present(frame);
    }

    fn key(&mut self, key: Key) {
        let (w, h) = self.camera.viewport();
        let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
        let step = h as f32 * 0.1;
        let pan = |c: &mut Camera, dx: f32, dy: f32| c.pan((cx, cy), (cx + dx, cy + dy));
        match key.as_ref() {
            Key::Character(c) if c.len() == 1 && c.as_bytes()[0].is_ascii_digit() => {
                let n = (c.as_bytes()[0] - b'0') as usize;
                if n > 0 && self.review.show(n - 1) {
                    self.changed(true);
                }
            }
            Key::Character("[") => {
                if self.review.index() > 0 && self.review.show(self.review.index() - 1) {
                    self.changed(true);
                }
            }
            Key::Character("]") => {
                if self.review.show(self.review.index() + 1) {
                    self.changed(true);
                }
            }
            Key::Character("r") | Key::Named(NamedKey::Home) => {
                self.camera.reset();
                self.changed(false);
            }
            Key::Character("m") => {
                self.camera.overview();
                self.changed(false);
            }
            Key::Named(NamedKey::Escape) => {
                self.review.select(None);
                self.changed(true);
            }
            Key::Named(NamedKey::ArrowLeft) => {
                pan(&mut self.camera, step, 0.0);
                self.changed(false);
            }
            Key::Named(NamedKey::ArrowRight) => {
                pan(&mut self.camera, -step, 0.0);
                self.changed(false);
            }
            Key::Named(NamedKey::ArrowUp) => {
                pan(&mut self.camera, 0.0, step);
                self.changed(false);
            }
            Key::Named(NamedKey::ArrowDown) => {
                pan(&mut self.camera, 0.0, -step);
                self.changed(false);
            }
            _ => {}
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gfx.is_some() {
            return;
        }
        match Gfx::new(event_loop, self.camera.viewport()) {
            Ok(gfx) => {
                let size = gfx.window.inner_size();
                self.camera.resize(size.width, size.height);
                self.gfx = Some(gfx);
                println!(
                    "Controls: drag or arrows pan | wheel zooms at cursor | click selects | \
                     1-{} or [ ] switch snapshot | R resets | M shows the map | Esc clears selection",
                    self.review.len()
                );
                self.changed(true);
            }
            Err(e) => {
                self.error = Some(format!("cannot open a GPU window: {e}"));
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(gfx) = &mut self.gfx {
                    gfx.resize(size);
                }
                self.camera.resize(size.width, size.height);
                self.changed(false);
            }
            WindowEvent::RedrawRequested => self.draw(),
            WindowEvent::CursorMoved { position, .. } => {
                let now = (position.x as f32, position.y as f32);
                self.cursor = now;
                if let Some(press) = self.press {
                    let (sx, sy) = press.start;
                    if press.dragging || (now.0 - sx).hypot(now.1 - sy) > DRAG_THRESHOLD {
                        self.camera.pan(press.last, now);
                        self.press = Some(Press {
                            last: now,
                            dragging: true,
                            ..press
                        });
                        self.changed(false);
                    }
                }
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => match state {
                ElementState::Pressed => {
                    self.press = Some(Press {
                        start: self.cursor,
                        last: self.cursor,
                        dragging: false,
                    })
                }
                ElementState::Released => {
                    if self.press.take().is_some_and(|p| !p.dragging) {
                        let (x, y) = self.cursor;
                        let ray = self.camera.ray(x, y);
                        let ground = self.camera.ground_point(x, y);
                        let cell = scene::pick(self.review.scene(), &ray, ground);
                        self.review.select(cell);
                        self.changed(true);
                    }
                }
            },
            WindowEvent::MouseWheel { delta, .. } => {
                let lines = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 40.0,
                };
                let (x, y) = self.cursor;
                self.camera.zoom_at(x, y, 0.88_f32.powf(lines));
                self.changed(false);
            }
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        logical_key,
                        state: ElementState::Pressed,
                        ..
                    },
                ..
            } => self.key(logical_key),
            _ => {}
        }
    }
}
