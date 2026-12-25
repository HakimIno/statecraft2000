//! The map layers: a tile for each thing that the map can be coloured for, and
//! beside them what the colours mean and what every country has of it.
use super::{
    Action, ShownMap,
    hud::{CARD, EDGE, GAP, PITCH, TILE, TRAY, Tile},
    icons::Icon,
    kit::{Align, CORNER, Rect, Ui, id},
    sheet::{self, MARGIN},
    theme::{self, Color},
};
use crate::{
    atlas::{Country, MapLayer},
    lang::{self, t},
    palette,
};
use game_core::NationId;
use simulation::{RESOURCES, Wealth};

/// A country with its share, and one with what it is known for.
const SHARE: f32 = 20.0;
const HEAD: f32 = 34.0;
const RAMP: f32 = 26.0;

fn key(wealth: Wealth) -> &'static str {
    match wealth {
        Wealth::Deposit(id) => RESOURCES.get(id).map_or("", |r| r.key.as_str()),
        _ => "",
    }
}

pub fn wealth_name(wealth: Wealth) -> &'static str {
    match wealth {
        Wealth::Forest => t!("map.forest"),
        Wealth::Soil => t!("map.soil"),
        Wealth::FreshWater => t!("map.fresh_water"),
        Wealth::Fish => t!("map.fish"),
        mineral => lang::find(&format!("resource.{}", key(mineral))).unwrap_or(key(mineral)),
    }
}

/// Where to look for it.
fn wealth_note(wealth: Wealth) -> &'static str {
    match wealth {
        Wealth::Forest => t!("map.forest_note"),
        Wealth::Soil => t!("map.soil_note"),
        Wealth::FreshWater => t!("map.fresh_water_note"),
        Wealth::Fish => t!("map.fish_note"),
        mineral => lang::find(&format!("resource_note.{}", key(mineral))).unwrap_or(""),
    }
}

fn name(layer: MapLayer) -> &'static str {
    match layer {
        MapLayer::LandValue => t!("map.value"),
        MapLayer::Countries => t!("map.countries"),
        MapLayer::Height => t!("map.height"),
        MapLayer::Wealth(wealth) => wealth_name(wealth),
    }
}

fn note(layer: MapLayer) -> &'static str {
    match layer {
        MapLayer::LandValue => t!("map.value_note"),
        MapLayer::Countries => t!("map.countries_note"),
        MapLayer::Height => t!("map.height_note"),
        MapLayer::Wealth(wealth) => wealth_note(wealth),
    }
}

fn icon(layer: MapLayer) -> Icon {
    match layer {
        MapLayer::LandValue => Icon::Coins,
        MapLayer::Countries => Icon::Flag,
        MapLayer::Height => Icon::Heights,
        MapLayer::Wealth(Wealth::Forest) => Icon::Park,
        MapLayer::Wealth(Wealth::Soil) => Icon::Wheat,
        MapLayer::Wealth(Wealth::FreshWater) => Icon::Drop,
        MapLayer::Wealth(Wealth::Fish) => Icon::Fish,
        MapLayer::Wealth(mineral) => match key(mineral) {
            "stone" => Icon::Rocks,
            "coal" => Icon::Coal,
            _ => Icon::Pick,
        },
    }
}

fn color(layer: MapLayer) -> Color {
    match layer {
        MapLayer::LandValue => theme::LEVEL,
        MapLayer::Countries => theme::WHITE,
        MapLayer::Height => Color::rgb(palette::HEIGHTS[4]),
        MapLayer::Wealth(wealth) => Color::rgb(palette::wealth_color(wealth)),
    }
}

/// The layers of this game, borders first.
fn offered(map: &ShownMap) -> Vec<MapLayer> {
    let value = map.land_value.map(|_| MapLayer::LandValue);
    let nature = map.atlas.wealth().map(MapLayer::Wealth);
    let first = [MapLayer::Countries, MapLayer::Height].into_iter();
    let first = first.chain(value);
    first.chain(nature).collect()
}

/// Where the tray may lie: down to `bottom`, with the card right of `beside` if it
/// ends before `right`.
#[derive(Clone, Copy)]
pub struct Place {
    pub bottom: f32,
    pub beside: f32,
    pub right: f32,
}

/// The tiles, and the card of the layer that shows. Returns the top edge.
pub fn tray(
    ui: &mut Ui,
    map: &ShownMap,
    player: NationId,
    place: Place,
    out: &mut Vec<Action>,
) -> f32 {
    let layers = offered(map);
    let window = ui.window();
    let w = layers.len() as f32 * PITCH + 12.0;
    let area = Rect::new(window.cx() - w / 2.0, place.bottom - TRAY, w, TRAY);
    ui.layer("map tray", area, |ui| {
        ui.panel(area, sheet::CORNER);
        let (style, ink) = (theme::HEADING, theme::MUTED);
        let title = t!("map.open").to_uppercase();
        ui.line(Align::Centre, area.cx(), area.y + 12.0, style, ink, &title);
        let cy = area.bottom() - 6.0 - TILE[1] / 2.0;
        for (i, layer) in layers.into_iter().enumerate() {
            let on = map.layer == Some(layer);
            let tile = Tile {
                icon: icon(layer),
                ink: Some(color(layer)),
                picture: None,
                name: match layer {
                    MapLayer::Wealth(Wealth::FreshWater) => t!("map.water_tile"),
                    layer => name(layer),
                },
                on,
                locked: false,
                zone: None,
                demand: None,
            };
            let cx = area.x + 6.0 + (i as f32 + 0.5) * PITCH;
            if tile.show(ui, id(("layer", layer)), cx, cy).0 {
                // A second click shows the plain land again.
                out.push(Action::SetLayer((!on).then_some(layer)));
            }
            ui.hint(Rect::around(cx, cy, TILE[0], TILE[1]), note(layer));
        }
    });
    let above = area.y - GAP;
    let Some(layer) = map.layer else { return above };
    // Beside the tray where the window is wide enough, or else above it.
    let beside = area.right().max(place.beside) + GAP;
    if beside + CARD <= place.right {
        card(ui, map, layer, player, (beside, window.h - EDGE));
        above
    } else {
        let x = window.cx() - CARD / 2.0;
        card(ui, map, layer, player, (x, above)) - GAP
    }
}

/// What the card says of one country.
struct Row {
    country: Country,
    /// A sentence each for what it has much and little of.
    known: Vec<(Color, String)>,
}

fn list(kinds: &[Wealth]) -> String {
    let names: Vec<&str> = kinds.iter().map(|&w| wealth_name(w)).collect();
    names.join(", ")
}

fn rows(map: &ShownMap) -> Vec<Row> {
    let row = |c: &Country| {
        let mut known = Vec::new();
        // The two that it has the most of say enough.
        let rich = &c.rich[..c.rich.len().min(2)];
        if !rich.is_empty() {
            known.push((theme::GOOD, t!("map.rich", what = list(rich))));
        }
        if !c.lacks.is_empty() {
            known.push((theme::CAUTION, t!("map.lacks", what = list(&c.lacks))));
        }
        Row {
            country: c.clone(),
            known,
        }
    };
    map.atlas.countries().iter().map(row).collect()
}

/// What the colours mean. Draws upward from `bottom` and returns the top edge.
fn card(
    ui: &mut Ui,
    map: &ShownMap,
    layer: MapLayer,
    player: NationId,
    (x, bottom): (f32, f32),
) -> f32 {
    const SPACE: f32 = 8.0;
    const NAME: f32 = 20.0;
    const KNOWN: f32 = 24.0;
    let (body, small) = (theme::BODY, theme::SMALL);
    let wide = CARD - 2.0 * MARGIN;
    let line = |s: theme::Style| s.size * s.leading;
    let said = ui.wrap(body, wide, note(layer)).len() as f32 * line(body);
    let rows = rows(map);
    let known = |ui: &mut Ui, row: &Row| -> f32 {
        let lines = |(_, text): &(Color, String)| ui.wrap(small, wide - KNOWN, text).len();
        row.known.iter().map(lines).sum::<usize>() as f32 * line(small)
    };
    let h = HEAD
        + said
        + SPACE
        + match layer {
            MapLayer::LandValue | MapLayer::Height => RAMP,
            MapLayer::Countries => {
                let rows = rows.iter().map(|r| NAME + known(ui, r) + SPACE);
                rows.sum::<f32>()
            }
            MapLayer::Wealth(_) => RAMP + rows.len() as f32 * SHARE + 4.0,
        };
    let r = Rect::new(x, bottom - h - 2.0, CARD, h + 2.0);
    ui.layer("map card", r, |ui| {
        ui.panel(r, sheet::CORNER);
        let x = r.x + MARGIN;
        let right = r.right() - MARGIN;
        let (left, cy) = (Align::Left, r.y + HEAD / 2.0 + 1.0);
        ui.icon(icon(layer), x + 8.0, cy, 17.0, color(layer));
        ui.line(left, x + 24.0, cy, theme::NAME, theme::WHITE, name(layer));
        let y = r.y + HEAD;
        let ink = theme::MUTED;
        let mut y = ui.paragraph(left, x, y, wide, body, ink, note(layer)) + SPACE;
        if layer != MapLayer::Countries {
            ramp(ui, map, layer, Rect::new(x, y, wide, RAMP - 8.0));
            y += RAMP;
        }
        for (slot, row) in rows.iter().enumerate() {
            let own = row.country.nation;
            let number = own.get().to_string();
            let ink = if own == player {
                theme::FIGURES
            } else {
                theme::WHITE
            };
            match layer {
                MapLayer::LandValue | MapLayer::Height => {}
                MapLayer::Countries => {
                    let cy = y + NAME / 2.0 - 1.0;
                    ui.badge(x + 8.0, cy, 8.0, theme::nation(own), &number);
                    let called = t!("nation.name", nation = own.get());
                    ui.line(left, x + KNOWN, cy, theme::LABEL, ink, &called);
                    let km = format!("{:.1}", row.country.land as f32 / 100.0);
                    let size = t!("map.size", km = km);
                    ui.line(Align::Right, right, cy, small, theme::MUTED, &size);
                    y += NAME;
                    for (ink, text) in &row.known {
                        y = ui.paragraph(left, x + KNOWN, y, wide - KNOWN, small, *ink, text);
                    }
                    y += SPACE;
                }
                MapLayer::Wealth(wealth) => {
                    let share = map.atlas.shares(wealth)[slot];
                    let cy = y + SHARE / 2.0;
                    ui.badge(x + 8.0, cy, 8.0, theme::nation(own), &number);
                    let bar = Rect::new(x + KNOWN, cy - 3.0, wide - KNOWN - 40.0, 6.0);
                    ui.bar(bar, share as f32 / 1e6, color(layer));
                    let text = format!("{}%", (share + 5_000) / 10_000);
                    ui.line(Align::Right, right, cy, theme::FIGURE, ink, &text);
                    y += SHARE;
                }
            }
        }
    });
    r.y
}

/// The steps of a colour with what they mean at both ends.
fn ramp(ui: &mut Ui, map: &ShownMap, layer: MapLayer, r: Rect) {
    const STEPS: u8 = 8;
    let (low, high) = match (layer, map.land_value) {
        (MapLayer::LandValue, Some(rules)) => {
            let (lo, hi) = crate::land::value_range(rules);
            let end = |ppm: u64| format!("{}%", ppm / 10_000);
            (end(lo), end(hi))
        }
        (MapLayer::Height, _) => {
            let end = |n: f32| t!("map.metres", n = n as u32);
            (end(palette::HEIGHT_STEPS[0]), end(palette::HEIGHT_STEPS[7]))
        }
        _ => (t!("map.little").into(), t!("map.much").into()),
    };
    let style = theme::SMALL;
    let side = ui.width(style, &low).max(ui.width(style, &high)) + 8.0;
    let cy = r.cy();
    ui.line(Align::Left, r.x, cy, style, theme::MUTED, &low);
    ui.line(Align::Right, r.right(), cy, style, theme::MUTED, &high);
    let step = (r.w - 2.0 * side) / f32::from(STEPS);
    for i in 0..STEPS {
        let shade = match layer {
            MapLayer::LandValue => {
                let hex = palette::VALUE_RAMP[usize::from(i)];
                Color::rgb(palette::muted(hex))
            }
            MapLayer::Height => Color::rgb(palette::HEIGHTS[usize::from(i)]),
            _ => {
                let much = f32::from(i) / f32::from(STEPS - 1);
                Color::rgb(0x3c4044).mix(color(layer), much)
            }
        };
        let x = r.x + side + f32::from(i) * step;
        ui.fill(Rect::new(x, cy - 4.0, step, 8.0), shade);
    }
}

/// A short legend while the player builds with a layer on the map.
pub fn strip(ui: &mut Ui, map: &ShownMap, bottom: f32) {
    let Some(layer) = map.layer.filter(|&l| l != MapLayer::Countries) else {
        return;
    };
    const RUN: f32 = 190.0;
    let text = name(layer);
    let named = ui.width(theme::LABEL, text) + 24.0;
    let w = named + RUN + 3.0 * MARGIN;
    let r = Rect::new(ui.window().cx() - w / 2.0, bottom - 26.0, w, 26.0);
    ui.panel(r, CORNER);
    let (x, cy) = (r.x + MARGIN, r.cy());
    ui.icon(icon(layer), x + 7.0, cy, 14.0, color(layer));
    ui.line(Align::Left, x + 21.0, cy, theme::LABEL, theme::WHITE, text);
    ramp(ui, map, layer, Rect::new(x + named + MARGIN, r.y, RUN, r.h));
}
