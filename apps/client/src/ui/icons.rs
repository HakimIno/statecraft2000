//! Colourful tritone bordered vector icons authored as standalone SVGs in
//! `assets/icons/` and baked by `tools/icons/build.py` into one embedded
//! 128 × 128 sprite sheet.
use super::pages::Page;
use crate::{
    drafting::Shape,
    sky::{Hold, Weather},
    tools::{Section, Tool},
};
use game_core::commands::{Service, Zone};

/// Side of one icon in the embedded sprite sheet, in pixels.
pub const SIDE: u32 = 128;
/// Grid of icons in `assets/runtime/icons/icons.png`.
pub const COLS: u32 = 8;
pub const ROWS: u32 = 9;
/// Mip levels from `SIDE` down to 1 × 1.
pub const MIP_LEVELS: u32 = SIDE.ilog2() + 1;

const SHEET_PNG: &[u8] = include_bytes!("../../../../assets/runtime/icons/icons.png");

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
#[repr(u32)]
pub enum Icon {
    Select,
    Road,
    Bulldozer,
    Straight,
    Curve,
    Chain,
    Over,
    Grid,
    Round,
    Replace,
    Twin,
    Raise,
    Angle,
    Ruler,
    Guides,
    Homes,
    Mixed,
    Shops,
    Industry,
    Park,
    Zones,
    Unzone,
    Clinic,
    Hospital,
    Layers,
    Flag,
    Heights,
    Wheat,
    Drop,
    Fish,
    Rocks,
    Pick,
    Coal,
    Coins,
    People,
    Pause,
    Play,
    Menu,
    Close,
    Warning,
    Lock,
    Economy,
    Works,
    Rivals,
    Records,
    Down,
    Work,
    Material,
    Check,
    Clock,
    Dawn,
    Sun,
    Dusk,
    Moon,
    Cloud,
    Rain,
    Storm,
    Fog,
    Snow,
    Continent,
    Islands,
    InlandSea,
    Peninsulas,
    FourSeas,
    Even,
    Uneven,
    Few,
    Many,
}

impl Icon {
    pub const COUNT: u32 = Self::ALL.len() as u32;

    pub const ALL: [Icon; 68] = [
        Icon::Select,
        Icon::Road,
        Icon::Bulldozer,
        Icon::Straight,
        Icon::Curve,
        Icon::Chain,
        Icon::Over,
        Icon::Grid,
        Icon::Round,
        Icon::Replace,
        Icon::Twin,
        Icon::Raise,
        Icon::Angle,
        Icon::Ruler,
        Icon::Guides,
        Icon::Homes,
        Icon::Mixed,
        Icon::Shops,
        Icon::Industry,
        Icon::Park,
        Icon::Zones,
        Icon::Unzone,
        Icon::Clinic,
        Icon::Hospital,
        Icon::Layers,
        Icon::Flag,
        Icon::Heights,
        Icon::Wheat,
        Icon::Drop,
        Icon::Fish,
        Icon::Rocks,
        Icon::Pick,
        Icon::Coal,
        Icon::Coins,
        Icon::People,
        Icon::Pause,
        Icon::Play,
        Icon::Menu,
        Icon::Close,
        Icon::Warning,
        Icon::Lock,
        Icon::Economy,
        Icon::Works,
        Icon::Rivals,
        Icon::Records,
        Icon::Down,
        Icon::Work,
        Icon::Material,
        Icon::Check,
        Icon::Clock,
        Icon::Dawn,
        Icon::Sun,
        Icon::Dusk,
        Icon::Moon,
        Icon::Cloud,
        Icon::Rain,
        Icon::Storm,
        Icon::Fog,
        Icon::Snow,
        Icon::Continent,
        Icon::Islands,
        Icon::InlandSea,
        Icon::Peninsulas,
        Icon::FourSeas,
        Icon::Even,
        Icon::Uneven,
        Icon::Few,
        Icon::Many,
    ];

    /// Layer index in the icon texture array, matching `tools/icons/build.py`.
    pub const fn layer(self) -> u32 {
        self as u32
    }

    /// Stem of the standalone SVG file in `assets/icons/<key>.svg`.
    #[cfg(test)]
    pub const fn key(self) -> &'static str {
        match self {
            Icon::Select => "select",
            Icon::Road => "road",
            Icon::Bulldozer => "bulldozer",
            Icon::Straight => "straight",
            Icon::Curve => "curve",
            Icon::Chain => "chain",
            Icon::Over => "over",
            Icon::Grid => "grid",
            Icon::Round => "round",
            Icon::Replace => "replace",
            Icon::Twin => "twin",
            Icon::Raise => "raise",
            Icon::Angle => "angle",
            Icon::Ruler => "ruler",
            Icon::Guides => "guides",
            Icon::Homes => "homes",
            Icon::Mixed => "mixed",
            Icon::Shops => "shops",
            Icon::Industry => "industry",
            Icon::Park => "park",
            Icon::Zones => "zones",
            Icon::Unzone => "unzone",
            Icon::Clinic => "clinic",
            Icon::Hospital => "hospital",
            Icon::Layers => "layers",
            Icon::Flag => "flag",
            Icon::Heights => "heights",
            Icon::Wheat => "wheat",
            Icon::Drop => "drop",
            Icon::Fish => "fish",
            Icon::Rocks => "rocks",
            Icon::Pick => "pick",
            Icon::Coal => "coal",
            Icon::Coins => "coins",
            Icon::People => "people",
            Icon::Pause => "pause",
            Icon::Play => "play",
            Icon::Menu => "menu",
            Icon::Close => "close",
            Icon::Warning => "warning",
            Icon::Lock => "lock",
            Icon::Economy => "economy",
            Icon::Works => "works",
            Icon::Rivals => "rivals",
            Icon::Records => "records",
            Icon::Down => "down",
            Icon::Work => "work",
            Icon::Material => "material",
            Icon::Check => "check",
            Icon::Clock => "clock",
            Icon::Dawn => "dawn",
            Icon::Sun => "sun",
            Icon::Dusk => "dusk",
            Icon::Moon => "moon",
            Icon::Cloud => "cloud",
            Icon::Rain => "rain",
            Icon::Storm => "storm",
            Icon::Fog => "fog",
            Icon::Snow => "snow",
            Icon::Continent => "continent",
            Icon::Islands => "islands",
            Icon::InlandSea => "inland_sea",
            Icon::Peninsulas => "peninsulas",
            Icon::FourSeas => "four_seas",
            Icon::Even => "even",
            Icon::Uneven => "uneven",
            Icon::Few => "few",
            Icon::Many => "many",
        }
    }
}

/// Decode the embedded sprite sheet into one premultiplied sRGB RGBA buffer per
/// icon layer.
pub fn decode_layers() -> Vec<Vec<u8>> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(SHEET_PNG));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().expect("embedded icon sheet header");
    let info = reader.info();
    let (sheet_w, sheet_h) = (COLS * SIDE, ROWS * SIDE);
    assert_eq!(
        (info.width, info.height, info.color_type),
        (sheet_w, sheet_h, png::ColorType::Rgba),
        "icon sprite sheet must be {sheet_w}x{sheet_h} RGBA"
    );
    let mut raw = vec![0u8; reader.output_buffer_size().expect("icon sheet size")];
    let frame = reader.next_frame(&mut raw).expect("decode icon sheet");
    let raw = &raw[..frame.buffer_size()];
    let side = SIDE as usize;
    let stride = sheet_w as usize * 4;

    Icon::ALL
        .iter()
        .map(|&icon| {
            let idx = icon.layer();
            let col = (idx % COLS) as usize;
            let row = (idx / COLS) as usize;
            let mut layer = vec![0u8; side * side * 4];
            for y in 0..side {
                let src_row = (row * side + y) * stride + col * side * 4;
                let dst_row = y * side * 4;
                for x in 0..side {
                    let s = src_row + x * 4;
                    let d = dst_row + x * 4;
                    let a = u16::from(raw[s + 3]);
                    // Premultiply in sRGB so bilinear filtering and mip downsampling
                    // stay halo-free in the sRGB interface pass.
                    layer[d] = ((u16::from(raw[s]) * a + 127) / 255) as u8;
                    layer[d + 1] = ((u16::from(raw[s + 1]) * a + 127) / 255) as u8;
                    layer[d + 2] = ((u16::from(raw[s + 2]) * a + 127) / 255) as u8;
                    layer[d + 3] = a as u8;
                }
            }
            layer
        })
        .collect()
}

/// Box-filter one premultiplied RGBA mip level down to half size.
pub fn downsample(src: &[u8], side: u32) -> Vec<u8> {
    let next = (side / 2).max(1) as usize;
    let s = side as usize;
    let mut out = vec![0u8; next * next * 4];
    for y in 0..next {
        for x in 0..next {
            let p00 = ((y * 2) * s + x * 2) * 4;
            let p10 = ((y * 2) * s + x * 2 + 1) * 4;
            let p01 = ((y * 2 + 1) * s + x * 2) * 4;
            let p11 = ((y * 2 + 1) * s + x * 2 + 1) * 4;
            let dst = (y * next + x) * 4;
            for c in 0..4 {
                let sum = u16::from(src[p00 + c])
                    + u16::from(src[p10 + c])
                    + u16::from(src[p01 + c])
                    + u16::from(src[p11 + c]);
                out[dst + c] = ((sum + 2) / 4) as u8;
            }
        }
    }
    out
}

impl From<Hold> for Icon {
    fn from(hold: Hold) -> Self {
        match hold {
            Hold::Dawn => Icon::Dawn,
            Hold::Day => Icon::Sun,
            Hold::Dusk => Icon::Dusk,
            Hold::Night => Icon::Moon,
        }
    }
}

impl From<Weather> for Icon {
    fn from(weather: Weather) -> Self {
        match weather {
            Weather::Clear => Icon::Sun,
            Weather::Cloudy => Icon::Cloud,
            Weather::Rain => Icon::Rain,
            Weather::Storm => Icon::Storm,
            Weather::Fog => Icon::Fog,
            Weather::Snow => Icon::Snow,
        }
    }
}

impl From<Tool> for Icon {
    fn from(tool: Tool) -> Self {
        match tool {
            Tool::Road(_) => Icon::Road,
            Tool::Bulldoze => Icon::Bulldozer,
            Tool::Zone(Zone::Residential(_)) => Icon::Homes,
            Tool::Zone(Zone::Mixed) => Icon::Mixed,
            Tool::Zone(Zone::Park) => Icon::Park,
            Tool::Zone(Zone::Commercial) => Icon::Shops,
            Tool::Zone(Zone::Offices) => Icon::Work,
            Tool::Zone(Zone::Industrial) => Icon::Industry,
            Tool::Zone(Zone::Unzoned) => Icon::Unzone,
            Tool::Store(_) => Icon::Shops,
            Tool::Service(Service::Clinic) => Icon::Clinic,
            Tool::Service(Service::Hospital) => Icon::Hospital,
        }
    }
}

impl From<Shape> for Icon {
    fn from(shape: Shape) -> Self {
        match shape {
            Shape::Straight => Icon::Straight,
            Shape::Curve => Icon::Curve,
            Shape::Chain => Icon::Chain,
            Shape::Over => Icon::Over,
            Shape::Grid => Icon::Grid,
            Shape::Round => Icon::Round,
            Shape::Replace => Icon::Replace,
        }
    }
}

impl From<Section> for Icon {
    fn from(section: Section) -> Self {
        match section {
            Section::Roads => Icon::Road,
            Section::Zones => Icon::Zones,
            Section::Stores => Icon::Shops,
            Section::Services => Icon::Clinic,
        }
    }
}

impl From<Page> for Icon {
    fn from(page: Page) -> Self {
        match page {
            Page::Treasury => Icon::Coins,
            Page::Housing => Icon::Homes,
            Page::Economy => Icon::Economy,
            Page::People => Icon::People,
            Page::Works => Icon::Works,
            Page::Rivals => Icon::Rivals,
            Page::Records => Icon::Records,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn every_icon_has_its_layer_visible_pixels_and_svg_source() {
        let layers = decode_layers();
        assert_eq!(layers.len(), Icon::ALL.len());
        let svg_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/icons");
        for (i, icon) in Icon::ALL.into_iter().enumerate() {
            assert_eq!(icon.layer(), i as u32);
            let pixels = &layers[i];
            assert_eq!(pixels.len(), (SIDE * SIDE * 4) as usize);
            let opaque = pixels
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[3] > 200)
                .count();
            assert!(
                opaque > 1_500,
                "{icon:?} has too few opaque pixels: {opaque}"
            );
            // Premultiplied invariant: no channel may exceed alpha.
            assert!(
                pixels
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .all(|p| p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3]),
                "{icon:?} has non-premultiplied texel"
            );
            let svg = svg_dir.join(format!("{}.svg", icon.key()));
            let text = std::fs::read_to_string(&svg)
                .unwrap_or_else(|e| panic!("missing {}: {e}", svg.display()));
            assert!(text.starts_with("<svg ") && text.contains("viewBox=\"0 0 128 128\""));
        }
        let mip1 = downsample(&layers[0], SIDE);
        assert_eq!(mip1.len(), ((SIDE / 2) * (SIDE / 2) * 4) as usize);
    }
}
