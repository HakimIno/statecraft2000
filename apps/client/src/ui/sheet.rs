//! Panels with a head, and the column of ribbons, rows, meters and settings
//! below it.
use super::{
    icons::Icon,
    kit::{Align, Rect, Ui, id},
    theme::{self, Color, Style},
};
use crate::portraits::Picture;
use game_core::NationId;
use std::hash::Hash;

pub struct Column<'a> {
    pub ui: &'a mut Ui,
    pub x: f32,
    pub w: f32,
    /// The bottom edge of what has been drawn.
    pub y: f32,
}

const ROW: f32 = 19.0;
/// Bars with their label and figure on them.
const BAR: f32 = 20.0;
/// Space between a panel's edge and its content.
pub const MARGIN: f32 = 12.0;
/// Corners of every panel.
pub const CORNER: f32 = 10.0;
/// Pictures in the head of a panel.
const PICTURE: f32 = 58.0;

/// The top of a panel.
#[derive(Default)]
pub struct Head<'a> {
    /// The nation it is about.
    pub nation: Option<NationId>,
    pub icon: Option<Icon>,
    pub title: &'a str,
    /// What the panel is for, in a few words.
    pub note: &'a str,
    pub picture: Option<Picture>,
    /// Name and explanation of the button that closes it.
    pub close: Option<(&'a str, &'a str)>,
}

impl Head<'_> {
    pub fn height(&self) -> f32 {
        if self.picture.is_some() { 70.0 } else { 53.0 }
    }

    /// Draw the panel and its head. Returns whether it was closed.
    pub fn show(&self, ui: &mut Ui, r: Rect) -> bool {
        ui.panel(r, CORNER);
        let mut right = r.right() - MARGIN;
        let mut closed = false;
        if let Some((name, hint)) = self.close {
            let b = Rect::new(r.right() - 26.0, r.y + 8.0, 18.0, 18.0);
            closed = icon_button(ui, name, b, Icon::Close, true, hint);
            right = b.x - 4.0;
        }
        if let Some(p) = self.picture {
            let r = Rect::new(right - PICTURE, r.y + 6.0, PICTURE, PICTURE);
            ui.picture(p, r, false);
            right = r.x - 4.0;
        }
        let (left, mut x, cy) = (r.x + MARGIN, r.x + MARGIN, r.y + 19.0);
        if let Some(n) = self.nation {
            let number = n.get().to_string();
            ui.badge(x + 8.0, cy, 8.5, theme::nation(n), &number);
            x += 22.0;
        } else if let Some(icon) = self.icon {
            ui.icon(icon, x + 8.0, cy, 16.0, theme::MAIN);
            x += 22.0;
        }
        ui.line(Align::Left, x, cy, theme::TITLE, theme::WHITE, self.title);
        let (style, w) = (theme::LABEL, right - left);
        ui.paragraph(
            Align::Left,
            left,
            r.y + 32.5,
            w,
            style,
            theme::MUTED,
            self.note,
        );
        closed
    }
}

/// The scrolling column of a framed panel, below `head`.
pub fn body(ui: &mut Ui, name: &str, r: Rect, head: f32, draw: impl FnOnce(&mut Column)) {
    let side = MARGIN - 9.0;
    let view = Rect::new(
        r.x + side,
        r.y + head,
        r.w - 2.0 * side,
        (r.h - head - 8.0).max(0.0),
    );
    ui.scroll(name, view, |ui, top| {
        let mut column = Column {
            ui,
            x: r.x + MARGIN,
            w: r.w - 2.0 * MARGIN,
            y: top,
        };
        draw(&mut column);
        column.y
    });
}

/// How tall a panel is around its content.
pub fn height(ui: &Ui, name: &str, head: f32) -> f32 {
    head + ui.content(name) + 10.0
}

/// A small square button with a pictogram.
pub fn icon_button(
    ui: &mut Ui,
    name: impl Hash,
    r: Rect,
    icon: Icon,
    on: bool,
    hint: &str,
) -> bool {
    let hit = ui.hit(id(name), r, true);
    ui.face(r, 5.0, hit, on);
    ui.icon(icon, r.cx(), r.cy(), r.h * 0.55, theme::on_face(on));
    ui.hint(r, hint);
    hit.clicked
}

/// A field for a figure, and how tall it and the button beside it are.
pub const FIELD: f32 = 84.0;
pub const CONTROL: f32 = 22.0;

/// What a [`Column::setting`] edits.
pub struct Setting<'a> {
    pub range: (u64, u64),
    pub step: u64,
    /// The value is in tenths of a percent.
    pub tenths: bool,
    pub submit: &'a str,
    /// Why it cannot be submitted now.
    pub blocked: Option<String>,
}

impl<'a> Column<'a> {
    /// The whole inside of a panel without a head, from `top` below its edge.
    pub fn inside(ui: &'a mut Ui, r: Rect, top: f32) -> Self {
        Self {
            ui,
            x: r.x + MARGIN,
            w: r.w - 2.0 * MARGIN,
            y: r.y + top,
        }
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn gap(&mut self, h: f32) {
        self.y += h;
    }

    /// A title in the middle of a thin line.
    pub fn heading(&mut self, text: &str) {
        self.y += 9.0;
        let (cx, cy) = (self.x + self.w / 2.0, self.y + 7.0);
        let text = text.to_uppercase();
        let half = self.ui.width(theme::HEADING, &text) / 2.0 + 9.0;
        let long = (self.w / 2.0 - half).max(0.0);
        for x in [self.x, cx + half] {
            self.ui.fill(Rect::new(x, cy - 0.5, long, 1.0), theme::LINE);
        }
        self.ui
            .line(Align::Centre, cx, cy, theme::HEADING, theme::WHITE, &text);
        self.y += 18.0;
    }

    /// How things stand, on a ribbon across the panel.
    pub fn ribbon(&mut self, paint: [Color; 2], text: &str) {
        let style = theme::LABEL;
        let r = Rect::new(self.x - 7.0, self.y + 1.0, self.w + 14.0, 0.0);
        let wide = r.w - 34.0;
        let lines = self.ui.wrap(style, wide, text).len() as f32;
        let h = lines * style.size * style.leading + 8.0;
        self.ui.ribbon(Rect { h, ..r }, paint);
        let (cx, y) = (r.cx(), r.y + 4.0);
        self.ui
            .paragraph(Align::Centre, cx, y, wide, style, theme::WHITE, text);
        self.y += h + 11.0;
    }

    pub fn note(&mut self, color: Color, text: &str) {
        self.wrapped(theme::BODY, color, text);
        self.y += 3.0;
    }

    /// A quiet remark.
    pub fn remark(&mut self, text: &str) {
        self.wrapped(theme::BODY, theme::MUTED, text);
        self.y += 4.0;
    }

    /// A dated line: when, then what.
    pub fn entry(&mut self, when: &str, color: Color, text: &str) {
        let style = theme::BODY;
        let side = 74.0;
        let cy = self.y + style.size * style.leading / 2.0;
        self.ui
            .line(Align::Left, self.x, cy, theme::SMALL, theme::MUTED, when);
        let (x, w) = (self.x + side, self.w - side);
        self.y = self
            .ui
            .paragraph(Align::Left, x, self.y, w, style, color, text);
        self.y += 4.0;
    }

    /// A sentence of its own in a list.
    pub fn fact(&mut self, text: &str) {
        self.wrapped(theme::BODY, theme::WHITE, text);
        self.y += 3.0;
    }

    fn wrapped(&mut self, style: Style, color: Color, text: &str) {
        let (x, y, w) = (self.x, self.y, self.w);
        self.y = self.ui.paragraph(Align::Left, x, y, w, style, color, text);
    }

    pub fn row(&mut self, label: &str, value: impl AsRef<str>) {
        self.toned(label, value, theme::WHITE);
    }

    /// A row with its value in a colour. A long value wraps below its label.
    pub fn toned(&mut self, label: &str, value: impl AsRef<str>, color: Color) {
        let value = value.as_ref();
        let named = self.ui.width(theme::BODY, label);
        let fits = self.ui.width(theme::FIGURE, value) <= self.w - named - 12.0;
        let (cy, right) = (self.y + ROW / 2.0, self.right());
        self.ui
            .line(Align::Left, self.x, cy, theme::BODY, theme::MUTED, label);
        self.y += ROW;
        if fits {
            self.ui
                .line(Align::Right, right, cy, theme::FIGURE, color, value);
        } else {
            self.wrapped(theme::BODY, color, value);
            self.y += 3.0;
        }
    }

    /// A bar with its label and figure on it. `mark` is a reference point
    /// along it.
    pub fn meter(
        &mut self,
        label: &str,
        value: &str,
        fraction: f32,
        mark: Option<f32>,
        color: Color,
    ) {
        const PAD: f32 = 7.0;
        const ROUND: f32 = 5.0;
        let r = Rect::new(self.x, self.y + 1.0, self.w, BAR);
        self.ui.pill(r, ROUND, theme::WELL);
        self.ui.pill(r, ROUND, theme::HOVER.fade(0.6));
        let w = r.w * fraction.clamp(0.0, 1.0);
        if w > 0.5 {
            let level = Rect {
                w: w.max(2.0 * ROUND),
                ..r
            };
            self.ui.pill(level, ROUND, theme::deep(color));
        }
        if let Some(m) = mark {
            let x = r.x + r.w * m - 0.5;
            let at = Rect::new(x, r.y, 1.0, r.h);
            self.ui.fill(at, theme::WHITE.fade(0.55));
        }
        let (body, figure, ink) = (theme::BODY, theme::FIGURE, theme::WHITE);
        let (left, right, cy) = (r.x + PAD, r.right() - PAD, r.cy());
        self.ui.line(Align::Left, left, cy, body, ink, label);
        self.ui.line(Align::Right, right, cy, figure, ink, value);
        self.y += BAR + 5.0;
    }

    /// One line of a table. The first cell aligns left, the others right, at
    /// the given right edges as fractions of the width.
    pub fn cells(&mut self, edges: &[f32], cells: &[(&str, Color)]) {
        self.spread(edges, theme::BODY, theme::FIGURE, cells);
        self.y += ROW;
    }

    pub fn head(&mut self, edges: &[f32], names: &[&str]) {
        let cells: Vec<_> = names.iter().map(|n| (*n, theme::MUTED)).collect();
        self.spread(edges, theme::SMALL, theme::SMALL, &cells);
        self.y += ROW - 2.0;
    }

    pub fn spread(&mut self, edges: &[f32], name: Style, rest: Style, cells: &[(&str, Color)]) {
        let cy = self.y + ROW / 2.0;
        for (i, (text, color)) in cells.iter().enumerate() {
            let (align, x, style) = match i {
                0 => (Align::Left, self.x, name),
                _ => (Align::Right, self.x + self.w * edges[i - 1], rest),
            };
            self.ui.line(align, x, cy, style, *color, text);
        }
    }

    /// A button across the column.
    pub fn button(&mut self, name: impl Hash, label: &str, enabled: bool, strong: bool) -> bool {
        self.y += 4.0;
        let r = Rect::new(self.x, self.y, self.w, 24.0);
        self.y += 29.0;
        self.ui.button(name, r, label, enabled, strong)
    }

    /// Tiles with a pictogram over a name, so many in a row. The chosen one is
    /// lit. Returns what a click picked.
    pub fn choice<T: Copy + Hash + PartialEq>(
        &mut self,
        name: &str,
        tiles: &[(Icon, &str, T)],
        chosen: T,
        across: usize,
    ) -> Option<T> {
        const GAP: f32 = 4.0;
        const HIGH: f32 = 40.0;
        let w = (self.w - GAP * (across - 1) as f32) / across as f32;
        let mut picked = None;
        for (i, &(icon, label, value)) in tiles.iter().enumerate() {
            let x = self.x + (i % across) as f32 * (w + GAP);
            let y = self.y + (i / across) as f32 * (HIGH + GAP);
            let r = Rect::new(x, y, w, HIGH);
            let hit = self.ui.hit(id((name, value)), r, true);
            let on = value == chosen;
            self.ui.face(r, CORNER - 5.0, hit, on);
            let ink = theme::on_face(on);
            self.ui.icon(icon, r.cx(), r.y + 14.0, 16.0, ink);
            let y = r.bottom() - 10.0;
            self.ui
                .line(Align::Centre, r.cx(), y, theme::SMALL, ink, label);
            if hit.clicked {
                picked = Some(value);
            }
        }
        self.y += tiles.len().div_ceil(across) as f32 * (HIGH + GAP);
        picked
    }

    /// A slider, the figure it sets and the button that submits it.
    pub fn setting(&mut self, name: impl Hash + Copy, value: &mut u64, s: Setting) -> bool {
        self.y += 3.0;
        let track = Rect::new(self.x, self.y, self.w, 16.0);
        self.ui
            .slider((name, "slider"), track, value, s.range, s.step);
        self.y += 21.0;
        let field = Rect::new(self.x, self.y, FIELD, CONTROL);
        self.ui
            .field((name, "field"), field, value, s.range, s.tenths);
        let w = self.w - FIELD - 6.0;
        let r = Rect::new(field.right() + 6.0, self.y, w, CONTROL);
        let clicked = self
            .ui
            .button((name, "submit"), r, s.submit, s.blocked.is_none(), true);
        if let Some(why) = s.blocked {
            self.ui.hint(r, why);
        }
        self.y += CONTROL + 7.0;
        clicked
    }
}
