//! Pictograms as SVG path data on a 24 × 24 grid, filled even-odd. The text
//! atlas rasterises them at the size they are drawn, so they stay sharp.
use super::pages::Page;
use crate::{
    drafting::Shape,
    sky::{Hold, Weather},
    tools::{Section, Tool},
};
use game_core::commands::{Service, Zone};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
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
    #[cfg(test)]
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

    pub fn path(self) -> &'static str {
        match self {
            Icon::Select => "M6 2.5 L19.5 12 L13.2 13.2 L16.8 20 L13.9 21.5 L10.3 14.7 L6 18.8 Z",
            Icon::Road => {
                "M9 3 H15 L20.5 21 H3.5 Z M11.5 5 H12.5 L12.7 8 H11.3 Z \
                 M11.1 10.5 H12.9 L13.2 14 H10.8 Z M10.6 16.5 H13.4 L13.7 20 H10.3 Z"
            }
            Icon::Bulldozer => {
                "M2 9 H4.6 V20.5 H2 Z M5.6 12.5 H9 V5 H16 L18 11.5 H22 V16 H5.6 Z \
                 M11 7 V11.5 H15.9 L14.5 7 Z \
                 M8.5 17.2 H19.8 A2.1 2.1 0 0 1 19.8 21.4 H8.5 A2.1 2.1 0 0 1 8.5 17.2 Z"
            }
            Icon::Straight => {
                "M7 14.8 L14.8 7 L17 9.2 L9.2 17 Z \
                 M2.5 18.5 A3 3 0 1 1 8.5 18.5 A3 3 0 1 1 2.5 18.5 Z \
                 M15.5 5.5 A3 3 0 1 1 21.5 5.5 A3 3 0 1 1 15.5 5.5 Z"
            }
            Icon::Curve => {
                "M4 15 A11 11 0 0 1 15 4 V7.2 A7.8 7.8 0 0 0 7.2 15 Z \
                 M2.6 18.5 A3 3 0 1 1 8.6 18.5 A3 3 0 1 1 2.6 18.5 Z \
                 M15.5 5.6 A3 3 0 1 1 21.5 5.6 A3 3 0 1 1 15.5 5.6 Z"
            }
            Icon::Chain => {
                "M3 21 V17.8 H6 A4.4 4.4 0 0 0 10.4 13.4 V10.6 A7.6 7.6 0 0 1 18 3 H21 V6.2 H18 \
                 A4.4 4.4 0 0 0 13.6 10.6 V13.4 A7.6 7.6 0 0 1 6 21 Z"
            }
            Icon::Grid => {
                "M3 3 H21 V21 H3 Z M5.8 5.8 V10.6 H10.6 V5.8 Z M13.4 5.8 V10.6 H18.2 V5.8 Z \
                 M5.8 13.4 V18.2 H10.6 V13.4 Z M13.4 13.4 V18.2 H18.2 V13.4 Z"
            }
            Icon::Round => {
                "M3 12 A9 9 0 1 1 21 12 A9 9 0 1 1 3 12 Z \
                 M7 12 A5 5 0 1 0 17 12 A5 5 0 1 0 7 12 Z"
            }
            // A road that rises over another.
            Icon::Over => {
                "M1.5 18.5 C6.5 18.5 7 8.5 12 8.5 C17 8.5 17.5 18.5 22.5 18.5 V15.3 \
                 C19.4 15.3 18.4 5.3 12 5.3 C5.6 5.3 4.6 15.3 1.5 15.3 Z \
                 M10.4 11.5 H13.6 V21 H10.4 Z"
            }
            // Two roads side by side.
            Icon::Twin => "M5 3 H9.4 V21 H5 Z M14.6 3 H19 V21 H14.6 Z",
            Icon::Replace => "M12 2.5 L20.5 11.5 H15.2 V16 H8.8 V11.5 H3.5 Z M5 18 H19 V21 H5 Z",
            Icon::Raise => "M12 7 L19.5 16.5 H4.5 Z",
            Icon::Angle => {
                "M3 21 L14.6 3.2 L16.8 4.6 L7.9 18.4 H21 V21 Z \
                 M12.2 10.2 A12 12 0 0 1 16.6 17 H14.2 A9.6 9.6 0 0 0 10.9 12.2 Z"
            }
            Icon::Ruler => {
                "M2 7.5 H22 V16.5 H2 Z M5 7.5 H6.6 V11 H5 Z M8.2 7.5 H9.8 V13 H8.2 Z \
                 M11.4 7.5 H13 V11 H11.4 Z M14.6 7.5 H16.2 V13 H14.6 Z M17.8 7.5 H19.4 V11 H17.8 Z"
            }
            // Two broken lines that cross.
            Icon::Guides => {
                "M2 10.8 H6.6 V13.2 H2 Z M9.4 10.8 H14.6 V13.2 H9.4 Z M17.4 10.8 H22 V13.2 H17.4 Z \
                 M10.8 2 H13.2 V7.6 H10.8 Z M10.8 16.4 H13.2 V22 H10.8 Z"
            }
            Icon::Homes => "M12 3 L22 11.5 H19 V21 H14 V14.5 H10 V21 H5 V11.5 H2 Z",
            Icon::Shops => {
                "M4 3.5 H20 L22 9.8 A2.5 2.5 0 0 1 17 9.8 A2.5 2.5 0 0 1 12 9.8 \
                 A2.5 2.5 0 0 1 7 9.8 A2.5 2.5 0 0 1 2 9.8 Z M4 13.8 H20 V21 H4 Z \
                 M6 15.6 V19 H11.5 V15.6 Z M14 15.6 V21 H17.8 V15.6 Z"
            }
            Icon::Industry => {
                "M3 21 V10.5 L8.5 14 V10.5 L14 14 L15 3 H18.6 L20 14 L21 21 Z \
                 M5.8 16.2 V18.7 H8.3 V16.2 Z M10.6 16.2 V18.7 H13.1 V16.2 Z \
                 M15.4 16.2 V18.7 H17.9 V16.2 Z"
            }
            // A tall building beside a low one.
            Icon::Mixed => {
                "M3 21 V3 H12 V21 Z M5.2 5.4 V8 H9.8 V5.4 Z M5.2 10 V12.6 H9.8 V10 Z \
                 M5.2 14.6 V17.2 H9.8 V14.6 Z M13.4 21 V11.5 H21 V21 Z M15.4 14 V17 H19 V14 Z"
            }
            // Two trees.
            Icon::Park => {
                "M9 2.5 L15 11 H12.4 L16 16.5 H10.2 V21 H7.8 V16.5 H2 L5.6 11 H3 Z \
                 M17.6 8 L21.6 14 H20 L22.6 18 H18.6 V21 H16.8 V18 H17 L14.6 13 H15.6 L14.8 11.6 Z"
            }
            Icon::Zones => {
                "M3 3 H11 V11 H3 Z M13 3 H21 V11 H13 Z M14.8 4.8 V9.2 H19.2 V4.8 Z \
                 M3 13 H11 V21 H3 Z M4.8 14.8 V19.2 H9.2 V14.8 Z M13 13 H21 V21 H13 Z"
            }
            Icon::Unzone => {
                "M3 3 H8 V5 H5 V8 H3 Z M16 3 H21 V8 H19 V5 H16 Z M3 16 H5 V19 H8 V21 H3 Z \
                 M19 16 H21 V21 H16 V19 H19 Z M8.2 6.8 L12 10.6 L15.8 6.8 L17.2 8.2 L13.4 12 \
                 L17.2 15.8 L15.8 17.2 L12 13.4 L8.2 17.2 L6.8 15.8 L10.6 12 L6.8 8.2 Z"
            }
            Icon::Clinic => "M9 3 H15 V9 H21 V15 H15 V21 H9 V15 H3 V9 H9 Z",
            Icon::Hospital => {
                "M5 21.5 V5.5 H9 V2.5 H15 V5.5 H19 V21.5 H13.6 V17 H10.4 V21.5 Z \
                 M11 7 V9 H9 V11 H11 V13 H13 V11 H15 V9 H13 V7 Z"
            }
            Icon::Layers => {
                "M12 2.5 L22 8 L12 13.5 L2 8 Z M4.3 10.9 L12 15.1 L19.7 10.9 L22 12.2 \
                 L12 17.7 L2 12.2 Z M4.3 15 L12 19.2 L19.7 15 L22 16.3 L12 21.8 L2 16.3 Z"
            }
            Icon::Continent => {
                "M4 7 C6 3.5 11 4 14 3.5 C18.5 3 21.5 6 21 10 C20.6 13 22 16 18.5 18.5 C15 21 12 \
                 19.5 9 20.5 C5 21.5 2.5 18 3 14 C3.3 11.5 2.5 9.5 4 7 Z"
            }
            Icon::Islands => {
                "M3 7 C3.4 3.6 8 2.4 10.4 4.6 C12.4 6.6 10.6 10 7.6 10.4 C4.8 10.8 2.8 9.4 3 7 Z \
                 M14 5.4 C16 3.4 20.4 4 21 6.8 C21.4 9.2 18.6 10.4 16.4 9.8 C14 9.2 12.6 7 14 5.4 Z \
                 M4.4 15 C6 12.8 9.6 13.4 10.2 16 C10.8 18.8 8.4 20.8 6 20.2 C3.6 19.6 3 17 4.4 15 \
                 Z M14 14 C16.6 12.2 20.8 13.4 21 16.6 C21.2 19.8 17.6 21.6 14.8 20.4 C12.2 19.2 \
                 11.8 15.6 14 14 Z"
            }
            Icon::InlandSea => "M14.5 2.8 A9.5 9.5 0 1 1 9.5 2.8 L10.6 7.2 A5 5 0 1 0 13.4 7.2 Z",
            Icon::Peninsulas => {
                "M2 3 H22 V8 C20.5 8.5 20.3 13 19.5 17 C19 20 16.8 20 16.3 17 C15.8 13 15.6 9.5 \
                 14.2 9.5 C12.8 9.5 13 14 12.4 18.5 C12 21.5 9.9 21.5 9.4 18.5 C8.9 14 9 9.5 7.8 \
                 9.5 C6.6 9.5 6.8 12.5 6.2 15.5 C5.7 18 3.9 18 3.4 15.5 C2.9 12.5 3 9 2 8 Z"
            }
            Icon::FourSeas => {
                "M3 6 C3 4 4 3 6 3 H10.4 V8.4 L8.4 10.4 H3 Z M13.6 3 H18 C20 3 21 4 21 6 V10.4 \
                 H15.6 L13.6 8.4 Z M3 13.6 H8.4 L10.4 15.6 V21 H6 C4 21 3 20 3 18 Z M15.6 13.6 H21 \
                 V18 C21 20 20 21 18 21 H13.6 V15.6 Z"
            }
            Icon::Even => "M3 9 H7.5 V21 H3 Z M9.75 9 H14.25 V21 H9.75 Z M16.5 9 H21 V21 H16.5 Z",
            Icon::Uneven => {
                "M3 3 H7.5 V21 H3 Z M9.75 17.5 H14.25 V21 H9.75 Z M16.5 11 H21 V21 H16.5 Z"
            }
            Icon::Few => {
                "M3 17.5 H7.5 V21 H3 Z M9.75 16 H14.25 V21 H9.75 Z M16.5 17.5 H21 V21 H16.5 Z"
            }
            Icon::Many => {
                "M3 4.5 H7.5 V21 H3 Z M9.75 3 H14.25 V21 H9.75 Z M16.5 4.5 H21 V21 H16.5 Z"
            }
            Icon::Flag => {
                "M4 2.5 H6.2 V21.5 H4 Z M7.2 4 C10 2.6 12.6 3.2 14.6 4.2 C16.8 5.2 18.8 5.2 21 4.4 \
                 V13.8 C18.8 14.7 16.6 14.6 14.4 13.6 C12.2 12.6 9.8 12.4 7.2 13.6 Z"
            }
            Icon::Wheat => {
                "M11.2 8 H12.8 V22 H11.2 Z M12 1.8 C13.8 3.6 13.8 6 12 7.6 C10.2 6 10.2 3.6 12 1.8 Z \
                 M13.6 10.6 C13.8 8 15.6 6.4 18.2 6.4 C18.2 9 16.4 10.6 13.6 10.6 Z \
                 M10.4 10.6 C10.2 8 8.4 6.4 5.8 6.4 C5.8 9 7.6 10.6 10.4 10.6 Z \
                 M13.6 15.4 C13.8 12.8 15.6 11.2 18.2 11.2 C18.2 13.8 16.4 15.4 13.6 15.4 Z \
                 M10.4 15.4 C10.2 12.8 8.4 11.2 5.8 11.2 C5.8 13.8 7.6 15.4 10.4 15.4 Z \
                 M13.6 20.2 C13.8 17.6 15.6 16 18.2 16 C18.2 18.6 16.4 20.2 13.6 20.2 Z \
                 M10.4 20.2 C10.2 17.6 8.4 16 5.8 16 C5.8 18.6 7.6 20.2 10.4 20.2 Z"
            }
            Icon::Drop => {
                "M12 2 C15.6 6.8 18.8 10.6 18.8 14.8 A6.8 6.8 0 0 1 5.2 14.8 C5.2 10.6 8.4 6.8 12 2 Z \
                 M7.6 14.8 A4.4 4.4 0 0 0 12 19.2 V17.6 A2.8 2.8 0 0 1 9.2 14.8 Z"
            }
            Icon::Fish => {
                "M2 12 C5 7.6 8.8 5.8 12.4 6 C15.4 6.2 17.4 8 19 10 L22.4 6.6 C21.8 10.2 21.8 13.8 \
                 22.4 17.4 L19 14 C17.4 16 15.4 17.8 12.4 18 C8.8 18.2 5 16.4 2 12 Z \
                 M6.4 10.8 A1.2 1.2 0 1 0 8.8 10.8 A1.2 1.2 0 1 0 6.4 10.8 Z"
            }
            Icon::Heights => {
                "M2 19 L9 6.4 L13 13 L15.4 9.4 L22 19 V21 H2 Z M5.6 18.4 H18.6 L15.4 13.2 L12.9 17 \
                 L9 10.4 Z M7.6 16.6 L9 14 L10.6 16.6 Z"
            }
            Icon::Rocks => {
                "M1.8 20.5 L4.2 13.4 L8.4 11.6 L12 14.6 L13.2 20.5 Z M9.4 10.4 L12.6 4.6 L18 3.6 \
                 L22.2 9.8 L22 20.5 H14.8 L13.4 13.6 Z"
            }
            Icon::Pick => {
                "M3.2 8.4 C7.4 2.8 15 1.6 21.4 4.8 C16.8 4.8 14.6 5.4 13.4 6.6 L15.4 8.6 L13.6 10.4 \
                 L11.4 8.2 C9.2 6.8 6.4 6.8 3.2 8.4 Z M10.4 9.4 L12.6 11.6 L4.6 20.8 L2.6 18.8 Z \
                 M14.6 21 L15.8 16.8 L19.4 15.4 L22.2 18 L22 21 Z"
            }
            Icon::Coal => {
                "M12 3 L15.6 5.4 L16 9.2 L12.2 11 L8.4 9.4 L8.6 5 Z M5.8 11.8 L9.8 12.6 L11.2 16.6 \
                 L9 20.8 L3.6 20.4 L1.8 15.6 Z M14.4 12.4 L18.8 11.6 L22.2 15.6 L20.8 20.4 L14.8 21 \
                 L12.8 16.6 Z"
            }
            Icon::Coins => {
                "M12 3 C17 3 21 4.6 21 6.6 C21 8.6 17 10.2 12 10.2 C7 10.2 3 8.6 3 6.6 \
                 C3 4.6 7 3 12 3 Z M3 9.6 C5 11.5 8.5 12.2 12 12.2 C15.5 12.2 19 11.5 21 9.6 \
                 V12 C21 14 17 15.6 12 15.6 C7 15.6 3 14 3 12 Z M3 15 C5 16.9 8.5 17.6 12 17.6 \
                 C15.5 17.6 19 16.9 21 15 V17.4 C21 19.4 17 21 12 21 C7 21 3 19.4 3 17.4 Z"
            }
            Icon::People => {
                "M12 3 A3.8 3.8 0 1 0 12 10.6 A3.8 3.8 0 1 0 12 3 Z \
                 M5 21 C5 15.4 7.8 12.2 12 12.2 C16.2 12.2 19 15.4 19 21 Z \
                 M4.6 6 A2.5 2.5 0 1 0 4.6 11 A2.5 2.5 0 1 0 4.6 6 Z \
                 M19.4 6 A2.5 2.5 0 1 0 19.4 11 A2.5 2.5 0 1 0 19.4 6 Z \
                 M0.8 19 C0.8 14.8 2.3 12.6 5.4 12.4 C4 14.2 3.3 16.4 3.2 19 Z \
                 M23.2 19 C23.2 14.8 21.7 12.6 18.6 12.4 C20 14.2 20.7 16.4 20.8 19 Z"
            }
            Icon::Pause => "M6 4 H10 V20 H6 Z M14 4 H18 V20 H14 Z",
            Icon::Play => "M7 3.5 L20.5 12 L7 20.5 Z",
            Icon::Menu => "M3 5 H21 V7.2 H3 Z M3 10.9 H21 V13.1 H3 Z M3 16.8 H21 V19 H3 Z",
            Icon::Close => {
                "M5.4 4 L12 10.6 L18.6 4 L20 5.4 L13.4 12 L20 18.6 L18.6 20 L12 13.4 L5.4 20 \
                 L4 18.6 L10.6 12 L4 5.4 Z"
            }
            Icon::Warning => {
                "M12 2.5 L22.5 21 H1.5 Z M10.9 9 L11.3 15 H12.7 L13.1 9 Z \
                 M11 16.6 H13 V18.6 H11 Z"
            }
            Icon::Lock => {
                "M6 10 V7.8 A6 6 0 0 1 18 7.8 V10 H20 V21 H4 V10 Z \
                 M8.4 10 H15.6 V7.8 A3.6 3.6 0 0 0 8.4 7.8 Z"
            }
            Icon::Economy => {
                "M3 20 H21 V22 H3 Z M4.5 12.5 H8 V18.5 H4.5 Z M10.2 8 H13.8 V18.5 H10.2 Z \
                 M16 3 H19.5 V18.5 H16 Z"
            }
            Icon::Works => {
                "M12 2 L21.5 7.4 V9.6 H2.5 V7.4 Z M4.6 11 H7.8 V17.4 H4.6 Z \
                 M10.4 11 H13.6 V17.4 H10.4 Z M16.2 11 H19.4 V17.4 H16.2 Z \
                 M2.5 18.8 H21.5 V21.6 H2.5 Z"
            }
            Icon::Down => "M3.5 7.5 H20.5 L12 17 Z",
            Icon::Rivals => {
                "M9 9 H15 V21 H9 Z M2.5 13 H8 V21 H2.5 Z M16 15.5 H21.5 V21 H16 Z \
                 M12 1.6 L13.5 4.1 L16.3 4.7 L14.4 6.9 L14.6 7.8 H9.4 L9.6 6.9 L7.7 4.7 L10.5 4.1 Z"
            }
            Icon::Records => {
                "M4.5 2.5 H14.5 L19.5 7.5 V21.5 H4.5 Z M13.5 4.6 V8.5 H17.4 Z \
                 M7.5 11 H16.5 V12.6 H7.5 Z M7.5 14.2 H16.5 V15.8 H7.5 Z M7.5 17.4 H13 V19 H7.5 Z"
            }
            Icon::Work => {
                "M8.5 3.8 H15.5 V7 H21.5 V12 H2.5 V7 H8.5 Z M10.4 5.6 V7 H13.6 V5.6 Z \
                 M2.5 13.6 H10.2 V15.6 H13.8 V13.6 H21.5 V20.5 H2.5 Z"
            }
            Icon::Material => {
                "M2.5 13.5 H11.2 V19.8 H2.5 Z M12.8 13.5 H21.5 V19.8 H12.8 Z M7.6 5.6 H16.4 V11.9 H7.6 Z"
            }
            Icon::Check => "M4.2 12.6 L6.8 10 L10.2 13.4 L17.4 6.2 L20 8.8 L10.2 18.6 Z",
            Icon::Clock => {
                "M12 2.5 A9.5 9.5 0 1 0 12 21.5 A9.5 9.5 0 1 0 12 2.5 Z \
                 M12 4.7 A7.3 7.3 0 1 1 12 19.3 A7.3 7.3 0 1 1 12 4.7 Z \
                 M11 7 H13 V11.4 L16.4 13.6 L15.3 15.3 L11 12.6 Z"
            }
            Icon::Dawn => {
                "M2 18.4 H22 V20.4 H2 Z M5.5 16.6 A6.5 6.5 0 0 1 18.5 16.6 Z \
                 M12 2 L15.8 6.2 H13 V8.4 H11 V6.2 H8.2 Z"
            }
            Icon::Sun => {
                "M12 7.2 A4.8 4.8 0 1 0 12 16.8 A4.8 4.8 0 1 0 12 7.2 Z \
                 M11 1.5 H13 V4.8 H11 Z M11 19.2 H13 V22.5 H11 Z \
                 M1.5 11 H4.8 V13 H1.5 Z M19.2 11 H22.5 V13 H19.2 Z \
                 M6.2 7.6 L7.6 6.2 L5.3 3.9 L3.9 5.3 Z M17.8 7.6 L16.4 6.2 L18.7 3.9 L20.1 5.3 Z \
                 M6.2 16.4 L7.6 17.8 L5.3 20.1 L3.9 18.7 Z \
                 M17.8 16.4 L16.4 17.8 L18.7 20.1 L20.1 18.7 Z"
            }
            Icon::Dusk => {
                "M2 18.4 H22 V20.4 H2 Z M5.5 16.6 A6.5 6.5 0 0 1 18.5 16.6 Z \
                 M12 8.4 L8.2 4.2 H11 V2 H13 V4.2 H15.8 Z"
            }
            Icon::Moon => "M14.5 2.8 A9.4 9.4 0 1 0 21.2 14.5 A8.2 8.2 0 0 1 14.5 2.8 Z",
            Icon::Cloud => {
                "M7 19 A5 5 0 0 1 6.4 9.1 A6.4 6.4 0 0 1 18.6 10.3 A4.4 4.4 0 0 1 18 19 Z"
            }
            Icon::Rain => {
                "M7 14.2 A4.4 4.4 0 0 1 6.5 5.5 A5.9 5.9 0 0 1 17.9 6.6 A3.9 3.9 0 0 1 17.6 14.2 Z \
                 M7.8 16.4 H10 L8.4 21.8 H6.2 Z M12.2 16.4 H14.4 L12.8 21.8 H10.6 Z \
                 M16.6 16.4 H18.8 L17.2 21.8 H15 Z"
            }
            Icon::Storm => {
                "M7 14.2 A4.4 4.4 0 0 1 6.5 5.5 A5.9 5.9 0 0 1 17.9 6.6 A3.9 3.9 0 0 1 17.6 14.2 Z \
                 M12.2 15.8 H15.8 L13.8 18.4 H16.4 L10.4 23.4 L11.9 19.8 H9.2 Z"
            }
            Icon::Fog => {
                "M5 4.8 H17 V6.9 H5 Z M3 9 H21 V11.1 H3 Z M6 13.2 H19 V15.3 H6 Z \
                 M3 17.4 H14 V19.5 H3 Z M16 17.4 H21 V19.5 H16 Z"
            }
            Icon::Snow => {
                "M7 14.2 A4.4 4.4 0 0 1 6.5 5.5 A5.9 5.9 0 0 1 17.9 6.6 A3.9 3.9 0 0 1 17.6 14.2 Z \
                 M7.8 16.2 A1.4 1.4 0 1 0 7.8 19 A1.4 1.4 0 1 0 7.8 16.2 Z \
                 M12.2 19 A1.4 1.4 0 1 0 12.2 21.8 A1.4 1.4 0 1 0 12.2 19 Z \
                 M16.6 16.2 A1.4 1.4 0 1 0 16.6 19 A1.4 1.4 0 1 0 16.6 16.2 Z"
            }
        }
    }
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
