//! Pictures without a window, for reviews and tests of how the game looks.
use crate::{
    camera::Camera,
    course::{self, Course, drawn},
    focus::{focus_cell, focus_point},
    governor,
    host::Live,
    menu::Menu,
    palette,
    panel_data::{PanelData, brush_rim, home_nation, map_overlay, menu_input, pictures},
    png,
    render::{self, Quality, Renderer},
    review::{Plan, Review},
    scene::{self, ViewParams},
    sky::{Place, Sky, Weather},
    terrain,
    ui::{self, Painter, Ui},
};
use game_core::{commands::Command, grid::Cell};
use std::{error::Error, time::Duration};

const CAPTURE_PIXELS_PER_POINT: f32 = 1.25;

/// One offscreen frame of the start screen, written to `start.png`.
pub fn capture_start(
    mut review: Review,
    menu: &Menu,
    mut camera: Camera,
    dir: &std::path::Path,
    no_assets: bool,
) -> Result<(), Box<dyn Error>> {
    let (adapter, device, queue) = render::headless_device()?;
    let mut renderer = Renderer::new(
        &device,
        &queue,
        render::CAPTURE_FORMAT,
        Quality::of(&adapter),
    );
    let portraits = renderer.portraits(&device, &queue);
    if let Some(made) = menu.made() {
        renderer.show_map(&queue, &made.picture);
    }
    let (mut ui, mut painter) = (
        Ui::default(),
        Painter::new(&device, &queue, render::CAPTURE_FORMAT, &portraits),
    );
    std::fs::create_dir_all(dir)?;
    let (w, h) = camera.viewport();
    camera.set_left_inset(ui::start_cover(
        [w, h],
        CAPTURE_PIXELS_PER_POINT,
        ui::Size::default(),
    ));
    review.set_view(ViewParams::from_camera(&camera));
    let place = Place::at(review.snapshot(), focus_cell(&camera));
    renderer.set_sky(Some(&Sky::evening(place)), 0.0);
    renderer.upload(&device, &queue, review.scene(), &palette(no_assets));
    let input = menu_input(menu);
    let pixels = render::capture(&device, &queue, &mut renderer, &camera, |target| {
        ui.still([w, h], CAPTURE_PIXELS_PER_POINT, |ui| {
            ui::start_screen(ui, &input)
        });
        painter.paint(&device, &queue, target, &mut ui);
    })?;
    let path = dir.join("start.png");
    std::fs::write(&path, png::encode_rgba(w, h, &pixels))?;
    println!("{}", path.display());
    Ok(())
}

/// Which pictures a capture takes, and where it puts them.
pub struct Shots<'a> {
    pub dir: &'a std::path::Path,
    pub holds: &'a [u64],
    pub clocks: &'a [f32],
    /// None for the light of a late morning.
    pub skies: &'a [(f32, Weather)],
}

/// Same camera, selection, lighting and scale for every capture.
/// A live session is paced in 50 ms frames to each held tick. With a panel
/// the interface is drawn too.
pub fn capture_all(
    mut review: Review,
    mut live: Option<Live>,
    mut camera: Camera,
    shots: &Shots<'_>,
    mut panel: Option<ui::Panel>,
    (draw, site): (Option<Course>, Option<Cell>),
    no_assets: bool,
) -> Result<(), Box<dyn Error>> {
    // Captures never ease: they draw where the camera is heading.
    camera.settle();
    review.set_view(ViewParams::from_camera(&camera));
    let pickables = review.scene().pickables.clone();
    camera.clear_of(|x, z| scene::roof_at(&pickables, x, z));
    review.set_view(ViewParams::from_camera(&camera));
    let (adapter, device, queue) = render::headless_device()?;
    let mut renderer = Renderer::new(
        &device,
        &queue,
        render::CAPTURE_FORMAT,
        Quality::of(&adapter),
    );
    let portraits = renderer.portraits(&device, &queue);
    let (mut ui, mut painter) = (
        Ui::default(),
        Painter::new(&device, &queue, render::CAPTURE_FORMAT, &portraits),
    );
    let palette = palette(no_assets);
    std::fs::create_dir_all(shots.dir)?;
    let (w, h) = camera.viewport();
    let mut holds = shots.holds.to_vec();
    holds.sort_unstable();
    holds.dedup();
    // Held snapshot index in review mode, or the tick to pace to in live mode.
    let targets: Vec<(usize, u64)> = if live.is_some() {
        holds.iter().map(|&tick| (0, tick)).collect()
    } else {
        (0..review.len()).map(|i| (i, 0)).collect()
    };
    for (index, tick) in targets {
        if let Some(live) = &mut live {
            // A hold past the end of the term captures the final report.
            while live.snapshot().tick().get() < tick && !live.finished() {
                live.frame(Duration::from_millis(50))?;
            }
            review.replace_current(live.snapshot());
        } else {
            review.show(index);
        }
        let mut pointer = (0.0, 0.0);
        if let Some(course) = &draw
            && let Some(nation) = home_nation(review.snapshot(), live.as_ref())
        {
            review.set_zones(true);
            review.set_plan(drawn(&review, nation, course));
            let &[x, z] = course.2.last().expect("a course has a point");
            pointer = camera.project(terrain::point(x, z));
        }
        if let (Some(at), Some(live)) = (site, &live) {
            review.set_plan(Some(Plan::Town(live.player(), at)));
            pointer = camera.project(focus_point(at));
        }
        for picture in pictures(&review, live.as_ref().map(Live::player)) {
            renderer.portray(&device, &queue, picture);
        }
        renderer.upload(&device, &queue, review.scene(), &palette);
        let data = PanelData::new(review.snapshot(), live.as_ref());
        let debug = ui::DebugStats {
            frame_ms: 0.0,
            // The interface's own draw is known only after painting.
            draw_calls: renderer.draw_calls(&camera),
            instances: renderer.instances(),
            chunks: review.params().chunks.len(),
            far_detail: review.params().detail == scene::Detail::Far,
            gpu_bytes: renderer.gpu_bytes(),
        };
        let (tool, drawing, brush) = match &draw {
            Some((tool, drawing, points)) => (Some(*tool), *drawing, course::brush(points)),
            None => Default::default(),
        };
        let overlay_data = ui::MapOverlay {
            brush: brush_rim(&camera, (tool, brush), pointer),
            ..map_overlay(&review, &camera, data.home)
        };
        let place = Place::at(review.snapshot(), focus_cell(&camera));
        let held = |&(hour, weather): &(f32, Weather)| Some(Sky::held(place, hour, weather));
        let mut skies: Vec<Option<Sky>> = shots.skies.iter().map(held).collect();
        if skies.is_empty() {
            skies.push(None);
        }
        let moments = skies
            .iter()
            .flat_map(|sky| shots.clocks.iter().map(move |&seconds| (sky, seconds)));
        let mut film = None;
        for (moment, (sky, seconds)) in moments.enumerate() {
            renderer.set_clocks(seconds, seconds);
            renderer.set_sky(sky.as_ref(), seconds);
            // Clocks that follow each other closely make a film.
            if !film.is_some_and(|last: f32| (0.0..=2.0).contains(&(seconds - last))) {
                renderer.cut();
            }
            film = (skies.len() == 1).then_some(seconds);
            let input = data.input(
                &review,
                live.as_ref(),
                false,
                (tool, drawing, brush),
                pointer,
                debug,
                None,
                sky.as_ref().map(Sky::report),
                &overlay_data,
            );
            let pixels = render::capture(&device, &queue, &mut renderer, &camera, |target| {
                if let Some(panel) = &mut panel {
                    ui.still([w, h], CAPTURE_PIXELS_PER_POINT, |ui| {
                        panel.show(ui, &input)
                    });
                    painter.paint(&device, &queue, target, &mut ui);
                }
            })?;
            let tick = review.snapshot().tick().get();
            let moment = if shots.clocks.len() * skies.len() > 1 {
                format!("-{moment:03}")
            } else {
                String::new()
            };
            let path = shots.dir.join(format!("tick-{tick:04}{moment}.png"));
            std::fs::write(&path, png::encode_rgba(w, h, &pixels))?;
            println!("{}", path.display());
        }
        if let Some(text) = review.describe() {
            println!("  {text}");
        }
    }
    Ok(())
}

/// Give an order before a live capture. The next one sees what it did.
pub fn give_now(review: &mut Review, live: &mut Live, plan: Plan) -> Result<(), Box<dyn Error>> {
    let nation = live.player();
    if let Plan::Road(order) = &plan
        && let Some(why) = order.answer(review.snapshot()).refused
    {
        return Err(format!("--order: {}", governor::rejection_text(why)).into());
    }
    let commands = plan.clone().commands(nation, review.snapshot());
    if commands.is_empty() {
        return Err("no square beside a road there".into());
    }
    live.set_paused(true);
    let mut now = |commands: Vec<Command>| -> Result<(), Box<dyn Error>> {
        for command in commands {
            live.submit(command)?;
        }
        if let Some((snapshot, _)) = live.nudge()? {
            review.replace_current(snapshot);
        }
        Ok(())
    };
    now(commands)?;
    if let Plan::Road(order) = &plan
        && let Some(last) = order.afterwards(&live.snapshot())
    {
        live.submit(last)?;
        if let Some((snapshot, _)) = live.nudge()? {
            review.replace_current(snapshot);
        }
    }
    live.set_paused(false);
    Ok(())
}
