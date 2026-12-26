//! What the command line asks for.
use crate::{
    atlas::MapLayer,
    course::{Course, course},
    focus::TOWN_HALF_HEIGHT,
    host::{AiSeats, FeeChange},
    lang::Lang,
    newgame::NewGame,
    sky::Weather,
    ui,
};
use game_core::{NationId, grid::Cell};
use std::{error::Error, path::PathBuf};

const USAGE: &str = "usage: client [--menu] [--saves DIR] [--lang en|th] \
[--scenario FILE | --riverside | --game GAME] [--permit-fee NATION AMOUNT] [--live [--spectate | --no-ai] | --hold T1,T2,..] \
[--found X Z | --site X Z] [--order TOOL POINTS].. [--after TICK] [--draw TOOL POINTS] [--focus X Z] [--zoom METRES] [--turn DEGREES] [--tilt DEGREES] [--capture DIR [--clock S1,S2,..] [--sky HOUR:WEATHER,..] [--forms | --houses | --panel [--page NAME]]] [--layer NAME] [--size WxH] [--no-assets] [--profile [--buildings | --pan | --steady]]\n\
TOOL is a kind of road such as street, oneway or parkavenue, or remove, with POINTS along the road such as 70.5,119:75,126. \
/SHAPE after it draws in another way: straight, curve, chain, over, grid, round or replace. @LEVEL raises the road by so many metres, or an over between its ramps. +twin after that lays a second road beside it. +guides after all that lets lines and round lengths hold the points. \
It is also a zone, low, medium, high, mixed, shops, offices, industry, park or clear, with one square to fill from, two corners of a frame or more points of a stroke. \
Or it is a store, walkup, showroom, parade, terraces, department, rotunda, arcade or mall, near one point. \
--order gives the order at the start of a live capture, or at the tick of --after, and --draw shows it being drawn. \
--found founds the town there before that, --site points there while the player looks for a place.\n\
--game sets up a new game and makes its map, such as islands:plenty:you-fishing,ai,off,ai-mines:42: \
the map is continent, islands, inland, peninsulas or drawn, what it holds is balanced, uneven, scarce or plenty, \
then who sits in each country, you, ai or off, with mines, farms, fishing or woods after a dash, and the number of the map. \
With --menu a capture shows the page of the new game, or else use it with --live.\n\
--sky takes a picture for each hour from 0 to 24 and weather: clear, cloudy, rain, storm, fog or snow. \
A profile keeps the first one. Without it the light is that of a late morning.\n\
Without a development flag the client opens the start screen.";

/// The dense riverside town, for review and the client profile.
pub const RIVERSIDE: &str = include_str!("../../../content/scenarios/riverside.toml");

pub struct Options {
    /// Scenario text. The policy fixture unless `--scenario` names a file.
    pub scenario: String,
    pub change: Option<FeeChange>,
    pub holds: Vec<u64>,
    pub live: bool,
    pub seats: AiSeats,
    /// None for the town, or the parcel of the fixture without one.
    pub focus: Option<Cell>,
    /// None for what suits what is shown.
    pub half_height: Option<f32>,
    /// Opening rotation and tilt of the camera in degrees.
    pub turn: f32,
    pub tilt: f32,
    pub capture: Option<PathBuf>,
    /// Seconds of ambient motion that captures show, one picture for each.
    pub clocks: Vec<f32>,
    /// Hours and weather of captures, one picture for each.
    pub skies: Vec<(f32, Weather)>,
    pub panel: bool,
    /// The page open in captures with the interface.
    pub page: Option<ui::Page>,
    /// The choice of hour and weather is open in them.
    pub sky_open: bool,
    /// What the map is coloured for at the start.
    pub layer: Option<MapLayer>,
    /// Roads that the player orders before a live capture, and one that shows
    /// as it is being drawn.
    pub orders: Vec<Course>,
    /// The tick at which the orders are given.
    pub after: u64,
    pub draw: Option<Course>,
    /// Where the player founds the town before a live capture, or only points.
    pub found: Option<Cell>,
    pub site: Option<Cell>,
    pub no_assets: bool,
    pub profile: bool,
    /// Profile cities of large buildings instead.
    pub buildings: bool,
    /// Profile a moving camera instead.
    pub pan: bool,
    /// Measure how much the picture blinks instead.
    pub steady: bool,
    /// Capture every form of large building instead of a town.
    pub forms: bool,
    /// Only the houses among them.
    pub houses: bool,
    pub size: (u32, u32),
    /// Open the start screen for the term scenario instead of a review or live session.
    pub menu: bool,
    pub saves: PathBuf,
    /// Overrides the stored choice.
    pub lang: Option<Lang>,
    /// A new game instead of a scenario.
    pub game: Option<NewGame>,
}

pub fn parse() -> Result<Options, Box<dyn Error>> {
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
        after: 0,
        draw: None,
        found: None,
        site: None,
        no_assets: false,
        profile: false,
        buildings: false,
        pan: false,
        steady: false,
        forms: false,
        houses: false,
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
                | "--houses"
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
            "--after" => options.after = next("tick")?.parse()?,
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
            "--houses" => options.houses = true,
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
