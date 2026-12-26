//! Offscreen client profile, separate from the headless simulation benchmark.
//! Each view runs a fresh live session for the same number of 60 Hz frames.
pub mod buildings;
pub mod pan;
pub mod steady;

use crate::{
    camera::Camera,
    drafting::Drawing,
    host::{FeeChange, Live},
    palette,
    panel_data::PanelData,
    render,
    render::{Quality, Renderer},
    review::Review,
    scene::{Detail, ViewParams},
    sky::{Place, Sky, Weather},
    ui::{self, Painter, Ui},
    workshop,
};
use game_core::{commands::Command, grid::Cell};
use simulation::Simulation;
use std::{
    error::Error,
    time::{Duration, Instant},
};

const FRAMES: usize = 300;
const WARM_UP: usize = 30;
const FRAME_STEP: Duration = Duration::from_micros(16_667);
const PIXELS_PER_POINT: f32 = 1.25;

struct View {
    name: &'static str,
    cell: (u32, u32),
    half_height: f32,
    /// Instead of the policy fixture.
    scenario: Option<&'static str>,
}

const VIEWS: [View; 10] = [
    View {
        name: "close-up",
        cell: (100, 100),
        half_height: 28.0,
        scenario: None,
    },
    View {
        name: "district",
        cell: (100, 100),
        half_height: 250.0,
        scenario: None,
    },
    View {
        name: "border 312",
        cell: (500, 500),
        half_height: 450.0,
        scenario: None,
    },
    View {
        name: "whole map",
        cell: (500, 500),
        // Replaced by the framing that fits all four corners.
        half_height: 0.0,
        scenario: None,
    },
    // The widest near-detail view over the densest opening town.
    View {
        name: "town",
        cell: (77, 477),
        half_height: 175.0,
        scenario: Some(crate::options::RIVERSIDE),
    },
    // The played term: the middle of nation 1's drawn town and all of it.
    View {
        name: "term centre",
        cell: (86, 90),
        half_height: 90.0,
        scenario: Some(simulation::TERM_SCENARIO),
    },
    // Mostly water: surf, open sea and the beach of nation 1.
    View {
        name: "coast",
        cell: (22, 40),
        half_height: 160.0,
        scenario: Some(simulation::TERM_SCENARIO),
    },
    View {
        name: "term town",
        cell: (80, 98),
        half_height: 420.0,
        scenario: Some(simulation::TERM_SCENARIO),
    },
    // Before the gate of a town that has just been founded.
    View {
        name: "harbour",
        cell: (24, 85),
        half_height: 90.0,
        scenario: Some(simulation::NEW_CITY_SCENARIO),
    },
    // Long grass from near by, up to the edge of a village.
    View {
        name: "meadow",
        cell: (600, 625),
        half_height: 28.0,
        scenario: Some(simulation::TERM_SCENARIO),
    },
];

fn percentile(sorted: &[f64], p: f64) -> f64 {
    let i = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[i]
}

fn summary(mut ms: Vec<f64>) -> String {
    ms.sort_by(f64::total_cmp);
    format!(
        "{:>6.2} {:>6.2} {:>6.2}",
        percentile(&ms, 0.5),
        percentile(&ms, 0.95),
        ms[ms.len() - 1]
    )
}

pub fn run(
    change: Option<FeeChange>,
    (width, height): (u32, u32),
    no_assets: bool,
    sky: Option<(f32, Weather)>,
) -> Result<(), Box<dyn Error>> {
    let (adapter, device, queue) = render::headless_device()?;
    let info = adapter.get_info();
    let quality = Quality::of(&adapter);
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("profile target"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: render::CAPTURE_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[ui::view_format(render::CAPTURE_FORMAT)],
    });
    let target = texture.create_view(&Default::default());
    let palette = palette(no_assets);
    println!(
        "Client profile | {} ({:?}) | {width}x{height}, {quality:?} | {} build | {FRAMES} frames at 60 Hz, first {WARM_UP} skipped",
        info.name,
        info.backend,
        if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        }
    );
    println!(
        "{:<11} {:>6} {:>6} {:>5} {:>6} {:>8} | ms p50 p95 max: {:<20} {:<20} {:<20} {:<20}",
        "view",
        "chunks",
        "items",
        "draws",
        "detail",
        "GPU MiB",
        "sim",
        "scene",
        "render+UI",
        "frame"
    );
    for view in VIEWS {
        let cell = Cell::new(view.cell.0, view.cell.1).ok_or("view outside map")?;
        let mut live = if let Some(text) = view.scenario {
            Live::new(
                || Simulation::from_toml(text, None).expect("bundled scenario"),
                None,
            )?
        } else {
            Live::new(|| Simulation::new(42), change)?
        };
        if live.founding() {
            let nation = live.player();
            live.submit(Command::FoundTown { nation, at: cell })?;
            live.set_paused(true);
            live.nudge()?;
            live.set_paused(false);
        }
        let mut camera = Camera::new(
            crate::focus_point(cell),
            view.half_height.max(1.0),
            width,
            height,
        );
        if view.half_height == 0.0 {
            camera.overview();
            camera.settle();
        }
        let mut review = Review::new(
            vec![live.snapshot()],
            ViewParams::from_camera(&camera),
            Some(cell),
        );
        let mut renderer = Renderer::new(&device, &queue, render::CAPTURE_FORMAT, quality);
        let place = Place::at(review.snapshot(), cell);
        let sky = sky.map(|(hour, weather)| Sky::held(place, hour, weather));
        let portraits = renderer.portraits(&device, &queue);
        let (mut ui, mut painter) = (
            Ui::default(),
            Painter::new(&device, &queue, render::CAPTURE_FORMAT, &portraits),
        );
        // The longest page is part of the cost.
        let mut panel = ui::Panel::on(Some(ui::Page::Records));
        let map_overlay = ui::MapOverlay::default();
        let mut sent = None;
        let card = (&device, &queue);
        workshop::deliver(&mut review, &mut renderer, card, &palette, &mut sent);
        review.open_workshop(&palette);
        let (mut sim, mut scene, mut draw, mut frame) = (vec![], vec![], vec![], vec![]);
        // Making the scene again after a step that changed it, and sending it.
        let (mut remade, mut upload) = (vec![], vec![]);
        let mut passes = std::collections::BTreeMap::<&str, Vec<f64>>::new();
        let (mut draws, mut max_items) = (0, 0);
        for i in 0..FRAMES {
            let t0 = Instant::now();
            let stepped = live.frame(FRAME_STEP)?;
            let t1 = Instant::now();
            // As in play: a step starts a scene, and a later frame shows it.
            if let Some((snapshot, _)) = stepped {
                review.replace_current(snapshot);
            }
            review.receive();
            let built = Instant::now();
            if workshop::deliver(&mut review, &mut renderer, card, &palette, &mut sent)
                && i >= WARM_UP
            {
                remade.push((built - t1).as_secs_f64() * 1000.0);
                upload.push(built.elapsed().as_secs_f64() * 1000.0);
            }
            let t2 = Instant::now();
            // Traffic, wind and video walls move, as in play.
            let seconds = i as f32 * FRAME_STEP.as_secs_f32();
            renderer.set_clocks(seconds, seconds);
            if let Some(sky) = &sky {
                renderer.set_look(sky.look(seconds));
            }
            renderer.render(&device, &queue, &target, &camera);
            let data = PanelData::new(review.snapshot(), Some(&live));
            let input = data.input(
                &review,
                Some(&live),
                false,
                (None, Drawing::default(), Default::default()),
                (0.0, 0.0),
                ui::DebugStats::default(),
                None,
                sky.as_ref().map(Sky::report),
                &map_overlay,
            );
            ui.begin([width, height], PIXELS_PER_POINT, FRAME_STEP.as_secs_f32());
            panel.show(&mut ui, &input);
            ui.end();
            let painted = painter.paint(&device, &queue, &texture, &mut ui);
            device
                .poll(wgpu::PollType::wait_indefinitely())
                .map_err(|e| format!("GPU poll failed: {e}"))?;
            let t3 = Instant::now();
            for (pass, ms) in renderer.timing.read(&device) {
                if i >= WARM_UP {
                    passes.entry(pass).or_default().push(ms);
                }
            }
            if i >= WARM_UP {
                let ms = |a: Instant, b: Instant| (b - a).as_secs_f64() * 1000.0;
                sim.push(ms(t0, t1));
                scene.push(ms(t1, t2));
                draw.push(ms(t2, t3));
                frame.push(ms(t0, t3));
                draws = draws.max(renderer.draw_calls(&camera) + painted);
                max_items = max_items.max(renderer.instances());
            }
        }
        let params = review.params();
        println!(
            "{:<11} {:>6} {:>6} {:>5} {:>6} {:>8.1} | {} | {} | {} | {}",
            view.name,
            params.chunks.len(),
            max_items,
            draws,
            if params.detail == Detail::Far {
                "far"
            } else {
                "near"
            },
            renderer.gpu_bytes() as f64 / 1_048_576.0,
            summary(sim),
            summary(scene),
            summary(draw),
            summary(frame),
        );
        let median = |mut ms: Vec<f64>| {
            ms.sort_by(f64::total_cmp);
            percentile(&ms, 0.5)
        };
        print!("{:<11} graphics card, ms p50:", "");
        for (pass, ms) in passes {
            print!(" {pass} {:.2},", median(ms));
        }
        if !upload.is_empty() {
            print!(" | {} times the scene again, ms p50 p95 max", remade.len());
            print!(" {}, sending it {}", summary(remade), summary(upload));
        }
        println!(" | final tick {}", review.snapshot().tick().get());
    }
    Ok(())
}
