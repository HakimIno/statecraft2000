//! What stays on screen during play. Windows open at the top of both sides: a
//! page on the left, the selected lot on the right. Goals and the clock lie at
//! the bottom left, what needs attention at the bottom right, and in the middle
//! the things to build over a row of small buttons for everything else.
use super::{
    Action, DebugStats, LiveState, MapFlow, MapLabel, MapOverlay, Notice, Panel, PanelInput,
    Sketch,
    icons::Icon,
    kit::{Align, CORNER, Rect, Ui, id},
    pages::Page,
    sheet::{self, Column, Head, MARGIN, icon_button},
    theme::{self, Color, Style},
    words::{goal_name, locked_text, place, request_text, tool_name, unlock_name},
};
use crate::{
    format::{date, days, grouped, long_date, signed},
    governor::{Access, Kind, NationSummary, Tone, ZoneDemand, rejection_text},
    host::Status,
    lang::t,
    models::{Country, Model},
    portraits::Picture,
    sky::{Hold, Report, Weather, Wish},
    tools::Tool,
    warnings::Warning,
};
use game_core::{calendar::TERM_END, commands::Service, road::RoadKind};
use simulation::points;

/// Space around the edge of the window, and between parts.
const EDGE: f32 = 8.0;
const GAP: f32 = 6.0;
/// The parts along the top, the clock and the dock.
const BAR: f32 = 36.0;
/// Windows start below the bar.
const TOP: f32 = EDGE + BAR + 8.0;
/// Everything at the left and at the right is this wide.
const SIDE: f32 = 272.0;
/// Goals stay beside an open page in windows at least this tall.
const TALL: f32 = 880.0;
/// Buttons of the dock, from one to the next.
const BUTTON: f32 = 30.0;
/// Tiles of the tray.
const TILE: [f32; 2] = [54.0, 56.0];
const PITCH: f32 = 56.0;
const GROUP_GAP: f32 = 12.0;
const TRAY: f32 = 86.0;
/// What a tool brings and costs, beside the tray.
const CARD: f32 = 216.0;
/// A line of the goals.
const GOAL: f32 = 18.0;
/// A demand level is full at this many buildings' worth.
const FULL_DEMAND: f32 = 5.0;
/// Seconds a message stays.
const NOTICE: f32 = 6.0;

/// One figure in the bar, after its pictogram.
struct Stat {
    icon: Option<Icon>,
    value: String,
    color: Color,
    hint: String,
}

/// Figures that belong together, under a title. A click opens their page.
struct Group {
    title: &'static str,
    page: Page,
    stats: Vec<Stat>,
}

fn stat(icon: Icon, value: String, hint: impl Into<String>) -> Stat {
    Stat {
        icon: Some(icon),
        value,
        color: theme::WHITE,
        hint: hint.into(),
    }
}

impl Stat {
    fn width(&self, ui: &mut Ui) -> f32 {
        ui.width(theme::FIGURE, &self.value) + self.icon.map_or(0.0, |_| 17.0)
    }

    fn show(&self, ui: &mut Ui, mut x: f32, cy: f32) {
        let r = Rect::new(x - 5.0, cy - 9.0, self.width(ui) + 10.0, 18.0);
        if let Some(icon) = self.icon {
            ui.icon(icon, x + 6.0, cy, 13.0, theme::MUTED);
            x += 17.0;
        }
        ui.line(Align::Left, x, cy, theme::FIGURE, self.color, &self.value);
        ui.hint(r, self.hint.as_str());
    }
}

impl Group {
    const GAP: f32 = 11.0;

    fn width(&self, ui: &mut Ui) -> f32 {
        let gaps = Self::GAP * (self.stats.len() - 1) as f32;
        let row: f32 = self.stats.iter().map(|s| s.width(ui)).sum();
        let title = ui.width(theme::HEADING, &self.title.to_uppercase());
        (row + gaps).max(title) + 22.0
    }

    /// Returns whether it was clicked. `open` tells that its page shows.
    fn show(&self, ui: &mut Ui, r: Rect, open: bool) -> bool {
        let hit = ui.hit(id(("figures", self.page)), r, true);
        ui.panel(r, CORNER);
        ui.pill(r, CORNER, theme::HOVER.fade(0.6 * hit.warm));
        let title = self.title.to_uppercase();
        let (cx, style) = (r.cx(), theme::HEADING);
        ui.line(Align::Centre, cx, r.y + 10.0, style, theme::MUTED, &title);
        let gaps = Self::GAP * (self.stats.len() - 1) as f32;
        let row: f32 = self.stats.iter().map(|s| s.width(ui)).sum::<f32>() + gaps;
        let mut x = cx - row / 2.0;
        for s in &self.stats {
            s.show(ui, x, r.y + 24.0);
            x += s.width(ui) + Self::GAP;
        }
        // A tab on the lower edge says that there is more behind it.
        let lit = ui.ease(id((self.page, "tab")), 0.0, f32::from(u8::from(open)), 16.0);
        let lit = lit.max(hit.warm);
        let tab = Rect::around(cx, r.bottom(), 16.0 + 6.0 * lit, 6.0);
        ui.pill(tab, 3.0, theme::MAIN);
        ui.icon(Icon::Down, cx, tab.cy() + 0.5, 6.0, theme::INK);
        hit.clicked
    }
}

impl Panel {
    pub fn show(&mut self, ui: &mut Ui, input: &PanelInput) -> Vec<Action> {
        let mut out = Vec::new();
        map_overlay(ui, input.overlay);
        if let (Some(s), false) = (input.summary, self.hidden) {
            let playing = input.live.as_ref().filter(|_| input.report.is_none());
            if let Some(sketch) = playing.and_then(|l| l.sketch.as_ref()) {
                sketch_label(ui, sketch);
            }
            let goals = self.goals_place(ui, input, s);
            let clock_top = ui.window().h - EDGE - BAR;
            let floor = goals.map_or(clock_top, |r| r.y) - GAP;
            self.open_page(ui, input, s, floor, &mut out);
            nation_card(ui, s);
            self.figures(ui, s);
            if input.slots.is_some() && menu_button(ui) {
                out.push(Action::OpenMenu);
            }
            let top = match (input.sky, &input.report) {
                (Some(sky), None) => self.sky(ui, sky, input.slots.is_some(), &mut out),
                _ => TOP,
            };
            clock(ui, input, s, &mut out);
            if let Some(r) = goals {
                self.goals(ui, r, s);
            }
            let floor = match input.report {
                None => self.warnings(ui, s),
                Some(_) => ui.window().h - EDGE,
            };
            self.lot(ui, input, top, floor, &mut out);
            self.dock(ui, input, s, playing, &mut out);
            self.announce(ui, input, s);
        }
        let message = input.message.as_deref();
        if let Some(report) = input.report {
            let player = input.summary.map(|s| s.nation);
            self.term_report(ui, report, player, input.slots.is_some(), &mut out);
        } else if let (Some(slots), true) = (input.slots, self.menu) {
            let nation = input.summary.map(|s| s.nation);
            self.game_menu(ui, nation, slots, message, &mut out);
        }
        if self.show_debug {
            debug(ui, &input.debug);
        }
        out
    }

    /// The row of small buttons at the bottom: ways to use the pointer, then
    /// the pages. What can be built lies in a tray above it.
    fn dock(
        &mut self,
        ui: &mut Ui,
        input: &PanelInput,
        s: &NationSummary,
        live: Option<&LiveState>,
        out: &mut Vec<Action>,
    ) {
        const PAD: f32 = 3.0;
        const BREAK: f32 = 11.0;
        let tray = live.and_then(|l| Some((l, Tray::new(ui, s, l)?)));
        let value = live.and_then(|l| l.land_value);
        let pages = Page::available(input);
        let first = tray.as_ref().map_or(0, |_| 2) + usize::from(value.is_some());
        let split = if first > 0 { BREAK } else { 0.0 };
        let w = (first + pages.len()) as f32 * BUTTON + split + 2.0 * PAD;
        let window = ui.window();
        let area = Rect::new(window.cx() - w / 2.0, window.h - EDGE - BAR, w, BAR);
        // A tool in hand shows where it lies.
        let held = live.and_then(|l| l.tool);
        let open = !self.folded || held.is_some();
        ui.layer("dock", area, |ui| {
            ui.panel(area, sheet::CORNER);
            let place = |i: usize| {
                let gap = if i < first { 0.0 } else { split };
                let x = area.x + PAD + gap + (i as f32 + 0.5) * BUTTON;
                Rect::around(x, area.cy(), BUTTON - 2.0, BUTTON - 2.0)
            };
            let lit = |on: bool| if on { Look::Chosen } else { Look::Plain };
            if tray.is_some() {
                let select = id(("tool", None::<Tool>));
                let hint = format!("{}\n{}", t!("tool.select"), t!("tool.select_note"));
                let look = lit(held.is_none());
                if dock_button(ui, select, place(0), Icon::Select, look, &hint) {
                    out.push(Action::SetTool(None));
                }
                let look = match (held, open) {
                    (Some(_), _) => Look::Chosen,
                    (None, true) => Look::Open,
                    (None, false) => Look::Plain,
                };
                let hint = t!("tool.build");
                if dock_button(ui, id("build"), place(1), Icon::Build, look, hint) {
                    self.folded = open;
                    if held.is_some() {
                        out.push(Action::SetTool(None));
                    }
                }
            }
            if let Some((_, on)) = value {
                let (r, icon) = (place(first - 1), Icon::LandValue);
                let hint = format!("{}\n{}", t!("tool.value"), t!("tool.value_note"));
                if dock_button(ui, id("land value"), r, icon, lit(on), &hint) {
                    out.push(Action::ToggleLandValue);
                }
            }
            if first > 0 {
                let x = place(first - 1).right() + 1.0 + BREAK / 2.0;
                ui.fill(Rect::around(x, area.cy(), 1.0, BAR - 16.0), theme::LINE);
            }
            for (i, page) in pages.into_iter().enumerate() {
                let r = place(first + i);
                let on = self.page == Some(page);
                let hint = format!("{}\n{}", page.name(), page.note());
                if dock_button(ui, id(page), r, page.into(), lit(on), &hint) {
                    self.turn_to(ui, page);
                }
                if !on && s.warnings.iter().any(|w| warning_page(w) == page) {
                    ui.disc(r.right() - 6.0, r.y + 6.0, 3.0, theme::CAUTION);
                }
            }
        });
        let mut top = area.y - GAP;
        if let (Some((live, tray)), true) = (tray, open) {
            top = tray.show(ui, s, live, out);
        }
        if let Some((rules, true)) = value {
            value_legend(ui, rules, window.cx(), top);
        }
    }

    /// Open a page, or close it when it is open.
    fn turn_to(&mut self, ui: &mut Ui, page: Page) {
        self.page = (self.page != Some(page)).then_some(page);
        ui.rewind("page");
    }

    /// Money, people, stock and health at the top centre.
    fn figures(&mut self, ui: &mut Ui, s: &NationSummary) {
        let mut money = vec![stat(
            Icon::Coins,
            grouped(s.treasury_minor),
            t!("bar.balance_hint"),
        )];
        if let Some(b) = s.budget {
            let result = super::pages::result(&b.last_month);
            money.push(Stat {
                icon: None,
                value: signed(result),
                color: theme::trend(result),
                hint: t!("bar.result_hint").into(),
            });
        }
        let n = |v: u32| grouped(u64::from(v));
        let mut homeless = stat(Icon::Homes, n(s.unmet_households), t!("bar.homeless_hint"));
        if s.unmet_households > 0 {
            homeless.color = theme::CAUTION;
        }
        let people = vec![
            stat(Icon::People, n(s.residents), t!("bar.residents_hint")),
            homeless,
            stat(Icon::Work, n(s.available_workers), t!("bar.idle_hint")),
        ];
        let stock = vec![stat(
            Icon::Material,
            n(s.material_units),
            t!("bar.material_hint", price = s.material_price_minor),
        )];
        let mut groups = vec![
            Group {
                title: t!("bar.treasury"),
                page: Page::Treasury,
                stats: money,
            },
            Group {
                title: t!("bar.people"),
                page: Page::People,
                stats: people,
            },
            Group {
                title: t!("bar.material"),
                page: Page::Economy,
                stats: stock,
            },
        ];
        if let Some(w) = &s.works {
            let covered = format!("{}%", w.coverage_ppm / 10_000);
            groups.push(Group {
                title: t!("bar.health"),
                page: Page::Works,
                stats: vec![stat(Icon::Clinic, covered, t!("bar.health_hint"))],
            });
        }
        let widths: Vec<f32> = groups.iter().map(|g| g.width(ui)).collect();
        let w = widths.iter().sum::<f32>() + GAP * (groups.len() - 1) as f32;
        let area = Rect::new(ui.window().cx() - w / 2.0, EDGE, w, BAR);
        ui.layer("figures", area, |ui| {
            let mut x = area.x;
            for (g, w) in groups.iter().zip(widths) {
                let open = self.page == Some(g.page);
                if g.show(ui, Rect::new(x, area.y, w, BAR), open) {
                    self.turn_to(ui, g.page);
                }
                x += w + GAP;
            }
        });
    }

    /// Where the milestones lie: above the clock, unless an open page needs
    /// the room.
    fn goals_place(&self, ui: &Ui, input: &PanelInput, s: &NationSummary) -> Option<Rect> {
        let window = ui.window();
        let covered = (self.page.is_some() || self.shown.is_some()) && window.h < TALL;
        if s.goals.is_empty() || input.report.is_some() || covered {
            return None;
        }
        let left = s.goals.iter().any(|g| g.reached_at.is_none());
        let bar = if left { 7.0 } else { 0.0 };
        let h = 34.0 + s.goals.len() as f32 * GOAL + bar;
        let y = window.h - EDGE - BAR - GAP - h;
        Some(Rect::new(EDGE, y, SIDE, h))
    }

    /// The milestones. The next one is a bar that fills up. A click opens the
    /// page with more about them.
    fn goals(&mut self, ui: &mut Ui, r: Rect, s: &NationSummary) {
        let next = s.goals.iter().position(|g| g.reached_at.is_none());
        ui.layer("goals", r, |ui| {
            let hit = ui.hit(id("goals"), r, true);
            ui.panel(r, sheet::CORNER);
            ui.pill(r, sheet::CORNER, theme::HOVER.fade(0.4 * hit.warm));
            let mut c = Column::inside(ui, r, -2.0);
            c.heading(t!("goal.heading"));
            for (i, g) in s.goals.iter().enumerate() {
                let from = c.y;
                let name = goal_name(&g.name);
                if next == Some(i) {
                    let share = s.residents as f32 / g.residents.max(1) as f32;
                    let text = t!("goal.progress", have = s.residents, residents = g.residents);
                    c.meter(name, &text, share, None, theme::LEVEL);
                } else {
                    let (cy, right) = (c.y + GOAL / 2.0, c.right() - 7.0);
                    let text = g.reached_at.map_or_else(|| grouped(g.residents), date);
                    let (x, ink) = (c.x + 7.0, theme::MUTED);
                    let mut at = x;
                    if g.reached_at.is_some() {
                        c.ui.icon(Icon::Check, x + 5.0, cy, 12.0, theme::GOOD);
                        at += 16.0;
                    }
                    c.ui.line(Align::Left, at, cy, theme::BODY, ink, name);
                    c.ui.line(Align::Right, right, cy, theme::FIGURE, ink, &text);
                    c.gap(GOAL);
                }
                if let Some(u) = g.unlocks {
                    let r = Rect::new(c.x, from, c.w, c.y - from);
                    let what = unlock_name(u);
                    c.ui.hint(r, t!("goal.unlocks", goal = name, what = what));
                }
            }
            if hit.clicked {
                self.page = Some(Page::Rivals);
                ui.rewind("page");
            }
        });
    }

    /// The open page slides in from the left, down to `floor` at most.
    fn open_page(
        &mut self,
        ui: &mut Ui,
        input: &PanelInput,
        s: &NationSummary,
        floor: f32,
        out: &mut Vec<Action>,
    ) {
        let open = ui.ease(
            id("page"),
            0.0,
            f32::from(u8::from(self.page.is_some())),
            14.0,
        );
        if self.page.is_some() {
            self.shown = self.page;
        } else if open <= 0.0 {
            self.shown = None;
        }
        let Some(page) = self.shown else { return };
        let head = Head {
            icon: Some(page.into()),
            title: page.name(),
            note: page.note(),
            picture: Some(page.picture(Country::of(s.nation))),
            close: Some(("close page", t!("page.close"))),
            ..Head::default()
        };
        let goal = sheet::height(ui, "page", head.height()).min(floor - TOP);
        let h = ui.ease(id("page height"), goal, goal, 16.0);
        let x = EDGE - (SIDE + EDGE) * (1.0 - open);
        let r = Rect::new(x, TOP, SIDE, h);
        ui.layer("page", r, |ui| {
            if head.show(ui, r) {
                self.page = None;
            }
            sheet::body(ui, "page", r, head.height(), |column| {
                self.page(page, column, input, s, out)
            });
        });
    }

    /// The selected lot, on the right between `top` and `floor`.
    fn lot(
        &mut self,
        ui: &mut Ui,
        input: &PanelInput,
        top: f32,
        floor: f32,
        out: &mut Vec<Action>,
    ) {
        let window = ui.window();
        let wanted = input.lot.is_some();
        let open = ui.ease(id("lot"), 0.0, f32::from(u8::from(wanted)), 14.0);
        if wanted {
            self.shown_lot = input.lot.clone().map(|lot| (lot, input.picture));
        } else if open <= 0.0 {
            self.shown_lot = None;
        }
        let Some((lot, picture)) = self.shown_lot.clone() else {
            return;
        };
        let (x, z) = lot.cell.coordinates();
        let place = t!("lot.place", nation = lot.owner.get(), x = x, z = z);
        let head = Head {
            nation: Some(lot.owner),
            title: t!("lot.heading"),
            note: &place,
            picture,
            close: Some(("close lot", t!("page.close"))),
            ..Head::default()
        };
        let room = (floor - GAP - top).max(0.0);
        let goal = sheet::height(ui, "lot", head.height()).min(room);
        let h = ui.ease(id("lot height"), goal, goal, 16.0);
        let x = window.w - (SIDE + EDGE) * open;
        let r = Rect::new(x, top, SIDE, h);
        ui.layer("lot", r, |ui| {
            if head.show(ui, r) {
                out.push(Action::Deselect);
            }
            sheet::body(ui, "lot", r, head.height(), |c| {
                let mut facts = lot.facts.iter();
                if let Some(state) = facts.next() {
                    c.ribbon(theme::RIBBON, state);
                }
                for fact in facts {
                    c.fact(fact);
                }
                if let Some(live) = &input.live {
                    let label = if live.following {
                        t!("lot.unfollow")
                    } else {
                        t!("lot.follow")
                    };
                    if c.button("follow", label, true, false) {
                        out.push(Action::ToggleFollow);
                    }
                }
            });
        });
    }

    /// The hour and the weather, beside the menu button. A click opens the
    /// choice of both below it. Returns where the rest of that side starts.
    fn sky(&mut self, ui: &mut Ui, sky: Report, menu: bool, out: &mut Vec<Action>) -> f32 {
        let hour = format!("{:02}:{:02}", sky.hour, sky.minute);
        let says = format!("{} {}°", weather_name(sky.weather), sky.degrees);
        let time = Style {
            size: 13.5,
            ..theme::FIGURE
        };
        // As wide as the longest name, or it would jump with the weather.
        let names = Weather::ALL.map(|w| ui.width(theme::SMALL, weather_name(w)));
        let text = names.into_iter().fold(0.0, f32::max) + ui.width(theme::SMALL, " −88°");
        let w = 34.0 + text.max(ui.width(time, "00:00")) + 10.0;
        let right = ui.window().w - EDGE - if menu { BAR + GAP } else { 0.0 };
        let area = Rect::new(right - w, EDGE, w, BAR);
        ui.layer("sky", area, |ui| {
            let hit = ui.hit(id("sky"), area, true);
            ui.panel(area, CORNER);
            ui.pill(area, CORNER, theme::HOVER.fade(0.6 * hit.warm));
            let clear = sky.weather == Weather::Clear;
            let icon = if clear && sky.night {
                Icon::Moon
            } else {
                Icon::from(sky.weather)
            };
            let color = if clear { theme::CAUTION } else { theme::WHITE };
            let color = if clear && sky.night {
                theme::SHOPS
            } else {
                color
            };
            ui.icon(icon, area.x + 18.0, area.cy(), 19.0, color);
            let (x, cy) = (area.x + 34.0, area.cy());
            ui.line(Align::Left, x, cy - 6.5, time, theme::WHITE, &hour);
            ui.line(Align::Left, x, cy + 8.0, theme::SMALL, theme::MUTED, &says);
            if !self.sky {
                ui.hint(area, t!("sky.hint"));
            }
            if hit.clicked {
                self.sky = !self.sky;
            }
        });
        let open = ui.ease(id("sky open"), 0.0, f32::from(u8::from(self.sky)), 14.0);
        if open <= 0.0 {
            return TOP;
        }
        let head = Head {
            title: t!("sky.title"),
            note: t!("sky.only"),
            close: Some(("close sky", t!("page.close"))),
            ..Head::default()
        };
        let goal = sheet::height(ui, "sky choice", head.height()).min(ui.window().h * 0.6);
        let h = ui.ease(id("sky height"), goal, goal, 16.0);
        let x = ui.window().w - (SIDE + EDGE) * open;
        let r = Rect::new(x, TOP, SIDE, h);
        ui.layer("sky choice", r, |ui| {
            if head.show(ui, r) {
                self.sky = false;
            }
            sheet::body(ui, "sky choice", r, head.height(), |c| {
                let wish = sky.wish;
                c.heading(t!("sky.time"));
                let hours = Hold::ALL.map(|h| (Icon::from(h), hold_name(h), Some(h)));
                let chosen = c.choice("hour", &with_auto(hours), wish.hour, 5);
                if let Some(hour) = chosen {
                    out.push(Action::SetSky(Wish { hour, ..wish }));
                }
                c.heading(t!("sky.weather"));
                let kinds = Weather::ALL.map(|w| (Icon::from(w), weather_name(w), Some(w)));
                let chosen = c.choice("weather", &with_auto(kinds), wish.weather, 4);
                if let Some(weather) = chosen {
                    out.push(Action::SetSky(Wish { weather, ..wish }));
                }
                c.gap(4.0);
                c.remark(t!("sky.note"));
            });
        });
        r.bottom() + GAP
    }

    /// What needs the player's attention, at the bottom right. A click opens
    /// the page where it can be dealt with. Returns the top edge.
    fn warnings(&mut self, ui: &mut Ui, s: &NationSummary) -> f32 {
        const INDENT: f32 = 21.0;
        const SPACE: f32 = 8.0;
        let window = ui.window();
        let floor = window.h - EDGE;
        let style = theme::BODY;
        let wide = SIDE - 2.0 * MARGIN - INDENT;
        let mut h = 38.0;
        let mut rows = Vec::new();
        for w in &s.warnings {
            let text = w.text();
            let lines = ui.wrap(style, wide, &text).len() as f32;
            let row = lines * style.size * style.leading + SPACE;
            // The lot above needs room too.
            if h + row > window.h * 0.4 {
                break;
            }
            h += row;
            rows.push((w, text, row));
        }
        if rows.is_empty() {
            return floor;
        }
        let r = Rect::new(window.w - EDGE - SIDE, floor - h, SIDE, h);
        ui.layer("warnings", r, |ui| {
            ui.panel(r, sheet::CORNER);
            let mut c = Column::inside(ui, r, -2.0);
            c.heading(t!("warning.heading"));
            for (i, (w, text, h)) in rows.into_iter().enumerate() {
                let row = Rect::new(c.x - 5.0, c.y, c.w + 10.0, h);
                let hit = c.ui.hit(id(("warning", i)), row, true);
                c.ui.pill(row, CORNER, theme::HOVER.fade(hit.warm));
                let color = if w.urgent() {
                    theme::BAD
                } else {
                    theme::CAUTION
                };
                let y = c.y + SPACE / 2.0;
                let middle = y + style.size * style.leading / 2.0;
                c.ui.icon(Icon::Warning, c.x + 7.0, middle, 14.0, color);
                let x = c.x + INDENT;
                c.ui.paragraph(Align::Left, x, y, wide, style, theme::WHITE, &text);
                let page = warning_page(w);
                c.ui.hint(row, t!("page.open", page = page.name()));
                if hit.clicked {
                    self.page = Some(page);
                    c.ui.rewind("page");
                }
                c.gap(h);
            }
        });
        r.y
    }

    /// Say what became of requests and which milestones were reached.
    fn announce(&mut self, ui: &mut Ui, input: &PanelInput, s: &NationSummary) {
        if let Some(live) = &input.live {
            for (i, r) in live.requests.iter().enumerate() {
                if self.known.get(i) == Some(&r.status) {
                    continue;
                }
                let color = match r.status {
                    Status::Refused(_) | Status::Rejected(_) => theme::BAD,
                    Status::Applied => theme::GOOD,
                    Status::Queued if live.paused => theme::CAUTION,
                    Status::Queued => continue,
                };
                self.notices.push(Notice {
                    text: request_text(r),
                    color,
                    age: 0.0,
                });
            }
            self.known = live.requests.iter().map(|r| r.status).collect();
        }
        let reached = s.goals.iter().filter(|g| g.reached_at.is_some()).count();
        // Milestones of a loaded game are old news.
        if self.reached.is_some_and(|before| reached > before) {
            let g = &s.goals[reached - 1];
            let goal = goal_name(&g.name);
            self.notices.push(Notice {
                text: match g.unlocks.map(unlock_name) {
                    Some(what) => t!("goal.reached_unlocks", goal = goal, what = what),
                    None => t!("goal.reached_notice", goal = goal),
                },
                color: theme::nation(s.nation),
                age: 0.0,
            });
        }
        self.reached = Some(reached);
        let (cx, mut y) = (ui.window().cx(), TOP + 12.0);
        let live = input.live.as_ref().filter(|_| input.report.is_none());
        if live.is_some_and(|l| l.paused) && !self.menu {
            let text = t!("clock.paused");
            let w = ui.width(theme::LABEL, text) + 28.0;
            let r = Rect::around(cx, y, w, 24.0);
            ui.panel(r, CORNER);
            ui.line(Align::Centre, cx, y, theme::LABEL, theme::CAUTION, text);
            y += 30.0;
        }
        for n in &mut self.notices {
            n.age += ui.seconds();
        }
        self.notices.retain(|n| n.age < NOTICE);
        let extra = self.notices.len().saturating_sub(4);
        self.notices.drain(..extra);
        if self.notices.is_empty() {
            return;
        }
        ui.keep_moving();
        for n in &self.notices {
            let alpha = (n.age * 6.0).min(1.0) * ((NOTICE - n.age) * 2.0).min(1.0);
            let w = ui.width(theme::BODY, &n.text) + 40.0;
            let r = Rect::around(cx, y, w, 26.0);
            ui.faint_panel(r, CORNER, alpha);
            ui.disc(r.x + 15.0, y, 3.5, n.color.fade(alpha));
            let ink = theme::WHITE.fade(alpha);
            ui.line(Align::Left, r.x + 27.0, y, theme::BODY, ink, &n.text);
            y += 31.0;
        }
    }
}

fn warning_page(w: &Warning) -> Page {
    match w {
        Warning::Crisis { .. } | Warning::LowCover { .. } => Page::Treasury,
        Warning::UnmetHouseholds { .. } => Page::Housing,
        Warning::FirmsWithoutLand => Page::Economy,
        Warning::Leaving { .. } | Warning::TermEnding { .. } => Page::Rivals,
    }
}

/// A choice before the others that leaves it to the town.
fn with_auto<T>(
    rest: impl IntoIterator<Item = (Icon, &'static str, Option<T>)>,
) -> Vec<(Icon, &'static str, Option<T>)> {
    let auto = (Icon::Clock, t!("sky.auto"), None);
    std::iter::once(auto).chain(rest).collect()
}

fn hold_name(hold: Hold) -> &'static str {
    match hold {
        Hold::Dawn => t!("sky.dawn"),
        Hold::Day => t!("sky.day"),
        Hold::Dusk => t!("sky.dusk"),
        Hold::Night => t!("sky.night"),
    }
}

fn weather_name(weather: Weather) -> &'static str {
    match weather {
        Weather::Clear => t!("sky.clear"),
        Weather::Cloudy => t!("sky.cloudy"),
        Weather::Rain => t!("sky.rain"),
        Weather::Storm => t!("sky.storm"),
        Weather::Fog => t!("sky.fog"),
        Weather::Snow => t!("sky.snow"),
    }
}

/// The nation and its standing, at the top left.
fn nation_card(ui: &mut Ui, s: &NationSummary) {
    let number = s.nation.get().to_string();
    let name = t!("nation.name", nation = s.nation.get());
    let own = s.rivals.iter().find(|r| r.id == s.nation);
    let standing = own.map_or(String::new(), |r| {
        t!(
            "nation.standing",
            points = points(r.score.index_ppm),
            place = place(r.score.rank),
            total = s.rivals.len()
        )
    });
    let title = theme::NAME;
    let text = ui
        .width(title, &name)
        .max(ui.width(theme::SMALL, &standing));
    let area = Rect::new(EDGE, EDGE, 38.0 + text + 12.0, BAR);
    ui.layer("nation", area, |ui| {
        ui.panel(area, CORNER);
        let (x, cy) = (area.x + 38.0, area.cy());
        ui.badge(area.x + 20.0, cy, 12.0, theme::nation(s.nation), &number);
        let y = if own.is_some() { cy - 6.5 } else { cy };
        ui.line(Align::Left, x, y, title, theme::WHITE, &name);
        ui.line(
            Align::Left,
            x,
            cy + 8.0,
            theme::SMALL,
            theme::MUTED,
            &standing,
        );
        ui.hint(area, t!("nation.hint"));
    });
}

/// The game menu, in the corner. Returns whether it was clicked.
fn menu_button(ui: &mut Ui) -> bool {
    let r = Rect::new(ui.window().w - EDGE - BAR, EDGE, BAR, BAR);
    ui.layer("menu", r, |ui| {
        ui.panel(r, CORNER);
        dock_button(ui, id("menu"), r, Icon::Menu, Look::Plain, t!("menu.open"))
    })
}

/// How a button of the dock stands out.
#[derive(Clone, Copy, PartialEq)]
enum Look {
    Plain,
    /// What it opens is on screen.
    Open,
    Chosen,
}

/// A pictogram that lights under the pointer.
fn dock_button(ui: &mut Ui, id: u64, r: Rect, icon: Icon, look: Look, hint: &str) -> bool {
    let hit = ui.hit(id, r, true);
    let chosen = f32::from(u8::from(look == Look::Chosen));
    let lit = ui.ease(id ^ 1, 0.0, chosen, 18.0);
    if look == Look::Open {
        ui.pill(r, CORNER, theme::HOVER);
    }
    ui.pill(r, CORNER, theme::HOVER.fade(hit.warm));
    ui.pill(r, CORNER, theme::MAIN.map(|p| p.fade(lit)));
    let ink = theme::WHITE.mix(theme::INK, lit);
    ui.icon(icon, r.cx(), r.cy(), 17.0, ink);
    ui.hint(r, hint);
    hit.clicked
}

/// The pace, and the date over how much of the term has passed.
fn clock(ui: &mut Ui, input: &PanelInput, s: &NationSummary, out: &mut Vec<Action>) {
    const PART: f32 = 24.0;
    let live = input.live.as_ref();
    let area = Rect::new(EDGE, ui.window().h - EDGE - BAR, SIDE, BAR);
    ui.layer("clock", area, |ui| {
        ui.panel(area, sheet::CORNER);
        let cy = area.cy();
        let mut x = area.x + 8.0;
        if let Some(live) = live {
            let part = |i: usize| Rect::new(x + i as f32 * (PART + 3.0), cy - 12.0, PART, 24.0);
            let (icon, hint) = if live.paused {
                (Icon::Play, t!("clock.resume"))
            } else {
                (Icon::Pause, t!("clock.pause"))
            };
            if icon_button(ui, "pause", part(0), icon, live.paused, hint) {
                out.push(Action::TogglePause);
            }
            for (i, speed) in crate::pacer::SPEEDS.into_iter().enumerate() {
                let r = part(i + 1);
                let hit = ui.hit(id(("speed", speed)), r, true);
                let on = !live.paused && live.speed == speed;
                ui.face(r, 5.0, hit, on);
                let text = format!("{speed}×");
                let (x, style) = (r.cx(), theme::LABEL);
                ui.line(Align::Centre, x, cy, style, theme::on_face(on), &text);
                ui.hint(r, t!("clock.key", key = i + 1));
                if hit.clicked {
                    out.push(Action::SetSpeed(speed));
                }
            }
            x = part(3).right() + 4.0;
        }
        x += 6.0;
        let w = area.right() - MARGIN - x;
        let date = long_date(s.tick);
        ui.line(Align::Left, x, cy - 5.0, theme::LABEL, theme::WHITE, &date);
        let share = s.tick.get() as f32 / TERM_END.get() as f32;
        ui.bar(Rect::new(x, cy + 7.0, w, 3.0), share, theme::LEVEL);
        ui.hint(Rect::new(x, area.y, w, BAR), t!("clock.term"));
    });
}

fn tool_note(tool: Tool) -> &'static str {
    match tool {
        Tool::Road(_) => t!("tool.road_note"),
        Tool::RemoveRoad => t!("tool.remove_road_note"),
        Tool::Zone => t!("tool.homes_note"),
        Tool::ZoneShops => t!("tool.shops_note"),
        Tool::ZoneIndustry => t!("tool.industry_note"),
        Tool::Unzone => t!("tool.unzone_note"),
        Tool::Clinic => t!("tool.clinic_note"),
        Tool::Hospital => t!("tool.hospital_note"),
    }
}

/// What a tool costs, in one line.
pub fn tool_cost(tool: Tool, live: &LiveState) -> Option<String> {
    let (road, zone) = live.zoning_costs?;
    let service = |service| {
        let (w, price) = live.works?;
        let c = w.service(service)?;
        Some(t!(
            "tool.service_cost",
            cost = price * u64::from(c.material_units) + c.wage_minor,
            time = days(c.duration_ticks),
            staff = c.staff_minor,
            residents = c.capacity
        ))
    };
    match tool {
        Tool::Road(kind) => {
            let build = match live.works {
                Some((w, price)) => {
                    let c = w.roads.of(kind);
                    t!(
                        "tool.road_cost",
                        cost = price * u64::from(c.material_units) + c.wage_minor,
                        time = days(c.ticks)
                    )
                }
                None => t!("tool.cell_cost", cost = road),
            };
            Some(match live.road_upkeep {
                Some(u) => t!("tool.road_upkeep", build = build, upkeep = u.of(kind)),
                None => build,
            })
        }
        Tool::RemoveRoad | Tool::Zone | Tool::ZoneShops | Tool::ZoneIndustry | Tool::Unzone => {
            Some(t!("tool.zone_cost", cost = zone))
        }
        Tool::Clinic => service(Service::Clinic),
        Tool::Hospital => service(Service::Hospital),
    }
}

/// The zone a tool lays out.
fn zone(tool: Tool) -> Option<Kind> {
    match tool {
        Tool::Zone => Some(Kind::Homes),
        Tool::ZoneShops => Some(Kind::Shops),
        Tool::ZoneIndustry => Some(Kind::Industry),
        _ => None,
    }
}

/// What the card beside the tray says.
struct Card {
    picture: Option<Picture>,
    name: &'static str,
    cost: String,
    note: &'static str,
    /// What developers want of a zone, and what they are doing.
    demand: Option<(Color, String, Color, &'static str)>,
}

/// What can be built: tiles in groups, each group named. Zones show their
/// demand.
struct Tray {
    groups: Vec<(&'static str, Vec<Tool>)>,
    area: Rect,
}

fn access(tool: Tool, s: &NationSummary, live: &LiveState) -> Access {
    match tool {
        Tool::Hospital => s.hospital.clone(),
        Tool::Clinic if live.works.is_none() => Access::Absent,
        _ => Access::Open,
    }
}

impl Tray {
    fn new(ui: &Ui, s: &NationSummary, live: &LiveState) -> Option<Self> {
        live.zoning_costs?;
        let roads = RoadKind::ALL.map(Tool::Road).into_iter();
        let all = [
            (
                t!("tool.roads"),
                roads.chain([Tool::RemoveRoad]).collect::<Vec<_>>(),
            ),
            (
                t!("tool.zones"),
                vec![
                    Tool::Zone,
                    Tool::ZoneShops,
                    Tool::ZoneIndustry,
                    Tool::Unzone,
                ],
            ),
            (t!("tool.services"), vec![Tool::Clinic, Tool::Hospital]),
        ];
        let groups: Vec<_> = all
            .into_iter()
            .map(|(name, mut tools)| {
                tools.retain(|t| access(*t, s, live) != Access::Absent);
                (name, tools)
            })
            .filter(|(_, tools)| !tools.is_empty())
            .collect();
        let tiles = groups.iter().map(|g| g.1.len()).sum::<usize>();
        let w = tiles as f32 * PITCH + (groups.len() - 1) as f32 * GROUP_GAP + 12.0;
        let window = ui.window();
        let y = window.h - EDGE - BAR - GAP - TRAY;
        let area = Rect::new(window.cx() - w / 2.0, y, w, TRAY);
        Some(Self { groups, area })
    }

    /// Returns where the next thing above may end.
    fn show(self, ui: &mut Ui, s: &NationSummary, live: &LiveState, out: &mut Vec<Action>) -> f32 {
        let area = self.area;
        let country = Country::of(s.nation);
        let mut card = None;
        ui.layer("tray", area, |ui| {
            ui.panel(area, sheet::CORNER);
            let cy = area.bottom() - 6.0 - TILE[1] / 2.0;
            let mut x = area.x + 6.0;
            for (g, (name, tools)) in self.groups.iter().enumerate() {
                if g > 0 {
                    x += GROUP_GAP;
                    let line = Rect::around(x - GROUP_GAP / 2.0, area.cy(), 1.0, TRAY - 26.0);
                    ui.fill(line, theme::LINE.fade(0.7));
                }
                let middle = x + tools.len() as f32 * PITCH / 2.0;
                let (style, ink) = (theme::HEADING, theme::MUTED);
                let name = name.to_uppercase();
                ui.line(Align::Centre, middle, area.y + 12.0, style, ink, &name);
                for &tool in tools {
                    let access = access(tool, s, live);
                    let demand = zone(tool).and_then(|k| s.demand.iter().find(|z| z.kind == k));
                    let on = live.tool == Some(tool);
                    let look = Tile {
                        icon: tool.into(),
                        picture: tile_picture(tool, country),
                        name: tile_name(tool),
                        on,
                        locked: access != Access::Open,
                        demand,
                    };
                    let cx = x + PITCH / 2.0;
                    let (clicked, over) = look.show(ui, id(("tool", Some(tool))), cx, cy);
                    if clicked {
                        // A second click puts it away.
                        out.push(Action::SetTool((!on).then_some(tool)));
                    }
                    if let Access::Locked(name, residents) = &access {
                        let r = Rect::around(cx, cy, TILE[0], TILE[1]);
                        ui.hint(r, locked_text(name, *residents));
                    } else if over || (on && card.is_none()) {
                        card = Some((cx, tool_card(tool, country, demand, live)));
                    }
                    x += PITCH;
                }
            }
        });
        let above = area.y - GAP;
        let Some((cx, card)) = card else { return above };
        // Beside the tray where the window is wide enough, or else over its
        // tile. Either way clear of what lies at both sides.
        let window = ui.window();
        let (from, to) = (EDGE + SIDE + GAP, window.w - EDGE - SIDE - GAP);
        if area.right() + GAP + CARD <= to {
            card.show(ui, area.right() + GAP, window.h - EDGE);
            above
        } else {
            let x = (cx - CARD / 2.0).min(to - CARD).max(from);
            card.show(ui, x, above) - GAP
        }
    }
}

/// Shorter than the name on the card.
fn tile_name(tool: Tool) -> &'static str {
    match tool {
        Tool::Road(RoadKind::Lane) => t!("tool.lane_tile"),
        Tool::Road(RoadKind::Street) => t!("tool.street_tile"),
        Tool::Road(RoadKind::Avenue) => t!("tool.avenue_tile"),
        Tool::Unzone => t!("tool.unzone_tile"),
        Tool::RemoveRoad => t!("tool.remove_road_tile"),
        tool => zone(tool).map_or_else(|| tool_name(tool), Kind::label),
    }
}

/// What a tool brings, as it stands on the map.
fn tile_picture(tool: Tool, country: Country) -> Option<Picture> {
    let own = country.style();
    match tool {
        Tool::Road(kind) => Some(Picture::Road(kind)),
        Tool::Zone => Some(Picture::Building(own.block)),
        Tool::ZoneShops => Some(Picture::Building(own.shop)),
        Tool::ZoneIndustry => Some(Picture::Building(Model::Factory)),
        Tool::Clinic => Some(Picture::Building(Model::Clinic)),
        Tool::Hospital => Some(Picture::Building(Model::Hospital)),
        Tool::Unzone | Tool::RemoveRoad => None,
    }
}

fn tool_card(tool: Tool, country: Country, demand: Option<&ZoneDemand>, live: &LiveState) -> Card {
    // The label beside the pointer has the figures while a road is drawn.
    let drawing = live.sketch.is_some();
    Card {
        picture: tile_picture(tool, country),
        name: tool_name(tool),
        cost: tool_cost(tool, live)
            .filter(|_| !drawing)
            .unwrap_or_default(),
        note: if drawing {
            t!("tool.drawing_note")
        } else {
            tool_note(tool)
        },
        demand: demand.map(|z| {
            let mut text = match z.kind {
                Kind::Homes => t!("demand.homes", n = z.wanted),
                Kind::Shops | Kind::Industry => t!("demand.jobs", n = z.wanted),
            };
            if z.under_way > 0 {
                text = t!("demand.under_way", demand = text, building = z.under_way);
            }
            (theme::zone(z.kind), text, theme::tone(z.tone), z.status)
        }),
    }
}

impl Card {
    /// Draws upward from `bottom`. Returns the top edge.
    fn show(&self, ui: &mut Ui, x: f32, bottom: f32) -> f32 {
        const INDENT: f32 = 18.0;
        const HEAD: f32 = 50.0;
        const SPACE: f32 = 6.0;
        let (body, figure) = (theme::BODY, theme::FIGURE);
        let wide = CARD - 2.0 * MARGIN;
        let tall = |ui: &mut Ui, style: Style, w: f32, text: &str| match text {
            "" => 0.0,
            _ => ui.wrap(style, w, text).len() as f32 * style.size * style.leading + SPACE,
        };
        let mut h = HEAD + tall(ui, body, wide, self.note);
        h += tall(ui, figure, wide - INDENT, &self.cost);
        if let Some((_, wanted, _, status)) = &self.demand {
            h += tall(ui, figure, wide - INDENT, wanted) + tall(ui, body, wide, status);
        }
        let r = Rect::new(x, bottom - h - 4.0, CARD, h + 4.0);
        ui.layer("tool card", r, |ui| {
            ui.panel(r, sheet::CORNER);
            let x = r.x + MARGIN;
            let mut title = x;
            if let Some(p) = self.picture {
                ui.picture(p, Rect::new(x - 4.0, r.y + 3.0, 44.0, 44.0), false);
                title += 46.0;
            }
            // Long names go on a second line.
            let style = theme::NAME;
            let room = r.right() - MARGIN - title;
            let lines = ui.wrap(style, room, self.name).len() as f32;
            let y = r.y + HEAD / 2.0 - lines * style.size * style.leading / 2.0;
            ui.paragraph(Align::Left, title, y, room, style, theme::WHITE, self.name);
            let mut y = r.y + HEAD;
            let left = Align::Left;
            let half = |s: Style| s.size * s.leading / 2.0;
            y = ui.paragraph(left, x, y, wide, body, theme::MUTED, self.note) + SPACE;
            let (at, room) = (x + INDENT, wide - INDENT);
            if !self.cost.is_empty() {
                let ink = theme::FIGURES;
                ui.icon(Icon::Coins, x + 6.0, y + half(figure), 13.0, theme::MUTED);
                y = ui.paragraph(left, at, y, room, figure, ink, &self.cost) + SPACE;
            }
            if let Some((color, wanted, tone, status)) = &self.demand {
                ui.disc(x + 6.0, y + half(figure), 4.0, *color);
                let ink = theme::WHITE;
                y = ui.paragraph(left, at, y, room, figure, ink, wanted) + SPACE;
                ui.paragraph(left, x, y, wide, body, *tone, status);
            }
        });
        r.y
    }
}

/// Length, price and time of the road being drawn, or why it cannot be.
fn sketch_label(ui: &mut Ui, sketch: &Sketch) {
    if ui.covers_pointer() {
        return;
    }
    const PAD: f32 = 12.0;
    let figure = theme::FIGURE;
    let long = t!("sketch.length", n = sketch.metres);
    let cost = grouped(sketch.cost_minor);
    let first = t!("sketch.first", length = long, time = days(sketch.ticks));
    let bridge = (sketch.bridge > 0).then(|| t!("sketch.bridge", n = sketch.bridge));
    let refused = sketch.refused.map(rejection_text);
    let priced = sketch.cost_minor > 0;
    let mut w = ui.width(figure, &first);
    let mut h = 30.0;
    if let Some(bridge) = &bridge {
        w = w.max(ui.width(theme::BODY, bridge));
        h += 18.0;
    }
    if priced {
        w = w.max(ui.width(figure, &cost) + 21.0);
        h += 20.0;
    }
    let why = refused.map_or(Vec::new(), |why| ui.wrap(theme::BODY, 220.0, why));
    for line in &why {
        w = w.max(ui.width(theme::BODY, line));
        h += 18.0;
    }
    let w = w + 2.0 * PAD;
    let window = ui.window();
    let [x, y] = ui.point(sketch.at);
    // Up and to the right of the pointer, where it hides least of the road.
    let x = (x + 18.0).min(window.w - w - EDGE).max(EDGE);
    let y = (y - h - 16.0).min(window.h - h - EDGE).max(TOP);
    let r = Rect::new(x, y, w, h);
    ui.panel(r, CORNER);
    let (x, mut y) = (r.x + PAD, r.y + 15.0);
    ui.line(Align::Left, x, y, figure, theme::WHITE, &first);
    if let Some(bridge) = &bridge {
        y += 18.0;
        ui.line(Align::Left, x, y, theme::BODY, theme::MUTED, bridge);
    }
    if priced {
        y += 20.0;
        ui.icon(Icon::Coins, x + 7.0, y, 14.0, theme::WHITE);
        ui.line(Align::Left, x + 21.0, y, figure, theme::FIGURES, &cost);
    }
    y += 1.0;
    for line in &why {
        y += 18.0;
        ui.line(Align::Left, x, y, theme::BODY, theme::BAD, line);
    }
}

struct Tile<'a> {
    icon: Icon,
    /// Shown in place of the pictogram.
    picture: Option<Picture>,
    name: &'a str,
    on: bool,
    locked: bool,
    demand: Option<&'a ZoneDemand>,
}

impl Tile<'_> {
    /// Returns whether it was clicked and whether the pointer is on it.
    fn show(&self, ui: &mut Ui, id: u64, x: f32, y: f32) -> (bool, bool) {
        let r = Rect::around(x, y, TILE[0], TILE[1]);
        let hit = ui.hit(id, r, !self.locked);
        let lit = ui.ease(id ^ 1, 0.0, f32::from(u8::from(self.on)), 18.0);
        ui.pill(r, CORNER, theme::HOVER.fade(hit.warm));
        ui.pill(r, CORNER, theme::MAIN.map(|p| p.fade(lit)));
        let middle = r.y + 20.0;
        if let Some(p) = self.picture {
            // It rises to the pointer.
            let size = 42.0 + 4.0 * hit.warm;
            ui.picture(p, Rect::around(x, middle, size, size), self.locked);
        } else {
            let mark = theme::WHITE.mix(theme::INK, lit);
            ui.icon(self.icon, x, middle, 20.0, mark);
        }
        if let Some(z) = self.demand {
            let full = z.per_building.max(1) as f32 * FULL_DEMAND;
            let bar = Rect::new(x - 17.0, r.bottom() - 16.5, 34.0, 3.0);
            // A dark trough keeps the zone's colour apart from the main one.
            ui.pill(bar.grow(1.0), 2.5, theme::INK.fade(lit));
            ui.bar(bar, z.wanted as f32 / full, theme::zone(z.kind));
            if z.tone == Tone::Blocked {
                let (x, y) = (r.right() - 8.0, r.y + 8.0);
                ui.disc(x, y, 6.0, theme::CAUTION);
                ui.line(Align::Centre, x, y, theme::SMALL, theme::INK, "!");
            }
        }
        if self.locked {
            ui.icon(Icon::Lock, x, middle, 15.0, theme::WHITE);
        }
        let name = if self.locked {
            theme::DIM
        } else {
            theme::MUTED
                .mix(theme::WHITE, hit.warm)
                .mix(theme::INK, lit)
        };
        let below = r.bottom() - 7.5;
        ui.line(Align::Centre, x, below, theme::SMALL, name, self.name);
        (hit.clicked, hit.warm > 0.5)
    }
}

/// The land value map's colour steps, with the values at both ends.
fn value_legend(ui: &mut Ui, rules: &simulation::LandValueRules, cx: f32, bottom: f32) {
    let (lo, hi) = crate::land::value_range(rules);
    let step = 18.0;
    let w = step * crate::palette::VALUE_RAMP.len() as f32;
    let r = Rect::new(cx - w / 2.0 - 50.0, bottom - 24.0, w + 100.0, 24.0);
    ui.panel(r, CORNER);
    let (left, cy) = (cx - w / 2.0, r.cy());
    let ramp = crate::palette::VALUE_RAMP.map(crate::palette::muted);
    for (i, hex) in ramp.into_iter().enumerate() {
        let r = Rect::new(left + i as f32 * step, cy - 4.0, step, 8.0);
        ui.fill(r, Color::rgb(hex));
    }
    let end = |ppm: u64| format!("{}%", ppm / 10_000);
    for (align, x, text) in [
        (Align::Right, left - 10.0, end(lo)),
        (Align::Left, left + w + 10.0, end(hi)),
    ] {
        ui.line(align, x, cy, theme::FIGURE, theme::WHITE, &text);
    }
}

fn debug(ui: &mut Ui, d: &DebugStats) {
    let frame = if d.frame_ms > 0.0 {
        format!("{:.2} ms", d.frame_ms)
    } else {
        "–".to_owned()
    };
    let rows = [
        ("Frame", frame),
        ("Draw calls", d.draw_calls.to_string()),
        ("Scene instances", d.instances.to_string()),
        ("Visible chunks", d.chunks.to_string()),
        ("Detail", if d.far_detail { "far" } else { "near" }.into()),
        (
            "Scene GPU memory",
            format!("{:.2} MiB", d.gpu_bytes as f64 / 1_048_576.0),
        ),
    ];
    let window = ui.window();
    let h = rows.len() as f32 * 22.0 + 28.0;
    let r = Rect::around(window.cx(), window.cy(), 250.0, h);
    ui.panel(r, sheet::CORNER);
    let mut column = Column {
        ui,
        x: r.x + MARGIN,
        w: r.w - 2.0 * MARGIN,
        y: r.y + 14.0,
    };
    for (label, value) in rows {
        column.row(label, value);
    }
}

/// Flows below the labels, so an arrow never hides a nation's name.
fn map_overlay(ui: &mut Ui, overlay: &MapOverlay) {
    for f in &overlay.flows {
        map_flow(ui, f);
    }
    for l in &overlay.labels {
        map_label(ui, l);
    }
}

/// A nation's badge over its town, with its name, points and rank.
fn map_label(ui: &mut Ui, l: &MapLabel) {
    let [x, y] = ui.point(l.at);
    let name = t!("nation.name", nation = l.nation.get());
    let score = l.score.as_ref().map(|(points, rank)| {
        t!(
            "nation.label",
            points = points.as_str(),
            place = place(*rank)
        )
    });
    let second = score.as_ref().map_or(0.0, |t| ui.width(theme::SMALL, t));
    let w = ui.width(theme::NAME, &name).max(second) + 46.0;
    let r = Rect::around(x, y, w, 32.0);
    ui.panel(r, CORNER);
    let color = if l.player {
        theme::FIGURES
    } else {
        theme::WHITE
    };
    let number = l.nation.get().to_string();
    ui.badge(r.x + 16.0, y, 11.0, theme::nation(l.nation), &number);
    let at = r.x + 34.0;
    let cy = if score.is_some() { y - 6.0 } else { y };
    ui.line(Align::Left, at, cy, theme::NAME, color, &name);
    if let Some(text) = score {
        ui.line(Align::Left, at, y + 8.0, theme::SMALL, theme::MUTED, &text);
    }
}

/// Points kept clear around a town for its label.
const FLOW_MARGIN: f32 = 58.0;

/// An arrow that bends to its right, so opposite flows stay apart.
fn map_flow(ui: &mut Ui, f: &MapFlow) {
    let (from, to) = (ui.point(f.from), ui.point(f.to));
    let sub = |a: [f32; 2], b: [f32; 2]| [a[0] - b[0], a[1] - b[1]];
    let along_by = |a: [f32; 2], d: [f32; 2], k: f32| [a[0] + d[0] * k, a[1] + d[1] * k];
    let unit = |d: [f32; 2]| {
        let l = d[0].hypot(d[1]).max(1e-3);
        [d[0] / l, d[1] / l]
    };
    let d = sub(to, from);
    let length = d[0].hypot(d[1]);
    if length < 3.0 * FLOW_MARGIN {
        return;
    }
    let along = unit(d);
    let side = [-along[1], along[0]];
    let bend = length * 0.12;
    let start = along_by(along_by(from, along, FLOW_MARGIN), side, bend * 0.4);
    let end = along_by(along_by(to, along, -FLOW_MARGIN), side, bend * 0.4);
    let control = along_by(along_by(start, sub(end, start), 0.5), side, bend);
    // Tens of people draw a hair line, a thousand a broad one.
    let width = (f.residents as f32).sqrt().mul_add(0.18, 1.0).min(8.0);
    let heading = unit(sub(end, control));
    let head = 6.0 + 1.6 * width;
    let base = along_by(end, heading, -head);
    let shade = theme::PANEL[1].fade(0.9);
    let color = theme::nation(f.origin).mix(Color::rgb(0xffffff), 0.35);
    ui.curve([start, control, base], width + 3.0, shade);
    ui.curve([start, control, base], width, color);
    let wing = [-heading[1], heading[0]];
    let point = |k: f32| along_by(base, wing, head * k);
    ui.triangle(
        [along_by(end, heading, 2.0), point(0.75), point(-0.75)],
        shade,
    );
    ui.triangle([end, point(0.55), point(-0.55)], color);
    let half = |a, b| along_by(a, sub(b, a), 0.5);
    let middle = half(half(start, control), half(control, base));
    let text = grouped(u64::from(f.residents));
    let w = ui.width(theme::FIGURE, &text) + 18.0;
    let r = Rect::around(middle[0], middle[1], w, 20.0);
    ui.panel(r, CORNER);
    let [x, y] = middle;
    ui.line(Align::Centre, x, y, theme::FIGURE, theme::WHITE, &text);
}
