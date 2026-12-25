//! What a moving camera costs: `--profile --pan`. The other profiles look at
//! one place, so they miss what happens when a place comes into view for the
//! first time. The camera moves the same way for every version of the client.
use super::percentile;
use crate::{
    camera::Camera,
    focus_point,
    palette::Palette,
    render::{self, Quality, Renderer},
    review::Review,
    scene::ViewParams,
    workshop,
};
use game_core::grid::Cell;
use simulation::Simulation;
use std::{error::Error, time::Instant};

/// Seconds that the camera moves on in a frame, however long the frame takes.
const STEP: f32 = 1.0 / 30.0;
/// A frame this long is felt as a halt, in ms.
const HALT: f64 = 50.0;

/// One way to come upon new places.
struct Leg {
    name: &'static str,
    frames: usize,
    /// Called before each frame with its number.
    drive: fn(&mut Camera, usize),
}

fn town(x: u32, z: u32) -> crate::camera::Vec3 {
    focus_point(Cell::new(x, z).expect("on the map"))
}

const LEGS: [Leg; 4] = [
    Leg {
        name: "still",
        frames: 30,
        drive: |_, _| {},
    },
    Leg {
        name: "pan over a town",
        frames: 210,
        drive: |camera, _| camera.drive(1.0, 0.0, 0.0, 0.0, STEP),
    },
    Leg {
        name: "fly to another town",
        frames: 60,
        drive: |camera, i| {
            if i == 0 {
                camera.go_home(town(580, 100), 135.0);
            }
        },
    },
    Leg {
        name: "zoom out to the map",
        frames: 60,
        drive: |camera, i| {
            if i == 0 {
                camera.overview();
            }
        },
    },
];

pub fn run((width, height): (u32, u32)) -> Result<(), Box<dyn Error>> {
    let (adapter, device, queue) = render::headless_device()?;
    let quality = Quality::of(&adapter);
    let target = device.create_texture(&wgpu::TextureDescriptor {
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
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let target = target.create_view(&Default::default());
    println!(
        "Moving camera | {} | {width}x{height}, {quality:?} | {} build",
        adapter.get_info().name,
        if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        },
    );
    let palette = Palette::placeholder();
    let snapshot = Simulation::from_toml(simulation::TERM_SCENARIO, None)?.snapshot();
    // South of the town of nation 1, which fills the view after a second or two.
    let mut camera = Camera::new(town(80, 175), 100.0, width, height);
    let start = Instant::now();
    let mut review = Review::new(vec![snapshot], ViewParams::from_camera(&camera), None);
    let mut renderer = Renderer::new(&device, &queue, render::CAPTURE_FORMAT, quality);
    let (mut sent, card) = (None, (&device, &queue));
    workshop::deliver(&mut review, &mut renderer, card, &palette, &mut sent);
    let ms = |since: Instant| since.elapsed().as_secs_f64() * 1000.0;
    println!("first view after {:.0} ms", ms(start));
    review.look_ahead();
    review.open_workshop(&palette);
    println!(
        "{:<20} {:>6} | {:>22} | {:>22} | {:>22} | {:>20} | halts over {HALT} ms | lacking a chunk",
        "ms p50 p95 max", "frames", "scene", "sending", "encoding", "frame"
    );
    let mut clock = 0.0;
    for leg in LEGS {
        let mut all: [Vec<f64>; 4] = Default::default();
        // Frames that lack a chunk of the view, which is still being made.
        let mut lacking = 0;
        for i in 0..leg.frames {
            let first = Instant::now();
            (leg.drive)(&mut camera, i);
            camera.animate(STEP);
            review.set_view(ViewParams::from_camera(&camera));
            review.receive();
            all[0].push(ms(first));
            lacking += usize::from(review.missing() > 0);
            let start = Instant::now();
            workshop::deliver(&mut review, &mut renderer, card, &palette, &mut sent);
            all[1].push(ms(start));
            let start = Instant::now();
            clock += STEP;
            renderer.set_clocks(clock, clock);
            renderer.render(&device, &queue, &target, &camera);
            all[2].push(ms(start));
            device
                .poll(wgpu::PollType::wait_indefinitely())
                .map_err(|e| format!("GPU poll failed: {e}"))?;
            all[3].push(ms(first));
        }
        let halts = all[3].iter().filter(|&&f| f > HALT).count();
        let [scene, sending, encoding, frame] = all.map(|mut own| {
            own.sort_by(f64::total_cmp);
            let [a, b, c] = [0.5, 0.95, 1.0].map(|p| percentile(&own, p));
            format!("{a:>6.2} {b:>7.2} {c:>7.2}")
        });
        println!(
            "{:<20} {:>6} | {scene} | {sending} | {encoding} | {frame} | {halts:>18} | {lacking}",
            leg.name, leg.frames
        );
    }
    Ok(())
}
