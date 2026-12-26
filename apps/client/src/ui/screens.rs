//! Full-screen frontend screens (Eastopia title screen, game setup) and
//! centred overlays over a live game (pause menu and end-of-term report).
use super::{
    Action, MenuInput, Panel,
    kit::{Align, CORNER, Rect, Size, Ui, id},
    setup,
    sheet::{self, Column, Head},
    theme::{self, Style},
    words::{goal_name, place, score_name, slot_text},
};
use crate::{
    format::{date, grouped, long_date, signed},
    lang::{self, Lang, t},
    menu::MenuPage,
    saves::Slot,
};
use game_core::NationId;
use simulation::{NationResult, points};
use std::hash::Hash;

/// Rank and badge before a nation's name in the report.
const RANKED: f32 = 42.0;
/// Standard side-by-side button height.
const BUTTON: f32 = 26.0;

/// The full-screen menus have no inset into the 3D view.
pub fn start_cover(_window: [u32; 2], _window_scale: f32, _size: Size) -> f32 {
    0.0
}

pub fn start_screen(ui: &mut Ui, input: &MenuInput) -> Vec<Action> {
    if let Some(setup) = &input.setup {
        return setup::page(ui, setup);
    }
    let mut out = Vec::new();
    let window = ui.window();
    ui.layer("start", window, |ui| match input.page {
        MenuPage::Main => {
            ui.backdrop(window, 0.0, 0.0);
            title(ui, window);
            main_menu(ui, window, &mut out);
        }
        MenuPage::Load | MenuPage::Settings => {
            ui.backdrop(window, 3.0, 0.30);
            let page = Rect::around(window.cx(), window.cy() - 28.0, 640.0, 300.0);
            ui.glow(page, 16.0, 20.0, theme::SHADOW);
            ui.menu_glass(page, 16.0, theme::PANEL, 0.85);
            let inner = page.grow(-32.0);
            let heading = if input.page == MenuPage::Load {
                t!("start.load_heading")
            } else {
                t!("start.settings")
            };
            ui.line(
                Align::Left,
                inner.x,
                inner.y + 10.0,
                theme::DISPLAY,
                theme::WHITE,
                heading,
            );
            ui.fill(
                Rect::new(inner.x, inner.y + 36.0, inner.w, 1.0),
                theme::LINE,
            );
            if input.page == MenuPage::Load {
                load_page(ui, inner, input, &mut out);
            } else {
                settings_page(ui, inner, &mut out);
            }
            let back = Rect::around(page.cx(), page.bottom() + 48.0, 184.0, 42.0);
            if ui.button("back", back, t!("start.back"), true, false) {
                out.push(Action::Leave);
            }
        }
        MenuPage::Setup => unreachable!("the setup page has its own layout"),
    });
    out
}

/// The city seal sits in the clear sky above the wordmark.
fn title(ui: &mut Ui, window: Rect) {
    let x = window.cx();
    let y = window.h * 0.22;
    let roof = y - 48.0;
    ui.disc(x + 19.0, roof - 32.0, 24.0, theme::GOLD);
    for (left, width, height) in [
        (-53.0, 12.0, 16.0),
        (-37.0, 15.0, 34.0),
        (-18.0, 18.0, 58.0),
        (4.0, 16.0, 41.0),
        (24.0, 14.0, 25.0),
        (42.0, 11.0, 13.0),
    ] {
        let x = x + left;
        let top = roof - height;
        ui.fill(Rect::new(x, top, width, height), theme::WHITE);
        ui.triangle(
            [[x, top], [x + width, top], [x + width, top - 0.5 * width]],
            theme::WHITE,
        );
    }
    ui.fill(Rect::new(x - 62.0, roof + 4.0, 124.0, 3.0), theme::WHITE);
    ui.line(Align::Centre, x, y, theme::HERO, theme::WHITE, "EASTOPIA");
    let era = Style {
        size: 16.0,
        tracking: 0.2,
        ..theme::HEADING
    };
    let cy = y + 55.0;
    let w = ui.line(Align::Centre, x, cy, era, theme::WHITE, t!("start.era"));
    let offset = w * 0.5 + 17.0;
    for left in [x - offset - 44.0, x + offset] {
        ui.fill(Rect::new(left, cy, 44.0, 1.5), theme::WHITE.fade(0.85));
    }
}

fn main_menu(ui: &mut Ui, window: Rect, out: &mut Vec<Action>) {
    ui.menu_navigation();
    let choices = [
        ("new game", t!("start.new_game"), Action::Plan),
        ("load game", t!("start.load_heading"), Action::BrowseSaves),
        ("settings", t!("start.settings"), Action::Settings),
        ("quit", t!("start.quit"), Action::Quit),
    ];
    let x = window.w * 0.045;
    let step = 47.0;
    let top = window.bottom() - window.h * 0.055 - step * choices.len() as f32;
    for (i, (name, label, action)) in choices.into_iter().enumerate() {
        let row = Rect::new(x - 18.0, top + step * i as f32, 240.0, step);
        let hit = ui.menu_item(id(name), row, i == 0);
        let cy = row.cy();
        if hit.warm > 0.0 {
            ui.triangle(
                [[x - 16.0, cy - 6.0], [x - 16.0, cy + 6.0], [x - 7.0, cy]],
                theme::GOLD.fade(hit.warm),
            );
        }
        let ink = theme::WHITE.mix(theme::GOLD, hit.warm);
        ui.line(Align::Left, x + 5.0 * hit.warm, cy, theme::MENU, ink, label);
        if hit.clicked {
            out.push(action);
        }
    }
}

fn load_page(ui: &mut Ui, r: Rect, input: &MenuInput, out: &mut Vec<Action>) {
    for (i, slot) in input.slots.iter().enumerate() {
        let row = Rect::new(r.x, r.y + 54.0 + 54.0 * i as f32, r.w, 46.0);
        let hit = ui.hit(id(("Load", i + 1)), row, matches!(slot, Slot::Saved { .. }));
        let color = match slot {
            Slot::Empty => theme::MUTED,
            Slot::Saved { .. } => theme::WHITE.mix(theme::GOLD, hit.warm),
            Slot::Unreadable(e) => {
                ui.hint(row, format!("{}\n{e}", t!("slot.damaged")));
                theme::BAD
            }
        };
        ui.pill(row, CORNER, theme::BUTTON.mix(theme::BUTTON_LIT, hit.warm));
        ui.line(
            Align::Left,
            row.x + 14.0,
            row.cy(),
            theme::TITLE,
            color,
            &slot_text(i + 1, slot),
        );
        if hit.clicked {
            out.push(Action::Load(i + 1));
        }
    }
    if let Some(message) = &input.message {
        ui.paragraph(
            Align::Left,
            r.x,
            r.y + 217.0,
            r.w,
            theme::BODY,
            theme::BAD,
            message,
        );
    }
}

fn settings_page(ui: &mut Ui, r: Rect, out: &mut Vec<Action>) {
    let langs = Lang::ALL.map(|l| (l, l.name()));
    let sizes = [
        (Size::Small, t!("size.small")),
        (Size::Medium, t!("size.medium")),
        (Size::Large, t!("size.large")),
    ];
    let row = |cy| Rect::new(r.right() - 302.0, cy - 22.0, 302.0, 44.0);
    let language = row(r.y + 93.0);
    let size = row(r.y + 183.0);
    for (label, control) in [(t!("start.language"), language), (t!("size.heading"), size)] {
        ui.line(
            Align::Left,
            r.x,
            control.cy(),
            theme::TITLE,
            theme::WHITE,
            label,
        );
    }
    ui.fill(Rect::new(r.x, r.y + 138.0, r.w, 1.0), theme::LINE);
    if let Some(picked) = seg_strip(ui, "language", language, &langs, lang::current()) {
        out.push(Action::Speak(picked));
    }
    if let Some(picked) = seg_strip(ui, "size", size, &sizes, ui.size()) {
        out.push(Action::Resize(picked));
    }
}

/// Borderless recessed segmented pill selector across `r`.
fn seg_strip<T: Copy + Hash + PartialEq>(
    ui: &mut Ui,
    name: &str,
    r: Rect,
    all: &[(T, &str)],
    chosen: T,
) -> Option<T> {
    const INSET: f32 = 3.0;
    ui.pill(r, 8.0, theme::WELL);
    let each = (r.w - 2.0 * INSET) / all.len() as f32;
    let mut picked = None;
    for (i, &(value, label)) in all.iter().enumerate() {
        let seg = Rect::new(
            r.x + INSET + i as f32 * each,
            r.y + INSET,
            each,
            r.h - 2.0 * INSET,
        );
        let on = value == chosen;
        let hit = ui.hit(id((name, value)), seg, true);
        if on {
            ui.pill(seg, 6.0, theme::MAIN);
        } else if hit.warm > 0.01 {
            ui.pill(seg, 6.0, theme::HOVER.fade(hit.warm));
        }
        let ink = if on {
            theme::INK
        } else {
            theme::MUTED.mix(theme::WHITE, hit.warm)
        };
        ui.line(Align::Centre, seg.cx(), seg.cy(), theme::LABEL, ink, label);
        if hit.clicked && !on {
            picked = Some(value);
        }
    }
    picked
}

/// Each language by its own name, side by side.
fn languages(c: &mut Column, out: &mut Vec<Action>) {
    c.heading(t!("start.language"));
    let all = Lang::ALL.map(|l| (l, l.name()));
    let picked = side_by_side(c, "language", &all, lang::current());
    out.extend(picked.map(Action::Speak));
}

/// How large the interface is.
fn sizes(c: &mut Column, out: &mut Vec<Action>) {
    c.heading(t!("size.heading"));
    let all = [
        (Size::Small, t!("size.small")),
        (Size::Medium, t!("size.medium")),
        (Size::Large, t!("size.large")),
    ];
    let picked = side_by_side(c, "size", &all, c.ui.size());
    out.extend(picked.map(Action::Resize));
}

/// Buttons across the column with the chosen one lit. Returns another one
/// that was clicked.
fn side_by_side<T: Copy + Hash + PartialEq>(
    c: &mut Column,
    name: &str,
    all: &[(T, &str)],
    chosen: T,
) -> Option<T> {
    const GAP: f32 = 6.0;
    let count = all.len() as f32;
    let w = (c.w - GAP * (count - 1.0)) / count;
    let mut picked = None;
    for (i, &(value, label)) in all.iter().enumerate() {
        let r = Rect::new(c.x + i as f32 * (w + GAP), c.y, w, BUTTON);
        let on = value == chosen;
        if c.ui.button((name, value), r, label, true, on) && !on {
            picked = Some(value);
        }
    }
    c.gap(BUTTON + 6.0);
    picked
}

/// One save slot with a button on its right, used in the in-game pause menu.
fn slot_row(
    c: &mut Column,
    number: usize,
    slot: &Slot,
    (name, label): (&str, &str),
    enabled: bool,
) -> bool {
    let cy = c.y + 13.0;
    let color = match slot {
        Slot::Empty => theme::MUTED,
        Slot::Saved { .. } => theme::WHITE,
        Slot::Unreadable(_) => theme::BAD,
    };
    let text = slot_text(number, slot);
    let w = c.ui.line(Align::Left, c.x, cy, theme::BODY, color, &text);
    if let Slot::Unreadable(e) = slot {
        let why = format!("{}\n{e}", t!("slot.damaged"));
        c.ui.hint(Rect::new(c.x, c.y, w, BUTTON), why);
    }
    let r = Rect::new(c.right() - 72.0, c.y + 1.0, 72.0, 24.0);
    c.gap(29.0);
    c.ui.button((name, number), r, label, enabled, false)
}

/// A panel in the middle of a dimmed map, with the nation's badge.
fn centred(
    ui: &mut Ui,
    name: &str,
    nation: Option<NationId>,
    [title, note]: [&str; 2],
    w: f32,
    draw: impl FnOnce(&mut Column),
) {
    let window = ui.window();
    let head = Head {
        nation,
        title,
        note,
        ..Head::default()
    };
    let h = sheet::height(ui, name, head.height()).min(window.h - 40.0);
    let r = Rect::around(window.cx(), window.cy(), w, h);
    ui.fill(window, theme::BACKDROP);
    // The dimmed map is out of reach while the panel is open.
    ui.layer(name, window, |ui| {
        head.show(ui, r);
        sheet::body(ui, name, r, head.height(), draw);
    });
}

impl Panel {
    /// Save, go back or leave.
    pub(super) fn game_menu(
        &mut self,
        ui: &mut Ui,
        nation: Option<NationId>,
        slots: &[Slot],
        message: Option<&str>,
        out: &mut Vec<Action>,
    ) {
        let text = [t!("menu.paused"), t!("menu.note")];
        centred(ui, "game menu", nation, text, 320.0, |c| {
            if c.button("resume", t!("menu.resume"), true, true) {
                self.menu = false;
                out.push(Action::TogglePause);
            }
            c.heading(t!("menu.save_heading"));
            for (i, slot) in slots.iter().enumerate() {
                if slot_row(c, i + 1, slot, ("Save", t!("menu.save")), true) {
                    out.push(Action::Save(i + 1));
                }
            }
            if let Some(m) = message {
                c.note(theme::BAD, m);
            }
            languages(c, out);
            sizes(c, out);
            leave(c, out);
        });
    }

    /// The end-of-term result: every nation by rank, and one explained.
    pub(super) fn term_report(
        &mut self,
        ui: &mut Ui,
        report: &simulation::TermReport,
        player: Option<NationId>,
        game_frame: bool,
        out: &mut Vec<Action>,
    ) {
        let first = report.nations.first().map(|r| r.id);
        let explained = self.explained.or(player).or(first);
        let own = report.nations.iter().find(|n| Some(n.id) == player);
        let title = own.map_or(t!("report.over").into(), |n| {
            t!("report.finished", place = place(n.score.rank))
        });
        let note = t!("report.ended_on", date = long_date(report.tick));
        centred(
            ui,
            "report",
            player.or(first),
            [&title, &note],
            720.0,
            |c| {
                const EDGES: [f32; 7] = [0.4, 0.5, 0.6, 0.7, 0.81, 0.91, 1.0];
                c.x += RANKED;
                c.w -= RANKED;
                c.head(
                    &EDGES,
                    &[
                        "",
                        t!("score.points"),
                        t!("score.homes"),
                        t!("score.jobs"),
                        t!("score.income"),
                        t!("score.finances"),
                        t!("score.people"),
                        t!("score.moved"),
                    ],
                );
                c.x -= RANKED;
                c.w += RANKED;
                for n in &report.nations {
                    let you = Some(n.id) == player;
                    let open = Some(n.id) == explained;
                    let row = Rect::new(c.x - 6.0, c.y, c.w + 12.0, 24.0);
                    let hit = c.ui.hit(id(("result", n.id.get())), row, true);
                    let color = theme::nation(n.id);
                    c.ui.pill(row, CORNER, theme::WELL);
                    c.ui.pill(row, CORNER, theme::HOVER.fade(hit.warm));
                    if open {
                        c.ui.pill(row, CORNER, theme::MAIN);
                    }
                    let [rank, number] = [n.score.rank, n.id.get()].map(|v| v.to_string());
                    let (x, cy) = (c.x, row.cy());
                    c.ui.line(
                        Align::Left,
                        x,
                        cy,
                        theme::FIGURE,
                        theme::on_face(open),
                        &rank,
                    );
                    c.ui.badge(x + 25.0, cy, 8.5, color, &number);
                    c.gap(2.5);
                    if hit.clicked {
                        self.explained = Some(n.id);
                    }
                    result_row(c, &EDGES, n, you, open);
                    c.gap(5.5);
                }
                if let Some(n) = report.nations.iter().find(|n| Some(n.id) == explained) {
                    explain(c, n);
                }
                if game_frame {
                    c.gap(4.0);
                    leave(c, out);
                }
            },
        );
    }
}

fn leave(c: &mut Column, out: &mut Vec<Action>) {
    c.gap(8.0);
    let w = (c.w - 6.0) / 2.0;
    for (i, (name, label, action)) in [
        ("Main menu", t!("menu.main"), Action::MainMenu),
        ("Quit", t!("start.quit"), Action::Quit),
    ]
    .into_iter()
    .enumerate()
    {
        let r = Rect::new(c.x + i as f32 * (w + 6.0), c.y, w, BUTTON);
        if c.ui.button(name, r, label, true, false) {
            out.push(action);
        }
    }
    c.gap(BUTTON + 4.0);
}

fn result_row(c: &mut Column, edges: &[f32], n: &NationResult, you: bool, open: bool) {
    let mut name = match you {
        true => t!("nation.you", nation = n.id.get()),
        false => t!("nation.name", nation = n.id.get()),
    };
    if let Some(at) = n.ended_at {
        name = t!("report.ended_early", name = name, date = date(at));
    } else if let Some(m) = &n.milestone {
        name = t!("report.with_goal", name = name, goal = goal_name(m));
    }
    let plain = theme::on_face(open);
    let color = if you && !open { theme::FIGURES } else { plain };
    let moved = i128::from(n.moved[0]) - i128::from(n.moved[1]);
    let cells = [
        points(n.score.index_ppm),
        points(n.score.homes_ppm),
        points(n.score.jobs_ppm),
        points(n.score.income_ppm),
        points(n.score.finances_ppm),
        grouped(u64::from(n.residents[1])),
        signed(moved),
    ];
    let mut row = vec![(name.as_str(), color)];
    row.extend(cells.iter().map(|t| (t.as_str(), plain)));
    row[1].1 = color;
    if !open {
        row[7].1 = theme::trend(moved);
    }
    c.x += RANKED;
    c.w -= RANKED;
    c.spread(edges, theme::BODY, theme::FIGURE, &row);
    c.x -= RANKED;
    c.w += RANKED;
    c.gap(19.0);
}

/// Where one nation's points came from.
fn explain(c: &mut Column, n: &NationResult) {
    c.heading(&t!("report.over_term", nation = n.id.get()));
    const EDGES: [f32; 4] = [0.46, 0.68, 0.84, 1.0];
    c.head(
        &EDGES,
        &[
            "",
            t!("report.start"),
            t!("report.end"),
            t!("score.points"),
            t!("score.rank"),
        ],
    );
    for r in &n.components {
        let cells = [
            grouped(r.start),
            grouped(r.end),
            points(r.ppm),
            place(r.rank),
        ];
        let mut row = vec![(score_name(r.component), theme::MUTED)];
        row.extend(cells.iter().map(|t| (t.as_str(), theme::WHITE)));
        c.cells(&EDGES, &row);
    }
    let ([start, end], [came, left]) = (n.residents, n.moved);
    let mut text = t!(
        "report.residents",
        start = start,
        end = end,
        came = came,
        left = left
    );
    if let Some((component, by)) = n.lead {
        let what = score_name(component);
        text += "\n";
        text += &t!("report.lead", what = what, points = points(by));
    }
    if let Some((component, by)) = n.gap {
        let what = score_name(component);
        text += "\n";
        text += &t!("report.gap", what = what, points = points(by));
    }
    c.gap(8.0);
    c.note(theme::WHITE, &text);
}
