//! Full sheets over the map: the start screen, the game menu and the report
//! at the end of the term.
use super::{
    Action, MenuInput, Panel,
    icons::Icon,
    kit::{Align, CORNER, Rect, Size, Ui, id},
    sheet::{self, Column, Head, MARGIN},
    theme,
    words::{goal_name, place, score_name, slot_text},
};
use crate::{
    format::{date, grouped, long_date, signed},
    lang::{self, Lang, t},
    models::Country,
    portraits::Picture,
    saves::Slot,
};
use game_core::NationId;
use simulation::{NationResult, points};
use std::hash::Hash;

/// Points the start screen covers on the left.
const START: f32 = 348.0;
/// Rank and badge before a nation's name in the report.
const RANKED: f32 = 42.0;
/// Buttons side by side.
const BUTTON: f32 = 24.0;

/// The same in physical pixels, for the camera.
pub fn start_cover(window: [u32; 2], window_scale: f32, size: Size) -> f32 {
    START * super::kit::fitted(window.map(|v| v as f32), window_scale, size)
}

/// New game, load and quit, beside the chosen nation's town.
pub fn start_screen(ui: &mut Ui, input: &MenuInput) -> Vec<Action> {
    let mut out = Vec::new();
    let window = ui.window();
    let (edge, head) = (12.0, 84.0);
    let h = sheet::height(ui, "start", head).min(window.h - 2.0 * edge);
    let r = Rect::new(edge, (window.h - h) / 2.0, START - 2.0 * edge, h);
    ui.layer("start", r, |ui| {
        ui.panel(r, sheet::CORNER);
        let (x, right) = (r.x + MARGIN, r.right() - MARGIN);
        ui.line(
            Align::Left,
            x,
            r.y + 27.0,
            theme::DISPLAY,
            theme::WHITE,
            "Statecraft 2000",
        );
        ui.paragraph(
            Align::Left,
            x,
            r.y + 43.0,
            right - x - 74.0,
            theme::LABEL,
            theme::MUTED,
            t!("start.about"),
        );
        let place = Rect::new(right - 68.0, r.y + 8.0, 68.0, 68.0);
        let own = Country::of(input.chosen).style();
        ui.picture(Picture::Building(own.hall), place, false);
        sheet::body(ui, "start", r, head, |c| {
            c.ribbon(theme::RIBBON, t!("start.rivals"));
            c.heading(t!("start.new_game"));
            for card in input.cards {
                // A single nation is no choice, so nothing marks it.
                let chosen = card.id == input.chosen && input.cards.len() > 1;
                nation_row(c, card, chosen, &mut out);
            }
            let label = t!("start.start", nation = input.chosen.get());
            if c.button("start", &label, true, true) {
                out.push(Action::NewGame);
            }
            c.heading(t!("start.load_heading"));
            for (i, slot) in input.slots.iter().enumerate() {
                let loadable = matches!(slot, Slot::Saved { .. });
                if slot_row(c, i + 1, slot, ("Load", t!("start.load")), loadable) {
                    out.push(Action::Load(i + 1));
                }
            }
            if let Some(m) = &input.message {
                c.note(theme::BAD, m);
            }
            languages(c, &mut out);
            sizes(c, &mut out);
            c.gap(5.0);
            c.note(theme::MUTED, t!("start.controls"));
            if c.button("quit", t!("start.quit"), true, false) {
                out.push(Action::Quit);
            }
        });
    });
    out
}

fn nation_row(c: &mut Column, card: &crate::menu::NationCard, chosen: bool, out: &mut Vec<Action>) {
    let r = Rect::new(c.x, c.y, c.w, 28.0);
    let hit = c.ui.hit(id(("nation", card.id.get())), r, true);
    let lit = c.ui.ease(
        id(("chosen", card.id.get())),
        0.0,
        f32::from(u8::from(chosen)),
        18.0,
    );
    let color = theme::nation(card.id);
    c.ui.pill(r, CORNER, theme::WELL);
    c.ui.pill(r, CORNER, theme::HOVER.fade(hit.warm));
    c.ui.pill(r, CORNER, theme::MAIN.map(|p| p.fade(lit)));
    let ink = theme::WHITE.mix(theme::INK, lit);
    let cy = r.cy();
    let number = card.id.get().to_string();
    c.ui.badge(r.x + 17.0, cy, 9.5, color, &number);
    let title = t!("nation.name", nation = card.id.get());
    c.ui.line(Align::Left, r.x + 34.0, cy, theme::NAME, ink, &title);
    for (value, icon, at) in [
        (grouped(u64::from(card.residents)), Icon::People, 0.67),
        (grouped(card.treasury_minor), Icon::Coins, 0.965),
    ] {
        let x = r.x + r.w * at;
        let w = c.ui.line(Align::Right, x, cy, theme::FIGURE, ink, &value);
        c.ui.icon(
            icon,
            x - w - 11.0,
            cy,
            12.0,
            theme::MUTED.mix(theme::INK, lit),
        );
    }
    if hit.clicked {
        out.push(Action::Choose(card.id));
    }
    c.gap(31.0);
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
    c.gap(BUTTON + 5.0);
    picked
}

/// One save slot with a button on its right, by its name and what it says.
fn slot_row(
    c: &mut Column,
    number: usize,
    slot: &Slot,
    (name, label): (&str, &str),
    enabled: bool,
) -> bool {
    let cy = c.y + 12.0;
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
    let r = Rect::new(c.right() - 72.0, c.y + 1.0, 72.0, 22.0);
    c.gap(26.0);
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
        centred(ui, "game menu", nation, text, 300.0, |c| {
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
            700.0,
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
                    c.ui.pill(row, 6.0, theme::WELL);
                    c.ui.pill(row, 6.0, theme::HOVER.fade(hit.warm));
                    if open {
                        c.ui.pill(row, 6.0, theme::MAIN);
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
    // On the green of the chosen row only ink stays readable.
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
