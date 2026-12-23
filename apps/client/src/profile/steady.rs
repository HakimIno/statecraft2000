//! How still the picture stays: `--profile --steady`. The camera creeps by a
//! small part of a pixel in each frame while people, water and video stand
//! still, so nothing in the picture has a reason to blink. A second run keeps the
//! camera and lets the clock go on, and shows whether the whole picture pulses.
//! With a folder it draws charts, and the end of a fast pan to look for trails.
use crate::{
    camera::{Camera, Vec3, add, scale},
    focus_point,
    palette::Palette,
    png,
    render::{self, Quality, Renderer},
    review::Review,
    scene::ViewParams,
    sky::{Place as Land, Sky, Weather},
};
use game_core::grid::Cell;
use simulation::Simulation;
use std::{error::Error, path::Path};

const FRAMES: usize = 32;
/// Pixels that the picture moves in a frame. Two pixels in all: an edge may
/// cross a place once, but nothing should come and go several times. A wall close
/// to the eye would slide much further, and every joint that passes would count.
const CREEP: f32 = 0.0625;
/// Pixels in a frame of a pan.
const RUSH: f32 = 9.0;
/// Brightness that must be lost and gained again, out of 255.
const STEP: f32 = 14.0;
/// Turns between brighter and darker from which a place blinks.
const TURNS: u8 = 3;

struct View {
    name: &'static str,
    at: (u32, u32),
    zoom: f32,
    /// Degrees from the opening view.
    turn: f32,
    tilt: f32,
    /// How far off the nearest wall is, as a share of the way to the middle.
    near: f32,
}

const fn view(name: &'static str, at: (u32, u32), all: [f32; 4]) -> View {
    let [zoom, turn, tilt, near] = all;
    View {
        name,
        at,
        zoom,
        turn,
        tilt,
        near,
    }
}

const VIEWS: [View; 6] = [
    view("street", (80, 99), [16.0, 300.0, -28.0, 1.0]),
    view("block", (77, 98), [45.0, 20.0, 0.0, 0.16]),
    view("facades", (81, 104), [60.0, 140.0, -20.0, 0.16]),
    view("town", (79, 101), [110.0, 0.0, 0.0, 1.0]),
    view("skyline", (79, 100), [190.0, 45.0, -18.0, 1.0]),
    view("country", (79, 100), [420.0, 20.0, 0.0, 1.0]),
];

/// Follows the brightness of one place.
#[derive(Clone, Copy, Default)]
struct Place {
    /// The last turning point, and the most or least since then.
    last: f32,
    rising: Option<bool>,
    turns: u8,
}

impl Place {
    fn see(&mut self, now: f32) {
        match self.rising {
            None if (now - self.last).abs() >= STEP => {
                self.rising = Some(now > self.last);
                self.last = now;
            }
            None => {}
            Some(up) => {
                if (now > self.last) == up {
                    self.last = now;
                } else if (now - self.last).abs() >= STEP {
                    self.rising = Some(!up);
                    self.last = now;
                    self.turns = self.turns.saturating_add(1);
                }
            }
        }
    }
}

fn brightness(rgba: &[u8]) -> f32 {
    0.299 * f32::from(rgba[0]) + 0.587 * f32::from(rgba[1]) + 0.114 * f32::from(rgba[2])
}

/// The last picture in grey, with every blinking place in red.
fn chart(places: &[Place], last: &[u8]) -> Vec<u8> {
    let marked = places.iter().zip(last.chunks(4));
    marked
        .flat_map(|(p, rgba)| match p.turns {
            t if t >= TURNS => [255, 40 * (t - TURNS).min(5), 0, 255],
            _ => {
                let grey = (brightness(rgba) * 0.55) as u8;
                [grey, grey, grey, 255]
            }
        })
        .collect()
}

/// The last picture of a fast pan while everything moves, to look for trails.
fn rush(
    draw: &mut impl FnMut(&Camera, f32) -> Result<Vec<u8>, String>,
    camera: &mut Camera,
    (start, way): (Vec3, Vec3),
) -> Result<Vec<u8>, String> {
    let mut last = Vec::new();
    for i in 0..16 {
        let i = i as f32 - 15.0;
        camera.look_at(add(start, scale(way, i * RUSH / CREEP)));
        camera.settle();
        last = draw(camera, 4.0 + i / 60.0)?;
    }
    Ok(last)
}

/// `dir` receives a chart of every view.
pub fn run(
    (width, height): (u32, u32),
    dir: Option<&Path>,
    sky: Option<(f32, Weather)>,
) -> Result<(), Box<dyn Error>> {
    let (adapter, device, queue) = render::headless_device()?;
    let quality = Quality::of(&adapter);
    let palette = Palette::placeholder();
    let snapshot = Simulation::from_toml(simulation::TERM_SCENARIO, None)?.snapshot();
    if let Some(dir) = dir {
        std::fs::create_dir_all(dir)?;
    }
    println!(
        "Steadiness | {} | {width}x{height}, {quality:?} | {FRAMES} frames, {CREEP} pixels each",
        adapter.get_info().name
    );
    println!(
        "view       blinking places in 10,000: camera creeps, only time goes on | most that the whole picture changes in a frame"
    );
    for v in &VIEWS {
        let cell = Cell::new(v.at.0, v.at.1).ok_or("a view lies off the map")?;
        let start: Vec3 = focus_point(cell);
        let mut camera = Camera::new(start, v.zoom, width, height);
        camera.orbit(v.turn.to_radians(), v.tilt.to_radians());
        camera.settle();
        let mut review = Review::new(
            vec![snapshot.clone()],
            ViewParams::from_camera(&camera),
            None,
        );
        let mut renderer = Renderer::new(&device, &queue, render::CAPTURE_FORMAT, quality);
        renderer.upload(&device, &queue, review.scene(), &palette);
        let sky = sky.map(|(hour, weather)| Sky::held(Land::at(&snapshot, cell), hour, weather));
        let way = scale([0.8, 0.0, 0.6], CREEP * camera.metres_per_pixel());
        let mut results = Vec::new();
        for creeping in [true, false] {
            let mut places = vec![Place::default(); (width * height) as usize];
            let mut mean: Option<f64> = None;
            let mut jump = 0.0_f64;
            let mut last = Vec::new();
            for i in 0..FRAMES {
                let clock = if creeping { 2.0 } else { 2.0 + i as f32 / 20.0 };
                if creeping {
                    camera.look_at(add(start, scale(way, v.near * i as f32)));
                    camera.settle();
                    review.set_view(ViewParams::from_camera(&camera));
                }
                renderer.set_clocks(clock, if creeping { 2.0 } else { clock });
                if let Some(sky) = &sky {
                    renderer.set_look(sky.look(clock));
                }
                last = render::capture_next(&device, &queue, &mut renderer, &camera, |_| {})?;
                let mut sum = 0.0;
                for (place, rgba) in places.iter_mut().zip(last.chunks(4)) {
                    let now = brightness(rgba);
                    sum += f64::from(now);
                    if i == 0 {
                        place.last = now;
                    } else {
                        place.see(now);
                    }
                }
                let own = sum / places.len() as f64;
                jump = jump.max(mean.map_or(0.0, |m| (own - m).abs()));
                mean = Some(own);
            }
            let blinking = places.iter().filter(|p| p.turns >= TURNS).count();
            results.push((blinking as f64 * 10_000.0 / places.len() as f64, jump));
            if let Some(dir) = dir {
                let kind = if creeping { "creep" } else { "time" };
                let path = dir.join(format!("{}-{kind}.png", v.name));
                let chart = chart(&places, &last);
                std::fs::write(path, png::encode_rgba(width, height, &chart))?;
            }
        }
        if let Some(dir) = dir {
            let mut draw = |camera: &Camera, clock: f32| {
                review.set_view(ViewParams::from_camera(camera));
                renderer.set_clocks(clock, clock);
                if let Some(sky) = &sky {
                    renderer.set_look(sky.look(clock));
                }
                render::capture_next(&device, &queue, &mut renderer, camera, |_| {})
            };
            let picture = rush(&mut draw, &mut camera, (start, way))?;
            let path = dir.join(format!("{}-pan.png", v.name));
            std::fs::write(path, png::encode_rgba(width, height, &picture))?;
        }
        println!(
            "{:<10} {:>8.1} {:>8.1} | {:>5.2} {:>5.2}",
            v.name, results[0].0, results[1].0, results[0].1, results[1].1
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turns(all: &[f32]) -> u8 {
        let mut place = Place {
            last: all[0],
            ..Place::default()
        };
        all[1..].iter().for_each(|&now| place.see(now));
        place.turns
    }

    #[test]
    fn an_edge_that_passes_is_no_blink() {
        assert_eq!(turns(&[10.0, 60.0, 120.0, 200.0, 200.0]), 0);
        assert_eq!(turns(&[10.0, 200.0, 200.0, 12.0]), 1);
        assert_eq!(turns(&[10.0, 18.0, 9.0, 17.0, 8.0]), 0);
        assert!(turns(&[10.0, 60.0, 12.0, 61.0, 9.0]) >= TURNS);
    }
}
