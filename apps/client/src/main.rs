//! Phase 7 client: an in-process host, held review snapshots or a live paced session,
//! and a perspective view that orbits, tilts and moves smoothly.
#[cfg(test)]
mod acceptance;
mod bridgework;
mod buildings;
mod camera;
mod city;
mod companies;
mod crowd;
mod drafting;
mod flora;
mod format;
mod governor;
mod grounds;
mod host;
mod inspect;
mod land;
mod lang;
mod material_maps;
mod menu;
mod models;
mod overlaps;
mod pacer;
mod palette;
mod parade;
mod people;
mod plants;
mod png;
mod portraits;
mod profile;
mod render;
mod review;
mod roads;
mod saves;
mod scene;
mod settings;
mod shadows;
mod sky;
mod square;
mod terrain;
mod tools;
mod traffic;
mod ui;
mod vehicles;
mod warnings;
mod woods;
mod zones;

use camera::Camera;
use drafting::{Click, Draft, Order, Point};
use game_core::{
    NationId,
    commands::{Command, Zone},
    grid::{Cell, Density},
    road::RoadKind,
};
use host::{AiSeats, FeeChange, Live};
use lang::Lang;
use menu::Menu;
use palette::Palette;
use render::{Quality, Renderer};
use review::{Plan, Review};
use scene::ViewParams;
use simulation::{Simulation, Snapshot};
use sky::{Look, Place, Sky, Weather};
use std::{
    collections::HashSet,
    error::Error,
    path::PathBuf,
    process::ExitCode,
    sync::Arc,
    time::{Duration, Instant},
};
use tools::Tool;
use ui::{Painter, Ui};
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalSize, PhysicalSize},
    event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{Window, WindowId},
};

const USAGE: &str = "usage: client [--menu] [--saves DIR] [--lang en|th] \
[--scenario FILE | --riverside] [--permit-fee NATION AMOUNT] [--live [--spectate | --no-ai] | --hold T1,T2,..] \
[--found X Z | --site X Z] [--order TOOL POINTS].. [--draw TOOL POINTS] [--focus X Z] [--zoom METRES] [--turn DEGREES] [--tilt DEGREES] [--capture DIR [--clock S1,S2,..] [--sky HOUR:WEATHER,..] [--forms | --panel [--page NAME]]] [--land-value] [--size WxH] [--no-assets] [--profile [--buildings | --pan | --steady]]\n\
TOOL is lane, street, avenue or remove, with POINTS along the road such as 70.5,119:75,126. \
It is also a zone, low, medium, high, shops, offices, industry or clear, with two corners of the lots or one lot to fill from. \
--order gives the order at the start of a live capture, --draw shows it being drawn. \
--found founds the town there before that, --site points there while the player looks for a place.\n\
--sky takes a picture for each hour from 0 to 24 and weather: clear, cloudy, rain, storm, fog or snow. \
A profile keeps the first one. Without it the light is that of a late morning.\n\
Without a development flag the client opens the start screen.";
const HOME_HALF_HEIGHT: f32 = 28.0;
/// The dense riverside town, for review and the client profile.
const RIVERSIDE: &str = include_str!("../../../content/scenarios/riverside.toml");
/// Opening view of a played town.
const TOWN_HALF_HEIGHT: f32 = 135.0;
/// The land around a place where there may be a town.
const LAND_HALF_HEIGHT: f32 = 620.0;
/// Nation labels appear from the scale where trees give way to terrain shading.
const LABEL_METRES_PER_PIXEL: f32 = 2.5;
const DRAG_THRESHOLD: f32 = 4.0;
const CAPTURE_PIXELS_PER_POINT: f32 = 1.25;
/// The pointer this close to a window edge scrolls the view.
const EDGE_PIXELS: f32 = 6.0;
/// Radians per second for the rotate and tilt keys, and per pixel of drag.
const TURN_SPEED: f32 = 1.6;
const TILT_SPEED: f32 = 0.8;
const DRAG_TURN: f32 = 0.006;
const DRAG_TILT: f32 = 0.004;
/// Zoom keys scale the view by e^this per second.
const ZOOM_SPEED: f32 = 1.8;
const CONTROLS: &str = "WASD or arrows move | Q E rotate | PgUp PgDn tilt | + - or wheel zoom | \
drag left to pan, middle or right to rotate and tilt | click selects";

/// Keys held for continuous movement, matched by position so any layout works.
const MOVEMENT_KEYS: [KeyCode; 16] = [
    KeyCode::KeyW,
    KeyCode::KeyA,
    KeyCode::KeyS,
    KeyCode::KeyD,
    KeyCode::ArrowUp,
    KeyCode::ArrowLeft,
    KeyCode::ArrowDown,
    KeyCode::ArrowRight,
    KeyCode::KeyQ,
    KeyCode::KeyE,
    KeyCode::PageUp,
    KeyCode::PageDown,
    KeyCode::Equal,
    KeyCode::Minus,
    KeyCode::NumpadAdd,
    KeyCode::NumpadSubtract,
];

/// A tool and the points it is given, in metres: along a road, or two corners
/// of the lots that a zone takes.
type Course = (Tool, Vec<[f32; 2]>);

fn course(tool: &str, points: &str) -> Result<Course, Box<dyn Error>> {
    let tool = match tool {
        "lane" => Tool::Road(RoadKind::Lane),
        "street" => Tool::Road(RoadKind::Street),
        "avenue" => Tool::Road(RoadKind::Avenue),
        "remove" => Tool::RemoveRoad,
        "low" => Tool::Zone(Zone::Residential(Density::Low)),
        "medium" => Tool::Zone(Zone::Residential(Density::Medium)),
        "high" => Tool::Zone(Zone::Residential(Density::High)),
        "shops" => Tool::Zone(Zone::Commercial),
        "offices" => Tool::Zone(Zone::Offices),
        "industry" => Tool::Zone(Zone::Industrial),
        "clear" => Tool::Zone(Zone::Unzoned),
        _ => return Err(format!("no tool {tool}").into()),
    };
    let point = |text: &str| -> Result<[f32; 2], Box<dyn Error>> {
        let (x, z) = text.split_once(',').ok_or("a point must be X,Z")?;
        let middle = |v: &str| v.parse::<f32>().map(|v| (v + 0.5) * 16.0);
        Ok([middle(x)?, middle(z)?])
    };
    let points = points.split(':').map(point).collect::<Result<_, _>>()?;
    Ok((tool, points))
}

/// What such points make.
fn drawn(review: &Review, nation: NationId, (tool, points): &Course) -> Option<Plan> {
    if let Tool::Zone(zone) = *tool {
        let cells: Vec<Cell> = points
            .iter()
            .filter_map(|p| scene::cell_at(p[0], p[1]))
            .collect();
        let (first, last) = (*cells.first()?, *cells.last()?);
        let snapshot = review.snapshot();
        return Some(if cells.len() > 1 {
            zones::within(snapshot, nation, zone, first, last)
        } else {
            zones::along(snapshot, nation, zone, first)
        });
    }
    let mut draft = Draft::default();
    for &at in points {
        draft.click(Point::new(review.roads(), at)?);
    }
    let order = draft.order(*tool, nation, review.roads(), None)?;
    Some(Plan::Road(order))
}

struct Options {
    /// Scenario text. The policy fixture unless `--scenario` names a file.
    scenario: String,
    change: Option<FeeChange>,
    holds: Vec<u64>,
    live: bool,
    seats: AiSeats,
    /// None for the town, or the parcel of the fixture without one.
    focus: Option<Cell>,
    /// None for what suits what is shown.
    half_height: Option<f32>,
    /// Opening rotation and tilt of the camera in degrees.
    turn: f32,
    tilt: f32,
    capture: Option<PathBuf>,
    /// Seconds of ambient motion that captures show, one picture for each.
    clocks: Vec<f32>,
    /// Hours and weather of captures, one picture for each.
    skies: Vec<(f32, Weather)>,
    panel: bool,
    /// The page open in captures with the interface.
    page: Option<ui::Page>,
    /// The choice of hour and weather is open in them.
    sky_open: bool,
    /// Open with the land value map shown.
    land_value: bool,
    /// Roads that the player orders before a live capture, and one that shows
    /// as it is being drawn.
    orders: Vec<Course>,
    draw: Option<Course>,
    /// Where the player founds the town before a live capture, or only points.
    found: Option<Cell>,
    site: Option<Cell>,
    no_assets: bool,
    profile: bool,
    /// Profile cities of large buildings instead.
    buildings: bool,
    /// Profile a moving camera instead.
    pan: bool,
    /// Measure how much the picture blinks instead.
    steady: bool,
    /// Capture every form of large building instead of a town.
    forms: bool,
    size: (u32, u32),
    /// Open the start screen for the term scenario instead of a review or live session.
    menu: bool,
    saves: PathBuf,
    /// Overrides the stored choice.
    lang: Option<Lang>,
}

fn parse() -> Result<Options, Box<dyn Error>> {
    let mut options = Options {
        scenario: simulation::DEFAULT_SCENARIO.to_owned(),
        change: None,
        holds: vec![60, 100, 141],
        live: false,
        seats: AiSeats::Rivals,
        focus: None,
        half_height: None,
        turn: 0.0,
        tilt: 0.0,
        capture: None,
        clocks: vec![0.0],
        skies: Vec::new(),
        panel: false,
        page: None,
        sky_open: false,
        land_value: false,
        orders: Vec::new(),
        draw: None,
        found: None,
        site: None,
        no_assets: false,
        profile: false,
        buildings: false,
        pan: false,
        steady: false,
        forms: false,
        size: (1600, 900),
        menu: false,
        saves: PathBuf::from("saves"),
        lang: None,
    };
    // Flags that choose a development mode instead of the start screen.
    let mut development = false;
    let mut force_menu = false;
    let mut riverside = false;
    let mut args = std::env::args().skip(1);
    let mut next = |what: &str| {
        args.next()
            .ok_or_else(|| format!("missing {what}\n{USAGE}"))
    };
    while let Ok(arg) = next("option") {
        development |= matches!(
            arg.as_str(),
            "--permit-fee"
                | "--hold"
                | "--live"
                | "--spectate"
                | "--no-ai"
                | "--riverside"
                | "--scenario"
                | "--capture"
                | "--forms"
                | "--profile"
        );
        match arg.as_str() {
            "--menu" => force_menu = true,
            "--saves" => options.saves = next("save directory")?.into(),
            "--lang" => {
                let code = next("language")?;
                let lang = Lang::from_code(&code).ok_or_else(|| format!("no language {code}"))?;
                options.lang = Some(lang);
            }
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
            "--live" => options.live = true,
            "--spectate" => options.seats = AiSeats::All,
            "--no-ai" => options.seats = AiSeats::Off,
            "--riverside" => {
                riverside = true;
                options.scenario = RIVERSIDE.to_owned();
            }
            "--scenario" => {
                riverside = false;
                let path = next("scenario file")?;
                options.scenario =
                    std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?;
            }
            "--focus" => {
                let (x, z) = (next("focus X")?.parse()?, next("focus Z")?.parse()?);
                options.focus = Some(Cell::new(x, z).ok_or("focus cell outside map")?);
            }
            "--zoom" => {
                options.half_height = Some(next("half view height in metres")?.parse()?);
            }
            "--turn" => options.turn = next("rotation in degrees")?.parse()?,
            "--tilt" => options.tilt = next("tilt in degrees")?.parse()?,
            "--panel" => options.panel = true,
            "--page" => {
                let name = next("page name")?;
                options.sky_open = name == "sky";
                if !options.sky_open {
                    let page = ui::Page::named(&name);
                    options.page = Some(page.ok_or_else(|| format!("no page {name}"))?);
                }
            }
            "--land-value" => options.land_value = true,
            "--order" => {
                let order = course(&next("road")?, &next("points")?)?;
                options.orders.push(order);
            }
            "--found" | "--site" => {
                let (x, z) = (next("town X")?.parse()?, next("town Z")?.parse()?);
                let at = Cell::new(x, z).ok_or("town outside map")?;
                match arg.as_str() {
                    "--found" => options.found = Some(at),
                    _ => options.site = Some(at),
                }
            }
            "--draw" => options.draw = Some(course(&next("road")?, &next("points")?)?),
            "--no-assets" => options.no_assets = true,
            "--profile" => options.profile = true,
            "--buildings" => options.buildings = true,
            "--pan" => options.pan = true,
            "--steady" => options.steady = true,
            "--forms" => options.forms = true,
            "--capture" => options.capture = Some(next("capture directory")?.into()),
            "--clock" => {
                options.clocks = next("seconds of motion")?
                    .split(',')
                    .map(str::parse)
                    .collect::<Result<_, _>>()?;
            }
            "--sky" => {
                let one = |text: &str| {
                    let (hour, weather) = text.split_once(':')?;
                    let hour = hour.parse().ok().filter(|h| (0.0..=24.0).contains(h))?;
                    Some((hour, Weather::named(weather)?))
                };
                options.skies = next("hours and weather")?
                    .split(',')
                    .map(one)
                    .collect::<Option<_>>()
                    .ok_or("--sky needs hours and weather such as 7.5:clear,21:rain")?;
            }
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
    options.menu = force_menu || !development;
    if riverside && options.focus.is_none() {
        options.focus = Cell::new(77, 489);
    }
    if riverside {
        options.half_height.get_or_insert(62.0);
    } else if options.live {
        options.half_height.get_or_insert(TOWN_HALF_HEIGHT);
    }
    Ok(options)
}

fn focus_point(cell: Cell) -> camera::Vec3 {
    let (x, z) = cell.origin().centimetres();
    let half = game_core::grid::CELL_METRES as f32 / 2.0;
    terrain::point(x as f32 / 100.0 + half, z as f32 / 100.0 + half)
}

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
    if options.forms {
        let dir = options.capture.ok_or("--forms needs --capture DIR")?;
        let turned = [options.turn, options.tilt].map(f32::to_radians);
        return parade::run(&dir, options.size, turned, options.clocks[0]);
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
    let live = if options.live {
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
    review.set_land_value(options.land_value);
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
            for order in &options.orders {
                let live = live.as_mut().ok_or("--order needs --live")?;
                let nation = live.player();
                let plan = drawn(&review, nation, order).ok_or("no such road")?;
                if let Plan::Road(order) = &plan {
                    let outcome = order.plan(review.snapshot()).outcome;
                    outcome.map_err(|why| format!("--order: {}", governor::rejection_text(why)))?;
                }
                // Each order sees the ones before it.
                let command = plan.command(nation).ok_or("no lot beside a road there")?;
                live.submit(command)?;
                live.set_paused(true);
                if let Some((snapshot, _)) = live.nudge()? {
                    review.replace_current(snapshot);
                }
                live.set_paused(false);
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
    let menu = Menu::new(simulation::NEW_CITY_SCENARIO, options.saves)?;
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

/// Where the start screen looks, and from how far.
fn menu_view(menu: &Menu) -> (camera::Vec3, f32) {
    let nation = menu.chosen();
    let founded = menu.opening().town_centre(nation).is_some();
    let half_height = if founded {
        TOWN_HALF_HEIGHT
    } else {
        LAND_HALF_HEIGHT
    };
    (focus_point(menu.town(nation)), half_height)
}

fn menu_input(menu: &Menu) -> ui::MenuInput<'_> {
    ui::MenuInput {
        cards: menu.cards(),
        chosen: menu.chosen(),
        slots: menu.slots(),
        message: menu.message(),
    }
}

/// One offscreen frame of the start screen, written to `start.png`.
fn capture_start(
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
    let (mut ui, mut painter) = (
        Ui::default(),
        Painter::new(&device, render::CAPTURE_FORMAT, &portraits),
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
    renderer.set_look(Sky::evening(place).look(0.0));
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
struct Shots<'a> {
    dir: &'a std::path::Path,
    holds: &'a [u64],
    clocks: &'a [f32],
    /// None for the light of a late morning.
    skies: &'a [(f32, Weather)],
}

/// Same camera, selection, lighting and scale for every capture.
/// A live session is paced in 50 ms frames to each held tick. With a panel
/// the interface is drawn too.
fn capture_all(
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
        Painter::new(&device, render::CAPTURE_FORMAT, &portraits),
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
            let &[x, z] = course.1.last().expect("a course has a point");
            pointer = camera.project(terrain::point(x, z));
        }
        if let (Some(at), Some(live)) = (site, &live) {
            review.set_plan(Some(Plan::Town(live.player(), at)));
            pointer = camera.project(focus_point(at));
        }
        if let Some(picture) = review.picture() {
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
        let overlay_data = map_overlay(review.snapshot(), &camera, data.home);
        let place = Place::at(review.snapshot(), focus_cell(&camera));
        let held = |&(hour, weather): &(f32, Weather)| Some(Sky::held(place, hour, weather));
        let mut skies: Vec<Option<Sky>> = shots.skies.iter().map(held).collect();
        if skies.is_empty() {
            skies.push(None);
        }
        let moments = skies
            .iter()
            .flat_map(|sky| shots.clocks.iter().map(move |&seconds| (sky, seconds)));
        for (moment, (sky, seconds)) in moments.enumerate() {
            renderer.set_clocks(seconds, seconds);
            renderer.set_look(sky.as_ref().map_or_else(Look::studio, |s| s.look(seconds)));
            let input = data.input(
                &review,
                live.as_ref(),
                false,
                draw.as_ref().map(|d| d.0),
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

/// The land that the camera looks at.
fn focus_cell(camera: &Camera) -> Cell {
    let [x, _, z] = camera.focus();
    let edge = game_core::grid::WORLD_METRES as f32 - 1.0;
    scene::cell_at(x.clamp(0.0, edge), z.clamp(0.0, edge)).expect("on the map")
}

/// Summaries computed once per frame so the panel can borrow them.
struct PanelData {
    home: Option<NationId>,
    summary: Option<governor::NationSummary>,
    baseline: Option<governor::NationSummary>,
    report: Option<simulation::TermReport>,
}

/// Fewer movers than this in a year draw no arrow.
const FLOW_RESIDENTS: u32 = 10;

/// Each nation's name, score and rank over its town, and who moved between
/// them in the last year, at national scale only.
fn map_overlay(snapshot: &Snapshot, camera: &Camera, player: Option<NationId>) -> ui::MapOverlay {
    let mut overlay = ui::MapOverlay::default();
    if camera.metres_per_pixel() < LABEL_METRES_PER_PIXEL {
        return overlay;
    }
    let scores = snapshot.scores();
    let (w, h) = camera.viewport();
    // Window position of every town in view.
    let towns: Vec<_> = snapshot
        .nations()
        .iter()
        .map(|&id| {
            let town = snapshot.town_centre(id)?;
            let (x, y) = camera.project(focus_point(town));
            if x < camera.left_inset() || x > w as f32 || !(0.0..=h as f32).contains(&y) {
                return None;
            }
            Some([x, y])
        })
        .collect();
    for (i, &id) in snapshot.nations().iter().enumerate() {
        let Some(at) = towns[i] else {
            continue;
        };
        let player = Some(id) == player;
        overlay.labels.push(ui::MapLabel {
            at,
            nation: id,
            score: scores.map(|s| (simulation::points(s[i].index_ppm), s[i].rank)),
            player,
        });
        for (origin, residents) in snapshot.moved_in(id).into_iter().enumerate() {
            if residents >= FLOW_RESIDENTS
                && let Some(from) = towns[origin]
            {
                overlay.flows.push(ui::MapFlow {
                    from,
                    to: at,
                    residents,
                    origin: snapshot.nations()[origin],
                });
            }
        }
    }
    overlay
}

/// What the road being drawn would take, once it leaves its first cell.
fn sketch(review: &Review, pointer: (f32, f32)) -> Option<ui::Sketch> {
    let (order, plan) = review.planned_road()?;
    (order.path.length() > 1).then(|| ui::Sketch {
        at: pointer.into(),
        metres: order.metres(),
        bridge: plan.bridge_metres,
        cost_minor: plan.cost_minor,
        ticks: plan.ticks,
        refused: plan.outcome.err(),
    })
}

/// What a zone tool would paint, once it is on a lot or a drag is under way.
fn painted(review: &Review, pointer: (f32, f32)) -> Option<ui::Painted> {
    let Some(&Plan::Zone { zone, lots, frame }) = review.plan() else {
        return None;
    };
    (lots.is_some() || frame.is_some()).then(|| ui::Painted {
        at: pointer.into(),
        zone,
        lots: lots.map_or(0, |l| l.count()),
    })
}

/// Time stands still until the player's nation has a town.
fn wait_for_town(live: &mut Live) {
    if live.founding() {
        live.set_paused(true);
    }
}

/// The search for a place, while the player's nation has no town.
fn founding(review: &Review, live: &Live, pointer: (f32, f32)) -> Option<ui::Founding> {
    let snapshot = review.snapshot();
    let families = snapshot.settlers(live.player())?;
    if !live.founding() {
        return None;
    }
    let site = review.survey().map(|s| ui::Site {
        at: pointer.into(),
        open_ppm: s.open_ppm,
        water: s.water,
        refused: s.outcome.err(),
    });
    Some(ui::Founding { families, site })
}

/// The live player's nation, or the first nation in review mode.
fn home_nation(snapshot: &Snapshot, live: Option<&Live>) -> Option<NationId> {
    live.map(Live::player)
        .or_else(|| snapshot.nations().first().copied())
}

impl PanelData {
    fn new(snapshot: &Snapshot, live: Option<&Live>) -> Self {
        let home = home_nation(snapshot, live);
        let summary = home.and_then(|h| governor::summarize(snapshot, h));
        let baseline = home
            .zip(live.map(Live::baseline))
            .and_then(|(h, b)| governor::summarize(&b, h));
        let report = live
            .filter(|l| l.finished())
            .and_then(|_| simulation::TermReport::new(snapshot));
        Self {
            home,
            summary,
            baseline,
            report,
        }
    }

    /// `menu` is present for a game started from the start screen.
    #[allow(clippy::too_many_arguments)]
    fn input<'a>(
        &'a self,
        review: &'a Review,
        live: Option<&'a Live>,
        following: bool,
        tool: Option<Tool>,
        pointer: (f32, f32),
        debug: ui::DebugStats,
        menu: Option<&'a Menu>,
        sky: Option<sky::Report>,
        overlay: &'a ui::MapOverlay,
    ) -> ui::PanelInput<'a> {
        ui::PanelInput {
            debug,
            live: live.map(|l| ui::LiveState {
                paused: l.paused(),
                speed: l.speed(),
                following,
                baseline: self.baseline.as_ref(),
                requests: l.requests(),
                recent: &l.events()[l.events().len().saturating_sub(8)..],
                tool,
                sketch: sketch(review, pointer),
                painted: painted(review, pointer),
                founding: founding(review, l, pointer),
                zoning_costs: review.snapshot().zoning_costs(),
                land_value: review
                    .snapshot()
                    .land_value_rules()
                    .map(|r| (r, review.land_value())),
                works: review.snapshot().public_works_rules().map(|w| {
                    let s = review.snapshot();
                    let home = self.home.unwrap_or(s.nations()[0]);
                    (w, s.material_price(home))
                }),
                road_upkeep: review
                    .snapshot()
                    .budget_rules()
                    .map(|b| b.road_upkeep_minor),
            }),
            summary: self.summary.as_ref(),
            rules: review.snapshot().permit_rules(),
            lot: review.lot(),
            picture: review.picture(),
            report: self.report.as_ref(),
            slots: menu.map(Menu::slots),
            message: menu.and_then(Menu::message),
            sky,
            overlay,
        }
    }
}

struct Gfx {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    renderer: Renderer,
    ui: Ui,
    painter: Painter,
    /// The scene that the renderer holds.
    sent: Option<u64>,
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
        let painter = Painter::new(&device, config.format, &portraits);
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

    fn resize(&mut self, size: PhysicalSize<u32>) {
        self.config.width = size.width.max(1);
        self.config.height = size.height.max(1);
        self.surface.configure(&self.device, &self.config);
    }
}

/// A held button: where it went down, the last pointer position and
/// whether it has moved far enough to count as a drag instead of a click.
#[derive(Clone, Copy)]
struct Press {
    start: (f32, f32),
    last: (f32, f32),
    dragging: bool,
}

impl Press {
    fn new(at: (f32, f32)) -> Self {
        Self {
            start: at,
            last: at,
            dragging: false,
        }
    }

    fn to(self, now: (f32, f32)) -> Self {
        let far = (now.0 - self.start.0).hypot(now.1 - self.start.1);
        Self {
            last: now,
            dragging: self.dragging || far > DRAG_THRESHOLD,
            ..self
        }
    }
}

struct App {
    review: Review,
    camera: Camera,
    palette: Palette,
    gfx: Option<Gfx>,
    cursor: (f32, f32),
    press: Option<Press>,
    error: Option<String>,
    live: Option<Live>,
    /// Wall time of the previous live frame. Host pacing only.
    last_frame: Option<Instant>,
    /// Keep the selected parcel at the centre of the view.
    follow: bool,
    panel: ui::Panel,
    debug: ui::DebugStats,
    /// Wall time of the previous drawn frame, for the debug frame time.
    last_draw: Option<Instant>,
    /// Active map tool. A left drag then plans an area instead of panning.
    tool: Option<Tool>,
    /// The points of a road that is being drawn.
    draft: Draft,
    /// Present in the game frame. Without a live session the start screen shows.
    menu: Option<Menu>,
    /// Set by the Quit button; the event loop exits after the frame.
    quit: bool,
    /// Movement keys held down.
    held: HashSet<KeyCode>,
    /// A held middle or right button rotates and tilts.
    orbit: Option<Press>,
    /// Wall time of the previous camera step while the view moves.
    last_move: Option<Instant>,
    /// Edge scrolling needs the pointer over a focused window.
    pointer_inside: bool,
    focused: bool,
    /// Presentation seconds of people and traffic. They run on the start
    /// screen and in unpaused play.
    clock: f32,
    /// Those of wind and water, which run whenever a frame is drawn, and the
    /// wall time that both last advanced.
    weather: f32,
    sky: Sky,
    last_clock: Option<Instant>,
}

impl App {
    fn new(
        review: Review,
        camera: Camera,
        palette: Palette,
        mut live: Option<Live>,
        menu: Option<Menu>,
    ) -> Self {
        if let Some(live) = &mut live {
            wait_for_town(live);
        }
        let place = Place::at(review.snapshot(), focus_cell(&camera));
        let sky = match menu {
            Some(_) => Sky::evening(place),
            None => Sky::new(place),
        };
        Self {
            review,
            camera,
            palette,
            gfx: None,
            cursor: (0.0, 0.0),
            press: None,
            error: None,
            live,
            last_frame: None,
            follow: false,
            panel: ui::Panel::default(),
            debug: ui::DebugStats::default(),
            last_draw: None,
            tool: None,
            draft: Draft::default(),
            menu,
            quit: false,
            held: HashSet::new(),
            orbit: None,
            last_move: None,
            pointer_inside: false,
            focused: true,
            clock: 0.0,
            weather: 0.0,
            sky,
            last_clock: None,
        }
    }

    /// Whether anything in the picture moves by itself. A review of held
    /// snapshots stays still.
    fn ambient(&self) -> bool {
        self.live.is_some() || self.menu.is_some()
    }

    /// Traffic and people stop with the game. Wind and water go on.
    fn bustling(&self) -> bool {
        self.live.as_ref().is_none_or(|live| !live.paused())
    }

    fn advance_clock(&mut self) {
        let now = Instant::now();
        if self.ambient() {
            let seconds = self
                .last_clock
                .map_or(0.0, |t| (now - t).as_secs_f32().min(0.1));
            self.weather = (self.weather + seconds) % 3600.0;
            // The hour goes as fast as the game, and stands still on the start
            // screen.
            let mut pace = 0.0;
            if self.bustling() {
                self.clock = (self.clock + seconds) % 3600.0;
                pace = self.live.as_ref().map_or(0.0, |live| live.speed() as f32);
            }
            let place = Place::at(self.review.snapshot(), focus_cell(&self.camera));
            self.sky.advance(place, seconds, pace);
            self.last_clock = Some(now);
        } else {
            self.last_clock = None;
        }
        if let Some(gfx) = &mut self.gfx {
            gfx.renderer.set_clocks(self.clock, self.weather);
            gfx.renderer.set_look(self.sky.look(self.weather));
        }
    }

    fn holding(&self, keys: &[KeyCode]) -> f32 {
        f32::from(u8::from(keys.iter().any(|k| self.held.contains(k))))
    }

    /// Edge scrolling as forward and right, outside the interface.
    fn edge(&self) -> (f32, f32) {
        let (w, h) = self.camera.viewport();
        let (x, y) = self.cursor;
        let inset = self.camera.left_inset();
        if !self.focused
            || !self.pointer_inside
            || self.press.is_some()
            || self.orbit.is_some()
            || x < inset
            || self.gfx.as_ref().is_some_and(|g| g.ui.covers_pointer())
        {
            return (0.0, 0.0);
        }
        let near = |v: f32| f32::from(u8::from(v < EDGE_PIXELS));
        let forward = near(y) - near(h as f32 - 1.0 - y);
        let right = near(w as f32 - 1.0 - x) - if inset < 1.0 { near(x) } else { 0.0 };
        (forward, right)
    }

    /// Apply held keys and edge scrolling, then ease the camera. Keeps
    /// requesting frames while the view moves.
    fn move_camera(&mut self) {
        let now = Instant::now();
        let seconds = self
            .last_move
            .map_or(0.0, |t| (now - t).as_secs_f32())
            .min(0.1);
        let (edge_forward, edge_right) = self.edge();
        let forward = self.holding(&[KeyCode::KeyW, KeyCode::ArrowUp])
            - self.holding(&[KeyCode::KeyS, KeyCode::ArrowDown])
            + edge_forward;
        let right = self.holding(&[KeyCode::KeyD, KeyCode::ArrowRight])
            - self.holding(&[KeyCode::KeyA, KeyCode::ArrowLeft])
            + edge_right;
        let turn = self.holding(&[KeyCode::KeyQ]) - self.holding(&[KeyCode::KeyE]);
        let tilt = self.holding(&[KeyCode::PageDown]) - self.holding(&[KeyCode::PageUp]);
        let zoom = self.holding(&[KeyCode::Minus, KeyCode::NumpadSubtract])
            - self.holding(&[KeyCode::Equal, KeyCode::NumpadAdd]);
        let input = [forward, right, turn, tilt, zoom].iter().any(|v| *v != 0.0);
        if forward != 0.0 || right != 0.0 {
            self.follow = false;
        }
        if input {
            self.camera.drive(
                forward.clamp(-1.0, 1.0),
                right.clamp(-1.0, 1.0),
                turn * TURN_SPEED,
                tilt * TILT_SPEED,
                seconds,
            );
            if zoom != 0.0 {
                let (w, h) = self.camera.viewport();
                let x = (self.camera.left_inset() + w as f32) * 0.5;
                self.camera
                    .zoom_at(x, h as f32 * 0.5, (zoom * ZOOM_SPEED * seconds).exp());
            }
        }
        let moving = self.camera.animate(seconds);
        if input || moving {
            let pickables = &self.review.scene().pickables;
            self.camera.clear_of(|x, z| scene::roof_at(pickables, x, z));
            self.last_move = Some(now);
            self.refresh(false, false);
            if self.tool.is_some_and(Tool::is_road) || self.founding() {
                self.show_plan();
            }
        } else {
            self.last_move = None;
        }
    }
    /// `scene` is true when the snapshot or selection changed. Camera moves
    /// rebuild only when the visible chunks, detail or outline width change.
    fn changed(&mut self, scene: bool) {
        self.refresh(scene, scene);
    }

    /// `announce` prints the inspection line. Live ticks refresh silently.
    fn refresh(&mut self, scene: bool, announce: bool) {
        if self.follow
            && let Some(cell) = self.review.selected()
        {
            self.camera.look_at(focus_point(cell));
        }
        // Zones show while the player plans with a map tool.
        let tinted = self.review.set_zones(self.tool.is_some());
        let rebuilt = self.review.set_view(ViewParams::from_camera(&self.camera)) || tinted;
        let Some(gfx) = &mut self.gfx else { return };
        if scene || rebuilt {
            if gfx.sent != Some(self.review.revision()) {
                gfx.sent = Some(self.review.revision());
                if let Some(picture) = self.review.picture() {
                    gfx.renderer.portray(&gfx.device, &gfx.queue, picture);
                }
                gfx.renderer
                    .upload(&gfx.device, &gfx.queue, self.review.scene(), &self.palette);
            }
            let text = self.review.describe().unwrap_or_else(|| {
                format!(
                    "Tick {} | no selection",
                    self.review.snapshot().tick().get()
                )
            });
            if announce {
                println!("{text}");
            }
            let params = self.review.params();
            let mode = match &self.live {
                None if self.menu.is_some() => "start screen".to_string(),
                Some(live) if live.paused() => "paused".to_string(),
                Some(_) if self.follow => "live, following".to_string(),
                Some(_) => "live".to_string(),
                None => format!("snapshot {}/{}", self.review.index() + 1, self.review.len()),
            };
            gfx.window.set_title(&format!(
                "Statecraft 2000 — {mode} | {} chunks, {} boxes, {:?} detail | {text}",
                params.chunks.len(),
                self.review.scene().instances.len(),
                params.detail,
            ));
        }
        gfx.window.request_redraw();
    }

    /// Advance the live session by the wall time since the previous frame.
    fn step_live(&mut self) -> Result<(), String> {
        let Some(live) = &mut self.live else {
            return Ok(());
        };
        let now = Instant::now();
        let elapsed = self
            .last_frame
            .map_or(Duration::ZERO, |previous| now - previous);
        self.last_frame = Some(now);
        if let Some((snapshot, first)) = live.frame(elapsed)? {
            self.advanced(snapshot, first);
        }
        Ok(())
    }

    /// The live session went on, with new events from `first`.
    fn advanced(&mut self, snapshot: Snapshot, first: usize) {
        let events = self.live.as_ref().map_or(&[][..], Live::events);
        for event in &events[first..] {
            println!(
                "[Tick {:04}] nation {} {:?}",
                event.tick.get(),
                event.nation.get(),
                event.fact
            );
        }
        self.review.replace_current(snapshot);
        self.refresh(true, false);
    }

    /// The player looks for a place to found a town. Time waits for it.
    fn founding(&self) -> bool {
        self.live.as_ref().is_some_and(Live::founding)
    }

    /// Found the town where the pointer is, fly down to it and let time run.
    fn found(&mut self) {
        let Some(&Plan::Town(nation, at)) = self.review.plan() else {
            return;
        };
        let refused = self.review.survey().and_then(|s| s.outcome.err());
        if let Some(reason) = refused {
            self.panel
                .refuse(&Command::FoundTown { nation, at }, reason);
            return;
        }
        self.submit_plan(|nation| Some(Command::FoundTown { nation, at }));
        if self.founding() {
            return;
        }
        self.show_plan();
        // The streets lie there already. Homes come next.
        self.panel.section = tools::Section::Zones;
        self.camera.fly_home(focus_point(at), TOWN_HALF_HEIGHT);
        if let Some(live) = &mut self.live {
            live.set_paused(false);
        }
        self.last_frame = None;
        self.changed(true);
    }

    fn toggle_pause(&mut self) {
        if self.founding() {
            self.panel.menu = false;
            self.changed(false);
            return;
        }
        let Some(live) = &mut self.live else { return };
        let paused = !live.paused();
        live.set_paused(paused);
        self.panel.menu &= paused;
        // A resumed session measures from the next frame, not from the pause.
        self.last_frame = None;
        println!("{}", if paused { "Paused" } else { "Resumed" });
        self.changed(true);
    }

    /// Pacing changes only how many steps run. A speed also resumes.
    fn set_speed(&mut self, speed: u32) {
        if self.founding() {
            return;
        }
        let Some(live) = &mut self.live else { return };
        live.set_speed(speed);
        self.panel.menu = false;
        if live.paused() {
            live.set_paused(false);
            self.last_frame = None;
        }
        println!("Speed {}×", live.speed());
        self.changed(false);
    }

    /// Pause and open the game menu, in a game from the start screen.
    fn open_menu(&mut self) {
        let Some(live) = self.live.as_ref().filter(|_| self.menu.is_some()) else {
            return;
        };
        // The term report offers the same choices.
        if live.finished() {
            return;
        }
        if !live.paused() {
            self.toggle_pause();
        }
        self.panel.menu = true;
        self.changed(false);
    }

    /// Start playing `live`, opening on its player's town.
    fn begin(&mut self, mut live: Live) {
        if self.menu.is_some() {
            let town = focus_point(menu::town(&live.snapshot(), live.player()));
            let half_height = if live.founding() {
                LAND_HALF_HEIGHT
            } else {
                TOWN_HALF_HEIGHT
            };
            self.camera.go_home(town, half_height);
        }
        wait_for_town(&mut live);
        println!(
            "Playing nation {} from {}",
            live.player().get(),
            game_core::calendar::Date::of(live.snapshot().tick())
        );
        self.review.replace_current(live.snapshot());
        self.review.select(None);
        self.take(None);
        self.live = Some(live);
        self.sky = Sky::new(Place::at(self.review.snapshot(), focus_cell(&self.camera)));
        self.panel.restart();
        self.last_frame = None;
        self.follow = false;
        self.changed(true);
    }

    /// Leave the played term for the start screen. Unsaved progress is dropped.
    fn main_menu(&mut self) {
        let Some(menu) = &mut self.menu else { return };
        menu.refresh();
        let (town, half_height) = menu_view(menu);
        self.review.replace_current(menu.opening().clone());
        self.camera.go_home(town, half_height);
        self.review.select(None);
        self.take(None);
        self.live = None;
        let place = Place::at(self.review.snapshot(), focus_cell(&self.camera));
        self.sky = Sky::evening(place);
        self.panel.restart();
        self.follow = false;
        self.changed(true);
    }

    fn save(&mut self, slot: usize) {
        let (Some(menu), Some(live)) = (&mut self.menu, &self.live) else {
            return;
        };
        match menu.save(live, slot) {
            Ok(()) => println!("Saved slot {slot}"),
            Err(e) => eprintln!("client: {e}"),
        }
        self.changed(false);
    }

    /// Follow the selected parcel, or the home nation's newest project.
    fn toggle_land_value(&mut self) {
        if self.review.snapshot().land_value_rules().is_some() {
            let on = !self.review.land_value();
            self.review.set_land_value(on);
            self.changed(true);
        }
    }

    fn toggle_follow(&mut self) {
        if self.follow {
            self.follow = false;
        } else {
            if self.review.selected().is_none() {
                let snapshot = self.review.snapshot();
                let site = home_nation(snapshot, self.live.as_ref())
                    .and_then(|home| snapshot.nation(home))
                    .and_then(|n| n.projects.last())
                    .map(|p| p.cell);
                self.review.select(site);
            }
            self.follow = self.review.selected().is_some();
        }
        self.changed(true);
    }

    /// Draw the scene, then the interface on top. Returns the player's intents.
    fn draw(&mut self) -> Vec<ui::Action> {
        let Self {
            gfx,
            review,
            live,
            panel,
            follow,
            camera,
            debug,
            last_draw,
            tool,
            cursor,
            menu,
            sky,
            ..
        } = self;
        let Some(gfx) = gfx else { return Vec::new() };
        let frame = match gfx.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f)
            | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                gfx.surface.configure(&gfx.device, &gfx.config);
                gfx.window.request_redraw();
                return Vec::new();
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Vec::new();
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                eprintln!("client: surface validation error");
                return Vec::new();
            }
        };
        let view = frame.texture.create_view(&Default::default());
        gfx.renderer.render(&gfx.device, &gfx.queue, &view, camera);

        let data = PanelData::new(review.snapshot(), live.as_ref());
        let start = menu.as_ref().filter(|_| live.is_none()).map(menu_input);
        let now = Instant::now();
        let mut seconds = 0.0;
        if let Some(previous) = last_draw.replace(now) {
            seconds = (now - previous).as_secs_f32();
            let ms = seconds * 1000.0;
            debug.frame_ms = if debug.frame_ms == 0.0 {
                ms
            } else {
                debug.frame_ms * 0.9 + ms * 0.1
            };
        }
        debug.instances = gfx.renderer.instances();
        debug.chunks = review.params().chunks.len();
        debug.far_detail = review.params().detail == scene::Detail::Far;
        debug.gpu_bytes = gfx.renderer.gpu_bytes();
        let overlay_data = map_overlay(review.snapshot(), camera, data.home);
        let input = data.input(
            review,
            live.as_ref(),
            *follow,
            *tool,
            *cursor,
            *debug,
            menu.as_ref(),
            Some(sky.report()),
            &overlay_data,
        );
        let size = [gfx.config.width, gfx.config.height];
        let scale = gfx.window.scale_factor() as f32;
        gfx.ui.begin(size, scale, seconds);
        let actions = match &start {
            Some(start) => ui::start_screen(&mut gfx.ui, start),
            None => panel.show(&mut gfx.ui, &input),
        };
        let moving = gfx.ui.end();
        let draws = gfx
            .painter
            .paint(&gfx.device, &gfx.queue, &frame.texture, &mut gfx.ui);
        gfx.window.pre_present_notify();
        gfx.queue.present(frame);
        debug.draw_calls = gfx.renderer.draw_calls(camera) + draws;
        // The start screen covers the left of the map. The town stays centred
        // in the rest.
        let cover = start.map_or(0.0, |_| ui::start_cover(size, scale, gfx.ui.size()));
        let shifted = (cover - camera.left_inset()).abs() > 0.5;
        if shifted {
            camera.set_left_inset(cover);
        }
        if moving || shifted {
            gfx.window.request_redraw();
        }
        actions
    }

    fn apply(&mut self, actions: Vec<ui::Action>) {
        for action in actions {
            match action {
                ui::Action::TogglePause => self.toggle_pause(),
                ui::Action::SubmitTax(tax, rate_ppm) => {
                    self.submit_governor(|nation| Command::SetTaxRate {
                        nation,
                        tax,
                        rate_ppm,
                    })
                }
                ui::Action::SubmitGrant(grant_minor) => {
                    self.submit_governor(|nation| Command::SetRelocationGrant {
                        nation,
                        grant_minor,
                    })
                }
                ui::Action::Borrow(amount_minor) => {
                    self.submit_governor(|nation| Command::Borrow {
                        nation,
                        amount_minor,
                    })
                }
                ui::Action::Repay(amount_minor) => self.submit_governor(|nation| Command::Repay {
                    nation,
                    amount_minor,
                }),
                ui::Action::SetTool(tool) => {
                    self.take(tool);
                    self.changed(false);
                }
                ui::Action::ToggleFollow => self.toggle_follow(),
                ui::Action::ToggleLandValue => self.toggle_land_value(),
                ui::Action::SetSpeed(speed) => self.set_speed(speed),
                ui::Action::Save(slot) => self.save(slot),
                ui::Action::Choose(nation) => {
                    let Some(menu) = &mut self.menu else { continue };
                    menu.choose(nation);
                    let (town, half_height) = menu_view(menu);
                    self.camera.go_home(town, half_height);
                    self.changed(false);
                }
                ui::Action::NewGame => {
                    let Some(menu) = &mut self.menu else { continue };
                    let live = menu.new_game();
                    self.begin(live);
                }
                ui::Action::Load(slot) => {
                    let Some(menu) = &mut self.menu else { continue };
                    match menu.load(slot) {
                        Some(live) => self.begin(live),
                        None => {
                            eprintln!("client: {}", menu.fault().unwrap_or("load failed"));
                            self.changed(false);
                        }
                    }
                }
                ui::Action::SetSky(wish) => {
                    self.sky.wish(wish);
                    self.changed(false);
                }
                ui::Action::ShowSite => {
                    let snapshot = self.review.snapshot();
                    let player = self.live.as_ref().map(Live::player);
                    let Some(at) = player.and_then(|p| snapshot.promising_site(p)) else {
                        continue;
                    };
                    self.camera
                        .fly_home(focus_point(at), LAND_HALF_HEIGHT / 2.0);
                    self.changed(false);
                }
                ui::Action::Deselect => {
                    self.follow = false;
                    self.review.select(None);
                    self.changed(true);
                }
                ui::Action::Speak(lang) => {
                    let Some(menu) = &self.menu else { continue };
                    if let Err(e) = menu.speak(lang) {
                        eprintln!("client: the language was not stored: {e}");
                    }
                    self.changed(false);
                }
                ui::Action::Resize(size) => {
                    if let Some(gfx) = &mut self.gfx {
                        gfx.ui.set_size(size);
                    }
                    let Some(menu) = &self.menu else { continue };
                    if let Err(e) = menu.resize(size) {
                        eprintln!("client: the size was not stored: {e}");
                    }
                    self.changed(false);
                }
                ui::Action::OpenMenu => self.open_menu(),
                ui::Action::MainMenu => self.main_menu(),
                ui::Action::Quit => self.quit = true,
                ui::Action::SubmitFee(fee_minor) => {
                    let Some(live) = &mut self.live else { continue };
                    let nation = live.player();
                    match live.submit_fee(FeeChange { nation, fee_minor }) {
                        Ok(status) => println!("Fee request {fee_minor}: {status:?}"),
                        Err(e) => eprintln!("client: {e}"),
                    }
                    self.changed(false);
                }
            }
        }
    }

    /// What a tool that is not for roads would do: along a drag that `press`
    /// began, or else on the lot that is seen under the pointer.
    fn placed(&self, tool: Tool, press: Option<Press>) -> Option<Plan> {
        let nation = self.live.as_ref()?.player();
        let snapshot = self.review.snapshot();
        let ground = |(x, y)| {
            let [x, _, z] = self.camera.ground_point(x, y)?;
            Some((x, z))
        };
        if let (Tool::Zone(zone), Some(press)) = (tool, press.filter(|p| p.dragging)) {
            let square = |at| ground(at).and_then(|(x, z)| scene::cell_at(x, z));
            let (from, to) = (square(press.start)?, square(self.cursor)?);
            return Some(zones::within(snapshot, nation, zone, from, to));
        }
        // Over the interface there is nothing to point at.
        if press.is_none() && !self.over_map() {
            return None;
        }
        let (x, z) = ground(self.cursor)?;
        let at = self.review.roads().cell_at(x, z)?;
        match tool {
            Tool::Zone(zone) => Some(zones::along(snapshot, nation, zone, at)),
            Tool::Service(service) => Some(Plan::Site(service, at)),
            Tool::Road(_) | Tool::RemoveRoad => None,
        }
    }

    /// The pointer is on the map, not on the interface.
    fn over_map(&self) -> bool {
        let covered = self.gfx.as_ref().is_some_and(|g| g.ui.covers_pointer());
        self.pointer_inside && !covered
    }

    /// Take up a map tool, or put it away. A road that is being drawn may
    /// still change its width.
    fn take(&mut self, tool: Option<Tool>) {
        let tool = tool.filter(|_| !self.founding());
        let road = |t: Option<Tool>| matches!(t, Some(Tool::Road(_)));
        if !road(self.tool) || !road(tool) {
            self.draft.clear();
        }
        self.tool = tool;
        self.show_plan();
    }

    /// Where a road would go through at a window position.
    fn point(&self, (x, y): (f32, f32)) -> Option<Point> {
        let [x, _, z] = self.camera.ground_point(x, y)?;
        Point::new(self.review.roads(), [x, z])
    }

    /// The pointer, unless the interface lies under it.
    fn pointer(&self) -> Option<Point> {
        self.over_map().then(|| self.point(self.cursor)).flatten()
    }

    /// The road from the points so far to the pointer, or along a drag.
    fn order(&self, tool: Tool, press: Option<Press>) -> Option<Order> {
        let mut draft = self.draft.clone();
        if draft.is_empty()
            && let Some(press) = press.filter(|p| p.dragging)
        {
            draft.click(self.point(press.start)?);
        }
        let nation = self.live.as_ref()?.player();
        draft.order(tool, nation, self.review.roads(), self.pointer())
    }

    /// Show on the map what the tool in hand would do.
    fn show_plan(&mut self) {
        let plan = match self.tool {
            None => self.town_site(),
            Some(tool) if tool.is_road() => {
                let order = self.order(tool, self.press);
                // Longer than one order may be. What fitted last stays.
                if order.is_none() && !self.draft.is_empty() {
                    return;
                }
                order.map(Plan::Road)
            }
            Some(tool) => self.placed(tool, self.press),
        };
        if self.review.set_plan(plan) {
            self.refresh(true, false);
        }
    }

    /// The town that a click would found here, while there is none.
    fn town_site(&self) -> Option<Plan> {
        if !self.founding() || !self.over_map() {
            return None;
        }
        let (x, y) = self.cursor;
        let [x, _, z] = self.camera.ground_point(x, y)?;
        let nation = self.live.as_ref()?.player();
        Some(Plan::Town(nation, scene::cell_at(x, z)?))
    }

    /// The left button came up with a road tool in hand: the end of a drag, or
    /// one more point.
    fn draw_road(&mut self, tool: Tool, press: Press) {
        let (Some(point), Some(order)) = (self.pointer(), self.order(tool, Some(press))) else {
            return;
        };
        if self.draft.is_empty() && press.dragging {
            self.give(order);
            return;
        }
        let before = self.draft.clone();
        if self.draft.click(point) == Click::Done {
            self.draft.clear();
            // Something is in the way: the player may go on from there.
            if !self.give(order) && before.len() > 1 {
                self.draft = before;
            }
        }
    }

    /// Order the road, unless the simulation would refuse it now. Then say why.
    fn give(&mut self, order: Order) -> bool {
        let command = order.command();
        match order.plan(self.review.snapshot()).outcome {
            Ok(()) => {
                self.submit_plan(|_| Some(command));
                true
            }
            Err(reason) => {
                self.panel.refuse(&command, reason);
                false
            }
        }
    }

    /// Finish the road at its last point.
    fn finish_road(&mut self) {
        let Some(tool) = self.tool.filter(|_| self.draft.len() > 1) else {
            return;
        };
        let Some(nation) = self.live.as_ref().map(Live::player) else {
            return;
        };
        let roads = self.review.roads();
        if let Some(order) = self.draft.order(tool, nation, roads, None)
            && self.give(order)
        {
            self.draft.clear();
        }
    }

    /// Submit an order on the map. It shows at once, even while paused.
    fn submit_plan(&mut self, make: impl FnOnce(NationId) -> Option<Command>) {
        let Some(command) = self.live.as_ref().and_then(|l| make(l.player())) else {
            return;
        };
        self.submit_governor(|_| command);
        match self.live.as_mut().map(Live::nudge) {
            Some(Ok(Some((snapshot, first)))) => self.advanced(snapshot, first),
            Some(Err(e)) => eprintln!("client: {e}"),
            _ => {}
        }
    }

    /// Submit a command for the player's nation and report the admission.
    fn submit_governor(&mut self, make: impl FnOnce(NationId) -> Command) {
        let Some(live) = &mut self.live else { return };
        let command = make(live.player());
        match live.submit(command) {
            Ok(status) => println!("{command:?}: {status:?}"),
            Err(e) => eprintln!("client: {e}"),
        }
    }

    fn moved(&mut self, now: (f32, f32)) {
        self.cursor = now;
        self.pointer_inside = true;
        if let Some(press) = self.orbit {
            let (last, press) = (press.last, press.to(now));
            self.orbit = Some(press);
            if press.dragging {
                self.follow = false;
                self.camera
                    .orbit(-(now.0 - last.0) * DRAG_TURN, (now.1 - last.1) * DRAG_TILT);
                self.changed(false);
            }
        } else if self.edge() != (0.0, 0.0) && self.last_move.is_none() {
            self.changed(false);
        }
        let last = self.press.map(|p| p.last);
        self.press = self.press.map(|p| p.to(now));
        if self.tool.is_some() {
            self.show_plan();
        } else if let (Some(press), Some(last)) = (self.press, last)
            && press.dragging
        {
            self.follow = false;
            self.camera.pan(last, now);
            self.changed(false);
        }
        if self.founding() {
            self.show_plan();
        }
    }

    /// The left button came up: a tool does its work, or a click selects.
    fn left_up(&mut self) {
        let press = self.press.take();
        if let (Some(press), Some(tool)) = (press, self.tool) {
            if tool.is_road() {
                self.draw_road(tool, press);
            } else if let Some(plan) = self.placed(tool, Some(press)) {
                self.submit_plan(|nation| plan.command(nation));
            }
            self.show_plan();
            self.refresh(true, false);
        } else if press.is_some_and(|p| !p.dragging) && self.founding() {
            self.show_plan();
            self.found();
        } else if press.is_some_and(|p| !p.dragging) {
            let (x, y) = self.cursor;
            let ray = self.camera.ray(x, y);
            let ground = self.camera.ground_point(x, y);
            let cell = scene::pick(self.review.scene(), self.review.roads(), &ray, ground);
            self.review.select(cell);
            self.changed(true);
        }
    }

    /// A right click that turned nothing takes back a point, then the tool.
    fn right_up(&mut self) {
        let clicked = self.orbit.take().is_some_and(|p| !p.dragging);
        if !clicked || self.tool.is_none() {
            return;
        }
        if self.draft.is_empty() {
            self.take(None);
        } else {
            self.draft.undo();
            self.show_plan();
        }
        self.changed(false);
    }

    fn key(&mut self, key: KeyCode) {
        let digit = [
            KeyCode::Digit1,
            KeyCode::Digit2,
            KeyCode::Digit3,
            KeyCode::Digit4,
            KeyCode::Digit5,
            KeyCode::Digit6,
            KeyCode::Digit7,
            KeyCode::Digit8,
            KeyCode::Digit9,
        ]
        .iter()
        .position(|&k| k == key);
        if let Some(n) = digit {
            if self.live.is_some() {
                // 1, 2 and 3 choose 1×, 2× and 4×.
                if let Some(&speed) = pacer::SPEEDS.get(n) {
                    self.set_speed(speed);
                }
            } else if self.review.show(n) {
                self.changed(true);
            }
            return;
        }
        match key {
            KeyCode::BracketLeft => {
                if self.review.index() > 0 && self.review.show(self.review.index() - 1) {
                    self.changed(true);
                }
            }
            KeyCode::BracketRight => {
                if self.review.show(self.review.index() + 1) {
                    self.changed(true);
                }
            }
            KeyCode::KeyR | KeyCode::Home => {
                self.follow = false;
                self.camera.reset();
                self.changed(false);
            }
            KeyCode::F3 => {
                self.panel.show_debug = !self.panel.show_debug;
                self.changed(false);
            }
            KeyCode::KeyH => {
                self.panel.hidden = !self.panel.hidden;
                self.take(None);
                self.changed(true);
            }
            KeyCode::Space => self.toggle_pause(),
            KeyCode::KeyF => self.toggle_follow(),
            KeyCode::KeyV => self.toggle_land_value(),
            KeyCode::KeyB => {
                // A tool in hand keeps the tray open, so it goes too.
                self.panel.folded = !self.panel.folded || self.tool.is_some();
                self.take(None);
                self.changed(false);
            }
            KeyCode::KeyM => {
                self.follow = false;
                self.camera.overview();
                self.changed(false);
            }
            KeyCode::Enter | KeyCode::NumpadEnter => {
                self.finish_road();
                self.show_plan();
                self.changed(false);
            }
            KeyCode::Backspace => {
                self.draft.undo();
                self.show_plan();
            }
            KeyCode::Escape if self.panel.menu => self.toggle_pause(),
            KeyCode::Escape if !self.draft.is_empty() => {
                self.draft.clear();
                self.show_plan();
            }
            KeyCode::Escape if std::mem::take(&mut self.panel.sky) => self.changed(false),
            KeyCode::Escape if self.panel.page.take().is_some() => self.changed(false),
            KeyCode::Escape
                if self.menu.is_some()
                    && self.tool.is_none()
                    && self.review.selected().is_none() =>
            {
                self.open_menu();
            }
            KeyCode::Escape => {
                self.follow = false;
                self.take(None);
                self.review.select(None);
                self.changed(true);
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
            Ok(mut gfx) => {
                let own = self.menu.as_ref().map(Menu::size);
                gfx.ui.set_size(own.unwrap_or_default());
                let size = gfx.window.inner_size();
                self.camera.resize(size.width, size.height);
                self.gfx = Some(gfx);
                self.review.look_ahead();
                let mode = if self.menu.is_some() {
                    "Start screen picks a nation | in play Space pauses, Esc opens the game menu, \
                     1 2 3 set 1× 2× 4× | F follows the site"
                        .to_string()
                } else if self.live.is_some() {
                    "Space pauses | 1 2 3 set 1× 2× 4× | F follows the site | Tools along the bottom"
                        .to_string()
                } else {
                    format!("1-{} or [ ] switch snapshot", self.review.len())
                };
                println!(
                    "Controls: {CONTROLS} | {mode} | R resets | M shows the map | \
                     H hides the interface | F3 stats | Esc clears selection"
                );
                self.changed(true);
            }
            Err(e) => {
                self.error = Some(format!("cannot open a GPU window: {e}"));
                event_loop.exit();
            }
        }
    }

    /// A running live session and the start screen redraw continuously,
    /// paced by vsync.
    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if self.ambient()
            && let Some(gfx) = &self.gfx
        {
            gfx.window.request_redraw();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        // Releases always count, so a key never sticks behind the interface.
        if let WindowEvent::KeyboardInput {
            event:
                KeyEvent {
                    physical_key: PhysicalKey::Code(code),
                    state: ElementState::Released,
                    ..
                },
            ..
        } = event
        {
            self.held.remove(&code);
        }
        if let Some(gfx) = &mut self.gfx {
            let taken = gfx.ui.event(&event);
            if matches!(
                event,
                WindowEvent::CursorMoved { .. }
                    | WindowEvent::CursorLeft { .. }
                    | WindowEvent::MouseInput { .. }
                    | WindowEvent::MouseWheel { .. }
                    | WindowEvent::KeyboardInput { .. }
            ) {
                gfx.window.request_redraw();
            }
            // The pointer position is always followed, for zooming and edges.
            if taken && !matches!(event, WindowEvent::CursorMoved { .. }) {
                return;
            }
        }
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(gfx) = &mut self.gfx {
                    gfx.resize(size);
                }
                self.camera.resize(size.width, size.height);
                self.changed(false);
            }
            WindowEvent::Focused(focused) => {
                self.focused = focused;
                if !focused {
                    self.held.clear();
                    self.orbit = None;
                }
            }
            WindowEvent::CursorEntered { .. } => self.pointer_inside = true,
            WindowEvent::CursorLeft { .. } => {
                self.pointer_inside = false;
                self.show_plan();
            }
            WindowEvent::RedrawRequested => {
                self.move_camera();
                self.advance_clock();
                if let Err(e) = self.step_live() {
                    self.error = Some(e);
                    event_loop.exit();
                    return;
                }
                let actions = self.draw();
                self.apply(actions);
                if self.quit {
                    event_loop.exit();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.moved((position.x as f32, position.y as f32));
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let pressed = state == ElementState::Pressed;
                match button {
                    MouseButton::Left if pressed => self.press = Some(Press::new(self.cursor)),
                    MouseButton::Left => self.left_up(),
                    MouseButton::Middle | MouseButton::Right if pressed => {
                        self.orbit = Some(Press::new(self.cursor));
                    }
                    MouseButton::Middle => self.orbit = None,
                    MouseButton::Right => self.right_up(),
                    _ => {}
                }
            }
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
                        physical_key: PhysicalKey::Code(code),
                        state: ElementState::Pressed,
                        repeat,
                        ..
                    },
                ..
            } => {
                if MOVEMENT_KEYS.contains(&code) {
                    self.held.insert(code);
                    self.changed(false);
                } else if !repeat {
                    self.key(code);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::{
        commands::Rejection,
        grid::CellUse,
        road::RoadKind::{Avenue, Street},
    };
    use host::Status;

    /// A term on the grid town without a window, looking at its southern edge.
    fn app() -> App {
        app_on(simulation::GRID_SCENARIO, (74, 122), 150.0, AiSeats::Off)
    }

    fn app_on(scenario: &str, (x, z): (u32, u32), half_height: f32, seats: AiSeats) -> App {
        let make = || Simulation::from_toml(scenario, None).unwrap();
        let live = Live::with_ai(make, None, seats).unwrap();
        let focus = focus_point(Cell::new(x, z).unwrap());
        let mut camera = Camera::new(focus, half_height, 1600, 900);
        camera.settle();
        let params = ViewParams::from_camera(&camera);
        let review = Review::new(vec![live.snapshot()], params, None);
        App::new(review, camera, Palette::empty(), Some(live), None)
    }

    impl App {
        fn hover(&mut self, x: u32, z: u32) {
            let at = self.camera.project(focus_point(Cell::new(x, z).unwrap()));
            self.moved(at);
        }

        fn click(&mut self, x: u32, z: u32) {
            self.hover(x, z);
            self.press = Some(Press::new(self.cursor));
            self.left_up();
        }

        fn use_at(&self, x: u32, z: u32) -> CellUse {
            let live = self.live.as_ref().unwrap();
            live.snapshot().land_use().at(Cell::new(x, z).unwrap())
        }

        fn statuses(&self) -> Vec<Status> {
            let requests = self.live.as_ref().unwrap().requests();
            requests.iter().map(|r| r.status).collect()
        }
    }

    #[test]
    fn time_waits_until_the_player_founds_a_town_with_a_click() {
        let new_city = |seats| {
            let scenario = simulation::NEW_CITY_SCENARIO;
            app_on(scenario, (82, 96), LAND_HALF_HEIGHT, seats)
        };
        let paused = |app: &App| app.live.as_ref().unwrap().paused();
        let mut app = new_city(AiSeats::Off);
        assert!(app.founding() && paused(&app));
        app.key(KeyCode::Space);
        app.set_speed(4);
        assert!(paused(&app), "nothing starts it before there is a town");
        app.take(Some(Tool::Road(Street)));
        assert_eq!(app.tool, None, "there is nothing to build on yet");
        // A place that is too narrow says so and orders nothing.
        let nation = app.live.as_ref().unwrap().player();
        let cramped = |app: &App, z: &u32| {
            let at = Cell::new(82, *z).unwrap();
            let survey = app.review.snapshot().survey(nation, at).unwrap();
            survey.outcome == Err(Rejection::Cramped)
        };
        let shore = (40..96).rev().find(|z| cramped(&app, z)).unwrap();
        app.click(82, shore);
        assert_eq!(app.statuses(), []);
        assert!(app.founding());
        // The town shows where it would be before the click.
        app.hover(82, 96);
        let at = Cell::new(82, 96).unwrap();
        assert_eq!(app.review.plan(), Some(&Plan::Town(nation, at)));
        let shown = |app: &App| {
            let site = |i: &&scene::Instance| {
                matches!(i.key, scene::VisualKey::TownSite { fits: true, .. })
            };
            app.review.scene().instances.iter().filter(site).count()
        };
        assert_eq!(shown(&app), 25 + 4 * 5, "the square and its streets");
        app.click(82, 96);
        assert_eq!(shown(&app), 0);
        assert_eq!(app.statuses(), [Status::Applied]);
        assert_eq!(app.use_at(82, 96), CellUse::Square);
        assert_eq!(app.panel.section, tools::Section::Zones);
        assert!(!app.founding() && !paused(&app));
        // The camera flies down to it, and time answers to the player.
        for _ in 0..400 {
            app.camera.animate(0.02);
        }
        assert_eq!(focus_cell(&app.camera), at);
        app.key(KeyCode::Space);
        assert!(paused(&app));
        // Who only watches waits for nobody.
        let app = new_city(AiSeats::All);
        assert!(!app.founding() && !paused(&app));
    }

    #[test]
    fn roads_are_drawn_with_the_mouse() {
        let mut app = app();
        // Paused, an order still shows at once.
        app.live.as_mut().unwrap().set_paused(true);
        app.take(Some(Tool::Road(Street)));
        app.hover(71, 119);
        assert!(app.review.planned_road().is_none(), "no point is given yet");
        assert!(
            !app.review.scene().plan.is_empty(),
            "it shows where it starts"
        );
        // A drag is one straight road.
        app.press = Some(Press::new(app.cursor));
        app.hover(71, 125);
        app.hover(71, 128);
        assert!(
            app.review.planned_road().is_some(),
            "a drag shows its price"
        );
        app.left_up();
        assert_eq!(app.use_at(71, 128), CellUse::RoadWorks(Street));
        assert!(app.draft.is_empty());
        // Clicks go on from there, and a right click takes one back.
        app.click(71, 128);
        app.click(76, 128);
        app.click(60, 140);
        app.orbit = Some(Press::new(app.cursor));
        app.right_up();
        app.hover(79, 126);
        let (order, plan) = app.review.planned_road().expect("a road to answer for");
        assert_eq!(plan.outcome, Ok(()));
        assert!(order.metres() > 100);
        // Another width keeps the points.
        app.take(Some(Tool::Road(Avenue)));
        app.click(79, 126);
        app.click(79, 126);
        assert_eq!(app.use_at(79, 126), CellUse::RoadWorks(Avenue));
        assert_eq!(app.statuses(), [Status::Applied; 2]);
        assert!(app.review.planned_road().is_none());
        // A right click with nothing drawn puts the tool away.
        app.orbit = Some(Press::new(app.cursor));
        app.right_up();
        assert_eq!(app.tool, None);
        assert!(app.review.scene().plan.is_empty());
    }

    #[test]
    fn zones_are_painted_on_the_lots_beside_a_road() {
        let mut app = app();
        app.live.as_mut().unwrap().set_paused(true);
        let zoned = |app: &App, x| app.use_at(x, 120) == CellUse::Offices;
        // The last street of the town runs along z = 119. Its southern side
        // lies open but for what the pointer finds there.
        app.take(Some(Tool::Zone(Zone::Offices)));
        app.hover(75, 124);
        let nothing = |app: &App| {
            let plan = app.review.plan();
            plan.is_some_and(|p| matches!(p, Plan::Zone { lots: None, .. }))
        };
        assert!(nothing(&app), "no road there");
        app.click(75, 124);
        assert_eq!(app.statuses(), []);
        // A drag takes the lots inside it, and no others.
        app.hover(74, 122);
        app.press = Some(Press::new(app.cursor));
        app.hover(77, 118);
        app.left_up();
        assert_eq!(app.statuses(), [Status::Applied]);
        let own: Vec<bool> = (72..80).map(|x| zoned(&app, x)).collect();
        assert_eq!(own, [false, false, true, true, true, true, false, false]);
        assert_ne!(app.use_at(75, 121), CellUse::Offices, "no road beside it");
        // A click goes on along the road from there, but not over them.
        app.take(Some(Tool::Zone(Zone::Industrial)));
        app.click(78, 120);
        assert_eq!(app.use_at(79, 120), CellUse::Industrial);
        assert!(zoned(&app, 77));
        // The same again changes nothing and asks for nothing.
        app.click(78, 120);
        assert_eq!(app.statuses().len(), 2);
        app.take(Some(Tool::Zone(Zone::Unzoned)));
        app.click(77, 120);
        assert_eq!(app.use_at(74, 120), CellUse::Unzoned);
    }

    #[test]
    fn b_closes_the_tray_with_the_tool_in_it_and_opens_it_again() {
        let mut app = app();
        app.take(Some(Tool::Zone(Zone::Commercial)));
        app.key(KeyCode::KeyB);
        assert!(app.panel.folded && app.tool.is_none());
        // A tool in hand shows the tray, so the key closes it again.
        app.take(Some(Tool::Zone(Zone::Commercial)));
        app.key(KeyCode::KeyB);
        assert!(app.panel.folded && app.tool.is_none());
        app.key(KeyCode::KeyB);
        assert!(!app.panel.folded);
    }

    #[test]
    fn a_road_that_cannot_be_is_not_ordered_and_can_be_mended() {
        let mut app = app();
        app.take(Some(Tool::Road(Street)));
        app.click(71, 130);
        app.click(75, 130);
        app.click(75, 130);
        assert_eq!(app.statuses(), []);
        assert_eq!(app.draft.len(), 2, "the points stay");
        let (_, plan) = app.review.planned_road().unwrap();
        assert_eq!(plan.outcome, Err(Rejection::NotConnected));
        app.key(KeyCode::Escape);
        assert!(app.draft.is_empty() && app.tool.is_some());
        // Enter builds it once it can be.
        app.click(71, 119);
        app.click(71, 124);
        app.click(75, 126);
        app.key(KeyCode::Enter);
        assert_eq!(app.statuses().len(), 1);
        assert!(app.draft.is_empty());
    }
}
