//! What the interface is given to show, worked out from the session.
use crate::{
    camera::{self, Camera},
    drafting::{Corner, Drawing, Order, Work},
    focus::focus_point,
    governor,
    guides::{degrees, turned},
    host::Live,
    menu::Menu,
    models::Country,
    portraits::Picture,
    review::{Plan, Review},
    sky, terrain,
    tools::{Brush, Tool},
    ui,
};
use game_core::{NationId, curve::Point};
use simulation::Snapshot;

/// Nation labels appear from the scale where trees give way to terrain shading.
const LABEL_METRES_PER_PIXEL: f32 = 2.5;

/// Fewer movers than this in a year draw no arrow.
const FLOW_RESIDENTS: u32 = 10;

pub fn menu_input(menu: &Menu) -> ui::MenuInput<'_> {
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

/// Pictures that the interface shows and that change: what stands on the chosen lot, and
/// the stores that the player may place.
pub fn pictures(review: &Review, player: Option<NationId>) -> Vec<Picture> {
    let rules = review.snapshot().public_works_rules();
    let stores = player.zip(rules).into_iter().flat_map(|(player, rules)| {
        let own = Country::of(player);
        rules.stores.keys().map(move |&s| Picture::Store(own, s))
    });
    review.picture().into_iter().chain(stores).collect()
}

/// Summaries computed once per frame so the panel can borrow them.
pub struct PanelData {
    pub home: Option<NationId>,
    pub summary: Option<governor::NationSummary>,
    pub baseline: Option<governor::NationSummary>,
    pub report: Option<simulation::TermReport>,
}

impl PanelData {
    pub fn new(snapshot: &Snapshot, live: Option<&Live>) -> Self {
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
    pub fn input<'a>(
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
                points: review.drawn_road().map_or(0, |o| o.points),
                brush,
                sketch: sketch(review, pointer, overlay),
                painted: painted(review, pointer),
                placing: review.placing().map(|plan| ui::Placing {
                    at: pointer.into(),
                    cost_minor: plan.price_minor,
                    refused: plan.outcome.err(),
                }),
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

/// Each nation's name, score and rank over its town or its land, and who moved
/// between them in the last year, at national scale only.
pub fn map_overlay(review: &Review, camera: &Camera, player: Option<NationId>) -> ui::MapOverlay {
    let snapshot = review.snapshot();
    let mut overlay = ui::MapOverlay {
        aids: review.drawn_road().map(|order| aids(order, camera)),
        ..ui::MapOverlay::default()
    };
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

/// Where a place on the ground is seen, or something so many metres over it.
fn seen(camera: &Camera, [x, z]: [f32; 2], rise: f32) -> Option<[f32; 2]> {
    let (w, h) = camera.viewport();
    let [x, y, z] = terrain::point(x, z);
    let (x, y) = camera.project([x, y + rise, z]);
    // Far outside the window a line has no use, and behind the eye no place.
    let near = x.abs() < 4.0 * w as f32 && y.abs() < 4.0 * h as f32;
    near.then_some([x, y])
}

/// The rim of the brush at the pointer, where the tool in hand paints with one
/// that is wider than a square.
pub fn brush_rim(
    camera: &Camera,
    (tool, brush): (Option<Tool>, Brush),
    (x, y): (f32, f32),
) -> Vec<[f32; 2]> {
    let reach = brush.reach().filter(|&r| r > 0.0);
    let (Some(Tool::Zone(_)), Some(reach)) = (tool, reach) else {
        return Vec::new();
    };
    let Some([x, _, z]) = camera.ground_point(x, y) else {
        return Vec::new();
    };
    const PARTS: u8 = 48;
    let on = |k: u8| {
        let (s, c) = (f32::from(k) / f32::from(PARTS) * std::f32::consts::TAU).sin_cos();
        seen(camera, [x + reach * c, z + reach * s], 0.0)
    };
    (0..=PARTS)
        .map(on)
        .collect::<Option<_>>()
        .unwrap_or_default()
}

/// The lines and corners of a road that is being drawn, as they are seen.
fn aids(order: &Order, camera: &Camera) -> ui::Aids {
    let (w, h) = camera.viewport();
    let seen = |p: Point, rise: u8| {
        let at = [p.x, p.z].map(|v| v as f32 / 100.0);
        seen(camera, at, f32::from(rise))
    };
    // The ground rises and falls under a line.
    let line = |from: Point, to: Point| -> Vec<[f32; 2]> {
        let parts = (from.distance(to) / 800).clamp(1, 60);
        let on = |k: i64| from.along(from.to(to), from.distance(to) * k / parts);
        (0..=parts).filter_map(|k| seen(on(k), 0)).collect()
    };
    let tip = order.tip;
    let guides = tip.into_iter().flat_map(|t| t.guides).flatten();
    let start = match order.work {
        Work::Road(course, _) => Some(course.ends()[0]),
        _ => None,
    };
    let legs = start.zip(order.bend).zip(tip);
    let legs = legs.map(|((start, bend), tip)| [line(start, bend), line(bend, tip.at)]);
    let inside = |[x, y]: [f32; 2]| {
        (camera.left_inset()..w as f32).contains(&x) && (0.0..h as f32).contains(&y)
    };
    let corner = |own: &Corner| {
        let [x, y] = seen(own.at, 0).filter(|&at| inside(at))?;
        // As large on the screen from near and from afar.
        let reach = (camera.pixel_on_ground(x, y) * 52.0).clamp(6.0, 200.0) * 100.0;
        let turn = degrees(own.ways[0], own.ways[1]);
        let at = |share: f64, far: f32| {
            let way = turned(own.ways[0], turn * share);
            seen(own.at.along(way, (reach * far) as i64), 0)
        };
        let rim = if own.degrees() == 90 {
            // A square corner is a square.
            let [a, b] = [0.0, 1.0].map(|share| at(share, 0.7));
            vec![a?, at(0.5, 0.7 * std::f32::consts::SQRT_2)?, b?]
        } else {
            let points = (0..=12).map(|k| at(f64::from(k) / 12.0, 1.0));
            points.collect::<Option<_>>()?
        };
        Some(ui::CornerMark {
            rim,
            label: at(0.5, 1.75)?,
            degrees: own.degrees(),
        })
    };
    ui::Aids {
        guides: guides.map(|g| line(g.from, g.to)).collect(),
        legs: legs.into_iter().flatten().collect(),
        corners: order.corners.iter().flatten().filter_map(corner).collect(),
        tip: tip.and_then(|t| Some((seen(t.at, t.rise)?, t.road.is_some()))),
    }
}

/// What the road being drawn would take, once it has begun.
fn sketch(review: &Review, pointer: (f32, f32), overlay: &ui::MapOverlay) -> Option<ui::Sketch> {
    let (order, answer) = review.planned_road()?;
    let angle = order.corners[0].map(|c| c.degrees());
    let squares = order.whole_squares();
    let shown = |n: &u16| {
        let aids = overlay.aids.iter().flat_map(|a| &a.corners);
        aids.map(|c| c.degrees).any(|own| own == *n)
    };
    Some(ui::Sketch {
        at: pointer.into(),
        // A length that is cut off below a metre would not agree with them.
        metres: squares
            .map(|n| n * 8)
            .filter(|n| n.abs_diff(answer.metres) <= 1)
            .unwrap_or(answer.metres),
        angle: angle.filter(|n| !shown(n)),
        squares,
        slope: answer.slope,
        high: order.high(),
        short: order.short,
        bridge: answer.bridge,
        cost_minor: answer.cost_minor,
        homes: answer.homes,
        jobs: answer.jobs,
        refused: answer.refused,
        alone: answer.alone,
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
pub fn home_nation(snapshot: &Snapshot, live: Option<&Live>) -> Option<NationId> {
    live.map(Live::player)
        .or_else(|| snapshot.nations().first().copied())
}
