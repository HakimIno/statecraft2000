//! Phase 7 client: an in-process host, held review snapshots or a live paced session,
//! and a perspective view that orbits, tilts and moves smoothly.
#[cfg(test)]
mod acceptance;
mod atlas;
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
mod harbour;
mod host;
mod inspect;
mod land;
mod lang;
mod material_maps;
mod menu;
mod models;
mod newgame;
mod overlaps;
mod pacer;
mod palette;
mod parade;
mod parks;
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
mod terrain;
mod tools;
mod traffic;
mod ui;
mod vehicles;
mod warnings;
mod woods;
mod yard;
mod zones;

use atlas::MapLayer;
use camera::Camera;
use drafting::{Aimed, Click, Draft, Drawing, Order, Shape};
use game_core::{
    NationId,
    commands::{Command, Zone},
    grid::{Cell, Density},
    road::RoadKind,
};
use host::{AiSeats, FeeChange, Live};
use lang::Lang;
use menu::Menu;
use newgame::NewGame;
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
use tools::{Brush, Tool};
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
[--scenario FILE | --riverside | --game GAME] [--permit-fee NATION AMOUNT] [--live [--spectate | --no-ai] | --hold T1,T2,..] \
[--found X Z | --site X Z] [--order TOOL POINTS].. [--draw TOOL POINTS] [--focus X Z] [--zoom METRES] [--turn DEGREES] [--tilt DEGREES] [--capture DIR [--clock S1,S2,..] [--sky HOUR:WEATHER,..] [--forms | --panel [--page NAME]]] [--layer NAME] [--size WxH] [--no-assets] [--profile [--buildings | --pan | --steady]]\n\
TOOL is a kind of road such as street, oneway or parkavenue, or remove, with POINTS along the road such as 70.5,119:75,126. \
/SHAPE after it draws in another way: straight, curve, chain, grid, round or replace. @LEVEL raises the road by so many metres. \
It is also a zone, low, medium, high, mixed, shops, offices, industry, park or clear, with one square to fill from, two corners of a frame or more points of a stroke. \
--order gives the order at the start of a live capture, --draw shows it being drawn. \
--found founds the town there before that, --site points there while the player looks for a place.\n\
--game sets up a new game and makes its map, such as islands:plenty:you-fishing,ai,off,ai-mines:42: \
the map is continent, islands, inland, peninsulas or drawn, what it holds is balanced, uneven, scarce or plenty, \
then who sits in each country, you, ai or off, with mines, farms, fishing or woods after a dash, and the number of the map. \
With --menu a capture shows the page of the new game, or else use it with --live.\n\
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
/// Degrees from the way out to sea to the eye over a town that was just founded.
const BEHIND_TOWN: f32 = 245.0;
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

/// A tool, how roads are drawn and the points that it is given, in metres:
/// clicks for a road, or two corners of the lots that a zone takes.
type Course = (Tool, Drawing, Vec<[f32; 2]>);

/// Clicks of a player who draws road upon road.
fn is_road(tool: Tool, drawing: &Drawing) -> bool {
    matches!(tool, Tool::Road(_)) && drawing.shape != Shape::Replace
}

fn course(tool: &str, points: &str) -> Result<Course, Box<dyn Error>> {
    let (tool, level) = tool.split_once('@').unwrap_or((tool, "0"));
    let (tool, shape) = tool.split_once('/').unwrap_or((tool, "straight"));
    let drawing = Drawing {
        shape: match shape {
            "straight" => Shape::Straight,
            "curve" => Shape::Curve,
            "chain" => Shape::Chain,
            "grid" => Shape::Grid,
            "round" => Shape::Round,
            "replace" => Shape::Replace,
            _ => return Err(format!("no way to draw {shape}").into()),
        },
        level: level.parse()?,
        // The points say exactly where it goes.
        snap: false,
    };
    let kind = |k: &RoadKind| format!("{k:?}").eq_ignore_ascii_case(tool);
    let road = RoadKind::ALL.into_iter().find(kind);
    let tool = match tool {
        _ if road.is_some() => Tool::Road(road.unwrap_or_default()),
        "remove" => Tool::Bulldoze,
        "low" => Tool::Zone(Zone::Residential(Density::Low)),
        "medium" => Tool::Zone(Zone::Residential(Density::Medium)),
        "high" => Tool::Zone(Zone::Residential(Density::High)),
        "mixed" => Tool::Zone(Zone::Mixed),
        "park" => Tool::Zone(Zone::Park),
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
    Ok((tool, drawing, points))
}

/// What lies at a point of the ground for a tool that follows roads.
fn aimed(review: &Review, draft: &Draft, tool: Tool, drawing: &Drawing, at: [f32; 2]) -> Aimed {
    let roads = review.roads();
    let net = review.snapshot().land_use().net();
    Aimed {
        spot: draft.aim(net, at, tool, drawing),
        over: roads.road_at(at[0], at[1]),
        lot: roads.cell_at(at[0], at[1]),
    }
}

/// What such points make when the last one is still under the pointer.
fn drawn(review: &Review, nation: NationId, (tool, drawing, points): &Course) -> Option<Plan> {
    if let Tool::Zone(zone) = *tool {
        let snapshot = review.snapshot();
        return Some(match points[..] {
            [at] => zones::along(snapshot, nation, zone, at),
            [from, to] => zones::within(snapshot, nation, zone, from, to),
            _ => zones::stroke(snapshot, nation, zone, points),
        });
    }
    let mut draft = Draft::default();
    let (&last, first) = points.split_last()?;
    for &at in first {
        let there = aimed(review, &draft, *tool, drawing, at);
        if is_road(*tool, drawing) {
            draft.click(there.spot, drawing.shape);
        } else {
            draft.sweep(there.over);
        }
    }
    let there = aimed(review, &draft, *tool, drawing, last);
    let order = draft.order(*tool, nation, review.snapshot(), drawing, Some(there))?;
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
    /// What the map is coloured for at the start.
    layer: Option<MapLayer>,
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
    /// A new game instead of a scenario.
    game: Option<NewGame>,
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
        layer: None,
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
        game: None,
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
            "--game" => {
                let text = next("game")?;
                let game = NewGame::parse(&text).ok_or_else(|| format!("no game {text}"))?;
                options.game = Some(game);
            }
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
            "--layer" => {
                let name = next("map layer")?;
                let layer = MapLayer::named(&name);
                options.layer = Some(layer.ok_or_else(|| format!("no map layer {name}"))?);
            }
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

/// A number for a map. Only the player's choice depends on the hour: the game
/// keeps the number.
fn any_seed() -> u64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let nanos = now.map_or(0, |d| d.as_nanos() as u64);
    (nanos / 1000).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 40
}

fn menu_input(menu: &Menu) -> ui::MenuInput<'_> {
    ui::MenuInput {
        setup: menu.game().map(|game| ui::SetupInput {
            game,
            progress: menu.progress(),
            eager: menu.eager(),
            facts: menu.made().map(|m| &m.facts[..]),
            failed: menu.no_map().is_some(),
        }),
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
    if let Some(made) = menu.made() {
        renderer.show_map(&queue, &made.picture);
    }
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
            let &[x, z] = course.2.last().expect("a course has a point");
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
        let overlay_data = map_overlay(&review, &camera, data.home);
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
                draw.as_ref().map_or(
                    (None, Drawing::default(), Brush::default()),
                    |(tool, drawing, points)| {
                        let brush = Brush::ALL[usize::from(points.len() > 2)];
                        (Some(*tool), *drawing, brush)
                    },
                ),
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

/// Each nation's name, score and rank over its town or its land, and who moved
/// between them in the last year, at national scale only.
fn map_overlay(review: &Review, camera: &Camera, player: Option<NationId>) -> ui::MapOverlay {
    let snapshot = review.snapshot();
    let mut overlay = ui::MapOverlay::default();
    if camera.metres_per_pixel() < LABEL_METRES_PER_PIXEL {
        return overlay;
    }
    let scores = snapshot.scores();
    let (w, h) = camera.viewport();
    // Window position of a place in view.
    let shown = |place: camera::Vec3| {
        let (x, y) = camera.project(place);
        let inside = (camera.left_inset()..=w as f32).contains(&x);
        (inside && (0.0..=h as f32).contains(&y)).then_some([x, y])
    };
    let towns: Vec<_> = (snapshot.nations().iter())
        .map(|&id| shown(focus_point(snapshot.town_centre(id)?)))
        .collect();
    for (i, &id) in snapshot.nations().iter().enumerate() {
        // A country without a town goes by its name in the middle of its land.
        let land = || {
            let [x, z] = review.atlas().countries()[i].middle;
            shown(terrain::point(x, z))
        };
        let founded = snapshot.town_centre(id).is_some();
        let Some(at) = towns[i].or_else(|| land().filter(|_| !founded)) else {
            continue;
        };
        let player = Some(id) == player;
        overlay.labels.push(ui::MapLabel {
            at,
            nation: id,
            score: (scores.as_ref()).map(|s| (simulation::points(s[i].index_ppm), s[i].rank)),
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

/// Give an order before a live capture. The next one sees what it did.
fn give_now(review: &mut Review, live: &mut Live, plan: Plan) -> Result<(), Box<dyn Error>> {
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

/// What the road being drawn would take, once it has begun.
fn sketch(review: &Review, pointer: (f32, f32)) -> Option<ui::Sketch> {
    let (order, answer) = review.planned_road()?;
    Some(ui::Sketch {
        at: pointer.into(),
        metres: answer.metres,
        angle: order.angle,
        bridge: answer.bridge,
        cost_minor: answer.cost_minor,
        homes: answer.homes,
        jobs: answer.jobs,
        refused: answer.refused,
    })
}

/// What a zone tool would paint, once it is on a square or a drag is under way.
fn painted(review: &Review, pointer: (f32, f32)) -> Option<ui::Painted> {
    let Some(Plan::Zone {
        zone,
        squares,
        frame,
    }) = review.plan()
    else {
        return None;
    };
    (!squares.is_empty() || frame.is_some()).then(|| ui::Painted {
        at: pointer.into(),
        zone: *zone,
        squares: squares.len() as u32,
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
        (tool, drawing, brush): (Option<Tool>, Drawing, Brush),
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
                drawing,
                brush,
                sketch: sketch(review, pointer),
                painted: painted(review, pointer),
                founding: founding(review, l, pointer),
                zoning_costs: review.snapshot().zoning_costs(),
                map: Some(ui::ShownMap {
                    atlas: review.atlas(),
                    layer: review.layer(),
                    land_value: review.snapshot().land_value_rules(),
                }),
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
    /// How roads are drawn, and the points of one that is.
    drawing: Drawing,
    brush: Brush,
    /// Where the pointer went while it paints zones square by square.
    stroke: Vec<[f32; 2]>,
    draft: Draft,
    /// A ring that was ordered. The roads inside it go once it is there, unless
    /// that takes longer than until this tick.
    ring: Option<(Order, u64)>,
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
            drawing: Drawing::default(),
            brush: Brush::default(),
            stroke: Vec::new(),
            draft: Draft::default(),
            ring: None,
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
        self.clear_ring();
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
        self.submit_plan(vec![Command::FoundTown { nation, at }]);
        if self.founding() {
            return;
        }
        self.show_plan();
        // One road leaves the harbour. The player takes it further.
        self.panel.section = tools::Section::Roads;
        self.camera.fly_home(focus_point(at), TOWN_HALF_HEIGHT);
        // Over the land, with the ships behind the town.
        if let Some(town) = self
            .review
            .snapshot()
            .nation(nation)
            .and_then(|n| n.founded)
        {
            let sea = town.harbour.facing.radians();
            self.camera.look_from(sea + BEHIND_TOWN.to_radians());
        }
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

    fn set_up(&mut self, change: impl FnOnce(&mut Menu)) {
        if let Some(menu) = &mut self.menu {
            change(menu);
        }
        self.changed(false);
    }

    /// Show the map of a new game once it is made, and start if the player waits
    /// for it.
    fn follow_setup(&mut self) {
        let Some(menu) = self.menu.as_mut().filter(|m| m.game().is_some()) else {
            return;
        };
        if self.live.is_some() {
            return;
        }
        if menu.poll() {
            if let (Some(gfx), Some(made)) = (&self.gfx, menu.made()) {
                gfx.renderer.show_map(&gfx.queue, &made.picture);
            }
            if menu.eager()
                && let Some(live) = menu.start()
            {
                self.begin(live);
            }
        }
    }

    /// Leave the played term for the start screen. Unsaved progress is dropped.
    fn main_menu(&mut self) {
        let Some(menu) = &mut self.menu else { return };
        menu.leave();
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

    fn set_layer(&mut self, layer: Option<MapLayer>) {
        self.review.set_layer(layer);
        self.changed(true);
    }

    /// Show the last map layer again, or the plain land.
    fn toggle_layer(&mut self) {
        let layer = match self.review.layer() {
            Some(_) => None,
            None => Some(self.panel.last_layer),
        };
        self.set_layer(layer);
    }

    /// Follow the selected parcel, or the home nation's newest project.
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
            drawing,
            brush,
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
        let overlay_data = map_overlay(review, camera, data.home);
        let input = data.input(
            review,
            live.as_ref(),
            *follow,
            (*tool, *drawing, *brush),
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
                ui::Action::SetDrawing(drawing) => self.draw_as(drawing),
                ui::Action::SetBrush(brush) => {
                    self.brush = brush;
                    self.show_plan();
                    self.changed(false);
                }
                ui::Action::ToggleFollow => self.toggle_follow(),
                ui::Action::SetLayer(layer) => self.set_layer(layer),
                ui::Action::SetSpeed(speed) => self.set_speed(speed),
                ui::Action::Save(slot) => self.save(slot),
                ui::Action::Plan => self.set_up(|menu| menu.plan(any_seed())),
                ui::Action::Leave => self.set_up(Menu::leave),
                ui::Action::Change(change) => self.set_up(|menu| menu.change(change)),
                ui::Action::AnotherMap => {
                    self.set_up(|menu| menu.change(newgame::Change::Seed(any_seed())));
                }
                ui::Action::NewGame => {
                    if let Some(live) = self.menu.as_mut().and_then(Menu::start) {
                        self.begin(live);
                    }
                    self.changed(false);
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
        let ground = |at| self.ground(at);
        if let (Tool::Zone(zone), Some(press)) = (tool, press.filter(|p| p.dragging)) {
            if self.brush == Brush::Square {
                return Some(zones::stroke(snapshot, nation, zone, &self.stroke));
            }
            let (from, to) = (ground(press.start)?, ground(self.cursor)?);
            return Some(zones::within(snapshot, nation, zone, from, to));
        }
        // Over the interface there is nothing to point at.
        if press.is_none() && !self.over_map() {
            return None;
        }
        let at = ground(self.cursor)?;
        match tool {
            Tool::Zone(zone) => Some(match self.brush {
                Brush::Block => zones::along(snapshot, nation, zone, at),
                Brush::Square => zones::stroke(snapshot, nation, zone, &[at]),
            }),
            Tool::Service(service) => {
                let lot = self.review.roads().cell_at(at[0], at[1])?;
                Some(Plan::Site(service, lot))
            }
            Tool::Road(_) | Tool::Bulldoze => None,
        }
    }

    /// The ground that is seen at a window position.
    fn ground(&self, (x, y): (f32, f32)) -> Option<[f32; 2]> {
        let [x, _, z] = self.camera.ground_point(x, y)?;
        Some([x, z])
    }

    /// Draw roads another way. Points for another shape would mean nothing.
    fn draw_as(&mut self, drawing: Drawing) {
        if drawing.shape != self.drawing.shape {
            self.draft.clear();
        }
        self.drawing = drawing;
        self.show_plan();
        self.changed(false);
    }

    /// The pointer is on the map, not on the interface.
    fn over_map(&self) -> bool {
        let covered = self.gfx.as_ref().is_some_and(|g| g.ui.covers_pointer());
        self.pointer_inside && !covered
    }

    /// Take up a map tool, or put it away. A road that is being drawn may
    /// still change its kind.
    fn take(&mut self, tool: Option<Tool>) {
        let tool = tool.filter(|_| !self.founding());
        let road = |t: Option<Tool>| matches!(t, Some(Tool::Road(_)));
        if !road(self.tool) || !road(tool) {
            self.draft.clear();
        }
        self.stroke.clear();
        self.tool = tool;
        self.show_plan();
    }

    /// What lies under a window position for a tool that follows roads, after
    /// the points of a draft.
    fn aimed(&self, draft: &Draft, tool: Tool, (x, y): (f32, f32)) -> Option<Aimed> {
        let ground = self.camera.ground_point(x, y)?;
        let at = [ground[0], ground[2]];
        let own = aimed(&self.review, draft, tool, &self.drawing, at);
        if tool != Tool::Bulldoze {
            return Some(own);
        }
        // The building that is seen there, not the ground behind it.
        let ray = self.camera.ray(x, y);
        let (scene, roads) = (self.review.scene(), self.review.roads());
        let lot = scene::pick(scene, roads, &ray, Some(ground));
        let over = own.over.filter(|_| lot == own.lot);
        Some(Aimed { lot, over, ..own })
    }

    /// The tool takes up or changes the roads that it passes.
    fn sweeps(&self, tool: Tool) -> bool {
        !is_road(tool, &self.drawing)
    }

    /// The points so far, with the one where a drag began, and what the pointer
    /// adds to them unless the interface lies under it.
    fn drafted(&self, tool: Tool, press: Option<Press>) -> (Draft, Option<Aimed>) {
        let mut draft = self.draft.clone();
        if draft.is_empty()
            && !self.sweeps(tool)
            && let Some(press) = press.filter(|p| p.dragging)
            && let Some(start) = self.aimed(&draft, tool, press.start)
        {
            draft.click(start.spot, self.drawing.shape);
        }
        let pointer = self
            .over_map()
            .then(|| self.aimed(&draft, tool, self.cursor));
        (draft, pointer.flatten())
    }

    /// The road from the points so far to the pointer, or along a drag.
    fn order(&self, tool: Tool, press: Option<Press>) -> Option<Order> {
        let (draft, pointer) = self.drafted(tool, press);
        let nation = self.live.as_ref()?.player();
        draft.order(tool, nation, self.review.snapshot(), &self.drawing, pointer)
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
        let cell = scene::cell_at(x, z)?;
        // Few places take a harbour, so the nearest one comes to the pointer.
        let near = self.review.snapshot().harbour_near(nation, cell);
        Some(Plan::Town(nation, near.unwrap_or(cell)))
    }

    /// The left button came up with a road tool in hand: the end of a drag, or
    /// one more point.
    fn draw_road(&mut self, tool: Tool, press: Press) {
        let order = self.order(tool, Some(press));
        let (mut draft, pointer) = self.drafted(tool, Some(press));
        if self.sweeps(tool) {
            self.draft.clear();
            if let Some(order) = order {
                self.give(order);
            }
            return;
        }
        let (Some(pointer), shape) = (pointer, self.drawing.shape) else {
            return;
        };
        let done = draft.click(pointer.spot, shape) == Click::Done;
        self.draft = draft;
        // Something may be in the way: then the player goes on from there.
        if done
            && let Some(order) = order.filter(|o| !o.is_start())
            && self.give(order)
        {
            self.draft.finish(&order, pointer.spot, shape);
        }
    }

    /// Order the road, unless the simulation would refuse it now. Then say why.
    fn give(&mut self, order: Order) -> bool {
        let snapshot = self.review.snapshot();
        let commands = order.commands(snapshot);
        let refused = order.answer(snapshot).refused;
        let until = snapshot.tick().get() + 20;
        if let Some(reason) = refused {
            if let Some(command) = commands.first() {
                self.panel.refuse(command, reason);
            }
            return false;
        }
        self.ring = Some((order, until));
        self.submit_plan(commands);
        true
    }

    /// Take up the roads inside a ring that was just laid.
    fn clear_ring(&mut self) {
        let Some((order, until)) = self.ring else {
            return;
        };
        let snapshot = self.review.snapshot();
        if order.is_laid(snapshot) {
            self.ring = None;
            if let Some(command) = order.afterwards(snapshot) {
                self.submit_plan(vec![command]);
            }
        } else if snapshot.tick().get() > until {
            self.ring = None;
        }
    }

    /// Submit orders on the map. They show at once, even while paused.
    fn submit_plan(&mut self, commands: Vec<Command>) {
        for command in commands {
            self.submit_governor(|_| command);
        }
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
        if let Some(tool) = self.tool {
            if tool.is_road() && self.sweeps(tool) && self.press.is_some_and(|p| p.dragging) {
                let under = self.aimed(&self.draft, tool, now);
                self.draft.sweep(under.and_then(|a| a.over));
            }
            let paints = matches!(tool, Tool::Zone(_)) && self.brush == Brush::Square;
            if let Some(press) = self.press.filter(|p| paints && p.dragging) {
                if self.stroke.is_empty() {
                    self.stroke.extend(self.ground(press.start));
                }
                // A hand at rest adds nothing.
                let last = self.stroke.last().copied();
                let moved =
                    |p: &[f32; 2]| last.is_none_or(|l| (p[0] - l[0]).hypot(p[1] - l[1]) > 1.0);
                self.stroke.extend(self.ground(now).filter(moved));
            }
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

    fn carry_out(&mut self, plan: Plan) {
        if let Some(nation) = self.live.as_ref().map(Live::player) {
            self.submit_plan(plan.commands(nation, self.review.snapshot()));
        }
    }

    /// The left button came up: a tool does its work, or a click selects.
    fn left_up(&mut self) {
        let press = self.press.take();
        if let (Some(press), Some(tool)) = (press, self.tool) {
            if tool.is_road() {
                self.draw_road(tool, press);
            } else if let Some(plan) = self.placed(tool, Some(press)) {
                self.carry_out(plan);
            }
            self.stroke.clear();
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
            KeyCode::KeyV => self.toggle_layer(),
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
                self.draft.clear();
                self.show_plan();
                self.changed(false);
            }
            KeyCode::Backspace => {
                self.draft.undo();
                self.show_plan();
            }
            KeyCode::Escape
                if self.live.is_none()
                    && self.menu.as_ref().is_some_and(|m| m.game().is_some()) =>
            {
                self.set_up(Menu::leave);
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
                self.follow_setup();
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
                let raised = matches!(self.tool, Some(Tool::Road(_)));
                if raised && matches!(code, KeyCode::PageUp | KeyCode::PageDown) {
                    let mut drawing = self.drawing;
                    drawing.raise(code == KeyCode::PageUp);
                    self.draw_as(drawing);
                } else if MOVEMENT_KEYS.contains(&code) {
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
        curve::Point,
        grid::{Area, CellUse},
        road::RoadKind::{Avenue, Street},
    };
    use host::Status;

    fn middle(x: u32, z: u32) -> Point {
        game_core::net::middle(Cell::new(x, z).unwrap())
    }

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

    /// The map is one for the whole program, so this needs a program of its own.
    #[test]
    fn a_game_on_another_map_leaves_nothing_of_the_old_one() {
        let own = std::env::current_exe().unwrap();
        let name = "tests::another_map_and_back";
        let mut run = std::process::Command::new(own);
        let out = run.args(["--exact", name, "--ignored"]).output().unwrap();
        let said = String::from_utf8_lossy(&out.stdout);
        assert!(out.status.success() && said.contains("1 passed"), "{said}");
    }

    #[test]
    #[ignore = "it changes the map under all other tests; the one above runs it"]
    fn another_map_and_back() {
        let dir = tempfile::tempdir().unwrap();
        let scenario = simulation::NEW_CITY_SCENARIO;
        let mut menu = Menu::new(scenario, dir.path().to_path_buf()).unwrap();
        let (town, half_height) = menu_view(&menu);
        let camera = Camera::new(town, half_height, 800, 500);
        let params = ViewParams::from_camera(&camera);
        let mut review = Review::new(vec![menu.opening().clone()], params, None);
        review.set_layer(Some(MapLayer::Wealth(simulation::Wealth::Forest)));
        let home = terrain::turn();
        // Seen by a card that goes on, as in the window, and by a fresh one.
        let card = render::headless_device().ok();
        let renderer = |(adapter, device, queue): &(wgpu::Adapter, _, _)| {
            Renderer::new(device, queue, render::CAPTURE_FORMAT, Quality::of(adapter))
        };
        let mut held = card.as_ref().map(renderer);
        let picture = |renderer: &mut Renderer, app: &App| {
            let (_, device, queue) = card.as_ref().unwrap();
            renderer.upload(device, queue, app.review.scene(), &app.palette);
            render::capture(device, queue, renderer, &app.camera, |_| {}).unwrap()
        };
        let mut same = |app: &App| {
            let shown = vec![app.review.snapshot().clone()];
            let params = ViewParams::from_camera(&app.camera);
            let mut fresh = Review::new(shown, params, None);
            fresh.set_layer(app.review.layer());
            assert!(fresh.scene() == app.review.scene(), "something old is left");
            if let (Some(held), Some(card)) = (&mut held, &card) {
                let [old, new] = [held, &mut renderer(card)].map(|r| picture(r, app));
                assert!(old == new, "the card draws something old");
            }
        };
        let game = NewGame::parse("islands:uneven:off,you-fishing,ai,off:42").unwrap();
        menu.plan_as(game).unwrap();
        assert_eq!(terrain::turn(), home, "the map waits for the game");
        let mut app = App::new(review, camera, palette(false), None, Some(menu));
        same(&app);
        let before = app.review.scene().clone();
        app.apply(vec![ui::Action::NewGame]);
        let live = app.live.as_ref().unwrap();
        assert_eq!(
            (live.player().get(), live.snapshot().nations().len()),
            (2, 2)
        );
        assert_ne!(terrain::turn(), home);
        app.camera.settle();
        app.changed(true);
        same(&app);
        // The same number and map with other goods is another land too.
        app.apply(vec![ui::Action::MainMenu]);
        app.camera.settle();
        app.changed(true);
        assert!(app.live.is_none() && app.menu.as_ref().unwrap().game().is_none());
        same(&app);
        assert!(*app.review.scene() == before, "back at the start screen");
        let drawn = NewGame::parse("drawn:scarce:you,ai,ai,ai:42").unwrap();
        app.menu.as_mut().unwrap().plan_as(drawn).unwrap();
        let turn = terrain::turn();
        app.apply(vec![ui::Action::NewGame]);
        app.camera.settle();
        app.changed(true);
        assert_eq!(terrain::turn(), turn, "the ground is the same");
        assert!(
            app.review.scene().chart != before.chart,
            "the woods are not"
        );
        same(&app);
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

        /// Lots lie along their road and not on the squares of the map.
        fn point_at(&mut self, [x, z]: [f32; 2]) {
            self.moved(self.camera.project(terrain::point(x, z)));
        }

        fn click_at(&mut self, at: [f32; 2]) {
            self.point_at(at);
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
            app_on(scenario, (31, 119), LAND_HALF_HEIGHT, seats)
        };
        let paused = |app: &App| app.live.as_ref().unwrap().paused();
        let mut app = new_city(AiSeats::Off);
        assert!(app.founding() && paused(&app));
        app.key(KeyCode::Space);
        app.set_speed(4);
        assert!(paused(&app), "nothing starts it before there is a town");
        app.take(Some(Tool::Road(Street)));
        assert_eq!(app.tool, None, "there is nothing to build on yet");
        // A place too far from the sea says so and orders nothing.
        let nation = app.live.as_ref().unwrap().player();
        app.click(75, 110);
        let refused = |app: &App| app.review.survey().and_then(|s| s.outcome.err());
        assert_eq!(refused(&app), Some(Rejection::NoCoast));
        assert_eq!(app.statuses(), []);
        assert!(app.founding());
        // A place near the shore leads to the harbour beside it.
        app.hover(42, 121);
        let Some(&Plan::Town(_, beside)) = app.review.plan() else {
            panic!("a harbour lies near");
        };
        assert_ne!(beside, Cell::new(42, 121).unwrap());
        assert_eq!(refused(&app), None);
        // The town shows where it would be before the click.
        app.hover(31, 119);
        let at = Cell::new(31, 119).unwrap();
        assert_eq!(app.review.plan(), Some(&Plan::Town(nation, at)));
        let shown = |app: &App| {
            let site =
                |i: &&scene::Instance| matches!(i.key, scene::VisualKey::TownSite { fits: true });
            app.review.scene().instances.iter().filter(site).count()
        };
        assert!(shown(&app) > 9, "the ground of the harbour");
        let lit = |i: &scene::Instance| {
            matches!(i.key, scene::VisualKey::Building { model, .. } if model == models::Model::Lighthouse)
                || matches!(i.key, scene::VisualKey::Distant { .. })
        };
        assert!(
            app.review.scene().instances.iter().any(lit),
            "as it will stand"
        );
        assert!(!app.review.scene().plan.is_empty(), "and its road");
        app.click(31, 119);
        assert_eq!(shown(&app), 0);
        assert_eq!(app.statuses(), [Status::Applied]);
        assert_eq!(app.use_at(30, 119), CellUse::Square);
        assert!(app.use_at(31, 119).is_paved());
        assert_eq!(app.panel.section, tools::Section::Roads);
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
        let (_, answer) = app.review.planned_road().expect("a drag shows its price");
        assert!(answer.cost_minor > 0 && answer.metres > 100, "{answer:?}");
        app.left_up();
        assert_eq!(app.use_at(71, 128), CellUse::Road(Street));
        assert!(app.draft.is_empty());
        // So are two clicks, and it takes hold of the end that is there.
        app.click(71, 128);
        app.hover(76, 128);
        app.click(76, 128);
        assert_eq!(app.use_at(75, 128), CellUse::Road(Street));
        assert!(app.draft.is_empty());
        let net = |app: &App| app.review.snapshot().land_use().net().clone();
        assert_eq!(net(&app).at_node(middle(71, 128)).len(), 2);
        // A bend takes a third point, a right click takes one back, and another
        // kind of road keeps them.
        app.draw_as(Drawing {
            shape: Shape::Curve,
            ..app.drawing
        });
        app.click(76, 128);
        app.click(60, 140);
        app.orbit = Some(Press::new(app.cursor));
        app.right_up();
        app.click(82, 128);
        app.take(Some(Tool::Road(Avenue)));
        app.click(82, 122);
        assert_eq!(app.use_at(82, 123), CellUse::Road(Avenue));
        assert_eq!(app.statuses(), [Status::Applied; 3]);
        assert!(app.review.planned_road().is_none());
        // A right click with nothing drawn puts the tool away.
        app.orbit = Some(Press::new(app.cursor));
        app.right_up();
        assert_eq!(app.tool, None);
        assert!(app.review.scene().plan.is_empty());
    }

    #[test]
    fn a_chain_of_clicks_bends_on_and_ends_at_another_road() {
        let mut app = app();
        app.live.as_mut().unwrap().set_paused(true);
        app.take(Some(Tool::Road(Street)));
        app.draw_as(Drawing {
            shape: Shape::Chain,
            ..app.drawing
        });
        app.click(71, 119);
        for (x, z) in [(71, 126), (75, 132), (82, 130)] {
            app.click(x, z);
            assert!(!app.draft.is_empty(), "it goes on from there");
        }
        app.click(82, 119);
        assert!(app.draft.is_empty(), "it met a street");
        assert_eq!(app.statuses(), [Status::Applied; 4]);
        // Each piece goes on the way that the last one went.
        let snapshot = app.review.snapshot();
        let net = snapshot.land_use().net();
        let joints = net.nodes().filter(|(at, own)| {
            let within = |v: i32, a: u32, b: u32| (a as i32 * 1_600..b as i32 * 1_600).contains(&v);
            own.len() == 2 && within(at.x, 69, 85) && within(at.z, 121, 140)
        });
        let mut seen = 0;
        for (at, own) in joints {
            let out = own.iter().map(|&id| {
                let curve = net.get(id).unwrap().curve;
                let curve = if curve.a == at {
                    curve
                } else {
                    curve.reversed()
                };
                let (x, z) = curve.way(0);
                let long = (x as f64).hypot(z as f64);
                [x as f64 / long, z as f64 / long]
            });
            let out: Vec<_> = out.collect();
            let turn = out[0][0] * out[1][0] + out[0][1] * out[1][1];
            assert!(turn < -0.98, "a kink of {turn} at {at:?}");
            seen += 1;
        }
        assert!(seen >= 3, "{seen}");
    }

    #[test]
    fn a_ring_takes_the_place_of_the_roads_in_it() {
        let mut app = app();
        app.live.as_mut().unwrap().set_paused(true);
        app.take(Some(Tool::Road(Street)));
        for (a, b) in [((71, 119), (71, 140)), ((64, 130), (80, 130))] {
            app.click(a.0, a.1);
            app.click(b.0, b.1);
        }
        assert_eq!(app.use_at(71, 130), CellUse::Road(Street));
        app.draw_as(Drawing {
            shape: Shape::Round,
            ..app.drawing
        });
        app.click(71, 130);
        app.click(73, 130);
        assert_eq!(app.statuses(), [Status::Applied; 4], "it clears its middle");
        assert_eq!(app.use_at(71, 130), CellUse::Unzoned);
        let snapshot = app.review.snapshot();
        let net = snapshot.land_use().net();
        let ring = net.iter().filter(|(_, r)| r.kind == RoadKind::OneWay);
        assert!(ring.count() >= 4);
        // Four roads meet it, and one can still drive through.
        let meets = net.nodes().filter(|(_, own)| {
            let of = |ring| {
                let is = |&&id: &&u32| (net.get(id).unwrap().kind == RoadKind::OneWay) == ring;
                own.iter().filter(is).count()
            };
            of(true) == 2 && of(false) == 1
        });
        assert_eq!(meets.count(), 4);
    }

    #[test]
    fn a_grid_costs_as_much_as_it_says_and_no_more_than_there_is() {
        let mut app = app();
        app.live.as_mut().unwrap().set_paused(true);
        app.take(Some(Tool::Road(RoadKind::Lane)));
        app.draw_as(Drawing {
            shape: Shape::Grid,
            ..app.drawing
        });
        app.click(66, 119);
        app.click(66, 131);
        app.hover(75, 131);
        let money = |app: &App| {
            let live = app.live.as_ref().unwrap();
            let s = live.snapshot();
            s.nation(live.player()).unwrap().treasury_minor
        };
        let (_, answer) = app.review.planned_road().unwrap();
        assert_eq!(answer.refused, None);
        let (before, cost) = (money(&app), answer.cost_minor);
        app.click(75, 131);
        let statuses = app.statuses();
        assert!(statuses.len() >= 4, "{statuses:?}");
        assert!(statuses.iter().all(|s| *s == Status::Applied));
        // Rounding each road by itself may add a little.
        let paid = before - money(&app);
        assert!(paid.abs_diff(cost) * 50 <= cost, "{paid} for {cost}");
    }

    #[test]
    fn the_bulldozer_takes_roads_and_buildings_and_another_kind_replaces_one() {
        let mut app = app();
        app.live.as_mut().unwrap().set_paused(true);
        app.take(Some(Tool::Road(Street)));
        app.click(71, 119);
        app.click(71, 130);
        app.draw_as(Drawing {
            shape: Shape::Replace,
            ..app.drawing
        });
        app.take(Some(Tool::Road(RoadKind::OneWay)));
        app.click(71, 125);
        assert_eq!(app.use_at(71, 125), CellUse::Road(RoadKind::OneWay));
        let way = |app: &App| {
            let snapshot = app.review.snapshot();
            let net = snapshot.land_use().net();
            net.iter()
                .find(|r| r.1.kind == RoadKind::OneWay)
                .unwrap()
                .1
                .curve
                .a
        };
        let before = way(&app);
        app.click(71, 125);
        assert_ne!(way(&app), before, "the same kind turns it round");
        app.take(Some(Tool::Bulldoze));
        app.click(71, 125);
        assert_eq!(app.use_at(71, 125), CellUse::Unzoned);
        // A building that is seen there goes, with its lot.
        let snapshot = app.review.snapshot();
        let nation = app.live.as_ref().unwrap().player();
        let roads = app.review.roads();
        let stands = |&c: &Cell| roads.plot(c).is_some() && snapshot.razed(nation, c).is_some();
        let near = Area::spanning(Cell::new(20, 60).unwrap(), Cell::new(140, 180).unwrap());
        let cell = near.cells().find(stands).expect("the town has buildings");
        app.camera.go_home(focus_point(cell), 60.0);
        app.camera.settle();
        let [x, z] = app.review.roads().plot(cell).unwrap().at;
        app.moved(app.camera.project(terrain::point(x, z)));
        // A house in front of it may hide it, and goes in its place.
        let seen = app.aimed(&app.draft, Tool::Bulldoze, app.cursor);
        let cell = seen.and_then(|a| a.lot).expect("a building");
        assert!(app.review.snapshot().razed(nation, cell).is_some());
        app.press = Some(Press::new(app.cursor));
        app.left_up();
        assert_eq!(app.review.snapshot().razed(nation, cell), None);
        assert!(app.statuses().iter().all(|s| *s == Status::Applied));
    }

    #[test]
    fn zones_are_painted_on_the_squares_beside_a_road() {
        let mut app = app();
        app.live.as_mut().unwrap().set_paused(true);
        // The last street of the town runs along z = 119. Its southern side
        // lies open but for what the pointer finds there. Its squares begin
        // some metres from the tar, and the first row holds this one.
        const ROW: f32 = 1_925.0;
        let zone = |app: &App, x: f32| {
            let s = app.live.as_ref().unwrap().snapshot();
            let at = game_core::curve::Point::new((x * 100.0) as i32, (ROW * 100.0) as i32);
            s.land_use().zone_at(at)
        };
        app.take(Some(Tool::Zone(Zone::Offices)));
        app.hover(75, 125);
        let nothing = |app: &App| {
            let plan = app.review.plan();
            plan.is_some_and(|p| matches!(p, Plan::Zone { squares, .. } if squares.is_empty()))
        };
        assert!(nothing(&app), "no road there");
        app.click(75, 125);
        assert_eq!(app.statuses(), []);
        // A drag takes the squares inside it, and no others.
        app.hover(74, 122);
        app.press = Some(Press::new(app.cursor));
        app.hover(77, 118);
        app.left_up();
        assert_eq!(app.statuses(), [Status::Applied]);
        assert_eq!(zone(&app, 1_216.0), Zone::Offices);
        for x in [1_180.0, 1_252.0] {
            assert_eq!(zone(&app, x), Zone::Unzoned, "outside the frame");
        }
        // A click goes on along the road from there, but not over them.
        app.take(Some(Tool::Zone(Zone::Industrial)));
        app.click_at([1_260.0, ROW]);
        assert_eq!(zone(&app, 1_276.0), Zone::Industrial);
        assert_eq!(zone(&app, 1_216.0), Zone::Offices);
        // The same again changes nothing and asks for nothing.
        let asked = app.statuses().len();
        app.click_at([1_260.0, ROW]);
        assert_eq!(app.statuses().len(), asked);
        app.take(Some(Tool::Zone(Zone::Unzoned)));
        app.click_at([1_216.0, ROW]);
        assert_eq!(zone(&app, 1_204.0), Zone::Unzoned);
        assert_eq!(zone(&app, 1_276.0), Zone::Industrial);
        // Square by square, only what the pointer passed.
        app.take(Some(Tool::Zone(Zone::Commercial)));
        app.brush = Brush::Square;
        app.point_at([1_180.0, ROW]);
        app.press = Some(Press::new(app.cursor));
        app.point_at([1_212.0, ROW]);
        app.left_up();
        assert_eq!(zone(&app, 1_196.0), Zone::Commercial);
        assert_eq!(zone(&app, 1_232.0), Zone::Unzoned);
        assert!(app.stroke.is_empty(), "the next one starts anew");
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
        app.live.as_mut().unwrap().set_paused(true);
        app.take(Some(Tool::Road(Street)));
        app.draw_as(Drawing {
            shape: Shape::Curve,
            ..app.drawing
        });
        app.click(71, 119);
        app.click(71, 128);
        // Back on itself: no car takes such a bend.
        app.click(72, 119);
        assert_eq!(app.statuses(), []);
        assert!(!app.draft.is_empty(), "the points stay");
        let (_, answer) = app.review.planned_road().unwrap();
        assert_eq!(answer.refused, Some(Rejection::TooSharp));
        app.click(78, 129);
        assert_eq!(app.statuses(), [Status::Applied]);
        assert!(app.draft.is_empty());
        app.click(71, 119);
        app.key(KeyCode::Escape);
        assert!(app.draft.is_empty() && app.tool.is_some());
    }
}
