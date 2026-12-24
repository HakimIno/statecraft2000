//! How roads are drawn: the bar over the tray while the player holds one, and
//! the tabs of the tray that lead to every kind of road.
use super::{
    Action,
    icons::Icon,
    kit::{Align, Rect, Ui, id},
    sheet::{self, icon_button},
    theme,
};
use crate::{
    drafting::{Drawing, Shape},
    guides::Snaps,
    lang::t,
    tools::RoadGroup,
};
use game_core::road::{HIGHEST, RoadKind};

const TALL: f32 = 32.0;
const BUTTON: f32 = 26.0;
const PITCH: f32 = 28.0;
const BREAK: f32 = 13.0;
/// The height between its two buttons.
const LEVEL: f32 = 54.0;
const PAD: f32 = 4.0;

pub fn shape_name(shape: Shape) -> &'static str {
    match shape {
        Shape::Straight => t!("shape.straight"),
        Shape::Curve => t!("shape.curve"),
        Shape::Chain => t!("shape.chain"),
        Shape::Grid => t!("shape.grid"),
        Shape::Round => t!("shape.round"),
        Shape::Replace => t!("shape.replace"),
    }
}

/// What to do with the pointer.
pub fn shape_note(shape: Shape) -> &'static str {
    match shape {
        Shape::Straight => t!("shape.straight_note"),
        Shape::Curve => t!("shape.curve_note"),
        Shape::Chain => t!("shape.chain_note"),
        Shape::Grid => t!("shape.grid_note"),
        Shape::Round => t!("shape.round_note"),
        Shape::Replace => t!("shape.replace_note"),
    }
}

pub fn road_note(kind: RoadKind) -> &'static str {
    match kind {
        RoadKind::Path => t!("road.path_note"),
        RoadKind::Track => t!("road.track_note"),
        RoadKind::Lane => t!("road.lane_note"),
        RoadKind::Street => t!("road.street_note"),
        RoadKind::OneWay => t!("road.one_way_note"),
        RoadKind::Green => t!("road.green_note"),
        RoadKind::Market => t!("road.market_note"),
        RoadKind::Avenue => t!("road.avenue_note"),
        RoadKind::OneWayAvenue => t!("road.one_way_avenue_note"),
        RoadKind::BusAvenue => t!("road.bus_avenue_note"),
        RoadKind::ParkAvenue => t!("road.park_avenue_note"),
        RoadKind::Boulevard => t!("road.boulevard_note"),
        RoadKind::Expressway => t!("road.expressway_note"),
        RoadKind::Carriageway => t!("road.carriageway_note"),
        RoadKind::Ramp => t!("road.ramp_note"),
    }
}

/// Short enough for a tile.
pub fn road_tile(kind: RoadKind) -> &'static str {
    match kind {
        RoadKind::Path => t!("road.path_tile"),
        RoadKind::Track => t!("road.track_tile"),
        RoadKind::Lane => t!("road.lane_tile"),
        RoadKind::Street => t!("road.street_tile"),
        RoadKind::OneWay | RoadKind::OneWayAvenue | RoadKind::Carriageway => {
            t!("road.one_way_tile")
        }
        RoadKind::Green => t!("road.green_tile"),
        RoadKind::Market => t!("road.market_tile"),
        RoadKind::Avenue => t!("road.avenue_tile"),
        RoadKind::BusAvenue => t!("road.bus_avenue_tile"),
        RoadKind::ParkAvenue => t!("road.park_avenue_tile"),
        RoadKind::Boulevard => t!("road.boulevard_tile"),
        RoadKind::Expressway => t!("road.expressway_tile"),
        RoadKind::Ramp => t!("road.ramp_tile"),
    }
}

fn group_name(group: RoadGroup) -> &'static str {
    match group {
        RoadGroup::Lanes => t!("road.lanes"),
        RoadGroup::Streets => t!("road.streets"),
        RoadGroup::Avenues => t!("road.avenues"),
        RoadGroup::Fast => t!("road.fast"),
    }
}

/// The tabs along the top of the tray. Returns the one that was clicked.
pub fn tabs(ui: &mut Ui, r: Rect, open: RoadGroup) -> Option<RoadGroup> {
    let wide = r.w / RoadGroup::ALL.len() as f32;
    let mut clicked = None;
    for (i, group) in RoadGroup::ALL.into_iter().enumerate() {
        let tab = Rect::new(r.x + i as f32 * wide, r.y, wide, r.h);
        let hit = ui.hit(id(("roads", group)), tab, true);
        let lit = f32::from(u8::from(group == open));
        let lit = ui.ease(id(("roads", group, "lit")), 0.0, lit, 18.0);
        ui.pill(tab.grow(-1.0), 5.0, theme::HOVER.fade(hit.warm.max(lit)));
        let ink = theme::MUTED.mix(theme::WHITE, hit.warm.max(lit));
        let (x, y, style) = (tab.cx(), tab.cy(), theme::LABEL);
        ui.line(Align::Centre, x, y, style, ink, group_name(group));
        if hit.clicked {
            clicked = Some(group);
        }
    }
    clicked
}

/// The ways to draw, the height and what holds the pointer. Returns the top edge.
pub fn bar(ui: &mut Ui, now: Drawing, cx: f32, bottom: f32, out: &mut Vec<Action>) -> f32 {
    let shapes = Shape::ALL.len() as f32 * PITCH;
    let level = 2.0 * PITCH + LEVEL;
    let w = shapes + BREAK + level + BREAK + 3.0 * PITCH + 2.0 * PAD;
    let area = Rect::new(cx - w / 2.0, bottom - TALL, w, TALL);
    ui.layer("road bar", area, |ui| {
        ui.panel(area, sheet::CORNER);
        let cy = area.cy();
        let button = |x: f32| Rect::around(x + PITCH / 2.0, cy, BUTTON, BUTTON);
        let mut set = |to: Drawing| out.push(Action::SetDrawing(to));
        let mut x = area.x + PAD;
        for shape in Shape::ALL {
            let hint = format!("{}\n{}", shape_name(shape), shape_note(shape));
            let on = shape == now.shape;
            if icon_button(ui, ("shape", shape), button(x), shape.into(), on, &hint) {
                set(Drawing { shape, ..now });
            }
            x += PITCH;
        }
        let split = |ui: &mut Ui, x: f32| {
            let line = Rect::around(x + BREAK / 2.0, cy, 1.0, TALL - 14.0);
            ui.fill(line, theme::LINE);
        };
        split(ui, x);
        x += BREAK;
        let own = now.level();
        let mut raised = |ui: &mut Ui, x: f32, up: bool, icon: Icon, hint: &str| {
            let mut to = now;
            to.raise(up);
            let clicked = icon_button(ui, ("level", up), button(x), icon, false, hint);
            if clicked && to != now {
                set(to);
            }
        };
        raised(ui, x, false, Icon::Down, t!("shape.lower"));
        let middle = x + PITCH + LEVEL / 2.0;
        let (text, ink) = match own {
            0 => (t!("shape.ground").to_owned(), theme::MUTED),
            n => (t!("shape.height", n = u32::from(n)), theme::WHITE),
        };
        ui.line(Align::Centre, middle, cy, theme::LABEL, ink, &text);
        let field = Rect::around(middle, cy, LEVEL, BUTTON);
        ui.hint(field, t!("shape.height_note", most = u32::from(HIGHEST)));
        raised(ui, x + PITCH + LEVEL, true, Icon::Raise, t!("shape.raise"));
        x += level;
        split(ui, x);
        x += BREAK;
        let own = now.snaps;
        let holds = [
            (
                Icon::Angle,
                own.angles,
                Snaps {
                    angles: !own.angles,
                    ..own
                },
                [t!("shape.angles"), t!("shape.angles_note")],
            ),
            (
                Icon::Ruler,
                own.lengths,
                Snaps {
                    lengths: !own.lengths,
                    ..own
                },
                [t!("shape.lengths"), t!("shape.lengths_note")],
            ),
            (
                Icon::Guides,
                own.lines,
                Snaps {
                    lines: !own.lines,
                    ..own
                },
                [t!("shape.lines"), t!("shape.lines_note")],
            ),
        ];
        for (icon, on, snaps, hint) in holds {
            if icon_button(ui, ("hold", icon), button(x), icon, on, &hint.join("\n")) {
                set(Drawing { snaps, ..now });
            }
            x += PITCH;
        }
    });
    area.y
}
