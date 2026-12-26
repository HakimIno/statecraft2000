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
/// The same row where its buttons have names.
const NAMED: f32 = 46.0;
/// The line above them that says what to do next.
const STEP: f32 = 20.0;
/// Between two buttons.
const SPACE: f32 = 2.0;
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
        Shape::Over => t!("shape.over"),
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
        Shape::Over => t!("shape.over_note"),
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
        let active = hit.warm.max(lit);
        if active > 0.01 {
            ui.pill(tab.grow(-1.0), 6.0, theme::HOVER.fade(active));
        }
        let ink = theme::MUTED.mix(theme::WHITE, hit.warm.max(lit));
        let (x, y, style) = (tab.cx(), tab.cy(), theme::LABEL);
        ui.line(Align::Centre, x, y, style, ink, group_name(group));
        if hit.clicked {
            clicked = Some(group);
        }
    }
    clicked
}

/// What the player does next, after so many points.
fn next_step(shape: Shape, points: usize) -> &'static str {
    match (shape, points) {
        (Shape::Straight | Shape::Curve | Shape::Chain, 0) => t!("step.start"),
        (Shape::Straight, _) => t!("step.end"),
        (Shape::Curve, 1) => t!("step.bend"),
        (Shape::Curve, _) => t!("step.end"),
        (Shape::Chain, _) => t!("step.next"),
        (Shape::Over, 0) => t!("step.before"),
        (Shape::Over, _) => t!("step.beyond"),
        (Shape::Grid, 0) => t!("step.corner"),
        (Shape::Grid, 1) => t!("step.side"),
        (Shape::Grid, _) => t!("step.depth"),
        (Shape::Round, 0) => t!("step.middle"),
        (Shape::Round, _) => t!("step.rim"),
        (Shape::Replace, _) => t!("step.roads"),
    }
}

/// A button with its name below the picture, where there is room for one.
struct Button<'a> {
    key: (&'static str, u32),
    icon: Icon,
    name: &'a str,
    hint: String,
    on: bool,
    to: Drawing,
}

impl Button<'_> {
    fn wide(&self, ui: &mut Ui, named: bool) -> f32 {
        if named {
            (ui.width(theme::SMALL, self.name) + 10.0).max(44.0)
        } else {
            PITCH
        }
    }

    fn show(&self, ui: &mut Ui, r: Rect, named: bool) -> bool {
        let key = id(self.key);
        if !named {
            return icon_button(ui, self.key, r, self.icon, self.on, &self.hint);
        }
        let hit = ui.hit(key, r, true);
        ui.face(r, 5.0, hit, self.on);
        let ink = theme::on_face(self.on);
        ui.icon(self.icon, r.cx(), r.y + 13.0, 21.0);
        let y = r.bottom() - 9.0;
        ui.line(Align::Centre, r.cx(), y, theme::SMALL, ink, self.name);
        ui.hint(r, self.hint.as_str());
        hit.clicked
    }
}

/// The ways to draw, the height, a road beside it and what holds the pointer,
/// under a line that says what to do next. `points` are given so far, and
/// `room` is how wide it may get. Returns its place.
pub fn bar(
    ui: &mut Ui,
    (now, points): (Drawing, usize),
    (cx, bottom): (f32, f32),
    room: f32,
    out: &mut Vec<Action>,
) -> Rect {
    let shapes = Shape::ALL.map(|shape| Button {
        key: ("shape", shape as u32),
        icon: shape.into(),
        name: shape_name(shape),
        hint: format!("{}\n{}", shape_name(shape), shape_note(shape)),
        on: shape == now.shape,
        to: Drawing { shape, ..now },
    });
    let own = now.snaps;
    let held = |key, icon, name, note, on, snaps| Button {
        key: ("hold", key),
        icon,
        name,
        hint: format!("{name}\n{note}"),
        on,
        to: Drawing { snaps, ..now },
    };
    let twin = Button {
        key: ("twin", 0),
        icon: Icon::Twin,
        name: t!("shape.twin"),
        hint: format!("{}\n{}", t!("shape.twin"), t!("shape.twin_note")),
        on: now.twin,
        to: Drawing {
            twin: !now.twin,
            ..now
        },
    };
    let holds = [
        held(
            0,
            Icon::Angle,
            t!("shape.angles"),
            t!("shape.angles_note"),
            own.angles,
            Snaps {
                angles: !own.angles,
                ..own
            },
        ),
        held(
            1,
            Icon::Ruler,
            t!("shape.lengths"),
            t!("shape.lengths_note"),
            own.lengths,
            Snaps {
                lengths: !own.lengths,
                ..own
            },
        ),
        held(
            2,
            Icon::Guides,
            t!("shape.lines"),
            t!("shape.lines_note"),
            own.lines,
            Snaps {
                lines: !own.lines,
                ..own
            },
        ),
    ];
    let level = 2.0 * PITCH + LEVEL;
    let long = |ui: &mut Ui, named: bool| {
        let mut own = shapes.iter().chain([&twin]);
        let own = own.by_ref().map(|b| b.wide(ui, named) + SPACE);
        own.sum::<f32>() + level + 3.0 * BREAK + 3.0 * PITCH + 2.0 * PAD
    };
    let named = long(ui, true) <= room;
    let w = long(ui, named);
    let row = if named { NAMED } else { TALL };
    let area = Rect::new(cx - w / 2.0, bottom - row - STEP, w, row + STEP);
    ui.layer("road bar", area, |ui| {
        ui.panel(area, sheet::CORNER);
        let (style, step) = (theme::BODY, next_step(now.shape, points));
        ui.line(
            Align::Centre,
            area.cx(),
            area.y + 12.0,
            style,
            theme::FIGURES,
            step,
        );
        let cy = area.bottom() - row / 2.0;
        let mut x = area.x + PAD;
        let tall = row - 6.0;
        let mut place = |ui: &mut Ui, own: &Button, named: bool, x: &mut f32| {
            let wide = own.wide(ui, named);
            let high = if named { tall } else { BUTTON };
            let r = Rect::around(*x + wide / 2.0, cy, wide - 1.0, high);
            if own.show(ui, r, named) {
                out.push(Action::SetDrawing(own.to));
            }
            *x += wide + SPACE;
        };
        let split = |ui: &mut Ui, x: &mut f32| {
            let line = Rect::around(*x + BREAK / 2.0, cy, 1.0, row - 14.0);
            ui.fill(line, theme::LINE);
            *x += BREAK;
        };
        for shape in &shapes {
            place(ui, shape, named, &mut x);
        }
        split(ui, &mut x);
        place(ui, &twin, named, &mut x);
        split(ui, &mut x);
        // The height between its two buttons.
        let raise = |up: bool, icon, hint: &str| {
            let mut to = now;
            to.raise(up);
            Button {
                key: ("level", u32::from(up)),
                icon,
                name: "",
                hint: hint.to_owned(),
                on: false,
                to,
            }
        };
        let middle = x + PITCH + LEVEL / 2.0;
        let (text, ink) = match now.height() {
            0 => (t!("shape.ground").to_owned(), theme::MUTED),
            n => (t!("shape.height", n = u32::from(n)), theme::WHITE),
        };
        ui.line(Align::Centre, middle, cy, theme::LABEL, ink, &text);
        let field = Rect::around(middle, cy, LEVEL, BUTTON);
        ui.hint(field, t!("shape.height_note", most = u32::from(HIGHEST)));
        let sides = [
            (x, raise(false, Icon::Down, t!("shape.lower"))),
            (
                x + PITCH + LEVEL,
                raise(true, Icon::Raise, t!("shape.raise")),
            ),
        ];
        for (at, own) in sides {
            let r = Rect::around(at + PITCH / 2.0, cy, BUTTON, BUTTON);
            if own.show(ui, r, false) && own.to != now {
                out.push(Action::SetDrawing(own.to));
            }
        }
        x += level;
        split(ui, &mut x);
        for own in &holds {
            let r = Rect::around(x + PITCH / 2.0, cy, BUTTON, BUTTON);
            if own.show(ui, r, false) {
                out.push(Action::SetDrawing(own.to));
            }
            x += PITCH;
        }
    });
    area
}
