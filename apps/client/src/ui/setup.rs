//! New game: map choices, resources and countries beside the live preview.
use super::{
    Action, SetupInput,
    icons::Icon,
    kit::{Align, CORNER, Rect, Ui, id},
    layerbar::wealth_name,
    sheet::Column,
    theme,
};
use crate::{
    lang::t,
    models::Country,
    newgame::{Change, Facts, LAST_SEED, Place, Seat},
    portraits::Picture,
};
use game_core::NationId;
use simulation::{Riches, Strength, Wealth};
use worldgen::Form;

const GAP: f32 = 18.0;
const PAD: f32 = 20.0;

fn form_text(form: Option<Form>) -> (Icon, &'static str, &'static str) {
    match form {
        Some(Form::Continent) => (
            Icon::Continent,
            t!("form.continent"),
            t!("form.continent_note"),
        ),
        Some(Form::Islands) => (Icon::Islands, t!("form.islands"), t!("form.islands_note")),
        Some(Form::InlandSea) => (Icon::InlandSea, t!("form.inland"), t!("form.inland_note")),
        Some(Form::Peninsulas) => (
            Icon::Peninsulas,
            t!("form.peninsulas"),
            t!("form.peninsulas_note"),
        ),
        None => (Icon::FourSeas, t!("form.drawn"), t!("form.drawn_note")),
    }
}

fn riches_text(riches: Riches) -> (Icon, &'static str, &'static str) {
    match riches {
        Riches::Natural | Riches::Balanced => (
            Icon::Even,
            t!("riches.balanced"),
            t!("riches.balanced_note"),
        ),
        Riches::Uneven => (Icon::Uneven, t!("riches.uneven"), t!("riches.uneven_note")),
        Riches::Scarce => (Icon::Few, t!("riches.scarce"), t!("riches.scarce_note")),
        Riches::Plenty => (Icon::Many, t!("riches.plenty"), t!("riches.plenty_note")),
    }
}

fn strength_text(strength: Strength) -> (Icon, &'static str, &'static str) {
    match strength {
        Strength::Mixed => (Icon::Mixed, t!("strength.mixed"), t!("strength.mixed_note")),
        Strength::Mines => (Icon::Pick, t!("strength.mines"), t!("strength.mines_note")),
        Strength::Farms => (Icon::Wheat, t!("strength.farms"), t!("strength.farms_note")),
        Strength::Fishing => (
            Icon::Fish,
            t!("strength.fishing"),
            t!("strength.fishing_note"),
        ),
        Strength::Woods => (Icon::Park, t!("strength.woods"), t!("strength.woods_note")),
    }
}

fn style_name(id: NationId) -> &'static str {
    match Country::of(id) {
        Country::China => t!("style.china"),
        Country::Japan => t!("style.japan"),
        Country::Korea => t!("style.korea"),
        Country::Singapore => t!("style.singapore"),
    }
}

pub fn page(ui: &mut Ui, input: &SetupInput) -> Vec<Action> {
    let mut out = Vec::new();
    let window = ui.window();
    ui.backdrop(window, 3.0, 0.30);
    ui.layer("setup", window, |ui| {
        let width = (window.w - 76.0).min(1420.0);
        let height = (window.h - 166.0).min(680.0);
        let body = Rect::around(window.cx(), window.cy() - 8.0, width, height);
        let header = Rect::new(0.0, 0.0, window.w, 62.0);
        ui.fill(header, theme::INK.fade(0.72));
        ui.line(
            Align::Left,
            body.x,
            header.cy(),
            theme::DISPLAY,
            theme::WHITE,
            t!("setup.title"),
        );

        let forms = Rect {
            w: width * 0.222,
            ..body
        };
        let preview = Rect::new(body.right() - width * 0.28, body.y, width * 0.28, height);
        let middle = Rect::new(
            forms.right() + GAP,
            body.y,
            preview.x - forms.right() - 2.0 * GAP,
            height,
        );
        map_options(ui, forms, input, &mut out);
        rules(ui, middle, input, &mut out);
        map_card(ui, preview, input, &mut out);

        let label = match input.progress {
            Some(done) if input.eager => t!("setup.waiting", done = done),
            _ => t!("setup.start").into(),
        };
        let cy = body.bottom() + 48.0;
        let start_w = (ui.width(theme::NAME, &label) + 48.0).max(220.0);
        let back = Rect::new(window.cx() - 188.0, cy - 21.0, 180.0, 42.0);
        let start = Rect::new(window.cx() + 8.0, cy - 21.0, start_w, 42.0);
        if ui.button("leave setup", back, t!("setup.leave"), true, false) {
            out.push(Action::Leave);
        }
        if ui.button("start", start, &label, !input.failed && !input.eager, true) {
            out.push(Action::NewGame);
        }
    });
    out
}

fn map_options(ui: &mut Ui, r: Rect, input: &SetupInput, out: &mut Vec<Action>) {
    ui.line(
        Align::Left,
        r.x + 4.0,
        r.y + 10.0,
        theme::TITLE,
        theme::WHITE,
        t!("setup.form"),
    );
    let forms = Form::ALL.map(Some).into_iter().chain([None]);
    let count = (Form::ALL.len() + 1) as f32;
    let gap = 10.0;
    let height = (r.h - 32.0 - gap * (count - 1.0)) / count;
    for (i, form) in forms.enumerate() {
        let card = Rect::new(r.x, r.y + 32.0 + i as f32 * (height + gap), r.w, height);
        let hit = ui.hit(id(("form", i)), card, true);
        let on = input.game.form == form;
        let (icon, name, note) = form_text(form);
        let tint = if on { theme::BUTTON_LIT } else { theme::BUTTON };
        let glass = theme::PANEL.map(|ink| ink.mix(tint, 0.15 + 0.35 * hit.warm));
        ui.menu_glass(card, 12.0, glass, 0.70);
        if on {
            ui.pill(
                Rect::new(card.x + 3.0, card.y + 12.0, 3.0, height - 24.0),
                1.5,
                theme::GOLD,
            );
        }
        let x = card.x + 62.0;
        let ink = if on { theme::GOLD } else { theme::WHITE };
        ui.icon(icon, card.x + 33.0, card.cy(), 37.0);
        let wide = card.right() - x - 12.0;
        let lines = ui.wrap(theme::BODY, wide, note).len() as f32;
        let text_h = lines * theme::BODY.size * theme::BODY.leading;
        let top = card.cy() - (text_h + 24.0) * 0.5;
        ui.line(Align::Left, x, top + 9.0, theme::TITLE, ink, name);
        ui.paragraph(
            Align::Left,
            x,
            top + 24.0,
            wide,
            theme::BODY,
            theme::MUTED,
            note,
        );
        if hit.clicked && !on {
            out.push(Action::Change(Change::Form(form)));
        }
    }
}

fn rules(ui: &mut Ui, r: Rect, input: &SetupInput, out: &mut Vec<Action>) {
    ui.menu_glass(r, 14.0, theme::PANEL, 0.85);
    let inner = r.grow(-PAD);
    let mut c = Column {
        ui,
        x: inner.x,
        y: inner.y,
        w: inner.w,
    };
    c.ui.line(
        Align::Left,
        c.x,
        c.y + 10.0,
        theme::TITLE,
        theme::WHITE,
        t!("setup.riches"),
    );
    c.gap(32.0);
    let tiles = Riches::CHOICES
        .into_iter()
        .enumerate()
        .map(|(i, riches)| {
            let (icon, label, _) = riches_text(riches);
            (icon, label, i)
        })
        .collect::<Vec<_>>();
    let selected = Riches::CHOICES
        .iter()
        .position(|&r| r == input.game.riches)
        .unwrap_or(0);
    if let Some(k) = c.choice("riches", &tiles, selected, tiles.len()) {
        out.push(Action::Change(Change::Riches(Riches::CHOICES[k])));
    }
    c.gap(6.0);
    c.remark(riches_text(input.game.riches).2);
    c.gap(10.0);
    c.ui.fill(Rect::new(c.x, c.y, c.w, 1.0), theme::LINE);
    c.gap(15.0);
    c.ui.line(
        Align::Left,
        c.x,
        c.y + 10.0,
        theme::TITLE,
        theme::WHITE,
        t!("setup.countries"),
    );
    c.gap(32.0);
    let row = (inner.bottom() - c.y + 8.0) / input.game.places.len() as f32;
    for place in &input.game.places {
        country(&mut c, input, *place, row, out);
    }
}

fn map_card(ui: &mut Ui, r: Rect, input: &SetupInput, out: &mut Vec<Action>) {
    ui.menu_glass(r, 14.0, theme::PANEL, 0.85);
    let inner = r.grow(-14.0);
    let mut c = Column {
        ui,
        x: inner.x,
        y: inner.y,
        w: inner.w,
    };
    let side = inner.w.min(inner.h - 200.0);
    map_preview(&mut c, input, side);
    number(&mut c, input, out);
    own_land(&mut c, input, inner.bottom());
}

/// Framed top-down stylized map preview with starting nation badges and
/// frosted generation progress overlay.
fn map_preview(c: &mut Column, input: &SetupInput, side: f32) {
    let all = Rect::around(c.x + c.w / 2.0, c.y + side / 2.0, side, side);
    c.ui.pill(all, 8.0, theme::WELL);
    if let Some(facts) = input.facts {
        let half = side / 2.0;
        for part in 0..4_u8 {
            let (x, z) = (f32::from(part % 2) * half, f32::from(part / 2) * half);
            let quarter = Rect::new(all.x + x, all.y + z, half, half);
            c.ui.picture(Picture::Map(part), quarter, false);
        }
        for f in facts {
            let [x, z] = [all.x + f.at[0] * side, all.y + f.at[1] * side];
            let number = f.id.get().to_string();
            c.ui.disc(x, z, 11.5, theme::INK.fade(0.75));
            c.ui.badge(x, z, 9.5, theme::nation(f.id), &number);
        }
    }
    if let Some(done) = input.progress {
        c.ui.pill(all, 8.0, theme::BACKDROP);
        let cy = all.cy();
        let text = t!("setup.making", done = done);
        let (style, white) = (theme::NAME, theme::WHITE);
        c.ui.line(Align::Centre, all.cx(), cy - 12.0, style, white, &text);
        let bar = Rect::around(all.cx(), cy + 10.0, side * 0.62, 6.0);
        c.ui.bar(bar, done as f32 / 100.0, theme::LEVEL);
        c.ui.keep_moving();
    } else if input.failed {
        c.ui.pill(all, 8.0, theme::BACKDROP);
        let y = all.cy() - 18.0;
        let (style, wide) = (theme::BODY, side - 36.0);
        let text = t!("setup.no_map");
        c.ui.paragraph(
            Align::Centre,
            all.cx(),
            y,
            wide,
            style,
            theme::CAUTION,
            text,
        );
    }
    c.gap(side + 10.0);
}

/// Seed input and randomizer inside a sleek recessed capsule.
fn number(c: &mut Column, input: &SetupInput, out: &mut Vec<Action>) {
    const HIGH: f32 = 34.0;
    let strip = Rect::new(c.x, c.y, c.w, HIGH);
    c.ui.pill(strip, 10.0, theme::CARD);
    let cy = strip.cy();
    let label = t!("setup.number");
    let w = c.ui.line(
        Align::Left,
        strip.x + 12.0,
        cy,
        theme::LABEL,
        theme::MUTED,
        label,
    );
    let other_text = t!("setup.another");
    let other_w = (c.ui.width(theme::NAME, other_text) + 22.0).max(106.0);
    let other = Rect::new(strip.right() - 6.0 - other_w, cy - 12.0, other_w, 24.0);
    let field = Rect::new(other.x - 6.0 - 78.0, cy - 12.0, 78.0, 24.0);
    c.ui.hint(
        Rect::new(strip.x + 10.0, strip.y, w + 8.0, HIGH),
        t!("setup.number_note"),
    );
    let mut seed = input.game.seed;
    c.ui.field("seed", field, &mut seed, (0, LAST_SEED), false);
    if seed != input.game.seed {
        out.push(Action::Change(Change::Seed(seed)));
    }
    if c.ui.button("another map", other, other_text, true, false) {
        out.push(Action::AnotherMap);
    }
    c.gap(HIGH + 10.0);
}

/// Summary card for the player's territory and all nations' land shares on the
/// previewed map.
fn own_land(c: &mut Column, input: &SetupInput, floor: f32) {
    let own_id = input.game.player();
    let Some(facts) = input.facts.filter(|_| input.progress.is_none()) else {
        return;
    };
    let Some(own) = facts.iter().find(|f| f.id == own_id) else {
        return;
    };
    let h = (floor - c.y).max(52.0);
    let card = Rect::new(c.x, c.y, c.w, h);
    c.ui.pill(card, 12.0, theme::CARD);
    let mut inner = Column {
        ui: c.ui,
        x: card.x + 12.0,
        w: card.w - 24.0,
        y: card.y + 10.0,
    };
    let km = |land: u32| format!("{}.{}", land / 100, land % 100 / 10);
    let Facts { land, .. } = *own;
    inner.toned(
        t!("setup.own_land"),
        t!("map.size", km = km(land)),
        theme::FIGURES,
    );
    let list = |kinds: &[Wealth]| -> String {
        let names: Vec<&str> = kinds.iter().map(|&w| wealth_name(w)).collect();
        names.join(", ")
    };
    if !own.rich.is_empty() {
        inner.note(theme::GOOD, &t!("map.rich", what = list(&own.rich)));
    }
    if !own.lacks.is_empty() {
        inner.note(theme::CAUTION, &t!("map.lacks", what = list(&own.lacks)));
    }
    // Show each nation's relative land share when there is vertical room.
    let max_land = facts.iter().map(|f| f.land).max().unwrap_or(1).max(1);
    let needed = facts.len() as f32 * 19.0 + 12.0;
    if facts.len() > 1 && inner.y + needed <= card.bottom() - 6.0 {
        inner.gap(4.0);
        inner
            .ui
            .fill(Rect::new(inner.x, inner.y, inner.w, 1.0), theme::LINE);
        inner.gap(7.0);
        for f in facts {
            let cy = inner.y + 8.5;
            let num = f.id.get().to_string();
            let color = theme::nation(f.id);
            inner.ui.badge(inner.x + 8.0, cy, 7.5, color, &num);
            let bar_x = inner.x + 22.0;
            let val = t!("map.size", km = km(f.land));
            let val_w = inner.ui.width(theme::SMALL, &val);
            let bar_w = (inner.w - 22.0 - val_w - 10.0).max(24.0);
            let bar = Rect::new(bar_x, cy - 3.0, bar_w, 6.0);
            inner.ui.bar(bar, f.land as f32 / max_land as f32, color);
            let ink = if f.id == own_id {
                theme::FIGURES
            } else {
                theme::MUTED
            };
            inner
                .ui
                .line(Align::Right, inner.right(), cy, theme::SMALL, ink, &val);
            inner.gap(19.0);
        }
    }
}

/// One country row: architectural portrait, nation badge, seat switcher and
/// specialty chips inside a borderless obsidian surface.
fn country(c: &mut Column, input: &SetupInput, place: Place, row: f32, out: &mut Vec<Action>) {
    const HIGH: f32 = 30.0;
    const SPACE: f32 = 5.0;
    let Place { id: own, seat, .. } = place;
    let (number, plays) = (own.get(), seat != Seat::Out);
    let is_you = seat == Seat::You;
    let r = Rect::new(c.x, c.y, c.w, row - 8.0);
    c.gap(row);
    let ui = &mut *c.ui;
    let fill = if is_you {
        [
            theme::CARD[0].mix(theme::BUTTON_LIT, 0.28),
            theme::CARD[1].mix(theme::BUTTON, 0.22),
        ]
    } else if plays {
        theme::CARD
    } else {
        [theme::WELL; 2]
    };
    ui.pill(r, 12.0, fill);

    let accent = theme::nation(own);
    if plays {
        ui.pill(
            Rect::new(r.x + 2.0, r.y + 10.0, 3.0, r.h - 20.0),
            1.5,
            accent,
        );
    }

    let ink = |on: bool| if on { theme::WHITE } else { theme::DIM };
    let hall = Country::of(own).style().hall;
    let frame = Rect::around(r.x + 40.0, r.cy(), 60.0, 60.0);
    ui.pill(frame, 8.0, theme::WELL);
    ui.picture(Picture::Building(hall), frame.grow(-2.0), !plays);
    ui.badge(
        frame.x + 9.0,
        frame.y + 9.0,
        8.5,
        accent,
        &number.to_string(),
    );

    let x = frame.right() + 12.0;
    let name = t!("nation.name", nation = number);
    let top = r.cy() - 34.0;
    ui.line(Align::Left, x, top + 15.0, theme::NAME, ink(plays), &name);
    let muted = if plays { theme::MUTED } else { theme::DIM };
    ui.line(
        Align::Left,
        x,
        top + 32.0,
        theme::SMALL,
        muted,
        style_name(own),
    );
    let (_, kind, note) = strength_text(place.strength);
    let y = top + 53.0;
    if plays {
        let w = ui.line(Align::Left, x, y, theme::LABEL, theme::GOOD, kind);
        ui.line(Align::Left, x + w + 8.0, y, theme::SMALL, muted, note);
    } else {
        ui.line(Align::Left, x, y, theme::SMALL, muted, t!("setup.out_note"));
    }

    // Reserve room for the portrait and country name before sizing the controls.
    let tile_w = ((r.w - 345.0) / 5.0).clamp(32.0, 46.0);
    let mut right = r.right() - 10.0;
    for (k, strength) in Strength::ALL.into_iter().enumerate().rev() {
        let tile = Rect::new(right - tile_w, top + 6.0, tile_w, HIGH);
        right = tile.x - SPACE;
        let on = plays && strength == place.strength;
        let hit = ui.hit(id(("strength", number, k)), tile, plays);
        let (icon, name, note) = strength_text(strength);
        if plays {
            ui.face(tile, CORNER - 1.0, hit, on);
        } else {
            ui.pill(tile, CORNER - 1.0, theme::WELL);
        }
        let alpha = if plays { 1.0 } else { 0.40 };
        ui.icon_toned(icon, tile.cx(), tile.cy(), 20.0, !plays, alpha);
        ui.hint(tile, format!("{name}\n{note}"));
        if hit.clicked && !on {
            out.push(Action::Change(Change::Strength(own, strength)));
        }
    }
    right -= 6.0;
    ui.fill(Rect::new(right, top + 11.0, 1.0, 20.0), theme::LINE);
    right -= 10.0;
    for (seat, label) in [
        (Seat::Out, t!("seat.out")),
        (Seat::Ai, t!("seat.ai")),
        (Seat::You, t!("seat.you")),
    ] {
        let tile = Rect::new(right - 48.0, top + 6.0, 48.0, HIGH);
        right = tile.x - SPACE;
        let on = seat == place.seat;
        let able = on || input.game.may(own, seat);
        if ui.button(("seat", number, seat), tile, label, able, on) && !on {
            out.push(Action::Change(Change::Seat(own, seat)));
        }
        if !able {
            let why = match input.game.form {
                None if seat == Seat::Out => t!("setup.all_four"),
                _ => t!("setup.sit_elsewhere"),
            };
            ui.hint(tile, why);
        }
    }
}
