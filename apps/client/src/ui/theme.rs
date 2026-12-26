//! The look of the interface: borderless etched dark obsidian glass surfaces
//! with soft frosted corner sheen and tonal depth over the blurred city,
//! luminous platinum-white primary controls with deep obsidian ink, cool slate
//! secondary text, and restrained semantic accents. Every colour and text style
//! lives here.
use super::text::Face;

/// sRGB with straight alpha, `0xRRGGBBAA`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Color(pub u32);

impl Color {
    pub const CLEAR: Self = Self(0);

    pub const fn rgb(hex: u32) -> Self {
        Self(hex << 8 | 0xff)
    }

    pub fn from_channels([r, g, b]: [u8; 3]) -> Self {
        Self(u32::from_be_bytes([r, g, b, 0xff]))
    }

    /// The same colour with its opacity scaled by `by`.
    pub fn fade(self, by: f32) -> Self {
        let a = (self.0 & 0xff) as f32 * by.clamp(0.0, 1.0);
        Self(self.0 & !0xff | a.round() as u32)
    }

    pub fn mix(self, other: Self, t: f32) -> Self {
        let (a, b) = (self.0.to_be_bytes(), other.0.to_be_bytes());
        let t = t.clamp(0.0, 1.0);
        Self(u32::from_be_bytes(std::array::from_fn(|i| {
            (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * t).round() as u8
        })))
    }
}

/// Top and bottom colours of a fill or a run of text.
impl From<Color> for [Color; 2] {
    fn from(c: Color) -> Self {
        [c, c]
    }
}

/// Smoked obsidian tint of panels over the blurred map or studio canvas.
pub const PANEL: [Color; 2] = [Color(0x1317_20e3), Color(0x090b_10eb)];
/// Borderless elevated dark surfaces inside menus and setup screens.
pub const CARD: [Color; 2] = [Color(0x161a_25d8), Color(0x0f12_1be0)];
/// Fields, meters and inset wells let into a panel.
pub const WELL: Color = Color(0x0709_0eb8);
/// What a level has yet to fill.
pub const TRACK: Color = Color(0xdce6_ff24);
/// The pointer on a tile or a row.
pub const HOVER: Color = Color(0xeef4_ff1f);
/// Subtle hairlines beside a heading or between bar groups.
pub const LINE: Color = Color(0xdce6_ff1c);
/// Plain borderless obsidian buttons, at rest and under the pointer.
pub const BUTTON: Color = Color::rgb(0x1d222e);
pub const BUTTON_LIT: Color = Color::rgb(0x2a3244);
/// Cool emerald accent for progress bars and positive results.
const EMERALD: Color = Color::rgb(0x6ee7b7);
/// The main button and what is chosen: luminous platinum white with deep
/// obsidian [`INK`].
pub const MAIN: [Color; 2] = [Color::rgb(0xf4f7fb), Color::rgb(0xdce2ed)];
pub const MAIN_LIT: [Color; 2] = [Color::rgb(0xffffff), Color::rgb(0xeef3fa)];
pub const LEVEL: Color = EMERALD;
/// Highlighted values, costs and the player's own rows.
pub const FIGURES: Color = Color::rgb(0xb8e3ff);
pub const WHITE: Color = Color::rgb(0xf5f7fb);
/// Labels and secondary text.
pub const MUTED: Color = Color::rgb(0xaab3c2);
/// What cannot be used now.
pub const DIM: Color = Color(0xaab3_c278);
/// Over a map out of reach, and soft ambient elevation shadow.
pub const BACKDROP: Color = Color(0x0405_09cc);
pub const SHADOW: Color = Color(0x0000_009c);
/// Elevated dark obsidian glass card for tooltips under the pointer.
pub const PAPER: [Color; 2] = [Color::rgb(0x151a24), Color::rgb(0x0d1018)];
/// Deep obsidian ink on platinum-white active controls.
pub const INK: Color = Color::rgb(0x0b0d13);
pub const GOOD: Color = EMERALD;
pub const BAD: Color = Color::rgb(0xff8088);
pub const CAUTION: Color = Color::rgb(0xffc95c);
/// Status banners inside panels, carrying crisp white text.
pub const RIBBON: [Color; 2] = [Color::rgb(0x16533e), Color::rgb(0x0f3d2e)];
pub const RIBBON_BAD: [Color; 2] = [Color::rgb(0x882630), Color::rgb(0x681c24)];
pub const RIBBON_CAUTION: [Color; 2] = [Color::rgb(0x824d12), Color::rgb(0x63390b)];
/// How far a bar that carries white text is darkened.
const DEEP: f32 = 0.56;
/// The zones of the map, luminous on obsidian panels.
pub const HOMES: Color = Color::rgb(0x6fdc84);
pub const SHOPS: Color = Color::rgb(0x86c2ff);
pub const INDUSTRY: Color = Color::rgb(0xffd057);

/// The colours the nations go by: on badges, labels and people moving.
const NATIONS: [Color; 4] = [
    Color::rgb(0xc7304f),
    Color::rgb(0x367d18),
    Color::rgb(0xb85508),
    Color::rgb(0x7a45c4),
];

/// What a button, tab or row says, by whether its face is the main colour.
pub fn on_face(main: bool) -> Color {
    if main { INK } else { WHITE }
}

/// A colour as the fill of a bar with white text on it.
pub fn deep(color: Color) -> Color {
    color.mix(Color::rgb(0x080a0f), DEEP)
}

/// Nations count from 1.
pub fn nation(id: game_core::NationId) -> Color {
    NATIONS[(id.get().max(1) as usize - 1) % NATIONS.len()]
}

#[derive(Clone, Copy, Debug)]
pub struct Style {
    pub face: Face,
    /// Points per em.
    pub size: f32,
    /// Extra space after each glyph, in ems.
    pub tracking: f32,
    /// Line height in ems for wrapped text.
    pub leading: f32,
}

const fn style(face: Face, size: f32, tracking: f32, leading: f32) -> Style {
    Style {
        face,
        size,
        tracking,
        leading,
    }
}

/// Large game wordmark on the full-screen start screen.
pub const HERO: Style = style(Face::Title, 76.0, 0.095, 1.06);
pub const MENU: Style = style(Face::Strong, 21.0, 0.0, 1.2);
pub const GOLD: Color = Color::rgb(0xffdc89);
/// Screen titles on menus and setup pages.
pub const DISPLAY: Style = style(Face::Title, 22.0, -0.015, 1.12);
pub const TITLE: Style = style(Face::Title, 16.0, -0.005, 1.2);
/// Names on the map, and buttons.
pub const NAME: Style = style(Face::Title, 12.5, 0.0, 1.2);
/// Set in capitals.
pub const HEADING: Style = style(Face::Title, 10.5, 0.06, 1.3);
pub const LABEL: Style = style(Face::Strong, 12.0, 0.0, 1.3);
pub const SMALL: Style = style(Face::Strong, 10.5, 0.0, 1.35);
pub const FIGURE: Style = style(Face::Title, 12.5, 0.0, 1.2);
pub const LARGE: Style = style(Face::Title, 21.0, -0.01, 1.1);
pub const BODY: Style = style(Face::Label, 12.5, 0.0, 1.38);

pub fn demand(kind: crate::governor::Kind) -> Color {
    use crate::governor::Kind;
    match kind {
        Kind::Homes => HOMES,
        Kind::Shops => SHOPS,
        Kind::Industry => INDUSTRY,
    }
}

pub fn tone(tone: crate::governor::Tone) -> Color {
    use crate::governor::Tone;
    match tone {
        Tone::Building | Tone::Idle => MUTED,
        Tone::Blocked => CAUTION,
    }
}

/// Green for better, red for worse, quiet for no change. Signs say the same.
pub fn trend(change: i128) -> Color {
    match change.signum() {
        1 => GOOD,
        -1 => BAD,
        _ => MUTED,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG relative luminance contrast.
    fn contrast(a: Color, b: Color) -> f32 {
        let luminance = |c: Color| {
            let [r, g, b, _] = c.0.to_be_bytes().map(|v| {
                let v = f32::from(v) / 255.0;
                if v <= 0.04045 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            });
            0.2126 * r + 0.7152 * g + 0.0722 * b
        };
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// Panels over the brightest ground a blurred city shows.
    fn panel() -> [Color; 2] {
        PANEL.map(|tint| {
            let alpha = (tint.0 & 0xff) as f32 / 255.0;
            Color::rgb(0xb0b2a8).mix(Color(tint.0 | 0xff), alpha)
        })
    }

    #[test]
    fn text_colours_stay_readable_on_their_ground() {
        for ground in panel() {
            for c in [
                WHITE, MUTED, FIGURES, GOOD, BAD, CAUTION, HOMES, SHOPS, INDUSTRY,
            ] {
                let ratio = contrast(c, ground);
                assert!(ratio >= 4.5, "{c:?} on {ground:?} {ratio}");
            }
        }
        let grounds = [BUTTON, BUTTON_LIT]
            .into_iter()
            .chain(NATIONS)
            .chain([RIBBON, RIBBON_BAD, RIBBON_CAUTION].concat())
            .chain([LEVEL, BAD, CAUTION, HOMES, SHOPS, INDUSTRY, MUTED].map(deep));
        for ground in grounds {
            let ratio = contrast(WHITE, ground);
            assert!(ratio >= 4.5, "{ground:?} {ratio}");
        }
        for ground in [MAIN, MAIN_LIT].concat() {
            let ratio = contrast(INK, ground);
            assert!(ratio >= 7.0, "{ground:?} {ratio}");
        }
        for ground in PAPER {
            let ratio = contrast(WHITE, ground);
            assert!(ratio >= 7.0, "tooltip {ground:?} {ratio}");
        }
    }

    #[test]
    fn colours_fade_and_mix_by_channel() {
        assert_eq!(Color::rgb(0x102030).fade(0.5).0, 0x1020_3080);
        let mid = Color::rgb(0x000000).mix(Color::rgb(0xffffff), 0.5);
        assert_eq!(mid.0, 0x8080_80ff);
        assert_eq!(Color::from_channels([1, 2, 3]), Color::rgb(0x010203));
    }
}
