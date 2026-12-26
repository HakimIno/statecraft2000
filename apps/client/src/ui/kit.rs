//! The interface toolkit: input, hit testing, easing, drawing and controls.
//! Immediate mode: each frame describes the whole interface again, in points.
//! It knows nothing about the game, the window or the GPU, so tests drive it.
use super::{
    icons::Icon,
    text::{Line, Text},
    theme::{self, Color, Style},
};
use crate::portraits::Picture;
use bytemuck::{Pod, Zeroable};
use std::{
    collections::{HashMap, HashSet},
    hash::{DefaultHasher, Hash, Hasher},
    rc::Rc,
};
use winit::{
    event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent},
    keyboard::{Key, NamedKey},
};

/// The window, in points, that the interface is designed for. In smaller ones
/// it shrinks a little and in larger ones it grows a little.
const DESIGN: [f32; 2] = [1600.0, 900.0];
/// The room that the layout needs, in points. Smaller windows shrink it further.
const LEAST: [f32; 2] = [1280.0, 720.0];
/// Points scrolled per wheel line.
const WHEEL: f32 = 40.0;
/// Corners of buttons and tiles.
pub const CORNER: f32 = 8.0;
/// Seconds of rest before a hint shows.
const HINT_DELAY: f32 = 0.3;

/// How large the player wants the interface.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum Size {
    Small,
    #[default]
    Medium,
    Large,
}

impl Size {
    pub const ALL: [Self; 3] = [Self::Small, Self::Medium, Self::Large];

    /// As it is stored.
    pub fn code(self) -> &'static str {
        match self {
            Self::Small => "small",
            Self::Medium => "medium",
            Self::Large => "large",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.code() == code)
    }

    fn factor(self) -> f32 {
        match self {
            Self::Small => 0.86,
            Self::Medium => 1.0,
            Self::Large => 1.2,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn around(cx: f32, cy: f32, w: f32, h: f32) -> Self {
        Self::new(cx - w / 2.0, cy - h / 2.0, w, h)
    }

    pub fn right(self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(self) -> f32 {
        self.y + self.h
    }

    pub fn cx(self) -> f32 {
        self.x + self.w / 2.0
    }

    pub fn cy(self) -> f32 {
        self.y + self.h / 2.0
    }

    pub fn grow(self, by: f32) -> Self {
        Self::new(
            self.x - by,
            self.y - by,
            self.w + 2.0 * by,
            self.h + 2.0 * by,
        )
    }

    pub fn contains(self, [x, y]: [f32; 2]) -> bool {
        (self.x..self.right()).contains(&x) && (self.y..self.bottom()).contains(&y)
    }

    pub fn meet(self, other: Self) -> Self {
        let (x, y) = (self.x.max(other.x), self.y.max(other.y));
        let w = self.right().min(other.right()) - x;
        let h = self.bottom().min(other.bottom()) - y;
        Self::new(x, y, w.max(0.0), h.max(0.0))
    }
}

/// One instanced quad for the shader. Positions are physical pixels.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Shape {
    rect: [f32; 4],
    clip: [f32; 4],
    a: [f32; 4],
    b: [f32; 4],
    /// Two fills, optional border colour and the kind.
    paint: [u32; 4],
}

#[derive(Clone, Copy)]
#[repr(u32)]
enum Kind {
    Box = 0,
    Sprite = 1,
    Panel = 2,
    Picture = 3,
    Curve = 4,
    Triangle = 5,
    Icon = 6,
    Backdrop = 7,
}

impl Shape {
    /// Whether it shows the blurred scene.
    pub fn is_panel(&self) -> bool {
        self.paint[3] == Kind::Panel as u32
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Align {
    Left,
    Centre,
    Right,
}

pub type Id = u64;

pub fn id(of: impl Hash) -> Id {
    let mut h = DefaultHasher::new();
    of.hash(&mut h);
    h.finish()
}

/// What a control saw this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Hit {
    pub held: bool,
    pub clicked: bool,
    /// Eases from 0 to 1 while the pointer or the keyboard is on it.
    pub warm: f32,
}

#[derive(Default)]
struct Input {
    /// In points. None while the pointer is outside the window.
    pointer: Option<[f32; 2]>,
    moved: bool,
    pressed: bool,
    released: bool,
    wheel: f32,
    typed: String,
    erase: usize,
    enter: bool,
    escape: bool,
    tab: i32,
    /// A press outside the interface ends typing.
    blur: bool,
}

struct Edit {
    id: Id,
    text: String,
    /// The first digit replaces the shown value.
    fresh: bool,
}

pub struct Ui {
    pub text: Text,
    shapes: Vec<Shape>,
    pixels: [f32; 2],
    size: Size,
    window_scale: f32,
    scale: f32,
    seconds: f32,
    /// Captures and tests: every easing value is already at its goal.
    settled: bool,
    input: Input,
    next: Input,
    clip: Rect,
    layer: Id,
    layers: Vec<(Id, Rect)>,
    last_layers: Vec<(Id, Rect)>,
    active: Option<Id>,
    /// The button went down on the interface, so its release belongs to it.
    captured: bool,
    focus: Option<Id>,
    /// On title menus the arrows move between controls and Esc goes back.
    menu_keys: bool,
    /// Focus just moved by keyboard: scroll it into view.
    focus_moved: bool,
    /// Controls of this frame in order, with the part that shows.
    stops: Vec<(Id, Rect)>,
    out_of_view: f32,
    edit: Option<Edit>,
    eased: HashMap<Id, f32>,
    touched: HashSet<Id>,
    /// Offset and content height of each scrolled sheet.
    scrolls: HashMap<Id, (f32, f32)>,
    hint: Option<(Id, Rect, String)>,
    hint_age: (Id, f32),
    moving: bool,
    /// Tests: each line of text as its layer, its box and its words.
    #[cfg(test)]
    pub written: Vec<(Id, Rect, String)>,
}

impl Default for Ui {
    fn default() -> Self {
        Self {
            text: Text::new(),
            shapes: Vec::new(),
            pixels: DESIGN,
            size: Size::default(),
            window_scale: 1.0,
            scale: 1.0,
            seconds: 0.0,
            settled: false,
            input: Input::default(),
            next: Input::default(),
            clip: Rect::new(0.0, 0.0, DESIGN[0], DESIGN[1]),
            layer: 0,
            layers: Vec::new(),
            last_layers: Vec::new(),
            active: None,
            captured: false,
            focus: None,
            menu_keys: false,
            focus_moved: false,
            stops: Vec::new(),
            out_of_view: 0.0,
            edit: None,
            eased: HashMap::new(),
            touched: HashSet::new(),
            scrolls: HashMap::new(),
            hint: None,
            hint_age: (0, 0.0),
            moving: false,
            #[cfg(test)]
            written: Vec::new(),
        }
    }
}

/// Pixels per point for a window: its own scale, adjusted so the design leaves
/// the map free in a small window and does not look lost in a large one. The
/// player's size counts as far as the layout still fits.
pub fn fitted(pixels: [f32; 2], window_scale: f32, size: Size) -> f32 {
    let within = |[w, h]: [f32; 2]| (pixels[0] / w).min(pixels[1] / h) / window_scale;
    let fit = within(DESIGN);
    let fit = if fit < 1.0 {
        fit.max(0.9)
    } else {
        (1.0 + (fit - 1.0) * 0.5).min(2.0)
    };
    window_scale * (fit * size.factor()).min(within(LEAST)).max(0.5)
}

/// Frames and input.
impl Ui {
    /// Start a frame of `size` physical pixels, `seconds` after the last one.
    pub fn begin(&mut self, size: [u32; 2], window_scale: f32, seconds: f32) {
        self.text.trim();
        self.pixels = size.map(|v| v.max(1) as f32);
        self.window_scale = window_scale;
        self.scale = fitted(self.pixels, window_scale, self.size);
        // An idle interface starts easing from now, not from its last frame.
        self.seconds = if self.moving { seconds.min(0.1) } else { 0.0 };
        let pointer = self.next.pointer;
        self.next.moved = pointer != self.input.pointer;
        self.input = std::mem::take(&mut self.next);
        self.next.pointer = pointer;
        self.shapes.clear();
        #[cfg(test)]
        self.written.clear();
        self.clip = self.window();
        self.layer = 0;
        self.layers.clear();
        self.stops.clear();
        self.menu_keys = false;
        self.touched.clear();
        self.hint = None;
        self.moving = false;
        if self.input.pressed {
            self.focus = None;
            self.edit = None;
        }
    }

    /// Finish the frame. Returns whether another one is needed soon.
    pub fn end(&mut self) -> bool {
        self.draw_hint();
        if self.input.released {
            self.active = None;
        }
        if self.input.blur || self.input.escape {
            self.edit = None;
            self.focus = None;
        }
        self.focus_moved = false;
        if self.input.tab != 0 && !self.stops.is_empty() {
            let n = self.stops.len() as i32;
            let at = self
                .focus
                .and_then(|f| self.stops.iter().position(|s| s.0 == f));
            let next = match at {
                Some(i) => (i as i32 + self.input.tab).rem_euclid(n),
                None if self.input.tab > 0 => 0,
                None => n - 1,
            };
            self.focus = Some(self.stops[next as usize].0);
            self.focus_moved = true;
            self.edit = None;
            self.moving = true;
        }
        // Controls that vanished lose their state.
        let gone = |id| !self.stops.iter().any(|s| s.0 == id);
        if self.focus.is_some_and(gone) {
            self.focus = None;
        }
        if self.edit.as_ref().is_some_and(|e| gone(e.id)) {
            self.edit = None;
        }
        let touched = &self.touched;
        self.eased.retain(|k, _| touched.contains(k));
        std::mem::swap(&mut self.layers, &mut self.last_layers);
        self.moving
    }

    /// Run a frame twice with no pointer and every easing value at its goal.
    pub fn still<R>(
        &mut self,
        size: [u32; 2],
        scale: f32,
        mut show: impl FnMut(&mut Ui) -> R,
    ) -> R {
        self.settled = true;
        self.begin(size, scale, 0.0);
        show(self);
        self.end();
        self.begin(size, scale, 0.0);
        let out = show(self);
        self.end();
        out
    }

    pub fn shapes(&self) -> &[Shape] {
        &self.shapes
    }

    pub fn size(&self) -> Size {
        self.size
    }

    /// Takes effect with the next frame.
    pub fn set_size(&mut self, size: Size) {
        self.size = size;
    }

    pub fn pixels(&self) -> [f32; 2] {
        self.pixels
    }

    /// The whole window, in points.
    pub fn window(&self) -> Rect {
        let [w, h] = self.pixels.map(|v| v / self.scale);
        Rect::new(0.0, 0.0, w, h)
    }

    /// A window position in physical pixels, in points.
    pub fn point(&self, at: [f32; 2]) -> [f32; 2] {
        at.map(|v| v / self.scale)
    }

    pub fn seconds(&self) -> f32 {
        self.seconds
    }

    /// Ask for another frame, for something that changes with time.
    pub fn keep_moving(&mut self) {
        self.moving = true;
    }

    fn top_layer(layers: &[(Id, Rect)], at: [f32; 2]) -> Option<Id> {
        layers
            .iter()
            .rev()
            .find(|(_, r)| r.contains(at))
            .map(|l| l.0)
    }

    /// Whether the interface covers the pointer.
    pub fn covers_pointer(&self) -> bool {
        self.next
            .pointer
            .is_some_and(|p| Self::top_layer(&self.last_layers, p).is_some())
    }

    /// Take a window event. True means the map must not see it.
    pub fn event(&mut self, event: &WindowEvent) -> bool {
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                let at = [position.x as f32, position.y as f32];
                self.next.pointer = Some(self.point(at));
                self.captured
            }
            WindowEvent::CursorLeft { .. } => {
                self.next.pointer = None;
                false
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button,
                ..
            } => {
                let over = self.covers_pointer();
                if *button == MouseButton::Left {
                    if over {
                        self.next.pressed = true;
                        self.captured = true;
                    } else {
                        self.next.blur = true;
                    }
                }
                over
            }
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Left,
                ..
            } => {
                self.next.released = true;
                std::mem::take(&mut self.captured)
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let over = self.covers_pointer();
                if over {
                    self.next.wheel += match delta {
                        MouseScrollDelta::LineDelta(_, y) => y * WHEEL,
                        MouseScrollDelta::PixelDelta(p) => p.y as f32 / self.scale,
                    };
                }
                over
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                self.key(&event.logical_key, event.text.as_deref())
            }
            _ => false,
        }
    }

    fn key(&mut self, key: &Key, text: Option<&str>) -> bool {
        match key {
            Key::Named(NamedKey::Tab) => self.next.tab += 1,
            Key::Named(NamedKey::ArrowDown | NamedKey::ArrowRight) if self.menu_keys => {
                self.next.tab += 1
            }
            Key::Named(NamedKey::ArrowUp | NamedKey::ArrowLeft) if self.menu_keys => {
                self.next.tab -= 1
            }
            Key::Named(NamedKey::Escape) if self.menu_keys => return false,
            Key::Named(NamedKey::Enter) if self.edit.is_some() || self.focus.is_some() => {
                self.next.enter = true;
            }
            Key::Named(NamedKey::Escape) if self.edit.is_some() || self.focus.is_some() => {
                self.next.escape = true;
            }
            Key::Named(NamedKey::Backspace) if self.edit.is_some() => self.next.erase += 1,
            _ if self.edit.is_some() => {
                let typed = text.unwrap_or_default().chars();
                self.next
                    .typed
                    .extend(typed.filter(|c| c.is_ascii_digit() || *c == '.'));
            }
            _ => return false,
        }
        true
    }
}

/// Drawing.
impl Ui {
    fn px(&self, r: Rect) -> [f32; 4] {
        let s = self.scale;
        [r.x * s, r.y * s, r.right() * s, r.bottom() * s].map(f32::round)
    }

    fn push(&mut self, kind: Kind, r: Rect, a: [f32; 4], b: [f32; 4], paint: [Color; 2]) {
        let (rect, clip) = (self.px(r), self.px(self.clip));
        let [first, second] = paint.map(|c| c.0);
        self.shapes.push(Shape {
            rect,
            clip,
            a,
            b,
            paint: [first, second, 0, kind as u32],
        });
    }

    /// Full-bleed city illustration for the menu
    /// screens, with optional blur (`0.0` sharp .. `3.0` soft) and darkening.
    pub fn backdrop(&mut self, r: Rect, blur: f32, dim: f32) {
        let a = [self.scale, blur, dim, 0.0];
        self.push(Kind::Backdrop, r, a, [0.0; 4], [Color::CLEAR; 2]);
    }

    pub fn fill(&mut self, r: Rect, color: Color) {
        self.pill(r, 0.0, color);
    }

    /// A rectangle with round corners.
    pub fn pill(&mut self, r: Rect, radius: f32, fill: impl Into<[Color; 2]>) {
        let a = [radius * self.scale, 0.0, 0.0, 0.0];
        self.push(Kind::Box, r, a, [0.0; 4], fill.into());
    }

    /// A borderless frosted obsidian glass surface over the menu key art, with
    /// creamy live blur and soft frosted corner sheen.
    pub fn menu_glass(&mut self, r: Rect, radius: f32, fill: impl Into<[Color; 2]>, frost: f32) {
        let a = [radius * self.scale, 0.0, 0.0, self.scale];
        let b = [frost, 0.0, 1.0, 0.0];
        self.push(Kind::Box, r, a, b, fill.into());
    }

    /// A soft light or shadow the shape of a rounded rectangle.
    pub fn glow(&mut self, r: Rect, radius: f32, soft: f32, color: Color) {
        let a = [radius * self.scale, 0.0, soft * self.scale, 0.0];
        self.push(Kind::Box, r, a, [0.0; 4], [color; 2]);
    }

    /// A panel that floats on the map and lets it through, blurred.
    pub fn panel(&mut self, r: Rect, radius: f32) {
        self.faint_panel(r, radius, 1.0);
    }

    /// A panel that comes or goes.
    pub fn faint_panel(&mut self, r: Rect, radius: f32, alpha: f32) {
        let low = Rect::new(r.x, r.y + 4.0, r.w, r.h);
        self.glow(low, radius, 12.0, theme::SHADOW.fade(alpha));
        let a = [radius * self.scale, alpha, 0.0, self.scale];
        self.push(Kind::Panel, r, a, [0.0; 4], theme::PANEL);
    }

    /// A picture in the largest square inside `r`. `grey` is for what is
    /// locked.
    pub fn picture(&mut self, picture: Picture, r: Rect, grey: bool) {
        let side = r.w.min(r.h);
        let a = [picture.layer() as f32, f32::from(u8::from(grey)), 0.0, 0.0];
        let paint = theme::WHITE.fade(if grey { 0.45 } else { 1.0 });
        let r = Rect::around(r.cx(), r.cy(), side, side);
        self.push(Kind::Picture, r, a, [0.0; 4], [paint; 2]);
    }

    /// A sleek borderless status banner with a soft accent bar on the left.
    pub fn ribbon(&mut self, r: Rect, paint: [Color; 2]) {
        let accent = paint[0].mix(theme::WHITE, 0.38);
        self.pill(r, 8.0, paint);
        let bar = Rect::new(r.x + 2.0, r.y + 3.0, 3.0, (r.h - 6.0).max(2.0));
        self.pill(bar, 1.5, accent);
    }

    /// A nation's badge: a disc of its colour with a mark.
    pub fn badge(&mut self, cx: f32, cy: f32, radius: f32, color: Color, mark: &str) {
        self.disc(cx, cy, radius, color);
        let style = Style {
            size: radius * 1.05,
            ..theme::NAME
        };
        self.line(Align::Centre, cx, cy, style, theme::WHITE, mark);
    }

    pub fn disc(&mut self, cx: f32, cy: f32, radius: f32, fill: Color) {
        let r = Rect::around(cx, cy, radius * 2.0, radius * 2.0);
        self.pill(r, radius, fill);
    }

    /// A quadratic curve through three points.
    pub fn curve(&mut self, points: [[f32; 2]; 3], width: f32, color: Color) {
        let r = bounds(&points).grow(width);
        let [a, b, c] = points.map(|p| p.map(|v| v * self.scale));
        let ends = [c[0], c[1], width * self.scale, 0.0];
        self.push(Kind::Curve, r, [a[0], a[1], b[0], b[1]], ends, [color; 2]);
    }

    pub fn triangle(&mut self, points: [[f32; 2]; 3], color: Color) {
        let r = bounds(&points);
        let [a, b, c] = points.map(|p| p.map(|v| v * self.scale));
        self.push(
            Kind::Triangle,
            r,
            [a[0], a[1], b[0], b[1]],
            [c[0], c[1], 0.0, 0.0],
            [color; 2],
        );
    }

    /// A colourful glossy icon centred on a point.
    pub fn icon(&mut self, icon: Icon, cx: f32, cy: f32, size: f32) {
        self.icon_toned(icon, cx, cy, size, false, 1.0);
    }

    /// A colourful glossy icon with optional desaturation and opacity.
    pub fn icon_toned(&mut self, icon: Icon, cx: f32, cy: f32, size: f32, grey: bool, alpha: f32) {
        let r = Rect::around(cx, cy, size, size);
        let a = [icon.layer() as f32, f32::from(u8::from(grey)), 0.0, 0.0];
        let paint = theme::WHITE.fade(alpha);
        self.push(Kind::Icon, r, a, [0.0; 4], [paint; 2]);
    }

    fn sprite(
        &mut self,
        s: super::text::Sprite,
        origin: [f32; 2],
        ends: [f32; 4],
        paint: [Color; 2],
    ) {
        let at = [origin[0] + s.offset[0], origin[1] + s.offset[1]];
        self.shapes.push(Shape {
            rect: [at[0], at[1], at[0] + s.size[0], at[1] + s.size[1]],
            clip: self.px(self.clip),
            a: ends,
            b: [s.texel[0], s.texel[1], 0.0, 0.0],
            paint: [paint[0].0, paint[1].0, 0, Kind::Sprite as u32],
        });
    }

    fn shape_line(&mut self, style: Style, text: &str) -> Rc<Line> {
        let size = style.size * self.scale;
        let tracking = style.tracking * size;
        self.text.line(style.face, size, tracking, text)
    }

    pub fn width(&mut self, style: Style, text: &str) -> f32 {
        self.shape_line(style, text).width / self.scale
    }

    /// One line with its capitals centred on `cy`. Returns its width.
    pub fn line(
        &mut self,
        align: Align,
        x: f32,
        cy: f32,
        style: Style,
        paint: impl Into<[Color; 2]>,
        text: &str,
    ) -> f32 {
        let line = self.shape_line(style, text);
        let (size, paint) = (style.size * self.scale, paint.into());
        let left = x * self.scale
            - match align {
                Align::Left => 0.0,
                Align::Centre => line.width / 2.0,
                Align::Right => line.width,
            };
        // Capitals are close to 0.7 em tall in every face.
        let cap = size * 0.7;
        let baseline = (cy * self.scale + cap / 2.0).round();
        #[cfg(test)]
        {
            let [x, w, h] = [left, line.width, cap].map(|v| v / self.scale);
            let r = Rect::new(x, cy - h / 2.0, w, h);
            // Text scrolled out of view does not count.
            if (self.clip.y..self.clip.bottom()).contains(&cy) {
                self.written.push((self.layer, r, text.to_owned()));
            }
        }
        let ends = [baseline - cap, baseline, 0.0, 0.0];
        for &(id, dx) in &line.glyphs {
            if let Some((s, whole)) = self.text.glyph(style.face, id, size, left + dx) {
                self.sprite(s, [whole, baseline], ends, paint);
            }
        }
        line.width / self.scale
    }

    /// Break text between words to fit `width`. A longer word gets its own
    /// line.
    pub fn wrap(&mut self, style: Style, width: f32, text: &str) -> Vec<String> {
        let mut out = Vec::new();
        for paragraph in text.split('\n') {
            let (mut start, mut end) = (0, 0);
            for &next in self.text.breaks(paragraph).iter() {
                let longer = paragraph[start..next].trim_end();
                if end > start && self.width(style, longer) > width {
                    out.push(paragraph[start..end].trim_end().to_owned());
                    start = end;
                }
                end = next;
            }
            out.push(paragraph[start..].trim_end().to_owned());
        }
        out
    }

    /// Wrapped lines from the top edge `y` down. Returns the bottom edge.
    #[allow(clippy::too_many_arguments)]
    pub fn paragraph(
        &mut self,
        align: Align,
        x: f32,
        y: f32,
        width: f32,
        style: Style,
        paint: impl Into<[Color; 2]>,
        text: &str,
    ) -> f32 {
        let (step, paint) = (style.size * style.leading, paint.into());
        let lines = self.wrap(style, width, text);
        for (i, line) in lines.iter().enumerate() {
            self.line(align, x, y + step * (i as f32 + 0.5), style, paint, line);
        }
        y + step * lines.len() as f32
    }
}

fn bounds(points: &[[f32; 2]; 3]) -> Rect {
    let min = |k: usize| points.iter().map(|p| p[k]).fold(f32::MAX, f32::min);
    let max = |k: usize| points.iter().map(|p| p[k]).fold(f32::MIN, f32::max);
    Rect::new(min(0), min(1), max(0) - min(0), max(1) - min(1))
}

/// Interaction and controls.
impl Ui {
    /// Everything inside `body` belongs to one sheet that covers `r`: the
    /// sheet on top takes the pointer, and the map below does not see it.
    pub fn layer<R>(&mut self, name: impl Hash, r: Rect, body: impl FnOnce(&mut Ui) -> R) -> R {
        let id = id(name);
        self.layers.push((id, r));
        let outer = std::mem::replace(&mut self.layer, id);
        let out = body(self);
        self.layer = outer;
        out
    }

    fn pointer_in(&self, r: Rect) -> bool {
        self.input.pointer.is_some_and(|p| {
            r.contains(p)
                && self.clip.contains(p)
                && Self::top_layer(&self.last_layers, p) == Some(self.layer)
        })
    }

    /// Ease a value toward `goal`, from `start` when it is new.
    pub fn ease(&mut self, id: Id, start: f32, goal: f32, speed: f32) -> f32 {
        self.touched.insert(id);
        let v = self.eased.entry(id).or_insert(start);
        if self.settled || (*v - goal).abs() < 0.004 {
            *v = goal;
        } else {
            *v += (goal - *v) * (1.0 - (-self.seconds * speed).exp());
            self.moving = true;
        }
        *v
    }

    pub fn menu_navigation(&mut self) {
        self.menu_keys = true;
    }

    /// A title menu row paints its own selection instead of the focus glow.
    /// A stationary pointer must not compete with the keyboard.
    pub fn menu_item(&mut self, id: Id, r: Rect, first: bool) -> Hit {
        if (first && self.focus.is_none())
            || ((self.input.moved || self.input.pressed) && self.pointer_in(r))
        {
            self.focus = Some(id);
        }
        self.track(id, r, true, true)
    }

    /// Track the pointer and the keyboard over a control.
    pub fn hit(&mut self, id: Id, r: Rect, enabled: bool) -> Hit {
        self.track(id, r, enabled, false)
    }

    fn track(&mut self, id: Id, r: Rect, enabled: bool, menu_item: bool) -> Hit {
        let over = self.pointer_in(r);
        if !enabled {
            return Hit::default();
        }
        self.stops.push((id, r.meet(self.clip)));
        if over && self.input.pressed {
            self.active = Some(id);
        }
        let held = self.active == Some(id);
        let focused = self.focus == Some(id);
        if focused && !menu_item {
            if self.focus_moved {
                let (below, above) = (r.bottom() - self.clip.bottom(), self.clip.y - r.y);
                self.out_of_view = if below > 0.0 {
                    below + 8.0
                } else {
                    -(above + 8.0).max(0.0)
                };
            }
            self.glow(r.grow(2.0), CORNER, 4.0, theme::FIGURES);
        }
        let warm = f32::from(u8::from(
            (!menu_item && over && (held || self.active.is_none())) || focused,
        ));
        Hit {
            held,
            clicked: (held && over && self.input.released)
                || (focused && self.input.enter && self.edit.is_none()),
            warm: self.ease(id, 0.0, warm, 18.0),
        }
    }

    /// Explain what is under the pointer after a short rest.
    pub fn hint(&mut self, r: Rect, text: impl Into<String>) {
        if self.pointer_in(r) && self.active.is_none() {
            let text = text.into();
            self.hint = Some((id((self.layer, &text)), r, text));
        }
    }

    fn draw_hint(&mut self) {
        let Some((id, r, text)) = self.hint.take() else {
            self.hint_age = (0, 0.0);
            return;
        };
        if self.hint_age.0 != id {
            self.hint_age = (id, 0.0);
        }
        self.hint_age.1 += self.seconds;
        if self.hint_age.1 < HINT_DELAY {
            self.moving = true;
            return;
        }
        let window = self.window();
        self.clip = window;
        let style = theme::BODY;
        let lines = self.wrap(style, 230.0, &text);
        let w = lines
            .iter()
            .map(|l| self.width(style, l))
            .fold(0.0, f32::max)
            + 20.0;
        let h = lines.len() as f32 * style.size * style.leading + 12.0;
        let x = (r.cx() - w / 2.0).clamp(8.0, (window.w - w - 8.0).max(8.0));
        let below = r.bottom() + 8.0;
        let y = if below + h < window.h {
            below
        } else {
            r.y - h - 8.0
        };
        let sheet = Rect::new(x, y, w, h);
        let low = Rect::new(x, y + 4.0, w, h);
        self.glow(low, 10.0, 14.0, theme::SHADOW);
        self.pill(sheet, 10.0, theme::PAPER);
        self.paragraph(
            Align::Left,
            x + 10.0,
            y + 6.0,
            w,
            style,
            theme::WHITE,
            &text,
        );
    }

    /// The face of a button: luminous platinum white for the main choice and
    /// active toggles (with deep obsidian ink), smooth borderless obsidian
    /// otherwise.
    pub fn face(&mut self, r: Rect, radius: f32, hit: Hit, main: bool) {
        let (rest, lit) = if main {
            (theme::MAIN, theme::MAIN_LIT)
        } else {
            ([theme::BUTTON; 2], [theme::BUTTON_LIT; 2])
        };
        let low = if hit.held { 1.0 } else { 0.0 };
        let r = Rect::new(r.x, r.y + low, r.w, r.h);
        let paint = [0, 1].map(|i| rest[i].mix(lit[i], hit.warm));
        self.pill(r, radius, paint);
    }

    /// A button. `strong` marks the main choice of its sheet.
    pub fn button(
        &mut self,
        name: impl Hash,
        r: Rect,
        label: &str,
        enabled: bool,
        strong: bool,
    ) -> bool {
        let hit = self.hit(id(name), r, enabled);
        let color = if enabled {
            self.face(r, CORNER, hit, strong);
            theme::on_face(strong)
        } else {
            self.pill(r, CORNER, theme::WELL);
            theme::DIM
        };
        self.line(Align::Centre, r.cx(), r.cy(), theme::NAME, color, label);
        hit.clicked
    }

    /// Two steppers and a track for a whole number of `step`s from the minimum.
    pub fn slider(
        &mut self,
        name: impl Hash,
        r: Rect,
        value: &mut u64,
        range: (u64, u64),
        step: u64,
    ) {
        let id = id(name);
        let (lo, hi) = (range.0, range.1.max(range.0));
        *value = (*value).clamp(lo, hi);
        for (k, sign, x) in [(0, "−", r.x), (1, "+", r.right() - r.h)] {
            let b = Rect::new(x, r.y, r.h, r.h);
            let hit = self.hit(
                super::kit::id((id, k)),
                b,
                if k == 0 { *value > lo } else { *value < hi },
            );
            if hit.clicked {
                *value = if k == 0 {
                    value.saturating_sub(step).max(lo)
                } else {
                    value.saturating_add(step).min(hi)
                };
            }
            self.face(b, 5.0, hit, false);
            self.line(
                Align::Centre,
                b.cx(),
                b.cy(),
                theme::FIGURE,
                theme::WHITE,
                sign,
            );
        }
        let track = Rect::new(r.x + r.h + 10.0, r.y, r.w - 2.0 * r.h - 20.0, r.h);
        let hit = self.hit(id, track.grow(4.0), hi > lo);
        if hit.held
            && let Some([x, _]) = self.input.pointer
        {
            let t = f64::from(((x - track.x) / track.w).clamp(0.0, 1.0));
            let steps = (t * (hi - lo) as f64 / step as f64).round() as u64;
            *value = if t >= 1.0 {
                hi
            } else {
                lo.saturating_add(steps * step).min(hi)
            };
        }
        let t = if hi > lo {
            ((*value - lo) as f64 / (hi - lo) as f64) as f32
        } else {
            0.0
        };
        self.bar(
            Rect::new(track.x, r.cy() - 2.0, track.w, 4.0),
            t,
            theme::LEVEL,
        );
        let x = track.x + track.w * t;
        self.disc(x, r.cy(), 6.0 + hit.warm, theme::WHITE);
    }

    /// A level in a trough, from the left.
    pub fn bar(&mut self, r: Rect, fraction: f32, color: Color) {
        let radius = r.h / 2.0;
        self.pill(r, radius, theme::TRACK);
        let w = r.w * fraction.clamp(0.0, 1.0);
        if w > 0.5 {
            let level = Rect::new(r.x, r.y, w.max(r.h), r.h);
            self.pill(level, radius, color);
        }
    }

    /// A figure that turns into a text field when clicked. `tenths` edits a
    /// value stored in tenths, shown with one decimal and a percent sign.
    pub fn field(
        &mut self,
        name: impl Hash,
        r: Rect,
        value: &mut u64,
        range: (u64, u64),
        tenths: bool,
    ) {
        let id = id(name);
        let shown = |v: u64| {
            if tenths {
                format!("{}.{}%", v / 10, v % 10)
            } else {
                crate::format::grouped(v)
            }
        };
        let hit = self.hit(id, r, true);
        if hit.clicked && self.edit.is_none() {
            let text = shown(*value).replace([',', '%'], "");
            self.edit = Some(Edit {
                id,
                text,
                fresh: true,
            });
            self.focus = Some(id);
        }
        let mut text = shown(*value);
        let mut editing = false;
        if let Some(mut e) = self.edit.take_if(|e| e.id == id) {
            editing = true;
            if e.fresh && (!self.input.typed.is_empty() || self.input.erase > 0) {
                e.text.clear();
                e.fresh = false;
            }
            for _ in 0..self.input.erase {
                e.text.pop();
            }
            e.text.push_str(&self.input.typed);
            e.text.truncate(16);
            // The value follows the typing, so a button pressed next sees it.
            if let Ok(v) = e.text.parse::<f64>() {
                let v = if tenths { v * 10.0 } else { v };
                *value = (v.round() as u64).clamp(range.0, range.1.max(range.0));
            }
            text = e.text.clone();
            if !(self.input.enter && !hit.clicked) {
                self.edit = Some(e);
            }
        }
        self.pill(r, 7.0, theme::WELL);
        let glow = if editing { 0.9 } else { hit.warm * 0.8 };
        self.pill(r, 7.0, theme::HOVER.fade(glow));
        let right = r.right() - 8.0;
        let fresh = editing && self.edit.as_ref().is_some_and(|e| e.fresh);
        if fresh {
            let w = self.width(theme::FIGURE, &text);
            let all = Rect::around(right - w / 2.0, r.cy(), w + 4.0, r.h - 8.0);
            self.pill(all, 3.0, theme::MAIN[0]);
        } else if editing {
            let caret = Rect::new(right + 1.0, r.y + 6.0, 1.0, r.h - 12.0);
            self.fill(caret, theme::WHITE);
        }
        let color = theme::on_face(fresh);
        self.line(Align::Right, right, r.cy(), theme::FIGURE, color, &text);
    }

    /// A window onto taller content. `body` draws from the given top edge and
    /// returns its bottom edge.
    pub fn scroll(&mut self, name: impl Hash, view: Rect, body: impl FnOnce(&mut Ui, f32) -> f32) {
        let id = id(name);
        let (offset, before) = self.scrolls.get(&id).copied().unwrap_or_default();
        let outer = self.clip;
        self.clip = outer.meet(view);
        self.out_of_view = 0.0;
        let bottom = body(self, view.y - offset);
        let height = bottom - (view.y - offset);
        let most = (height - view.h).max(0.0);
        let mut next = offset + std::mem::take(&mut self.out_of_view);
        if self.pointer_in(view) {
            next -= self.input.wheel;
        }
        let next = next.clamp(0.0, most);
        if next != offset || height != before {
            self.moving = true;
        }
        self.scrolls.insert(id, (next, height));
        if most > 0.5 {
            let edge = 20.0;
            if next < most - 0.5 {
                let r = Rect::new(view.x, view.bottom() - edge, view.w, edge);
                // The panel itself comes in over the text, so no edge shows.
                let a = [0.0, 1.0, 1.0, 0.0];
                self.push(Kind::Panel, r, a, [0.0; 4], [theme::PANEL[1]; 2]);
            }
            let tall = (view.h * view.h / height).max(24.0);
            let y = view.y + (view.h - tall) * next / most;
            let thumb = Rect::new(view.right() - 3.0, y, 3.0, tall);
            self.pill(thumb, 1.5, theme::WHITE.fade(0.3));
        }
        self.clip = outer;
    }

    /// How tall a scrolled sheet's content was in the last frame.
    pub fn content(&self, name: impl Hash) -> f32 {
        self.scrolls.get(&id(name)).map_or(0.0, |s| s.1)
    }

    /// Start a scrolled sheet from its top again.
    pub fn rewind(&mut self, name: impl Hash) {
        if let Some(s) = self.scrolls.get_mut(&id(name)) {
            s.0 = 0.0;
        }
    }
}

#[cfg(test)]
pub mod testing {
    //! Drive the interface as a player would, without a window.
    use super::*;

    impl Ui {
        pub fn aim(&mut self, at: [f32; 2]) {
            self.next.pointer = Some(at);
        }

        pub fn press(&mut self) {
            self.next.pressed = true;
            self.captured = true;
        }

        pub fn release(&mut self) {
            self.next.released = true;
            self.captured = false;
        }

        pub fn turn_wheel(&mut self, points: f32) {
            self.next.wheel += points;
        }

        pub fn named(&mut self, key: NamedKey) -> bool {
            self.key(&Key::Named(key), None)
        }

        pub fn types(&mut self, text: &str) -> bool {
            text.chars().all(|c| {
                let c = c.to_string();
                self.key(&Key::Character(c.as_str().into()), Some(&c))
            })
        }

        /// Where a control of the last frame shows. None when it is absent,
        /// disabled or scrolled out of view.
        pub fn find(&self, control: Id) -> Option<Rect> {
            let r = self.stops.iter().find(|s| s.0 == control)?.1;
            (r.w > 0.0 && r.h > 0.0).then_some(r)
        }

        /// The sheets of the last frame, bottom first.
        pub fn sheets(&self) -> Vec<Rect> {
            self.last_layers.iter().map(|l| l.1).collect()
        }

        /// Text of the last frame that lies on the map and not on a sheet.
        pub fn loose(&self) -> Vec<(Rect, &str)> {
            let sheet = |id: &Id| self.last_layers.iter().any(|l| l.0 == *id);
            let loose = self.written.iter().filter(|w| !sheet(&w.0));
            loose.map(|(_, r, text)| (*r, text.as_str())).collect()
        }

        /// Text of the last frame that runs into other text of its sheet, or
        /// out of its sheet or button.
        pub fn crowded(&self) -> Vec<String> {
            let mut out = Vec::new();
            let within = |a: Rect, b: Rect| a.x > b.x - 0.5 && a.right() < b.right() + 0.5;
            for (i, (layer, r, text)) in self.written.iter().enumerate() {
                // The map's own labels move with the map.
                let Some((_, sheet)) = self.last_layers.iter().find(|l| l.0 == *layer) else {
                    continue;
                };
                if !within(*r, *sheet) {
                    out.push(format!("{text:?} leaves its sheet"));
                }
                let about = |c: &Rect| c.contains([r.cx(), r.cy()]);
                for (_, c) in self.stops.iter().filter(|s| about(&s.1)) {
                    if !within(*r, *c) {
                        out.push(format!("{text:?} leaves its control"));
                    }
                }
                let around = Rect::new(r.x - 4.0, r.y, r.w + 8.0, r.h);
                for (_, other, words) in self.written[..i].iter().filter(|w| w.0 == *layer) {
                    let shared = around.meet(*other);
                    if shared.w > 0.0 && shared.h > 0.0 {
                        out.push(format!("{text:?} runs into {words:?}"));
                    }
                }
            }
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: [u32; 2] = [1280, 720];
    const SHEET: Rect = Rect::new(0.0, 0.0, 400.0, 300.0);

    fn frame<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
        ui.begin(SIZE, 1.0, 1.0 / 60.0);
        let out = ui.layer("sheet", SHEET, body);
        ui.end();
        out
    }

    fn click(ui: &mut Ui, at: [f32; 2], mut body: impl FnMut(&mut Ui) -> bool) -> bool {
        frame(ui, &mut body);
        ui.aim(at);
        ui.press();
        ui.release();
        frame(ui, &mut body)
    }

    #[test]
    fn a_button_clicks_once_when_pressed_and_released_on_it() {
        let r = Rect::new(20.0, 20.0, 100.0, 30.0);
        let button = |ui: &mut Ui| ui.button("b", r, "Go", true, false);
        let mut ui = Ui::default();
        assert!(click(&mut ui, [50.0, 30.0], button));
        assert!(!frame(&mut ui, button), "a click lasts one frame");
        assert!(!click(&mut ui, [200.0, 30.0], button), "beside it");
        // Pressed on it, released elsewhere.
        ui.aim([50.0, 30.0]);
        ui.press();
        assert!(!frame(&mut ui, button));
        ui.aim([200.0, 30.0]);
        ui.release();
        assert!(!frame(&mut ui, button));
        let disabled = |ui: &mut Ui| ui.button("b", r, "Go", false, false);
        assert!(!click(&mut ui, [50.0, 30.0], disabled));
    }

    #[test]
    fn the_sheet_on_top_takes_the_pointer_from_the_one_below_and_the_map() {
        let r = Rect::new(20.0, 20.0, 100.0, 30.0);
        let mut ui = Ui::default();
        let both = |ui: &mut Ui| {
            ui.begin(SIZE, 1.0, 0.016);
            let below = ui.layer("below", SHEET, |ui| ui.button("b", r, "Below", true, false));
            let above = ui.layer("above", r, |ui| ui.button("a", r, "Above", true, false));
            ui.end();
            (below, above)
        };
        both(&mut ui);
        ui.aim([50.0, 30.0]);
        assert!(ui.covers_pointer());
        ui.press();
        ui.release();
        assert_eq!(both(&mut ui), (false, true));
        ui.aim([600.0, 500.0]);
        assert!(!ui.covers_pointer(), "the map stays reachable");
    }

    #[test]
    fn a_slider_drags_in_steps_and_stays_in_range() {
        let r = Rect::new(0.0, 0.0, 300.0, 20.0);
        let mut ui = Ui::default();
        let mut value = 5_000;
        let show = |ui: &mut Ui, value: &mut u64| {
            frame(ui, |ui| ui.slider("s", r, value, (1_000, 20_000), 100));
        };
        show(&mut ui, &mut value);
        // The track runs from 30 to 270.
        ui.aim([150.0, 10.0]);
        ui.press();
        show(&mut ui, &mut value);
        assert_eq!(value, 10_500);
        ui.aim([900.0, 400.0]);
        show(&mut ui, &mut value);
        assert_eq!(value, 20_000, "a drag keeps the slider outside it");
        ui.aim([-50.0, 10.0]);
        ui.release();
        show(&mut ui, &mut value);
        assert_eq!(value, 1_000);
        ui.aim([290.0, 10.0]);
        ui.press();
        ui.release();
        show(&mut ui, &mut value);
        assert_eq!(value, 1_100, "a stepper adds one step");
    }

    #[test]
    fn a_figure_can_be_typed_and_is_clamped() {
        let r = Rect::new(20.0, 20.0, 100.0, 30.0);
        let mut ui = Ui::default();
        let mut value = 50;
        let show = |ui: &mut Ui, value: &mut u64| {
            frame(ui, |ui| ui.field("f", r, value, (0, 400), true));
        };
        show(&mut ui, &mut value);
        assert!(!ui.types("1"), "keys reach the game until a field is open");
        ui.aim([50.0, 30.0]);
        ui.press();
        ui.release();
        show(&mut ui, &mut value);
        assert!(ui.types("12x.5"), "a field takes every key");
        show(&mut ui, &mut value);
        assert_eq!(value, 125);
        ui.named(NamedKey::Backspace);
        ui.named(NamedKey::Backspace);
        show(&mut ui, &mut value);
        assert_eq!(value, 120);
        ui.types("99");
        ui.named(NamedKey::Enter);
        show(&mut ui, &mut value);
        assert_eq!(value, 400, "clamped to the range");
        assert!(!ui.types("1"), "Enter closes the field");
    }

    #[test]
    fn tab_moves_between_controls_and_enter_presses_them() {
        let mut ui = Ui::default();
        let show = |ui: &mut Ui| {
            frame(ui, |ui| {
                let a = ui.button("a", Rect::new(0.0, 0.0, 80.0, 20.0), "A", true, false);
                ui.button("off", Rect::new(0.0, 30.0, 80.0, 20.0), "Off", false, false);
                let b = ui.button("b", Rect::new(0.0, 60.0, 80.0, 20.0), "B", true, false);
                (a, b)
            })
        };
        show(&mut ui);
        assert!(!ui.named(NamedKey::Enter), "nothing has the focus");
        for (tabs, pressed) in [(1, (true, false)), (1, (false, true)), (1, (true, false))] {
            for _ in 0..tabs {
                ui.named(NamedKey::Tab);
                show(&mut ui);
            }
            assert!(ui.named(NamedKey::Enter));
            assert_eq!(show(&mut ui), pressed);
        }
        assert!(ui.named(NamedKey::Escape));
        show(&mut ui);
        assert!(!ui.named(NamedKey::Enter));
    }

    #[test]
    fn a_sheet_scrolls_within_its_content_and_clips_controls() {
        let view = Rect::new(0.0, 0.0, 200.0, 100.0);
        let mut ui = Ui::default();
        let show = |ui: &mut Ui| {
            let mut out = (0.0, false);
            frame(ui, |ui| {
                ui.scroll("s", view, |ui, top| {
                    let r = Rect::new(0.0, top + 220.0, 80.0, 20.0);
                    out = (top, ui.button("deep", r, "Deep", true, false));
                    top + 300.0
                });
            });
            out
        };
        show(&mut ui);
        // The button lies below the view: a click at its place misses.
        ui.aim([40.0, 230.0]);
        ui.press();
        ui.release();
        assert!(!show(&mut ui).1);
        ui.aim([40.0, 50.0]);
        ui.turn_wheel(-1_000.0);
        show(&mut ui);
        assert_eq!(show(&mut ui).0, -200.0, "no further than the content");
        ui.aim([40.0, 30.0]);
        ui.press();
        ui.release();
        assert!(show(&mut ui).1);
        ui.turn_wheel(1_000.0);
        show(&mut ui);
        assert_eq!(show(&mut ui).0, 0.0);
        // Keyboard focus brings it into view.
        ui.named(NamedKey::Tab);
        show(&mut ui);
        show(&mut ui);
        assert!(show(&mut ui).0 <= -140.0);
    }

    #[test]
    fn the_design_fits_small_windows_and_grows_in_large_ones() {
        let sized =
            |size: [f32; 2], scale: f32, own| size.map(|v| (v / fitted(size, scale, own)).round());
        let points = |size, scale| sized(size, scale, Size::Medium);
        assert_eq!(points([1600.0, 900.0], 1.0), [1600.0, 900.0]);
        assert_eq!(points([3200.0, 1800.0], 2.0), [1600.0, 900.0]);
        let [w, h] = points([1280.0, 720.0], 1.0);
        assert!(w > 1280.0 && w < 1600.0 && h > 720.0, "{w} {h}");
        assert_eq!(points([1024.0, 576.0], 1.0), [1280.0, 720.0]);
        let [w, h] = points([2560.0, 1440.0], 1.0);
        assert!(w > 1600.0 && w < 2560.0 && h > 900.0, "{w} {h}");
        // The player's size changes the room, but never below what it needs.
        for size in [[1280.0, 720.0], [1920.0, 1080.0], [3840.0, 2160.0]] {
            let widths = Size::ALL.map(|own| sized(size, 1.0, own)[0]);
            assert!(widths[0] > widths[1] && widths[1] > widths[2], "{widths:?}");
            assert!(widths[2] >= LEAST[0], "{widths:?}");
        }
        for size in Size::ALL {
            assert_eq!(Size::from_code(size.code()), Some(size));
        }
    }

    #[test]
    fn text_wraps_at_spaces_and_keeps_line_breaks() {
        let mut ui = Ui::default();
        ui.begin(SIZE, 1.0, 0.0);
        let text = "Zone more land for homes near jobs and clinics";
        let lines = ui.wrap(theme::BODY, 120.0, text);
        assert!(lines.len() > 1);
        assert_eq!(lines.join(" "), text);
        for l in &lines {
            assert!(ui.width(theme::BODY, l) <= 120.0, "{l}");
        }
        assert_eq!(ui.wrap(theme::BODY, 500.0, "a\nb"), ["a", "b"]);
    }
}
