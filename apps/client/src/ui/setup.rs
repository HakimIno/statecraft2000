//! The page on which the player sets up a new game: who plays, on what map, and
//! what each country gains and gives up.
use super::{
    Action, SetupInput,
    icons::Icon,
    kit::{Align, CORNER, Rect, Ui, id},
    layerbar::wealth_name,
    sheet::{Column, Head, MARGIN},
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

const SIZE: [f32; 2] = [912.0, 546.0];
/// The map, a square on the left.
const MAP: f32 = 308.0;
const BETWEEN: f32 = 16.0;
const ROW: f32 = 71.0;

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
    let r = Rect::around(window.cx(), window.cy(), SIZE[0], SIZE[1]);
    ui.layer("setup", r, |ui| {
        let head = Head {
            icon: Some(Icon::Flag),
            title: t!("setup.title"),
            note: t!("setup.note"),
            close: Some(("leave setup", t!("setup.leave"))),
            ..Head::default()
        };
        if head.show(ui, r) {
            out.push(Action::Leave);
        }
        let y = r.y + head.height();
        let mut left = Column {
            ui,
            x: r.x + MARGIN,
            w: MAP,
            y,
        };
        map(&mut left, input);
        number(&mut left, input, &mut out);
        own_land(&mut left, input);
        let button = Rect::new(left.x, r.bottom() - MARGIN - 34.0, MAP, 34.0);
        let label = match input.progress {
            Some(done) if input.eager => t!("setup.waiting", done = done),
            _ => t!("setup.start").into(),
        };
        let able = !input.failed && !input.eager;
        if ui.button("start", button, &label, able, true) {
            out.push(Action::NewGame);
        }
        let x = r.x + MARGIN + MAP + BETWEEN;
        let mut right = Column {
            ui,
            x,
            w: r.right() - MARGIN - x,
            y: y - 9.0,
        };
        kinds(&mut right, input, &mut out);
        right.heading(t!("setup.countries"));
        for place in &input.game.places {
            country(&mut right, input, *place, &mut out);
        }
    });
    out
}

/// The map from above with a mark where each country may begin. While another one
/// is made, the last one fades and a bar fills.
fn map(c: &mut Column, input: &SetupInput) {
    let all = Rect::new(c.x, c.y, MAP, MAP);
    c.ui.pill(all, 4.0, theme::WELL);
    if let Some(facts) = input.facts {
        let half = MAP / 2.0;
        for part in 0..4_u8 {
            let (x, z) = (f32::from(part % 2) * half, f32::from(part / 2) * half);
            let quarter = Rect::new(all.x + x, all.y + z, half, half);
            c.ui.picture(Picture::Map(part), quarter, false);
        }
        for f in facts {
            let [x, z] = [all.x + f.at[0] * MAP, all.y + f.at[1] * MAP];
            let number = f.id.get().to_string();
            c.ui.badge(x, z, 9.0, theme::nation(f.id), &number);
        }
    }
    if let Some(done) = input.progress {
        c.ui.pill(all, 4.0, theme::BACKDROP);
        let cy = all.cy();
        let text = t!("setup.making", done = done);
        let (style, white) = (theme::NAME, theme::WHITE);
        c.ui.line(Align::Centre, all.cx(), cy - 11.0, style, white, &text);
        let bar = Rect::around(all.cx(), cy + 8.0, MAP * 0.6, 6.0);
        c.ui.bar(bar, done as f32 / 100.0, theme::LEVEL);
        c.ui.keep_moving();
    } else if input.failed {
        c.ui.pill(all, 4.0, theme::BACKDROP);
        let y = all.cy() - 18.0;
        let (style, wide) = (theme::BODY, MAP - 40.0);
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
    c.gap(MAP + 8.0);
}

/// The number of the map: the same number and wishes give the same map.
fn number(c: &mut Column, input: &SetupInput, out: &mut Vec<Action>) {
    const HIGH: f32 = 24.0;
    let cy = c.y + HIGH / 2.0;
    let label = t!("setup.number");
    let w =
        c.ui.line(Align::Left, c.x, cy, theme::LABEL, theme::MUTED, label);
    let other = Rect::new(c.right() - 104.0, c.y, 104.0, HIGH);
    let field = Rect::new(other.x - 6.0 - 76.0, c.y, 76.0, HIGH);
    c.ui.hint(Rect::new(c.x, c.y, w, HIGH), t!("setup.number_note"));
    let mut seed = input.game.seed;
    c.ui.field("seed", field, &mut seed, (0, LAST_SEED), false);
    if seed != input.game.seed {
        out.push(Action::Change(Change::Seed(seed)));
    }
    if c.ui
        .button("another map", other, t!("setup.another"), true, false)
    {
        out.push(Action::AnotherMap);
    }
    c.gap(HIGH + 8.0);
}

/// What the player's country has on the map that shows.
fn own_land(c: &mut Column, input: &SetupInput) {
    let own = input.game.player();
    let facts = input.facts.filter(|_| input.progress.is_none());
    let Some(own) = facts.and_then(|f| f.iter().find(|f| f.id == own)) else {
        return;
    };
    let Facts { land, .. } = *own;
    let km = format!("{}.{}", land / 100, land % 100 / 10);
    c.row(t!("setup.own_land"), t!("map.size", km = km));
    let list = |kinds: &[Wealth]| -> String {
        let names: Vec<&str> = kinds.iter().map(|&w| wealth_name(w)).collect();
        names.join(", ")
    };
    if !own.rich.is_empty() {
        c.note(theme::GOOD, &t!("map.rich", what = list(&own.rich)));
    }
    if !own.lacks.is_empty() {
        c.note(theme::CAUTION, &t!("map.lacks", what = list(&own.lacks)));
    }
}

/// The kind of map and what it holds, each with what the choice means.
fn kinds(c: &mut Column, input: &SetupInput, out: &mut Vec<Action>) {
    let game = input.game;
    c.heading(t!("setup.form"));
    let forms = Form::ALL.map(Some).into_iter().chain([None]);
    let tiles: Vec<_> = forms.map(|f| (f, form_text(f))).collect();
    let tiles: Vec<_> = tiles
        .iter()
        .map(|&(f, (i, name, _))| (i, name, f))
        .collect();
    // Tiles are told apart by their place, as kinds of map have no order.
    let at = |form| tiles.iter().position(|t| t.2 == form).unwrap_or(0);
    let numbered: Vec<_> = (tiles.iter().enumerate())
        .map(|(k, t)| (t.0, t.1, k))
        .collect();
    if let Some(k) = c.choice("form", &numbered, at(game.form), numbered.len()) {
        out.push(Action::Change(Change::Form(tiles[k].2)));
    }
    c.remark(form_text(game.form).2);
    c.heading(t!("setup.riches"));
    let numbered: Vec<_> = (Riches::CHOICES.into_iter().enumerate())
        .map(|(k, r)| (riches_text(r).0, riches_text(r).1, k))
        .collect();
    let at = Riches::CHOICES.iter().position(|&r| r == game.riches);
    if let Some(k) = c.choice("riches", &numbered, at.unwrap_or(0), numbered.len()) {
        out.push(Action::Change(Change::Riches(Riches::CHOICES[k])));
    }
    c.remark(riches_text(game.riches).2);
}

/// One country: its look, who governs it and what it is good at.
fn country(c: &mut Column, input: &SetupInput, place: Place, out: &mut Vec<Action>) {
    const SEAT: f32 = 46.0;
    const TILE: [f32; 2] = [40.0, 26.0];
    const SPACE: f32 = 4.0;
    let Place { id: own, seat, .. } = place;
    let (number, plays) = (own.get(), seat != Seat::Out);
    let r = Rect::new(c.x, c.y, c.w, ROW - 6.0);
    c.gap(ROW);
    let ui = &mut *c.ui;
    ui.pill(r, CORNER, theme::WELL);
    let ink = |on: bool| if on { theme::WHITE } else { theme::DIM };
    let hall = Country::of(own).style().hall;
    ui.picture(
        Picture::Building(hall),
        Rect::new(r.x + 3.0, r.y + 3.0, 59.0, 59.0),
        !plays,
    );
    ui.badge(
        r.x + 12.0,
        r.y + 12.0,
        8.5,
        theme::nation(own),
        &number.to_string(),
    );
    let x = r.x + 68.0;
    let name = t!("nation.name", nation = number);
    ui.line(Align::Left, x, r.y + 15.0, theme::NAME, ink(plays), &name);
    let muted = if plays { theme::MUTED } else { theme::DIM };
    ui.line(
        Align::Left,
        x,
        r.y + 30.0,
        theme::SMALL,
        muted,
        style_name(own),
    );
    // What it gains and gives up, on a line of its own.
    let (_, kind, note) = strength_text(place.strength);
    let y = r.y + 50.0;
    if plays {
        let w = ui.line(Align::Left, x, y, theme::LABEL, theme::GOOD, kind);
        ui.line(Align::Left, x + w + 8.0, y, theme::SMALL, muted, note);
    } else {
        ui.line(Align::Left, x, y, theme::SMALL, muted, t!("setup.out_note"));
    }
    let mut right = r.right() - 7.0;
    for (k, strength) in Strength::ALL.into_iter().enumerate().rev() {
        let tile = Rect::new(right - TILE[0], r.y + 7.0, TILE[0], TILE[1]);
        right = tile.x - SPACE;
        let on = plays && strength == place.strength;
        let hit = ui.hit(id(("strength", number, k)), tile, plays);
        let (icon, name, note) = strength_text(strength);
        if plays {
            ui.face(tile, 6.0, hit, on);
        } else {
            ui.pill(tile, 6.0, theme::WELL);
        }
        let ink = if plays {
            theme::on_face(on)
        } else {
            theme::DIM
        };
        ui.icon(icon, tile.cx(), tile.cy(), 16.0, ink);
        ui.hint(tile, format!("{name}\n{note}"));
        if hit.clicked && !on {
            out.push(Action::Change(Change::Strength(own, strength)));
        }
    }
    right -= 8.0;
    for (seat, label) in [
        (Seat::Out, t!("seat.out")),
        (Seat::Ai, t!("seat.ai")),
        (Seat::You, t!("seat.you")),
    ] {
        let tile = Rect::new(right - SEAT, r.y + 7.0, SEAT, TILE[1]);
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
