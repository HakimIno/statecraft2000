//! What stays on screen during play: the nation, its figures and the menu along
//! the top, the pages on the left, goals and the clock at the bottom left, the
//! building tools at the bottom, and warnings and the selected lot on the right.
use super::{
    Action, DebugStats, LiveState, MapFlow, MapLabel, MapOverlay, Notice, Panel, PanelInput,
    Sketch,
    icons::Icon,
    kit::{Align, CORNER, Rect, Ui, id},
    pages::Page,
    sheet::{self, Column, Head, MARGIN, icon_button},
    theme::{self, Color, Style},
    words::{goal_name, locked_text, place, request_text, road_name, tool_name, unlock_name},
};
use crate::{
    format::{days, grouped, long_date, signed},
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

/// Space around every part.
const EDGE: f32 = 8.0;
/// The parts along the top, and the clock.
const BAR: f32 = 46.0;
/// Everything at the sides starts below them.
const TOP: f32 = 2.0 * EDGE + BAR;
/// The tabs down the left side.
const SIDE: f32 = 64.0;
const ITEM: f32 = 45.0;
/// Pages open beside their tabs.
const PAGE_LEFT: f32 = EDGE + SIDE + 6.0;
const PAGE: f32 = 326.0;
const LOT: f32 = 288.0;
/// The goals and the clock below them.
const CORNERED: f32 = 296.0;
const TILE: [f32; 2] = [59.0, 84.0];
const PITCH: f32 = 61.0;
const GROUP_GAP: f32 = 9.0;
const TOOLBAR: f32 = 100.0;
/// The buttons for the widths of a road.
const WIDTHS: f32 = 46.0;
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
        ui.width(theme::FIGURE, &self.value) + self.icon.map_or(0.0, |_| 21.0)
    }

    fn show(&self, ui: &mut Ui, mut x: f32, cy: f32) {
        let r = Rect::new(x - 5.0, cy - 11.0, self.width(ui) + 10.0, 22.0);
        if let Some(icon) = self.icon {
            ui.icon(icon, x + 8.0, cy, 16.0, theme::WHITE);
            x += 21.0;
        }
        ui.line(Align::Left, x, cy, theme::FIGURE, self.color, &self.value);
        ui.hint(r, self.hint.as_str());
    }
}

impl Group {
    const GAP: f32 = 13.0;

    fn width(&self, ui: &mut Ui) -> f32 {
        let gaps = Self::GAP * (self.stats.len() - 1) as f32;
        let row: f32 = self.stats.iter().map(|s| s.width(ui)).sum();
        let title = ui.width(theme::HEADING, &self.title.to_uppercase());
        (row + gaps).max(title) + 26.0
    }

    /// Returns whether it was clicked.
    fn show(&self, ui: &mut Ui, r: Rect) -> bool {
        let hit = ui.hit(id(("figures", self.page)), r, true);
        ui.panel(r, CORNER);
        ui.pill(r, CORNER, theme::HOVER.fade(0.6 * hit.warm));
        let title = self.title.to_uppercase();
        ui.line(
            Align::Centre,
            r.cx(),
            r.y + 12.0,
            theme::HEADING,
            theme::MUTED,
            &title,
        );
        let gaps = Self::GAP * (self.stats.len() - 1) as f32;
        let row: f32 = self.stats.iter().map(|s| s.width(ui)).sum::<f32>() + gaps;
        let mut x = r.cx() - row / 2.0;
        for s in &self.stats {
            s.show(ui, x, r.y + 31.0);
            x += s.width(ui) + Self::GAP;
        }
        hit.clicked
    }
}

impl Panel {
    pub fn show(&mut self, ui: &mut Ui, input: &PanelInput) -> Vec<Action> {
        let mut out = Vec::new();
        map_overlay(ui, input.overlay);
        if let (Some(s), false) = (input.summary, self.hidden) {
            let playing = input.live.as_ref().filter(|_| input.report.is_none());
            if let Some(Tool::Road(kind)) = playing.and_then(|l| l.tool) {
                self.road = kind;
            }
            if let Some(sketch) = playing.and_then(|l| l.sketch.as_ref()) {
                sketch_label(ui, sketch);
            }
            let tools = playing.and_then(|live| Tools::new(ui, s, live, self.road));
            let taken = tools.as_ref().map(|t| t.area);
            self.open_page(ui, input, s, taken, &mut out);
            self.tabs(ui, input);
            nation_card(ui, s);
            self.figures(ui, s);
            if input.slots.is_some() {
                let r = Rect::new(ui.window().w - EDGE - 36.0, EDGE, 36.0, 36.0);
                ui.layer("menu", r, |ui| {
                    if icon_button(ui, "menu", r, Icon::Menu, true, t!("menu.open")) {
                        out.push(Action::OpenMenu);
                    }
                });
            }
            let top = match (input.sky, &input.report) {
                (Some(sky), None) => self.sky(ui, sky, input.slots.is_some(), &mut out),
                _ => TOP,
            };
            clock(ui, input, s, &mut out);
            if self.shown.is_none() && input.report.is_none() {
                self.goals(ui, s);
            }
            let floor = self.lot(ui, input, &mut out);
            if input.report.is_none() {
                self.warnings(ui, s, top, floor);
            }
            if let (Some(tools), Some(live)) = (tools, &input.live) {
                // Clear of an open page.
                let page = PAGE_LEFT + PAGE;
                let left = self.shown.map_or(EDGE + CORNERED, |_| page) + 6.0;
                tools.show(ui, s, live, left, &mut out);
            }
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

    /// The pages down the left side.
    fn tabs(&mut self, ui: &mut Ui, input: &PanelInput) {
        let pages = Page::available(input);
        let area = Rect::new(EDGE, TOP, SIDE, pages.len() as f32 * ITEM + 6.0);
        ui.layer("tabs", area, |ui| {
            ui.panel(area, sheet::CORNER);
            for (i, page) in pages.into_iter().enumerate() {
                let y = area.y + 3.0 + i as f32 * ITEM;
                let r = Rect::new(area.x + 3.0, y + 1.0, SIDE - 6.0, ITEM - 2.0);
                let hit = ui.hit(id(page), r, true);
                let open = self.page == Some(page);
                let lit = ui.ease(id((page, "open")), 0.0, f32::from(u8::from(open)), 16.0);
                ui.pill(r, CORNER, theme::HOVER.fade(hit.warm));
                ui.pill(r, CORNER, theme::MAIN.map(|p| p.fade(lit)));
                let color = theme::MUTED.mix(theme::WHITE, hit.warm);
                let color = color.mix(theme::INK, lit);
                let mark = theme::WHITE.mix(theme::INK, lit);
                ui.icon(page.into(), r.cx(), r.y + 16.0, 19.0, mark);
                let y = r.bottom() - 9.5;
                ui.line(Align::Centre, r.cx(), y, theme::SMALL, color, page.name());
                if hit.clicked {
                    self.page = (!open).then_some(page);
                    ui.rewind("page");
                }
            }
        });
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
        const GAP: f32 = 4.0;
        let widths: Vec<f32> = groups.iter().map(|g| g.width(ui)).collect();
        let w = widths.iter().sum::<f32>() + GAP * (groups.len() - 1) as f32;
        let area = Rect::new(ui.window().cx() - w / 2.0, EDGE, w, BAR);
        ui.layer("figures", area, |ui| {
            let mut x = area.x;
            for (g, w) in groups.iter().zip(widths) {
                if g.show(ui, Rect::new(x, area.y, w, BAR)) {
                    self.page = Some(g.page);
                    ui.rewind("page");
                }
                x += w + GAP;
            }
        });
    }

    /// The milestones, above the clock while no page is open. A click opens
    /// the page with more about them.
    fn goals(&mut self, ui: &mut Ui, s: &NationSummary) {
        if s.goals.is_empty() {
            return;
        }
        const ROW: f32 = 20.0;
        let next = s.goals.iter().position(|g| g.reached_at.is_none());
        let bar = next.map_or(0.0, |_| 9.0);
        let h = 38.0 + s.goals.len() as f32 * ROW + bar;
        let r = Rect::new(
            EDGE,
            ui.window().h - 2.0 * EDGE - BAR - h + 2.0,
            CORNERED,
            h,
        );
        ui.layer("goals", r, |ui| {
            let hit = ui.hit(id("goals"), r, true);
            ui.panel(r, sheet::CORNER);
            ui.pill(r, sheet::CORNER, theme::HOVER.fade(0.4 * hit.warm));
            let mut c = Column {
                ui,
                x: r.x + 14.0,
                w: r.w - 28.0,
                y: r.y - 4.0,
            };
            c.heading(t!("goal.heading"));
            for (i, g) in s.goals.iter().enumerate() {
                let (cy, right) = (c.y + ROW / 2.0, c.right());
                let from = c.y;
                let current = next == Some(i);
                let (mark, name) = match (g.reached_at.is_some(), current) {
                    (true, _) => (theme::GOOD, theme::MUTED),
                    (_, true) => (theme::FIGURES, theme::WHITE),
                    _ => (theme::DIM, theme::MUTED),
                };
                if g.reached_at.is_some() {
                    c.ui.icon(Icon::Check, c.x + 7.0, cy, 14.0, mark);
                } else {
                    c.ui.disc(c.x + 7.0, cy, 3.5, mark);
                }
                let text = match g.reached_at {
                    Some(at) => crate::format::date(at),
                    None if current => {
                        t!("goal.progress", have = s.residents, residents = g.residents)
                    }
                    None => grouped(g.residents),
                };
                let at = c.x + 22.0;
                c.ui.line(Align::Left, at, cy, theme::LABEL, name, goal_name(&g.name));
                c.ui.line(Align::Right, right, cy, theme::LABEL, name, &text);
                c.gap(ROW);
                if current {
                    let share = s.residents as f32 / g.residents.max(1) as f32;
                    let r = Rect::new(at, c.y + 1.0, right - at, 4.0);
                    c.ui.bar(r, share, theme::LEVEL);
                    c.gap(bar);
                }
                if let Some(u) = g.unlocks {
                    let r = Rect::new(c.x, from, c.w, c.y - from);
                    let (goal, what) = (goal_name(&g.name), unlock_name(u));
                    c.ui.hint(r, t!("goal.unlocks", goal = goal, what = what));
                }
            }
            if hit.clicked {
                self.page = Some(Page::Rivals);
                ui.rewind("page");
            }
        });
    }

    /// The open page slides out from behind the tabs.
    fn open_page(
        &mut self,
        ui: &mut Ui,
        input: &PanelInput,
        s: &NationSummary,
        taken: Option<Rect>,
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
        let left = PAGE_LEFT;
        // Down to the clock, or to the tools where they reach this far.
        let floor = match taken {
            Some(t) if t.x < left + PAGE + EDGE => t.y - EDGE,
            _ => ui.window().h - 2.0 * EDGE - BAR,
        };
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
        let r = Rect::new(left - (PAGE + left) * (1.0 - open), TOP, PAGE, h);
        ui.layer("page", r, |ui| {
            if head.show(ui, r) {
                self.page = None;
            }
            sheet::body(ui, "page", r, head.height(), |column| {
                self.page(page, column, input, s, out)
            });
        });
    }

    /// The selected lot, at the bottom right. Returns its top edge.
    fn lot(&mut self, ui: &mut Ui, input: &PanelInput, out: &mut Vec<Action>) -> f32 {
        let window = ui.window();
        let wanted = input.lot.is_some();
        let open = ui.ease(id("lot"), 0.0, f32::from(u8::from(wanted)), 14.0);
        if wanted {
            self.shown_lot = input.lot.clone().map(|lot| (lot, input.picture));
        } else if open <= 0.0 {
            self.shown_lot = None;
        }
        let Some((lot, picture)) = self.shown_lot.clone() else {
            return window.h - EDGE;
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
        let goal = sheet::height(ui, "lot", head.height()).min(window.h * 0.6);
        let h = ui.ease(id("lot height"), goal, goal, 16.0);
        let x = window.w - (LOT + EDGE) * open;
        let r = Rect::new(x, window.h - EDGE - h, LOT, h);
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
        r.y
    }

    /// The hour and the weather, beside the menu button. A click opens the
    /// choice of both below it. Returns where the rest of that side starts.
    fn sky(&mut self, ui: &mut Ui, sky: Report, menu: bool, out: &mut Vec<Action>) -> f32 {
        let hour = format!("{:02}:{:02}", sky.hour, sky.minute);
        let says = format!("{} {}°", weather_name(sky.weather), sky.degrees);
        let time = Style {
            size: 15.0,
            ..theme::FIGURE
        };
        // As wide as the longest name, or it would jump with the weather.
        let names = Weather::ALL.map(|w| ui.width(theme::SMALL, weather_name(w)));
        let text = names.into_iter().fold(0.0, f32::max) + ui.width(theme::SMALL, " −88°");
        let w = 42.0 + text.max(ui.width(time, "00:00")) + 12.0;
        let right = ui.window().w - EDGE - if menu { 36.0 + 6.0 } else { 0.0 };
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
            ui.icon(icon, area.x + 23.0, area.cy(), 24.0, color);
            let (x, cy) = (area.x + 42.0, area.cy());
            ui.line(Align::Left, x, cy - 8.0, time, theme::WHITE, &hour);
            ui.line(Align::Left, x, cy + 9.0, theme::SMALL, theme::MUTED, &says);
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
        let x = ui.window().w - (LOT + EDGE) * open;
        let r = Rect::new(x, TOP, LOT, h);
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
        r.bottom() + 6.0
    }

    /// What needs the player's attention, below the menu. A click opens the
    /// page where it can be dealt with, which also names the warning.
    fn warnings(&mut self, ui: &mut Ui, s: &NationSummary, top: f32, floor: f32) {
        const TEXT: f32 = LOT - 60.0;
        let style = theme::BODY;
        let left = ui.window().w - EDGE - LOT;
        let mut y = top;
        for (i, w) in s.warnings.iter().enumerate() {
            let color = if w.urgent() {
                theme::BAD
            } else {
                theme::CAUTION
            };
            let text = w.text();
            let lines = ui.wrap(style, TEXT, &text).len() as f32;
            let h = lines * style.size * style.leading + 42.0;
            if y + h > floor - 8.0 {
                break;
            }
            let r = Rect::new(left, y, LOT, h);
            ui.layer(("warning", i), r, |ui| {
                let hit = ui.hit(id(("warning", i)), r, true);
                ui.panel(r, sheet::CORNER);
                ui.pill(r, sheet::CORNER, theme::HOVER.fade(0.6 * hit.warm));
                let page = warning_page(w);
                ui.icon(Icon::Warning, r.x + 24.0, y + 21.0, 20.0, color);
                let x = r.x + 42.0;
                ui.line(Align::Left, x, y + 19.0, theme::NAME, color, page.name());
                ui.paragraph(Align::Left, x, y + 29.0, TEXT, style, theme::WHITE, &text);
                ui.hint(r, t!("page.open", page = page.name()));
                if hit.clicked {
                    self.page = Some(page);
                    ui.rewind("page");
                }
            });
            y += h + 6.0;
        }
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
        let (cx, mut y) = (ui.window().cx(), TOP + 8.0);
        let live = input.live.as_ref().filter(|_| input.report.is_none());
        if live.is_some_and(|l| l.paused) && !self.menu {
            let text = t!("clock.paused");
            let w = ui.width(theme::LABEL, text) + 36.0;
            let r = Rect::around(cx, y, w, 28.0);
            ui.panel(r, CORNER);
            ui.line(Align::Centre, cx, y, theme::LABEL, theme::CAUTION, text);
            y += 36.0;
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
            let w = ui.width(theme::BODY, &n.text) + 52.0;
            let r = Rect::around(cx, y, w, 32.0);
            ui.faint_panel(r, CORNER, alpha);
            ui.disc(r.x + 19.0, y, 4.5, n.color.fade(alpha));
            let ink = theme::WHITE.fade(alpha);
            ui.line(Align::Left, r.x + 34.0, y, theme::BODY, ink, &n.text);
            y += 38.0;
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
    let title = Style {
        size: 15.0,
        ..theme::NAME
    };
    let text = ui
        .width(title, &name)
        .max(ui.width(theme::SMALL, &standing));
    let area = Rect::new(EDGE, EDGE, 48.0 + text + 14.0, BAR);
    ui.layer("nation", area, |ui| {
        ui.panel(area, CORNER);
        let (x, cy) = (area.x + 48.0, area.cy());
        ui.badge(area.x + 25.0, cy, 15.0, theme::nation(s.nation), &number);
        let y = if own.is_some() { cy - 8.0 } else { cy };
        ui.line(Align::Left, x, y, title, theme::WHITE, &name);
        ui.line(
            Align::Left,
            x,
            cy + 9.0,
            theme::SMALL,
            theme::MUTED,
            &standing,
        );
        ui.hint(area, t!("nation.hint"));
    });
}

/// The pace, and the date over how much of the term has passed.
fn clock(ui: &mut Ui, input: &PanelInput, s: &NationSummary, out: &mut Vec<Action>) {
    const PART: f32 = 32.0;
    let live = input.live.as_ref();
    let area = Rect::new(EDGE, ui.window().h - EDGE - BAR, CORNERED, BAR);
    ui.layer("clock", area, |ui| {
        ui.panel(area, sheet::CORNER);
        let cy = area.cy();
        let mut x = area.x + 8.0;
        if let Some(live) = live {
            let part = |i: usize| Rect::new(x + i as f32 * (PART + 3.0), cy - 15.0, PART, 30.0);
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
                let (x, style) = (r.cx(), theme::FIGURE);
                ui.line(Align::Centre, x, cy, style, theme::on_face(on), &text);
                ui.hint(r, t!("clock.key", key = i + 1));
                if hit.clicked {
                    out.push(Action::SetSpeed(speed));
                }
            }
            x = part(3).right() + 6.0;
        }
        x += 6.0;
        let w = area.right() - 12.0 - x;
        let date = long_date(s.tick);
        ui.line(Align::Left, x, cy - 6.0, theme::FIGURE, theme::WHITE, &date);
        let share = s.tick.get() as f32 / TERM_END.get() as f32;
        ui.bar(Rect::new(x, cy + 8.0, w, 4.0), share, theme::LEVEL);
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
fn zone(tool: Option<Tool>) -> Option<Kind> {
    match tool? {
        Tool::Zone => Some(Kind::Homes),
        Tool::ZoneShops => Some(Kind::Shops),
        Tool::ZoneIndustry => Some(Kind::Industry),
        _ => None,
    }
}

/// What the card above the tools says.
struct Card {
    picture: Option<Picture>,
    name: String,
    cost: String,
    note: String,
    /// What developers want of a zone, and what they are doing.
    demand: Option<(Color, String, Color, &'static str)>,
    /// The width of the road, to choose from.
    width: Option<RoadKind>,
}

/// The building tools: groups of tiles, each named. Zones show their demand.
struct Tools {
    /// None selects lots.
    groups: Vec<Vec<Option<Tool>>>,
    area: Rect,
}

fn access(tool: Option<Tool>, s: &NationSummary, live: &LiveState) -> Access {
    match tool {
        Some(Tool::Hospital) => s.hospital.clone(),
        Some(Tool::Clinic) if live.works.is_none() => Access::Absent,
        _ => Access::Open,
    }
}

impl Tools {
    /// `road` is the width that the road tool starts with.
    fn new(ui: &Ui, s: &NationSummary, live: &LiveState, road: RoadKind) -> Option<Self> {
        live.zoning_costs?;
        let all: [&[Option<Tool>]; 4] = [
            &[None],
            &[Some(Tool::Road(road)), Some(Tool::RemoveRoad)],
            &[
                Some(Tool::Zone),
                Some(Tool::ZoneShops),
                Some(Tool::ZoneIndustry),
                Some(Tool::Unzone),
            ],
            &[Some(Tool::Clinic), Some(Tool::Hospital)],
        ];
        let groups: Vec<Vec<_>> = all
            .iter()
            .map(|g| {
                let open = |t: &Option<Tool>| access(*t, s, live) != Access::Absent;
                g.iter().copied().filter(open).collect()
            })
            .filter(|g: &Vec<_>| !g.is_empty())
            .collect();
        let tiles = groups.iter().map(Vec::len).sum::<usize>();
        let extra = live.land_value.map_or(0.0, |_| GROUP_GAP + PITCH);
        let w = tiles as f32 * PITCH + (groups.len() - 1) as f32 * GROUP_GAP + extra + 14.0;
        let window = ui.window();
        // In the middle, but clear of the clock.
        let x = (window.cx() - w / 2.0).max(2.0 * EDGE + CORNERED);
        let area = Rect::new(x, window.h - EDGE - TOOLBAR, w, TOOLBAR);
        Some(Self { groups, area })
    }

    fn show(
        self,
        ui: &mut Ui,
        s: &NationSummary,
        live: &LiveState,
        left: f32,
        out: &mut Vec<Action>,
    ) {
        let area = self.area;
        let country = Country::of(s.nation);
        let mut card = None;
        ui.layer("tools", area, |ui| {
            ui.panel(area, sheet::CORNER);
            let cy = area.cy();
            let mut x = area.x + 7.0 + PITCH / 2.0;
            for (g, group) in self.groups.iter().enumerate() {
                if g > 0 {
                    x += GROUP_GAP;
                }
                for &tool in group {
                    let access = access(tool, s, live);
                    let demand = zone(tool).and_then(|k| s.demand.iter().find(|z| z.kind == k));
                    let icon = tool.map_or(Icon::Select, Icon::from);
                    let on = live.tool == tool;
                    let look = Tile {
                        icon,
                        picture: tool.and_then(|t| tile_picture(t, country)),
                        name: tile_name(tool),
                        on,
                        locked: access != Access::Open,
                        demand,
                    };
                    let (clicked, over) = look.show(ui, id(("tool", icon)), x, cy);
                    if clicked {
                        out.push(Action::SetTool(tool));
                    }
                    if let Access::Locked(name, residents) = &access {
                        let r = Rect::around(x, cy, TILE[0], TILE[1]);
                        ui.hint(r, locked_text(name, *residents));
                    } else if over || (on && tool.is_some() && card.is_none()) {
                        card = Some(tool_card(tool, country, demand, live));
                    }
                    x += PITCH;
                }
            }
            if let Some((_, on)) = live.land_value {
                x += GROUP_GAP;
                let look = Tile {
                    icon: Icon::LandValue,
                    picture: None,
                    name: t!("tool.value_tile"),
                    on,
                    locked: false,
                    demand: None,
                };
                let (clicked, over) = look.show(ui, id("land value"), x, cy);
                if clicked {
                    out.push(Action::ToggleLandValue);
                }
                if over {
                    card = Some(Card {
                        picture: None,
                        name: t!("tool.value").into(),
                        cost: t!("clock.key", key = "V"),
                        note: t!("tool.value_note").into(),
                        demand: None,
                        width: None,
                    });
                }
            }
        });
        let mut top = area.y - 6.0;
        if let Some(card) = card {
            top = card.show(ui, area.cx(), top, left, out) - 6.0;
        }
        if let Some((rules, true)) = live.land_value {
            value_legend(ui, rules, area.cx(), top);
        }
    }
}

/// Shorter than the name on the card.
fn tile_name(tool: Option<Tool>) -> &'static str {
    match tool {
        None => t!("tool.select"),
        Some(Tool::Unzone) => t!("tool.unzone_tile"),
        Some(Tool::Road(_)) => t!("tool.road"),
        Some(Tool::RemoveRoad) => t!("tool.remove_road_tile"),
        Some(tool) => zone(Some(tool)).map_or_else(|| tool_name(tool), Kind::label),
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

fn tool_card(
    tool: Option<Tool>,
    country: Country,
    demand: Option<&ZoneDemand>,
    live: &LiveState,
) -> Card {
    let Some(tool) = tool else {
        return Card {
            picture: None,
            name: t!("tool.select").into(),
            cost: String::new(),
            note: t!("tool.select_note").into(),
            demand: None,
            width: None,
        };
    };
    // The label beside the pointer has the figures while a road is drawn.
    let drawing = live.sketch.is_some();
    Card {
        picture: tile_picture(tool, country).filter(|_| !drawing),
        name: tool_name(tool).into(),
        cost: tool_cost(tool, live)
            .filter(|_| !drawing)
            .unwrap_or_default(),
        note: if drawing {
            t!("tool.drawing_note").into()
        } else {
            tool_note(tool).into()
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
        width: match tool {
            Tool::Road(kind) => Some(kind),
            _ => None,
        },
    }
}

impl Card {
    /// Draws upward from `bottom`, right of `left`. Returns the top edge.
    fn show(&self, ui: &mut Ui, cx: f32, bottom: f32, left: f32, out: &mut Vec<Action>) -> f32 {
        const PAD: f32 = 14.0;
        // Longer sentences go on a second line.
        const TEXT: f32 = 340.0;
        const NEXT: f32 = 18.0;
        let (title, body, figure) = (theme::TITLE, theme::BODY, theme::FIGURE);
        let side = self.picture.map_or(0.0, |_| 104.0);
        let note = ui.wrap(body, TEXT, &self.note);
        let cost = match self.cost.as_str() {
            "" => Vec::new(),
            cost => ui.wrap(figure, TEXT, cost),
        };
        let status = self.demand.as_ref();
        let status = status.map_or(Vec::new(), |d| ui.wrap(body, TEXT, d.3));
        let widest = |ui: &mut Ui, style: Style, lines: &[String]| {
            let widths = lines.iter().map(|l| ui.width(style, l));
            widths.fold(0.0, f32::max)
        };
        let mut w = ui.width(title, &self.name);
        w = w.max(widest(ui, body, &note));
        w = w.max(widest(ui, figure, &cost) + 21.0);
        w = w.max(widest(ui, body, &status));
        let mut lines = note.len() - 1;
        let mut h = 54.0;
        if !cost.is_empty() {
            h += 21.0;
            lines += cost.len() - 1;
        }
        if let Some((_, wanted, ..)) = &self.demand {
            w = w.max(ui.width(figure, wanted) + 14.0);
            h += 42.0;
            lines += status.len() - 1;
        }
        if self.width.is_some() {
            w = w.max(TEXT);
            h += WIDTHS + 15.0;
        }
        let (w, h) = (w + side + 2.0 * PAD, h + NEXT * lines as f32);
        let x = (cx - w / 2.0).max(left);
        let r = Rect::new(x, bottom - h, w, h);
        ui.layer("tool card", r, |ui| {
            ui.panel(r, sheet::CORNER);
            if let Some(p) = self.picture {
                let size = 100.0_f32.min(h - 8.0);
                let x = r.x + PAD - 4.0 + 50.0;
                ui.picture(p, Rect::around(x, r.cy(), size, size), false);
            }
            let x = r.x + PAD + side;
            let mut y = r.y + 19.0;
            ui.line(Align::Left, x, y, title, theme::WHITE, &self.name);
            y += 21.0 - NEXT;
            for line in &note {
                y += NEXT;
                ui.line(Align::Left, x, y, body, theme::MUTED, line);
            }
            if !cost.is_empty() {
                y += 21.0;
                ui.icon(Icon::Coins, x + 7.0, y, 15.0, theme::WHITE);
                y -= NEXT;
                for line in &cost {
                    y += NEXT;
                    ui.line(Align::Left, x + 21.0, y, figure, theme::FIGURES, line);
                }
            }
            if let Some((color, wanted, tone, _)) = &self.demand {
                y += 23.0;
                ui.disc(x + 4.0, y, 4.0, *color);
                ui.line(Align::Left, x + 14.0, y, figure, theme::WHITE, wanted);
                y += 19.0 - NEXT;
                for line in &status {
                    y += NEXT;
                    ui.line(Align::Left, x, y, body, *tone, line);
                }
            }
            if let Some(chosen) = self.width {
                let row = Rect::new(x, r.bottom() - PAD - WIDTHS, r.right() - PAD - x, WIDTHS);
                if let Some(kind) = widths(ui, row, chosen) {
                    out.push(Action::SetTool(Some(Tool::Road(kind))));
                }
            }
        });
        r.y
    }
}

/// The three widths of road side by side, each as it looks from above.
/// Returns the one that was clicked.
fn widths(ui: &mut Ui, row: Rect, chosen: RoadKind) -> Option<RoadKind> {
    const GAP: f32 = 6.0;
    let w = (row.w - 2.0 * GAP) / 3.0;
    let mut clicked = None;
    for (i, kind) in RoadKind::ALL.into_iter().enumerate() {
        let r = Rect::new(row.x + i as f32 * (w + GAP), row.y, w, row.h);
        let hit = ui.hit(id(("width", kind)), r, true);
        ui.face(r, CORNER, hit, kind == chosen);
        let (thick, lines) = match kind {
            RoadKind::Lane => (6.0, 0),
            RoadKind::Street => (10.0, 1),
            RoadKind::Avenue => (17.0, 3),
        };
        let road = Rect::around(r.cx(), r.y + 17.0, w - 24.0, thick);
        ui.pill(road, 2.0, theme::TAR);
        for line in 1..=lines {
            let y = road.y + thick * line as f32 / (lines + 1) as f32;
            // The line in the middle of an avenue is whole.
            if lines == 3 && line == 2 {
                ui.fill(Rect::around(r.cx(), y, road.w - 6.0, 1.2), theme::WHITE);
                continue;
            }
            for k in 0..5 {
                let x = road.x + road.w * (k as f32 + 0.5) / 5.0;
                ui.fill(Rect::around(x, y, road.w / 11.0, 1.2), theme::WHITE);
            }
        }
        let ink = theme::on_face(kind == chosen);
        let y = r.bottom() - 10.0;
        ui.line(Align::Centre, r.cx(), y, theme::SMALL, ink, road_name(kind));
        if hit.clicked {
            clicked = Some(kind);
        }
    }
    clicked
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
        let middle = r.y + 33.0;
        if let Some(p) = self.picture {
            // It rises to the pointer.
            let size = 57.0 + 5.0 * hit.warm;
            ui.picture(p, Rect::around(x, middle, size, size), self.locked);
        } else {
            let mark = theme::WHITE.mix(theme::INK, lit);
            ui.icon(self.icon, x, middle, 27.0, mark);
        }
        if let Some(z) = self.demand {
            let full = z.per_building.max(1) as f32 * FULL_DEMAND;
            let bar = Rect::new(x - 22.0, r.bottom() - 22.0, 44.0, 4.0);
            // A dark trough keeps the zone's colour apart from the main one.
            ui.pill(bar.grow(1.5), 3.5, theme::INK.fade(lit));
            ui.bar(bar, z.wanted as f32 / full, theme::zone(z.kind));
            if z.tone == Tone::Blocked {
                let (x, y) = (r.right() - 10.0, r.y + 10.0);
                ui.disc(x, y, 7.5, theme::CAUTION);
                ui.line(Align::Centre, x, y, theme::FIGURE, theme::INK, "!");
            }
        }
        if self.locked {
            ui.icon(Icon::Lock, x, middle, 19.0, theme::WHITE);
        }
        let name = if self.locked {
            theme::DIM
        } else {
            theme::MUTED
                .mix(theme::WHITE, hit.warm)
                .mix(theme::INK, lit)
        };
        let below = r.bottom() - 9.0;
        ui.line(Align::Centre, x, below, theme::SMALL, name, self.name);
        (hit.clicked, hit.warm > 0.5)
    }
}

/// The land value map's colour steps, with the values at both ends.
fn value_legend(ui: &mut Ui, rules: &simulation::LandValueRules, cx: f32, bottom: f32) {
    let (lo, hi) = crate::land::value_range(rules);
    let step = 22.0;
    let w = step * crate::palette::VALUE_RAMP.len() as f32;
    let r = Rect::new(cx - w / 2.0 - 58.0, bottom - 28.0, w + 116.0, 28.0);
    ui.panel(r, CORNER);
    let (left, cy) = (cx - w / 2.0, r.cy());
    let ramp = crate::palette::VALUE_RAMP.map(crate::palette::muted);
    for (i, hex) in ramp.into_iter().enumerate() {
        let r = Rect::new(left + i as f32 * step, cy - 5.0, step, 10.0);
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
    let w = ui.width(theme::NAME, &name).max(second) + 58.0;
    let r = Rect::around(x, y, w, 36.0);
    ui.panel(r, CORNER);
    let color = if l.player {
        theme::FIGURES
    } else {
        theme::WHITE
    };
    let number = l.nation.get().to_string();
    ui.badge(r.x + 18.0, y, 14.0, theme::nation(l.nation), &number);
    let at = r.x + 40.0;
    let cy = if score.is_some() { y - 7.0 } else { y };
    ui.line(Align::Left, at, cy, theme::NAME, color, &name);
    if let Some(text) = score {
        ui.line(Align::Left, at, y + 9.0, theme::SMALL, theme::MUTED, &text);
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
