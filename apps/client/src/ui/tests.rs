//! The interface driven as a player would: aim, press, release, read the intents.
use super::{
    kit::{Id, Rect, id},
    *,
};
use crate::{
    atlas::MapLayer,
    drafting::Shape,
    host::{AiSeats, Live},
    lang::{self, Lang},
    menu::Menu,
    newgame::{Change, Seat},
    panel_data::{PanelData, menu_input},
    review::Review,
    scene::ViewParams,
    sky::{Hold, Place, Sky, Weather, Wish},
    tools::{RoadGroup, Section, Tool},
};
use game_core::{
    commands::{Service, Zone},
    grid::{Cell, Density},
    road::RoadKind,
};
use simulation::{Riches, Simulation, Strength, Wealth};
use std::time::Duration;
use worldgen::Form;

const SIZE: [u32; 2] = [1280, 720];

const LAYERS: [&str; 9] = [
    "countries",
    "land_value",
    "forest",
    "soil",
    "fresh_water",
    "fish",
    "stone",
    "iron_ore",
    "coal",
];

/// Every tool that the older term offers.
fn tools() -> Vec<Tool> {
    let there = |tool: &Tool| match tool {
        Tool::Zone(Zone::Residential(density)) => *density == Density::Low,
        Tool::Zone(Zone::Offices | Zone::Mixed) | Tool::Store(_) => false,
        _ => true,
    };
    let all = Section::ALL.into_iter().flat_map(Section::tools);
    all.filter(there).collect()
}

/// A played term with the interface over it.
struct Game {
    ui: Ui,
    panel: Panel,
    live: Live,
    review: Review,
    menu: Menu,
    sky: Sky,
    size: [u32; 2],
    tool: Option<Tool>,
    pointer: (f32, f32),
}

impl Game {
    fn new() -> Self {
        Self::of(simulation::TERM_SCENARIO)
    }

    fn of(scenario: &'static str) -> Self {
        let make = || Simulation::from_toml(scenario, None).unwrap();
        let live = Live::with_ai(make, None, AiSeats::Rivals).unwrap();
        let camera = crate::Camera::new([1100.0, 0.0, 1400.0], 135.0, SIZE[0], SIZE[1]);
        let params = ViewParams::from_camera(&camera);
        let mut game = Self {
            ui: Ui::default(),
            panel: Panel::default(),
            review: Review::new(vec![live.snapshot()], params, None),
            sky: Sky::new(Place::at(&live.snapshot(), Cell::new(60, 60).unwrap())),
            live,
            menu: Menu::new(scenario, "no-such-directory".into()).unwrap(),
            size: SIZE,
            tool: None,
            pointer: (0.0, 0.0),
        };
        game.settle();
        game
    }

    fn run_to(&mut self, tick: u64) {
        while self.live.snapshot().tick().get() < tick {
            self.live.frame(Duration::from_millis(50)).unwrap();
        }
        self.review.replace_current(self.live.snapshot());
    }

    fn frame(&mut self) -> Vec<Action> {
        let data = PanelData::new(self.review.snapshot(), Some(&self.live));
        let overlay = MapOverlay::default();
        let input = data.input(
            &self.review,
            Some(&self.live),
            false,
            (self.tool, Drawing::default(), Brush::default()),
            self.pointer,
            DebugStats::default(),
            Some(&self.menu),
            Some(self.sky.report()),
            &overlay,
        );
        self.ui.begin(self.size, 1.0, 0.05);
        let actions = self.panel.show(&mut self.ui, &input);
        self.ui.end();
        actions
    }

    /// Let sheets finish sliding.
    fn settle(&mut self) {
        for _ in 0..40 {
            assert_eq!(self.frame(), []);
        }
    }

    fn click(&mut self, control: Id) -> Vec<Action> {
        let r = self.ui.find(control).expect("the control shows");
        self.ui.aim([r.cx(), r.cy()]);
        assert!(self.ui.covers_pointer(), "a click stays off the map");
        self.ui.press();
        self.ui.release();
        let actions = self.frame();
        assert!(self.frame().is_empty(), "one click, one intent");
        actions
    }
}

#[test]
fn the_dock_opens_pages_and_closes_them_again() {
    let mut g = Game::new();
    for page in Page::ALL {
        assert_eq!(g.click(id(page)), []);
        assert_eq!(g.panel.page, Some(page));
        g.settle();
    }
    g.click(id(Page::Records));
    assert_eq!(g.panel.page, None);
    g.settle();
    assert!(g.panel.shown.is_none(), "the sheet has slid away");
    g.click(id(Page::Housing));
    g.settle();
    g.click(id("close page"));
    assert_eq!(g.panel.page, None);
}

#[test]
fn a_tax_rate_is_set_with_the_stepper_and_its_button() {
    let mut g = Game::new();
    g.click(id(Page::Treasury));
    g.settle();
    let slider = id((("tax", 0_usize), "slider"));
    assert_eq!(g.click(id((slider, 1))), []);
    assert_eq!(g.click(id((slider, 1))), []);
    let submit = id((("tax", 0_usize), "submit"));
    assert_eq!(
        g.click(submit),
        [Action::SubmitTax(Tax::Income, 102_000)],
        "two steps of a tenth above 10%"
    );
    // The simulation holds the change, so the button waits.
    let nation = g.live.player();
    let command = game_core::commands::Command::SetTaxRate {
        nation,
        tax: Tax::Income,
        rate_ppm: 102_000,
    };
    g.live.submit(command).unwrap();
    g.run_to(5);
    g.frame();
    assert_eq!(g.ui.find(submit), None, "blocked while pending");
    assert_eq!(g.panel.notices.len(), 1);
    assert!(g.panel.notices[0].text.contains("accepted"));
    for _ in 0..200 {
        g.frame();
    }
    assert!(g.panel.notices.is_empty(), "messages leave on their own");
}

#[test]
fn the_tray_offers_every_unlocked_tool_and_can_be_put_away() {
    let mut g = Game::new();
    let tile = |tool: Tool| id(("tool", Some(tool)));
    let section = |s: Section| id(("section", s));
    // Roads lie open at the start.
    for tool in tools() {
        if g.panel.section != tool.section() {
            assert_eq!(g.click(section(tool.section())), []);
            g.settle();
        }
        if let Tool::Road(kind) = tool
            && g.panel.group != RoadGroup::of(kind)
        {
            assert_eq!(g.click(id(("roads", RoadGroup::of(kind)))), []);
            g.settle();
        }
        if tool == Tool::Service(Service::Hospital) {
            assert_eq!(g.ui.find(tile(tool)), None, "locked until a milestone");
        } else {
            assert_eq!(g.click(tile(tool)), [Action::SetTool(Some(tool))]);
        }
    }
    let put_away = [Action::SetTool(None)];
    let avenue = Tool::Road(RoadKind::Avenue);
    g.tool = Some(avenue);
    g.settle();
    // Another group gives a road of its own into the hand.
    let expressway = [Action::SetTool(Some(Tool::Road(RoadKind::Expressway)))];
    assert_eq!(g.click(id(("roads", RoadGroup::Fast))), expressway);
    // The bar over the tray tells how it is drawn.
    let drawn = |shape, level| Drawing {
        shape,
        level,
        ..Drawing::default()
    };
    for shape in Shape::ALL {
        let picked = g.click(id(("shape", shape as u32)));
        assert_eq!(picked, [Action::SetDrawing(drawn(shape, 0))]);
    }
    let raised = [Action::SetDrawing(drawn(Shape::Straight, 3))];
    assert_eq!(g.click(id(("level", 1_u32))), raised);
    assert_eq!(g.click(id(("level", 0_u32))), [], "it lies on the ground");
    assert_eq!(g.click(tile(avenue)), put_away, "a second click");
    assert_eq!(g.click(id(("tool", None::<Tool>))), put_away);
    // The tray closes with the tool in it, and opens for one in hand.
    assert_eq!(g.click(section(Section::Roads)), put_away);
    g.tool = None;
    g.settle();
    assert_eq!(g.ui.find(tile(avenue)), None);
    g.tool = Some(avenue);
    g.settle();
    assert!(g.ui.find(tile(avenue)).is_some());
    g.tool = None;
    g.settle();
    assert_eq!(g.click(section(Section::Roads)), []);
    g.settle();
    assert!(g.ui.find(tile(avenue)).is_some());
}

#[test]
fn the_map_layers_lie_in_a_tray_of_their_own() {
    let mut g = Game::new();
    let tile = |layer| id(("layer", layer));
    let roads = id(("tool", Some(Tool::Road(RoadKind::Avenue))));
    let forest = MapLayer::Wealth(Wealth::Forest);
    g.click(id(("section", Section::Roads)));
    // The first look is at the countries.
    let show = |layer| [Action::SetLayer(layer)];
    let to_borders = g.click(id("map"));
    assert_eq!(to_borders, show(Some(MapLayer::Countries)));
    g.review.set_layer(Some(MapLayer::Countries));
    g.settle();
    assert_eq!(g.ui.find(roads), None, "in place of what can be built");
    for layer in [MapLayer::LandValue, forest, MapLayer::Wealth(Wealth::Fish)] {
        assert_eq!(g.click(tile(layer)), show(Some(layer)));
    }
    for name in ["stone", "iron_ore", "coal"] {
        let layer = MapLayer::named(name).unwrap();
        assert_eq!(g.click(tile(layer)), show(Some(layer)));
        g.review.set_layer(Some(layer));
        g.settle();
    }
    assert_eq!(g.click(tile(MapLayer::named("coal").unwrap())), show(None));
    // The layer stays on the map while the player builds.
    g.review.set_layer(Some(forest));
    g.settle();
    assert_eq!(g.click(id(("section", Section::Zones))), []);
    g.settle();
    assert_eq!(g.ui.find(tile(forest)), None);
    assert_eq!(g.click(id("map")), [], "back to the tray");
    g.settle();
    assert!(g.ui.find(tile(forest)).is_some());
    assert_eq!(g.click(id("map")), show(None));
    g.review.set_layer(None);
    g.settle();
    assert_eq!(g.ui.find(tile(forest)), None);
    // It opens again on what the player saw last, and puts a tool away.
    g.tool = Some(Tool::Bulldoze);
    g.settle();
    let again = [Action::SetLayer(Some(forest)), Action::SetTool(None)];
    assert_eq!(g.click(id("map")), again);
}

#[test]
fn the_bar_over_the_zones_tells_how_they_are_painted() {
    let mut g = Game::new();
    let brush = |b: Brush| id(("brush", b));
    g.settle();
    assert_eq!(g.ui.find(brush(Brush::Block)), None, "no zone is in hand");
    g.tool = Some(Tool::Zone(Zone::Commercial));
    g.settle();
    for b in Brush::ALL {
        assert_eq!(g.click(brush(b)), [Action::SetBrush(b)]);
    }
}

#[test]
fn the_clock_sets_the_pace_and_opens_the_game_menu() {
    let mut g = Game::new();
    assert_eq!(g.click(id("pause")), [Action::TogglePause]);
    for speed in crate::pacer::SPEEDS {
        assert_eq!(g.click(id(("speed", speed))), [Action::SetSpeed(speed)]);
    }
    assert_eq!(g.click(id("menu")), [Action::OpenMenu]);
    g.live.set_paused(true);
    g.panel.menu = true;
    g.settle();
    assert_eq!(g.click(id(("Save", 2_usize))), [Action::Save(2)]);
    assert_eq!(g.click(id("Main menu")), [Action::MainMenu]);
    assert_eq!(g.click(id("Quit")), [Action::Quit]);
    // The menu covers everything else.
    let r = g.ui.find(id("pause")).unwrap();
    g.ui.aim([r.cx(), r.cy()]);
    g.ui.press();
    g.ui.release();
    assert_eq!(g.frame(), []);
    assert_eq!(g.click(id("resume")), [Action::TogglePause]);
    assert!(!g.panel.menu);
}

#[test]
fn a_lot_and_a_page_stay_open_together_and_the_map_stays_reachable() {
    let mut g = Game::new();
    g.review.select(Some(g.menu.town(g.menu.chosen())));
    g.settle();
    assert!(
        g.panel
            .shown_lot
            .as_ref()
            .is_some_and(|(lot, _)| !lot.facts.is_empty())
    );
    g.click(id(Page::People));
    g.settle();
    assert_eq!(g.click(id("follow")), [Action::ToggleFollow]);
    assert_eq!(g.panel.shown, Some(Page::People));
    assert_eq!(g.click(id("close lot")), [Action::Deselect]);
    // The middle of the window is map.
    g.ui.aim([640.0, 360.0]);
    assert!(!g.ui.covers_pointer());
}

#[test]
fn a_warning_opens_the_page_that_deals_with_it() {
    let mut g = Game::new();
    g.run_to(20);
    g.settle();
    assert_eq!(g.click(id(("warning", 0_usize))), []);
    assert_eq!(g.panel.page, Some(Page::Housing), "households lack homes");
}

#[test]
fn sheets_stay_apart_at_every_window_size() {
    let mut g = Game::new();
    g.run_to(20);
    g.panel.page = Some(Page::Treasury);
    g.review.select(Some(g.menu.town(g.menu.chosen())));
    for size in [
        [1280, 720],
        [900, 600],
        [1600, 900],
        [2560, 1080],
        [1024, 1366],
    ] {
        g.size = size;
        g.settle();
        let window = g.ui.window();
        let sheets = g.ui.sheets();
        // Goals make room for the page in a low window.
        let goals = usize::from(window.h >= 880.0);
        assert_eq!(
            sheets.len(),
            10 + goals,
            "page, dock, nation, figures, sky, menu, clock, lot, warnings, tray"
        );
        for (i, a) in sheets.iter().enumerate() {
            let inside = a.meet(window);
            assert!(
                a.w - inside.w < 0.5 && a.h - inside.h < 0.5,
                "{size:?} {a:?} leaves the window"
            );
            for b in &sheets[..i] {
                let shared: Rect = a.meet(*b);
                assert!(shared.w * shared.h < 1.0, "{size:?}: {a:?} covers {b:?}");
            }
        }
    }
}

/// No sheet leaves the window or covers another, and no text runs into text.
fn assert_tidy(g: &Game, what: &str) {
    let window = g.ui.window();
    let sheets = g.ui.sheets();
    for (i, a) in sheets.iter().enumerate() {
        let inside = a.meet(window);
        assert!(
            a.w - inside.w < 0.5 && a.h - inside.h < 0.5,
            "{what}: {a:?} leaves the window"
        );
        for b in &sheets[..i] {
            let shared = a.meet(*b);
            assert!(shared.w * shared.h < 1.0, "{what}: {a:?} covers {b:?}");
        }
    }
    assert_eq!(g.ui.crowded(), [""; 0], "{what}");
}

#[test]
fn a_new_game_asks_for_a_place_and_then_shows_the_first_steps() {
    use crate::review::Plan;
    use game_core::commands::Command;
    let mut g = Game::of(simulation::NEW_CITY_SCENARIO);
    let nation = g.live.player();
    let at = g.review.snapshot().promising_site(nation).unwrap();
    let abroad = Cell::new(900, 900).unwrap();
    let sizes = [[1280, 720], [900, 600], [1600, 900], [1024, 1366]];
    let each = || {
        let langs = Lang::ALL.into_iter().rev();
        langs.flat_map(move |l| sizes.map(|s| (l, s)))
    };
    for (lang, size) in each() {
        lang::set(lang);
        g.size = size;
        for (site, pointer) in [
            (None, (0.0, 0.0)),
            (Some(at), (500.0, 300.0)),
            (Some(abroad), (size[0] as f32 - 1.0, 1.0)),
        ] {
            g.review.set_plan(site.map(|at| Plan::Town(nation, at)));
            g.pointer = pointer;
            g.settle();
            let what = format!("{} {size:?} {site:?}", lang.code());
            assert_tidy(&g, &what);
            let label = g.ui.loose();
            assert_eq!(label.is_empty(), site.is_none(), "{what}: {label:?}");
            let window = g.ui.window();
            for (r, text) in &label {
                assert!(r.x >= 0.0 && r.right() <= window.w, "{what}: {text:?}");
                assert!(r.y >= 0.0 && r.bottom() <= window.h, "{what}: {text:?}");
            }
        }
        // Nothing to govern shows yet.
        assert!(g.ui.find(id(Page::Treasury)).is_none());
    }
    assert_eq!(g.click(id("show site")), [Action::ShowSite]);

    g.review.set_plan(None);
    g.live.submit(Command::FoundTown { nation, at }).unwrap();
    g.run_to(20);
    let steps = |g: &Game| {
        let data = PanelData::new(g.review.snapshot(), Some(&g.live));
        data.summary.unwrap().first_steps
    };
    assert_eq!(steps(&g).unwrap().homes, (0, 40));
    for (lang, size) in each() {
        lang::set(lang);
        g.size = size;
        g.settle();
        assert_tidy(&g, &format!("{} {size:?} first steps", lang.code()));
    }
    assert!(g.ui.find(id("show site")).is_none());
}

#[test]
fn stores_lie_in_a_tray_and_say_what_they_cost_and_want() {
    use crate::review::Plan;
    use game_core::commands::{Command, Store};
    let mut g = Game::of(simulation::NEW_CITY_SCENARIO);
    let nation = g.live.player();
    let at = g.review.snapshot().promising_site(nation).unwrap();
    g.live.submit(Command::FoundTown { nation, at }).unwrap();
    g.run_to(20);
    g.settle();
    assert_eq!(g.click(id(("section", Section::Stores))), []);
    g.settle();
    for store in Store::ALL {
        let tool = Some(Tool::Store(store));
        let tile = id(("tool", tool));
        if matches!(store, Store::Walkup | Store::Showroom) {
            assert_eq!(g.click(tile), [Action::SetTool(tool)]);
        } else {
            assert_eq!(g.ui.find(tile), None, "{store:?} wants a larger town");
        }
    }
    // Off every sheet, where the map takes the clicks.
    g.ui.aim([450.0, 200.0]);
    let middle = |cell: Cell| {
        let (x, z) = cell.origin().centimetres();
        [x, z].map(|v| v as f32 / 100.0 + 8.0)
    };
    let abroad = Cell::new(900, 900).unwrap();
    let sizes = [[1280, 720], [900, 600], [1600, 900], [2560, 1440]];
    for (lang, size) in Lang::ALL.into_iter().flat_map(|l| sizes.map(|s| (l, s))) {
        lang::set(lang);
        g.size = size;
        let corner = (size[0] as f32 - 1.0, 1.0);
        for (store, cell, pointer, lines) in [
            (Store::Walkup, at, (500.0, 300.0), 1),
            (Store::Walkup, abroad, corner, 2),
            (Store::Mall, at, corner, 2),
        ] {
            g.tool = Some(Tool::Store(store));
            g.review
                .set_plan(Some(Plan::store(nation, store, middle(cell))));
            g.pointer = pointer;
            g.settle();
            let what = format!("{} {size:?} {store:?} {cell:?}", lang.code());
            assert_tidy(&g, &what);
            // The price, and below it why not.
            let label = g.ui.loose();
            assert!(label.len() >= lines, "{what}: {label:?}");
            assert_eq!(label.len() > 1, lines > 1, "{what}: {label:?}");
            let window = g.ui.window();
            for (r, text) in &label {
                assert!(r.x >= 0.0 && r.right() <= window.w, "{what}: {text:?}");
                assert!(r.y >= 0.0 && r.bottom() <= window.h, "{what}: {text:?}");
            }
        }
    }
}

#[test]
fn a_tools_card_keeps_off_an_open_page() {
    let mut g = Game::new();
    g.run_to(20);
    g.panel.page = Some(Page::Treasury);
    g.review.select(Some(g.menu.town(g.menu.chosen())));
    // A hospital is still locked and has no card.
    let tools = tools()
        .into_iter()
        .filter(|t| *t != Tool::Service(Service::Hospital));
    // Over its tile in the first window, and beside the tray in the others.
    let sizes = [[1280, 720], [1600, 900], [2560, 1440]];
    for (tool, size) in tools.flat_map(|t| sizes.map(|s| (t, s))) {
        g.tool = Some(tool);
        g.size = size;
        g.settle();
        let sheets = g.ui.sheets();
        let goals = usize::from(g.ui.window().h >= 880.0);
        // A road and a zone bring the ways to draw them, too.
        let bar = usize::from(matches!(tool, Tool::Road(_) | Tool::Zone(_)));
        let wanted = 11 + goals + bar;
        assert_eq!(sheets.len(), wanted, "{tool:?}: the card joins the rest");
        for (i, a) in sheets.iter().enumerate() {
            for b in &sheets[..i] {
                let shared = a.meet(*b);
                assert!(
                    shared.w * shared.h < 1.0,
                    "{size:?} {tool:?}: {a:?} covers {b:?}"
                );
            }
        }
    }
}

#[test]
fn an_hour_and_a_weather_are_held_and_let_go() {
    let mut g = Game::new();
    assert!(g.ui.find(id(("hour", None::<Hold>))).is_none(), "closed");
    assert_eq!(g.click(id("sky")), []);
    g.settle();
    let mut wish = Wish::default();
    for hour in Hold::ALL.map(Some).into_iter().chain([None]) {
        wish.hour = hour;
        assert_eq!(g.click(id(("hour", hour))), [Action::SetSky(wish)]);
        g.sky.wish(wish);
    }
    wish.hour = Some(Hold::Dusk);
    g.sky.wish(wish);
    for weather in Weather::ALL.map(Some).into_iter().chain([None]) {
        wish.weather = weather;
        assert_eq!(g.click(id(("weather", weather))), [Action::SetSky(wish)]);
        g.sky.wish(wish);
    }
    g.click(id("close sky"));
    assert!(!g.panel.sky);
    g.click(id("sky"));
    g.click(id("sky"));
    assert!(!g.panel.sky, "the card closes what it opened");
}

#[test]
fn the_choice_of_weather_covers_nothing_and_reads_in_every_language() {
    let mut g = Game::new();
    g.run_to(20);
    g.review.select(Some(g.menu.town(g.menu.chosen())));
    g.panel.sky = true;
    for lang in Lang::ALL {
        lang::set(lang);
        for size in [[1280, 720], [900, 600], [1600, 900], [1024, 1366]] {
            g.size = size;
            g.settle();
            assert_eq!(g.ui.crowded(), [""; 0], "{} {size:?}", lang.code());
            let sheets = g.ui.sheets();
            for (i, a) in sheets.iter().enumerate() {
                for b in &sheets[..i] {
                    let shared = a.meet(*b);
                    assert!(shared.w * shared.h < 1.0, "{size:?}: {a:?} covers {b:?}");
                }
            }
        }
    }
}

#[test]
fn a_road_being_drawn_says_what_it_takes_beside_the_pointer() {
    use crate::{
        drafting::{Order, Work},
        lang::t,
        review::Plan,
    };
    use game_core::{net::middle, road::Course};
    let mut g = Game::new();
    g.tool = Some(Tool::Road(RoadKind::Street));
    g.settle();
    assert_eq!(g.ui.loose(), []);
    let town = g.menu.town(g.menu.chosen());
    let (x, z) = town.coordinates();
    let cell = |x, z| Cell::new(x, z).unwrap();
    // Along a street that is there, and into the lake.
    let paths = [(town, cell(x + 1, z)), (cell(73, 145), cell(73, 150))];
    for (i, (from, to)) in paths.into_iter().enumerate() {
        let order = Order {
            nation: g.live.player(),
            work: Work::Road(
                Course::straight(middle(from), middle(to)).unwrap(),
                RoadKind::Street,
            ),
            corners: [None; 3],
            bend: None,
            tip: None,
            points: 1,
            short: false,
            twins: [None; 3],
        };
        g.review.set_plan(Some(Plan::Road(Box::new(order))));
        let plan = &g.review.planned_road().unwrap().1;
        assert!(plan.refused.is_some(), "{plan:?}");
        let (bridge, slope) = (plan.bridge, plan.slope);
        assert_eq!(bridge > 0, i == 1);
        for lang in Lang::ALL.into_iter().rev() {
            lang::set(lang);
            // At the corners of the window the label stays inside it.
            for pointer in [(640.0, 300.0), (1279.0, 1.0), (1.0, 300.0)] {
                g.pointer = pointer;
                g.settle();
                let label = g.ui.loose();
                let over = t!("sketch.bridge", n = bridge);
                let says = label.iter().any(|l| l.1 == over);
                assert_eq!(says, i == 1, "{label:?}");
                let climbs = t!("sketch.slope", n = slope);
                let says = label.iter().any(|l| l.1.contains(&climbs));
                assert_eq!(says, slope > 0, "{slope}: {label:?}");
                assert!(label.len() >= 2 + i, "and why it cannot be: {label:?}");
                for (k, (r, text)) in label.iter().enumerate() {
                    let window = g.ui.window();
                    assert!(r.x >= 0.0 && r.right() <= window.w, "{text:?} at {r:?}");
                    assert!(r.y >= 0.0 && r.bottom() <= window.h, "{text:?} at {r:?}");
                    for (other, _) in &label[..k] {
                        let shared = r.meet(*other);
                        assert!(shared.w <= 0.0 || shared.h <= 2.0, "{label:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn text_keeps_apart_in_every_language() {
    let mut g = Game::new();
    let fee = crate::host::FeeChange {
        nation: g.live.player(),
        fee_minor: 6_000,
    };
    g.live.submit_fee(fee).unwrap();
    let _ = g.live.submit_fee(fee);
    g.run_to(1_200);
    g.review.select(Some(g.menu.town(g.menu.chosen())));
    // The tall window shows each page whole.
    for (lang, size) in Lang::ALL
        .into_iter()
        .flat_map(|l| [(l, [1280, 720]), (l, [1600, 900]), (l, [1280, 2600])])
    {
        lang::set(lang);
        g.size = size;
        g.settle();
        for page in Page::ALL {
            g.panel.page = Some(page);
            g.settle();
            assert_eq!(g.ui.crowded(), [""; 0], "{} {page:?}", lang.code());
        }
        for tool in tools() {
            g.tool = Some(tool);
            g.settle();
            assert_eq!(g.ui.crowded(), [""; 0], "{} {tool:?}", lang.code());
        }
        g.tool = None;
        for name in LAYERS {
            g.review.set_layer(MapLayer::named(name));
            g.settle();
            assert_eq!(g.ui.crowded(), [""; 0], "{} {name}", lang.code());
        }
        g.review.set_layer(None);
        g.panel.menu = true;
        g.settle();
        assert_eq!(g.ui.crowded(), [""; 0], "{} menu", lang.code());
        g.panel.menu = false;
    }
}

#[test]
fn a_tiny_window_still_draws() {
    let mut g = Game::new();
    g.run_to(20);
    g.review.select(Some(g.menu.town(g.menu.chosen())));
    g.tool = Some(Tool::Zone(Zone::Commercial));
    for size in [[1, 1], [160, 90], [300, 150]] {
        g.size = size;
        for page in Page::ALL {
            g.panel.page = Some(page);
            g.settle();
        }
        g.panel.menu = true;
        g.settle();
        g.panel.menu = false;
    }
}

/// The start screen, or the page of a new game.
fn start(ui: &mut Ui, menu: &Menu) -> Vec<Action> {
    ui.begin(SIZE, 1.0, 0.05);
    let actions = start_screen(ui, &menu_input(menu));
    ui.end();
    actions
}

#[track_caller]
fn click(ui: &mut Ui, menu: &Menu, control: Id) -> Vec<Action> {
    start(ui, menu);
    start(ui, menu);
    let r = ui.find(control).expect("the control shows");
    ui.aim([r.cx(), r.cy()]);
    ui.press();
    ui.release();
    start(ui, menu)
}

#[test]
fn the_title_menu_follows_the_keyboard_with_a_stationary_pointer() {
    use winit::keyboard::NamedKey;

    let dir = tempfile::tempdir().unwrap();
    let menu = Menu::new(simulation::NEW_CITY_SCENARIO, dir.path().to_path_buf()).unwrap();
    let mut ui = Ui::default();
    start(&mut ui, &menu);
    let first = ui.find(id("new game")).unwrap();
    assert!(first.y > ui.window().cy());
    ui.aim([first.cx(), first.cy()]);
    start(&mut ui, &menu);
    assert!(ui.named(NamedKey::ArrowDown));
    start(&mut ui, &menu);
    assert!(ui.named(NamedKey::Enter));
    assert_eq!(start(&mut ui, &menu), [Action::BrowseSaves]);
    assert!(ui.named(NamedKey::ArrowUp));
    start(&mut ui, &menu);
    assert!(ui.named(NamedKey::Enter));
    assert_eq!(start(&mut ui, &menu), [Action::Plan]);
}

#[test]
fn the_start_screen_offers_a_new_game_and_saved_ones() {
    let dir = tempfile::tempdir().unwrap();
    let mut menu = Menu::new(simulation::TERM_SCENARIO, dir.path().to_path_buf()).unwrap();
    let mut ui = Ui::default();
    assert_eq!(click(&mut ui, &menu, id("settings")), [Action::Settings]);
    menu.settings();
    for lang in Lang::ALL.into_iter().rev() {
        let chosen = click(&mut ui, &menu, id(("language", lang)));
        assert_eq!(ui.crowded(), [""; 0], "{}", lang::current().code());
        let new = (lang != lang::current()).then_some(Action::Speak(lang));
        assert_eq!(chosen, Vec::from_iter(new));
        menu.speak(lang).unwrap();
        assert_eq!(lang::stored(dir.path()), Some(lang), "it holds next time");
    }
    for size in [Size::Small, Size::Large, Size::Medium] {
        let chosen = click(&mut ui, &menu, id(("size", size)));
        assert_eq!(chosen, [Action::Resize(size)]);
        let before = ui.window().w;
        ui.set_size(size);
        start(&mut ui, &menu);
        assert_ne!(ui.window().w, before);
        assert_eq!(ui.crowded(), [""; 0], "{size:?}");
        menu.resize(size).unwrap();
        assert_eq!(menu.size(), size, "it holds next time");
    }
    assert_eq!(click(&mut ui, &menu, id("back")), [Action::Leave]);
    menu.leave();
    assert_eq!(click(&mut ui, &menu, id("new game")), [Action::Plan]);
    assert_eq!(
        click(&mut ui, &menu, id("load game")),
        [Action::BrowseSaves]
    );
    menu.browse_saves();
    start(&mut ui, &menu);
    assert_eq!(ui.find(id(("Load", 1_usize))), None, "nothing to load");
    let live = menu.new_game();
    menu.save(&live, 1).unwrap();
    let load = click(&mut ui, &menu, id(("Load", 1_usize)));
    assert_eq!(load, [Action::Load(1)]);
    assert_eq!(click(&mut ui, &menu, id("back")), [Action::Leave]);
    menu.leave();
    assert_eq!(click(&mut ui, &menu, id("quit")), [Action::Quit]);
}

#[test]
fn a_new_game_is_set_up_and_starts_when_its_map_is_there() {
    let dir = tempfile::tempdir().unwrap();
    let mut menu = Menu::new(simulation::NEW_CITY_SCENARIO, dir.path().to_path_buf()).unwrap();
    let mut ui = Ui::default();
    menu.plan(7);
    // The drawn map needs no making, so the test does not wait long.
    let drawn = click(&mut ui, &menu, id(("form", Form::ALL.len())));
    assert_eq!(drawn, [Action::Change(Change::Form(None))]);
    menu.change(Change::Form(None));
    let nation = |n| NationId::new(n).unwrap();
    let three = click(&mut ui, &menu, id(("seat", 3_u32, Seat::You)));
    assert_eq!(three, [Action::Change(Change::Seat(nation(3), Seat::You))]);
    menu.change(Change::Seat(nation(3), Seat::You));
    let mines = click(&mut ui, &menu, id(("strength", 2_u32, 1_usize)));
    let mines_of_two = Change::Strength(nation(2), Strength::Mines);
    assert_eq!(mines, [Action::Change(mines_of_two)]);
    menu.change(mines_of_two);
    start(&mut ui, &menu);
    let out = ui.find(id(("seat", 1_u32, Seat::Out)));
    assert_eq!(out, None, "the drawn map takes all four");
    assert_eq!(
        click(&mut ui, &menu, id("another map")),
        [Action::AnotherMap]
    );
    assert_eq!(click(&mut ui, &menu, id("start")), [Action::NewGame]);
    assert!(
        menu.start().is_none() && menu.eager(),
        "it waits for the map"
    );
    start(&mut ui, &menu);
    assert_eq!(ui.find(id("start")), None, "once is enough");
    let until = std::time::Instant::now() + Duration::from_secs(60);
    while !menu.poll() {
        assert!(std::time::Instant::now() < until, "no map came");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(menu.made().unwrap().facts.len(), 4);
    for lang in Lang::ALL.into_iter().rev() {
        lang::set(lang);
        for size in [Size::Small, Size::Large, Size::Medium] {
            ui.set_size(size);
            for (form, riches, strength) in [
                (Some(Form::Continent), Riches::Balanced, Strength::Mixed),
                (Some(Form::Islands), Riches::Uneven, Strength::Mines),
                (Some(Form::InlandSea), Riches::Scarce, Strength::Farms),
                (Some(Form::Peninsulas), Riches::Plenty, Strength::Fishing),
                (None, Riches::Balanced, Strength::Woods),
            ] {
                menu.change(Change::Form(form));
                menu.change(Change::Riches(riches));
                menu.change(Change::Seat(nation(4), Seat::Out));
                (1..=4).for_each(|n| menu.change(Change::Strength(nation(n), strength)));
                start(&mut ui, &menu);
                start(&mut ui, &menu);
                assert_eq!(ui.crowded(), [""; 0], "{} {form:?} {size:?}", lang.code());
                let sheet = ui.sheets()[0];
                let form = ui.find(id(("form", 0_usize))).unwrap();
                let seed = ui.find(id("seed")).unwrap();
                let last = ui.find(id(("seat", 4_u32, Seat::You))).unwrap();
                assert!(form.right() < last.x && last.right() < seed.x);
                assert!(
                    last.bottom() + 40.0 < sheet.bottom(),
                    "{last:?} in {sheet:?}"
                );
            }
        }
        menu.change(Change::Seat(nation(4), Seat::Ai));
    }
    // Back to what the map was made for: it is still there.
    menu.change(Change::Riches(Riches::Balanced));
    (1..=4).for_each(|n| menu.change(Change::Strength(nation(n), Strength::Mixed)));
    menu.change(mines_of_two);
    assert_eq!(menu.progress(), None);
    start(&mut ui, &menu);
    assert_eq!(ui.crowded(), [""; 0]);
    let live = menu.start().expect("the map is there");
    assert_eq!(live.player(), nation(3));
    menu.save(&live, 1).unwrap();
    assert_eq!(click(&mut ui, &menu, id("leave setup")), [Action::Leave]);
    menu.leave();
    assert!(menu.game().is_none());
    let loaded = menu.load(1).expect("a game that was set up loads");
    assert_eq!(loaded.snapshot(), live.snapshot());
}

#[test]
fn the_report_explains_any_nation() {
    let mut g = Game::new();
    g.live.set_speed(4);
    while !g.live.finished() {
        g.live.frame(Duration::from_secs(1)).unwrap();
    }
    g.review.replace_current(g.live.snapshot());
    for lang in Lang::ALL.into_iter().rev() {
        lang::set(lang);
        g.settle();
        assert_eq!(g.ui.crowded(), [""; 0], "{}", lang.code());
    }
    assert_eq!(g.click(id(("result", 3_u32))), []);
    assert_eq!(g.panel.explained, NationId::new(3));
    assert_eq!(g.click(id("Main menu")), [Action::MainMenu]);
}
