//! What the interface is given to show, worked out from the session.
use crate::{
    camera::{self, Camera},
    drafting::Drawing,
    focus::focus_point,
    governor,
    host::Live,
    menu::Menu,
    review::{Plan, Review},
    sky, terrain,
    tools::{Brush, Tool},
    ui,
};
use game_core::NationId;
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

/// Each nation's name, score and rank over its town or its land, and who moved
/// between them in the last year, at national scale only.
pub fn map_overlay(review: &Review, camera: &Camera, player: Option<NationId>) -> ui::MapOverlay {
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
