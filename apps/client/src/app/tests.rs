use super::*;
use crate::{
    drafting::Shape,
    focus::menu_view,
    host::{AiSeats, Status},
    models,
    newgame::NewGame,
    palette,
    render::{self, Quality, Renderer},
    review::Plan,
    scene::{self, ViewParams},
    terrain, tools,
};
use game_core::{
    commands::{Rejection, Store, Zone},
    curve::Point,
    grid::{Area, Cell, CellUse},
    road::RoadKind::{self, Avenue, Street},
};
use simulation::{Simulation, StructureState};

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
    let name = "app::tests::another_map_and_back";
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
        self.left_down();
        self.left_up();
    }

    /// Without a turn of the view.
    fn right_click(&mut self) {
        self.orbit = Some(Press::new(self.cursor));
        self.right_up();
    }

    /// Lots lie along their road and not on the squares of the map.
    fn point_at(&mut self, [x, z]: [f32; 2]) {
        self.moved(self.camera.project(terrain::point(x, z)));
    }

    fn click_at(&mut self, at: [f32; 2]) {
        self.point_at(at);
        self.left_down();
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
        app_on(scenario, (24, 85), LAND_HALF_HEIGHT, seats)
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
    app.hover(35, 87);
    let Some(&Plan::Town(_, beside)) = app.review.plan() else {
        panic!("a harbour lies near");
    };
    assert_ne!(beside, Cell::new(35, 87).unwrap());
    assert_eq!(refused(&app), None);
    // The town shows where it would be before the click.
    app.hover(24, 85);
    let at = Cell::new(24, 85).unwrap();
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
    app.click(24, 85);
    assert_eq!(shown(&app), 0);
    assert_eq!(app.statuses(), [Status::Applied]);
    assert_eq!(app.use_at(23, 85), CellUse::Square);
    assert!(app.use_at(24, 85).is_paved());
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
    app.left_down();
    app.hover(71, 125);
    app.hover(71, 128);
    let (_, answer) = app.review.planned_road().expect("a drag shows its price");
    assert!(answer.cost_minor > 0 && answer.metres > 100, "{answer:?}");
    app.left_up();
    assert_eq!(app.use_at(71, 128), CellUse::Road(Street));
    assert!(app.draft.is_empty());
    // So are two clicks, and it takes hold of the end that is there. The next
    // road goes on from its end, until a right click.
    app.click(71, 128);
    app.hover(76, 128);
    app.click(76, 128);
    assert_eq!(app.use_at(75, 128), CellUse::Road(Street));
    assert!(!app.draft.is_empty());
    app.hover(79, 131);
    assert!(app.review.planned_road().is_some());
    app.right_click();
    assert!(app.draft.is_empty());
    assert_eq!(app.tool, Some(Tool::Road(Street)));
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
    app.right_click();
    app.click(82, 128);
    app.take(Some(Tool::Road(Avenue)));
    app.click(82, 122);
    assert_eq!(app.use_at(82, 123), CellUse::Road(Avenue));
    assert_eq!(app.statuses(), [Status::Applied; 3]);
    assert!(app.review.planned_road().is_none());
    // A right click ends it, and one with nothing drawn puts the tool away.
    for _ in 0..2 {
        assert!(app.tool.is_some());
        app.right_click();
    }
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
fn a_road_climbs_as_far_as_it_can_and_another_meets_it_in_the_air() {
    let mut app = app();
    app.live.as_mut().unwrap().set_paused(true);
    app.take(Some(Tool::Road(Street)));
    app.click(71, 119);
    let mut raised = app.drawing;
    raised.level = 9;
    app.draw_as(raised);
    // 48 m are too short for 9 m, and it says so instead of a refusal.
    app.hover(71, 122);
    let (order, answer) = app.review.planned_road().unwrap();
    assert_eq!((order.short, answer.refused), (true, None));
    assert_eq!(order.high(), Some(6));
    app.hover(71, 128);
    let (order, _) = app.review.planned_road().unwrap();
    assert_eq!((order.short, order.high()), (false, Some(9)));
    app.click(71, 128);
    app.click(71, 138);
    app.right_click();
    // From the side, as high.
    app.click(78, 133);
    app.click(71, 133);
    assert!(app.draft.is_empty(), "it met the raised road");
    assert_eq!(app.statuses(), [Status::Applied; 3]);
    let snapshot = app.review.snapshot();
    let net = snapshot.land_use().net();
    let joint = net.nodes().find(|(_, own)| {
        let high = own.iter().all(|&id| net.get(id).unwrap().rise == [9, 9]);
        own.len() == 3 && high
    });
    assert!(joint.is_some());
}

#[test]
fn a_flyover_is_two_clicks_and_a_second_road_runs_beside_it() {
    let mut app = app();
    app.live.as_mut().unwrap().set_paused(true);
    app.take(Some(Tool::Road(Street)));
    app.click(71, 119);
    app.click(71, 140);
    app.right_click();
    let count = |app: &App| app.review.snapshot().land_use().net().iter().count();
    let before = count(&app);
    app.take(Some(Tool::Road(RoadKind::Carriageway)));
    app.draw_as(Drawing {
        shape: Shape::Over,
        twin: true,
        ..app.drawing
    });
    app.click(62, 131);
    app.hover(80, 131);
    let (order, answer) = app.review.planned_road().unwrap();
    assert_eq!((order.high(), answer.refused), (Some(6), None));
    app.click(80, 131);
    assert_eq!(app.statuses().len(), 7);
    assert!(app.statuses().iter().all(|s| *s == Status::Applied));
    assert_eq!(count(&app), before + 6, "the street below stays whole");
    // Traffic runs both ways: one road goes east, the other one west.
    let snapshot = app.review.snapshot();
    let net = snapshot.land_use().net();
    let fast = net.iter().map(|r| r.1);
    let fast = fast.filter(|r| r.kind == RoadKind::Carriageway);
    let east = fast.filter(|r| r.curve.c.x > r.curve.a.x).count();
    assert_eq!(east, 3);
}

#[test]
fn a_ring_takes_the_place_of_the_roads_in_it() {
    let mut app = app();
    app.live.as_mut().unwrap().set_paused(true);
    app.take(Some(Tool::Road(Street)));
    for (a, b) in [((71, 119), (71, 140)), ((64, 130), (80, 130))] {
        app.click(a.0, a.1);
        app.click(b.0, b.1);
        app.right_click();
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
    app.left_down();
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
    app.brush = Brush::Block;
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
    app.left_down();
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
    app.brush = Brush::Small;
    app.point_at([1_180.0, ROW]);
    app.left_down();
    app.point_at([1_212.0, ROW]);
    app.left_up();
    assert_eq!(zone(&app, 1_196.0), Zone::Commercial);
    assert_eq!(zone(&app, 1_232.0), Zone::Unzoned);
    assert!(app.stroke.is_empty(), "the next one starts anew");
}

#[test]
fn a_zone_in_hand_is_a_brush_that_paints_while_the_button_is_held() {
    let mut app = app();
    app.live.as_mut().unwrap().set_paused(true);
    let squares = |app: &App| match app.review.plan() {
        Some(Plan::Zone { squares, frame, .. }) => {
            assert!(frame.is_none(), "no frame to draw");
            squares.clone()
        }
        other => panic!("no zone: {other:?}"),
    };
    app.take(Some(Tool::Zone(Zone::Commercial)));
    // Pointing shows the ground under the brush, not a whole block.
    app.point_at([1_180.0, 1_930.0]);
    let under = squares(&app).len();
    assert!((4..=12).contains(&under), "{under}");
    // The squares light up on the way and stay lit behind the pointer.
    app.left_down();
    let mut last = squares(&app);
    for x in [1_200.0, 1_220.0, 1_240.0] {
        app.point_at([x, 1_930.0]);
        let now = squares(&app);
        assert!(now.len() > last.len());
        assert!(last.iter().all(|s| now.contains(s)), "none goes out again");
        last = now;
    }
    assert_eq!(app.statuses(), []);
    app.left_up();
    assert!(app.statuses().iter().all(|s| *s == Status::Applied));
    let s = app.live.as_ref().unwrap().snapshot();
    for square in &last {
        assert_eq!(s.land_use().zone_at(square.at), Zone::Commercial);
    }
}

#[test]
fn a_store_is_built_where_and_as_it_was_shown() {
    let scenario = simulation::NEW_CITY_SCENARIO;
    let mut app = app_on(scenario, (28, 85), 90.0, AiSeats::Off);
    app.click(24, 85);
    assert_eq!(app.statuses(), [Status::Applied], "a town");
    let made = |app: &App| -> Vec<scene::Instance> {
        let own = |i: &&scene::Instance| matches!(i.key, scene::VisualKey::Made { .. });
        app.review
            .scene()
            .instances
            .iter()
            .filter(own)
            .copied()
            .collect()
    };
    let red = |app: &App| {
        let own = |i: &scene::Instance| i.key.upright() == scene::VisualKey::Razed;
        app.review.scene().instances.iter().any(own)
    };
    assert_eq!(made(&app), []);
    app.live.as_mut().unwrap().set_paused(true);
    app.take(Some(Tool::Store(Store::Showroom)));
    // In the sea it says why not, and a click there orders nothing.
    app.hover(15, 85);
    let placing = app.review.placing().unwrap();
    assert_eq!(placing.outcome, Err(Rejection::NoEligibleSite));
    assert!(made(&app).is_empty() && red(&app), "the ground it wants");
    app.click(15, 85);
    assert_eq!(app.statuses(), [Status::Applied]);
    // Beside the road stands the building itself, before anything is ordered.
    app.hover(29, 86);
    let placing = app.review.placing().unwrap();
    assert_eq!(placing.outcome, Ok(()));
    assert!(placing.price_minor > 0);
    let (cell, _) = placing.site.unwrap();
    let shown = made(&app);
    assert!(!shown.is_empty() && !red(&app));
    app.click(29, 86);
    assert_eq!(app.statuses(), [Status::Applied; 2]);
    app.take(None);
    let until = |app: &mut App, tick: u64| {
        let live = app.live.as_mut().unwrap();
        live.set_paused(false);
        while live.snapshot().tick().get() < tick {
            live.frame(std::time::Duration::from_millis(50)).unwrap();
        }
        app.review.replace_current(live.snapshot());
    };
    until(&mut app, 100);
    assert_eq!(made(&app), [], "there is only its site");
    until(&mut app, 450);
    assert_eq!(made(&app), shown, "it looks as it was shown");
    let built = app.review.snapshot().world_view().parcel(cell).occupant;
    let store = built.and_then(|b| match b.state {
        StructureState::Firm { store, .. } => store,
        _ => None,
    });
    assert_eq!(store, Some(Store::Showroom));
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
    assert!(!app.draft.is_empty(), "the next one goes on from there");
    app.key(KeyCode::Escape);
    assert!(app.draft.is_empty() && app.tool.is_some());
}

/// Where the road that is being drawn ends, in metres.
fn tip(app: &App) -> [f32; 2] {
    let at = app.review.drawn_road().and_then(|o| o.tip).unwrap().at;
    [at.x as f32 / 100.0, at.z as f32 / 100.0]
}

#[test]
fn the_end_of_a_road_stays_at_the_pointer_from_near_and_from_afar() {
    for (half_height, moves) in [(40.0, 0.5), (150.0, 0.25)] {
        let mut app = app_on(
            simulation::GRID_SCENARIO,
            (74, 130),
            half_height,
            AiSeats::Off,
        );
        app.take(Some(Tool::Road(Street)));
        // Open land, off every round angle.
        app.click_at([1_180.0, 2_080.0]);
        let (mut ends, mut farthest) = (std::collections::BTreeSet::new(), 0.0_f32);
        const STEPS: usize = 120;
        for i in 0..STEPS {
            // Two pixels at a time.
            app.moved((900.0 + 2.0 * i as f32, 520.0));
            let (at, there) = (tip(&app), app.ground(app.cursor).unwrap());
            let pixel = app.camera.pixel_on_ground(app.cursor.0, app.cursor.1);
            farthest = farthest.max((at[0] - there[0]).hypot(at[1] - there[1]) / pixel);
            ends.insert(at.map(|v| (v * 100.0) as i32));
        }
        // It rests on a line or a length now and then, never far away.
        assert!(farthest < 30.0, "{farthest} pixels at {half_height}");
        let share = ends.len() as f32 / STEPS as f32;
        assert!(share > moves, "{} places at {half_height}", ends.len());
    }
}

#[test]
fn a_road_that_leads_nowhere_shows_its_squares_and_says_so() {
    let mut app = app();
    app.take(Some(Tool::Road(Street)));
    let answer = |app: &App| {
        let order = *app.review.drawn_road().unwrap();
        order.answer(app.review.snapshot())
    };
    app.click(66, 130);
    app.hover(76, 130);
    let alone = answer(&app);
    assert_eq!(alone.refused, None);
    assert!(alone.alone && alone.shown.squares.is_empty());
    assert!(alone.shown.faint.len() > 100, "{}", alone.shown.faint.len());
    // From the street above it the same land counts at once.
    app.draft.clear();
    app.click(71, 119);
    app.hover(71, 130);
    let joined = answer(&app);
    assert_eq!(joined.refused, None);
    assert!(!joined.alone && joined.shown.faint.is_empty());
    assert!(joined.shown.squares.len() > 100);
    // It leaves the street at a right angle.
    let order = app.review.drawn_road().unwrap();
    assert_eq!(order.corners[0].map(|c| c.degrees()), Some(90));
}

/// Turn, zoom and move the view with the pointer at rest.
fn move_view(app: &mut App) {
    app.camera.zoom_at(300.0, 200.0, 0.6);
    app.camera.orbit(0.4, 0.1);
    app.camera.drive(0.6, -0.5, 0.0, 0.0, 0.3);
    app.camera.settle();
    app.show_plan();
}

#[test]
fn what_a_drag_began_stays_on_the_ground_while_the_view_moves() {
    let mut app = app();
    app.live.as_mut().unwrap().set_paused(true);
    app.take(Some(Tool::Road(Street)));
    let start = |app: &App| match app.review.drawn_road().unwrap().work {
        crate::drafting::Work::Road(course, _) => course.ends()[0],
        other => panic!("no road: {other:?}"),
    };
    // On open land, where nothing but the ground holds it.
    app.point_at([1_183.0, 2_045.0]);
    app.left_down();
    app.point_at([1_230.0, 2_071.0]);
    let (began, ended) = (start(&app), tip(&app));
    move_view(&mut app);
    assert_eq!(start(&app), began, "the view moved, the road did not");
    assert_ne!(tip(&app), ended, "its end stays at the pointer");
    // It is laid from there too.
    app.point_at([1_230.0, 2_071.0]);
    app.left_up();
    assert_eq!(app.statuses(), [Status::Applied]);
    let net = app.review.snapshot().land_use().net().clone();
    assert_eq!(net.at_node(began).len(), 1);
    // A click counts where the button went down.
    app.point_at([1_183.0, 1_985.0]);
    app.left_down();
    let there = app.ground(app.cursor).unwrap();
    move_view(&mut app);
    app.left_up();
    app.point_at([1_120.0, 1_985.0]);
    let at = start(&app);
    let off = (at.x as f32 / 100.0 - there[0]).hypot(at.z as f32 / 100.0 - there[1]);
    assert!(off < 5.0, "{off} metres away");
}

#[test]
fn the_frame_of_a_zone_stays_where_it_began_while_the_view_moves() {
    let mut app = app();
    app.live.as_mut().unwrap().set_paused(true);
    app.brush = Brush::Block;
    app.take(Some(Tool::Zone(Zone::Offices)));
    let squares = |app: &App| match app.review.plan() {
        Some(Plan::Zone { squares, .. }) => squares.clone(),
        other => panic!("no zone: {other:?}"),
    };
    app.hover(74, 122);
    app.left_down();
    app.hover(77, 118);
    let before = squares(&app);
    assert!(!before.is_empty());
    move_view(&mut app);
    app.hover(77, 118);
    assert!(
        squares(&app) == before,
        "the same corners, the same squares"
    );
}
