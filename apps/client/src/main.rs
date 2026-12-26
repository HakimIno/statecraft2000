//! Phase 7 client: an in-process host, held review snapshots or a live paced session,
//! and a perspective view that orbits, tilts and moves smoothly.
#[cfg(test)]
mod acceptance;
mod app;
mod atlas;
mod bridgework;
mod buildings;
mod calls;
mod camera;
mod capture;
mod city;
mod companies;
mod construction;
mod course;
mod crowd;
mod drafting;
mod flora;
mod focus;
mod format;
mod governor;
mod grounds;
mod guides;
mod harbour;
mod homes;
mod host;
mod inspect;
mod journeys;
mod land;
mod lang;
mod margins;
mod material_maps;
mod menu;
mod models;
mod newgame;
mod options;
mod overlaps;
mod pacer;
mod palette;
mod panel_data;
mod parade;
mod parks;
mod paving;
mod people;
mod plants;
mod png;
mod portraits;
mod profile;
mod queues;
mod render;
mod review;
mod roads;
mod saves;
mod scene;
mod settings;
mod shadows;
mod ships;
mod sky;
mod street;
mod terrain;
mod tools;
mod town;
mod traffic;
mod trips;
mod ui;
mod vehicles;
mod warnings;
mod window;
mod woods;
mod workshop;
mod yard;
mod zones;

use app::App;
use camera::Camera;
use capture::{Shots, capture_all, capture_start, give_now};
use course::{drawn, is_road};
use drafting::Shape;
use focus::{HOME_HALF_HEIGHT, focus_point, menu_view};
use game_core::{commands::Command, grid::Cell};
use host::Live;
use menu::Menu;
use options::{Options, parse};
use palette::Palette;
use panel_data::home_nation;
use review::Review;
use scene::ViewParams;
use simulation::Simulation;
use std::{error::Error, process::ExitCode, time::Duration};
use winit::event_loop::{ControlFlow, EventLoop};

fn palette(no_assets: bool) -> Palette {
    if no_assets {
        Palette::empty()
    } else {
        Palette::placeholder()
    }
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
    // Captures and measurements do not depend on the player's choice.
    let recorded = options.capture.is_some() || options.profile;
    let stored = || lang::stored(&options.saves).filter(|_| !recorded);
    lang::set(options.lang.or_else(stored).unwrap_or_default());
    if options.forms || options.houses {
        let dir = options.capture.ok_or("--forms needs --capture DIR")?;
        let turned = [options.turn, options.tilt].map(f32::to_radians);
        return parade::run(
            &dir,
            options.size,
            turned,
            options.clocks[0],
            options.houses,
        );
    }
    if options.profile && options.pan {
        return profile::pan::run(options.size);
    }
    if options.profile && options.steady {
        let sky = options.skies.first().copied();
        return profile::steady::run(options.size, options.capture.as_deref(), sky);
    }
    if options.profile && options.buildings {
        return profile::buildings::run(options.size);
    }
    if options.profile {
        let sky = options.skies.first().copied();
        return profile::run(options.change, options.size, options.no_assets, sky);
    }
    if options.menu {
        return start_screen(options);
    }
    // Validate once so the live factory below cannot fail.
    Simulation::from_toml(&options.scenario, None)?;
    let live = if let Some(game) = &options.game {
        let made = game.make()?;
        Some(Live::open(&made.world, game.player(), options.seats))
    } else if options.live {
        let text = options.scenario.clone();
        Some(Live::with_ai(
            move || Simulation::from_toml(&text, None).expect("validated scenario"),
            options.change,
            options.seats,
        )?)
    } else {
        None
    };
    let snapshots = match &live {
        Some(live) => vec![live.snapshot()],
        None => host::run_review(
            Simulation::from_toml(&options.scenario, None)?,
            options.change,
            &options.holds,
        )?,
    };
    terrain::play_on(snapshots[0].relief());
    let (w, h) = options.size;
    let half_height = options.half_height.unwrap_or(HOME_HALF_HEIGHT);
    // What a town is founded for shows by itself, without a selection.
    let selected = options.focus.or_else(|| {
        let review = !snapshots[0].has_founding();
        Cell::new(100, 100).filter(|_| review)
    });
    let founded = options.found.or(options.site);
    let focus = selected.or(founded).unwrap_or_else(|| {
        let nation = home_nation(&snapshots[0], live.as_ref());
        menu::town(&snapshots[0], nation.expect("validated scenario"))
    });
    let mut camera = Camera::new(focus_point(focus), half_height, w, h);
    camera.orbit(options.turn.to_radians(), options.tilt.to_radians());
    let mut review = Review::new(snapshots, ViewParams::from_camera(&camera), selected);
    review.set_layer(options.layer);
    match options.capture {
        Some(dir) => {
            let mut live = live;
            if let Some(at) = options.found {
                let live = live.as_mut().ok_or("--found needs --live")?;
                let nation = live.player();
                live.submit(Command::FoundTown { nation, at })?;
                live.set_paused(true);
                if let Some((snapshot, _)) = live.nudge()? {
                    review.replace_current(snapshot);
                }
                live.set_paused(false);
                if review.snapshot().town_centre(nation) != Some(at) {
                    return Err("--found: no town can be there".into());
                }
            }
            if let Some(live) = live.as_mut().filter(|_| options.after > 0) {
                while live.snapshot().tick().get() < options.after && !live.finished() {
                    live.frame(Duration::from_millis(50))?;
                }
                review.replace_current(live.snapshot());
            }
            for order in &options.orders {
                let live = live.as_mut().ok_or("--order needs --live")?;
                let nation = live.player();
                let (tool, drawing, points) = order;
                // As many points as one road takes; the next begins at its end.
                let most = match drawing.shape {
                    _ if !is_road(*tool, drawing) => points.len(),
                    Shape::Curve | Shape::Grid => 3,
                    _ => 2,
                };
                let mut from = 0;
                while from + 1 < points.len() || from == 0 {
                    let to = (from + most).min(points.len());
                    let own = (*tool, *drawing, points[from..to].to_vec());
                    let plan = drawn(&review, nation, &own).ok_or("no such road")?;
                    give_now(&mut review, live, plan)?;
                    from = to.max(2) - 1;
                }
            }
            capture_all(
                review,
                live,
                camera,
                &Shots {
                    dir: &dir,
                    holds: &options.holds,
                    clocks: &options.clocks,
                    skies: &options.skies,
                },
                options.panel.then(|| {
                    let mut panel = ui::Panel::on(options.page);
                    panel.sky = options.sky_open;
                    panel
                }),
                (options.draw, options.site),
                options.no_assets,
            )
        }
        None => {
            let event_loop = EventLoop::new()?;
            event_loop.set_control_flow(ControlFlow::Wait);
            let mut app = App::new(review, camera, palette(options.no_assets), live, None);
            event_loop.run_app(&mut app)?;
            app.error.map_or(Ok(()), |e| Err(e.into()))
        }
    }
}

/// The game frame: the start screen over the chosen town, then a played term.
fn start_screen(options: Options) -> Result<(), Box<dyn Error>> {
    let mut menu = Menu::new(simulation::NEW_CITY_SCENARIO, options.saves)?;
    if let Some(game) = options.game {
        menu.plan_as(game)?;
    }
    let (town, half_height) = menu_view(&menu);
    let (w, h) = options.size;
    let half_height = options.half_height.unwrap_or(half_height);
    let mut camera = Camera::new(town, half_height, w, h);
    camera.orbit(options.turn.to_radians(), options.tilt.to_radians());
    let review = Review::new(
        vec![menu.opening().clone()],
        ViewParams::from_camera(&camera),
        None,
    );
    if let Some(dir) = options.capture {
        return capture_start(review, &menu, camera, &dir, options.no_assets);
    }
    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut app = App::new(review, camera, palette(options.no_assets), None, Some(menu));
    event_loop.run_app(&mut app)?;
    app.error.map_or(Ok(()), |e| Err(e.into()))
}
