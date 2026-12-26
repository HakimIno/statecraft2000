//! A tool with the points that it is given, and what they make on the map.
use crate::{
    drafting::{Aimed, Draft, Drawing, Shape},
    guides::Snaps,
    review::{Plan, Review},
    tools::{Brush, Tool},
    zones,
};
use game_core::{
    NationId,
    commands::{Store, Zone},
    grid::Density,
    road::{HEADROOM, RoadKind},
};
use std::error::Error;

/// A tool, how roads are drawn and the points that it is given, in metres:
/// clicks for a road, or two corners of the lots that a zone takes.
pub type Course = (Tool, Drawing, Vec<[f32; 2]>);

/// Clicks of a player who draws road upon road.
pub fn is_road(tool: Tool, drawing: &Drawing) -> bool {
    matches!(tool, Tool::Road(_)) && drawing.shape != Shape::Replace
}

/// Metres that a pixel covers where points come from the command line.
const PIXEL: f32 = 0.1;

pub fn course(tool: &str, points: &str) -> Result<Course, Box<dyn Error>> {
    let (tool, held) = match tool.strip_suffix("+guides") {
        Some(tool) => (tool, true),
        None => (tool, false),
    };
    let (tool, twin) = match tool.strip_suffix("+twin") {
        Some(tool) => (tool, true),
        None => (tool, false),
    };
    let (tool, level) = tool.split_once('@').unwrap_or((tool, "0"));
    let (tool, shape) = tool.split_once('/').unwrap_or((tool, "straight"));
    let level: u8 = level.parse()?;
    let drawing = Drawing {
        twin,
        span: level.max(HEADROOM),
        shape: match shape {
            "straight" => Shape::Straight,
            "curve" => Shape::Curve,
            "chain" => Shape::Chain,
            "over" => Shape::Over,
            "grid" => Shape::Grid,
            "round" => Shape::Round,
            "replace" => Shape::Replace,
            _ => return Err(format!("no way to draw {shape}").into()),
        },
        level,
        // The points say exactly where it goes, unless lines may hold them.
        snaps: if held { Snaps::ALL } else { Snaps::NONE },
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
        "walkup" => Tool::Store(Store::Walkup),
        "showroom" => Tool::Store(Store::Showroom),
        "parade" => Tool::Store(Store::Parade),
        "terraces" => Tool::Store(Store::Terraces),
        "department" => Tool::Store(Store::Department),
        "rotunda" => Tool::Store(Store::Rotunda),
        "arcade" => Tool::Store(Store::Arcade),
        "mall" => Tool::Store(Store::Mall),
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

/// What lies at a point of the ground for a tool that follows roads. A pixel
/// there covers so many metres.
pub fn aimed(
    review: &Review,
    draft: &Draft,
    tool: Tool,
    drawing: &Drawing,
    at: [f32; 2],
    pixel: f32,
) -> Aimed {
    let roads = review.roads();
    let net = review.snapshot().land_use().net();
    Aimed {
        spot: draft.aim(net, at, pixel, tool, drawing),
        over: roads.road_at(at[0], at[1]),
        lot: roads.cell_at(at[0], at[1]),
    }
}

/// How a zone tool paints what such points name: a click, a frame or a stroke.
pub fn brush(points: &[[f32; 2]]) -> Brush {
    match points.len() {
        1 | 2 => Brush::Block,
        _ => Brush::default(),
    }
}

/// What such points make when the last one is still under the pointer.
pub fn drawn(review: &Review, nation: NationId, (tool, drawing, points): &Course) -> Option<Plan> {
    if let Tool::Zone(zone) = *tool {
        let snapshot = review.snapshot();
        return Some(match (brush(points).reach(), &points[..]) {
            (Some(reach), _) => zones::stroke(snapshot, nation, zone, points, reach),
            (None, &[from, to]) => zones::within(snapshot, nation, zone, from, to),
            (None, _) => zones::along(snapshot, nation, zone, points[0]),
        });
    }
    if let Tool::Store(store) = *tool {
        return Some(Plan::store(nation, store, *points.last()?));
    }
    let mut draft = Draft::default();
    let (&last, first) = points.split_last()?;
    for &at in first {
        let there = aimed(review, &draft, *tool, drawing, at, PIXEL);
        if is_road(*tool, drawing) {
            draft.click(there.spot, drawing.shape);
        } else {
            draft.sweep(there.over);
        }
    }
    let there = aimed(review, &draft, *tool, drawing, last, PIXEL);
    let order = draft.order(*tool, nation, review.snapshot(), drawing, Some(there))?;
    Some(Plan::Road(Box::new(order)))
}
