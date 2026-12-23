//! The look of the interface: black panels that let the blurred city through,
//! white text, ribbons for how things stand, pictures of the real buildings,
//! paper for explanations, and mint green for what is chosen or can be
//! pressed. Nothing is outlined. Every colour and text style lives here.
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

/// The tint of panels over the blurred map.
pub const PANEL: [Color; 2] = [Color(0x0d0d_12b8), Color(0x0707_0ac4)];
/// Fields and lists let into a panel.
pub const WELL: Color = Color(0x0000_0059);
/// What a level has yet to fill.
pub const TRACK: Color = Color(0xffff_ff2b);
/// The pointer on a tile or a row.
pub const HOVER: Color = Color(0xffff_ff24);
/// Lines beside a heading.
pub const LINE: Color = Color(0xffff_ff38);
/// Plain buttons, at rest and under the pointer.
pub const BUTTON: Color = Color::rgb(0x3a3a44);
pub const BUTTON_LIT: Color = Color::rgb(0x4e4e5a);
/// The one accent: levels, and results that are good.
const MINT: Color = Color::rgb(0x80de98);
/// The main button and what is chosen. It is too bright for white, so text
/// and pictograms on it are in [`INK`].
pub const MAIN: [Color; 2] = [Color::rgb(0x88e4a0), Color::rgb(0x76d68f)];
pub const MAIN_LIT: [Color; 2] = [Color::rgb(0xa2efb6), Color::rgb(0x90e5a7)];
pub const LEVEL: Color = MINT;
/// The player's own, costs and what is new.
pub const FIGURES: Color = Color::rgb(0xb8f0c7);
pub const WHITE: Color = Color::rgb(0xffffff);
/// Labels and secondary text.
pub const MUTED: Color = Color::rgb(0xc6c6cc);
/// What cannot be used now.
pub const DIM: Color = Color(0xc6c6_cc80);
/// Over a map out of reach, and what panels cast on it.
pub const BACKDROP: Color = Color(0x0606_0999);
pub const SHADOW: Color = Color(0x0000_0059);
/// Explanations under the pointer.
pub const PAPER: [Color; 2] = [Color::rgb(0xf7f7f7), Color::rgb(0xe4e4e4)];
/// Text on paper and on the main colour.
pub const INK: Color = Color::rgb(0x1e1d2a);
pub const GOOD: Color = MINT;
pub const BAD: Color = Color::rgb(0xff8d85);
pub const CAUTION: Color = Color::rgb(0xffc45c);
/// Ribbons, for text in white.
pub const RIBBON: [Color; 2] = [Color::rgb(0x237c49), Color::rgb(0x1a673b)];
pub const RIBBON_BAD: [Color; 2] = [Color::rgb(0xb93a35), Color::rgb(0x982a28)];
pub const RIBBON_CAUTION: [Color; 2] = [Color::rgb(0x9a5b0c), Color::rgb(0x7f4906)];
/// How far a bar that carries white text is darkened.
const DEEP: f32 = 0.52;
/// The zone tints of the map, brighter on a card.
pub const HOMES: Color = Color::rgb(0xffd057);
pub const SHOPS: Color = Color::rgb(0x86c2ff);
pub const INDUSTRY: Color = Color::rgb(0xd3aeff);

/// The colours the nations go by: on badges, labels and people moving.
const NATIONS: [Color; 4] = [
    Color::rgb(0xc7304f),
    Color::rgb(0x3f7f0c),
    Color::rgb(0xb65400),
    Color::rgb(0x7a45c4),
];

/// What a button, tab or row says, by whether its face is the main colour.
pub fn on_face(main: bool) -> Color {
    if main { INK } else { WHITE }
}

/// A colour as the fill of a bar with white text on it.
pub fn deep(color: Color) -> Color {
    color.mix(Color::rgb(0x0a0a0c), DEEP)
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

/// The game's name on the start screen.
pub const DISPLAY: Style = style(Face::Title, 24.0, -0.01, 1.1);
pub const TITLE: Style = style(Face::Title, 16.0, 0.0, 1.2);
/// Names on the map, and buttons.
pub const NAME: Style = style(Face::Title, 12.5, 0.0, 1.2);
/// Set in capitals.
pub const HEADING: Style = style(Face::Title, 10.5, 0.05, 1.3);
pub const LABEL: Style = style(Face::Strong, 12.0, 0.0, 1.3);
pub const SMALL: Style = style(Face::Strong, 10.5, 0.0, 1.35);
pub const FIGURE: Style = style(Face::Title, 12.5, 0.0, 1.2);
pub const LARGE: Style = style(Face::Title, 21.0, -0.01, 1.1);
pub const BODY: Style = style(Face::Label, 12.5, 0.0, 1.38);

pub fn zone(kind: crate::governor::Kind) -> Color {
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
        for ground in [MAIN, MAIN_LIT, PAPER].concat() {
            let ratio = contrast(INK, ground);
            assert!(ratio >= 7.0, "{ground:?} {ratio}");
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
