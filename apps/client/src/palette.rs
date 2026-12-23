//! Placeholder material table. A missing entry falls back to a visible colour
//! and never removes or reshapes geometry.
use crate::scene::VisualKey;
use game_core::{commands::Zone, grid::Density};
use std::collections::HashMap;

pub type Rgba = [f32; 4];

/// Land value map, poorest to best: red through yellow to green.
pub const VALUE_RAMP: [u32; crate::land::VALUE_BANDS as usize] = [
    0xd73027, 0xf46d43, 0xfdae61, 0xfee08b, 0xd9ef8b, 0xa6d96a, 0x66bd63, 0x1a9850,
];

/// What the lots of each zone look like on the map: greens for homes, darker
/// where more families share a lot.
pub const ZONES: [(Zone, u32); 7] = [
    (Zone::Unzoned, 0xffffff),
    (Zone::Residential(Density::Low), 0x9fe25c),
    (Zone::Residential(Density::Medium), 0x2fbf57),
    (Zone::Residential(Density::High), 0x0b8a4b),
    (Zone::Commercial, 0x3d95f2),
    (Zone::Offices, 0xa45cf0),
    (Zone::Industrial, 0xf2c21f),
];

/// Loud magenta so a missing key is obvious in review captures.
pub const FALLBACK: Rgba = [0.8, 0.0, 0.8, 1.0];

pub fn srgb(hex: u32, alpha: f32) -> Rgba {
    let c = |shift: u32| ((((hex >> shift) & 0xff) as f32) / 255.0).powf(2.2);
    [c(16), c(8), c(0), alpha]
}

/// A map colour softened toward the ground, so an opaque tint stays calm.
pub fn muted(hex: u32) -> u32 {
    let ground = 0x8c917c;
    let mix = |shift: u32| {
        let (a, b) = ((hex >> shift) & 0xff, (ground >> shift) & 0xff);
        ((a * 55 + b * 45) / 100) << shift
    };
    mix(16) | mix(8) | mix(0)
}

pub struct Palette(HashMap<VisualKey, Rgba>);

impl Palette {
    /// No visual assets at all. Everything draws with the fallback colour.
    pub fn empty() -> Self {
        Self(HashMap::new())
    }

    pub fn placeholder() -> Self {
        // Muted territory tints. Unbuildable land is darker and greyer.
        let land = [
            (0x8a9a6a, 0x5f6652),
            (0xa89a74, 0x6e665a),
            (0x7f8e96, 0x5a6066),
            (0xa08482, 0x6a5e5e),
        ];
        let mut map = HashMap::new();
        for (i, (open, closed)) in land.into_iter().enumerate() {
            for (buildable, hex) in [(true, open), (false, closed)] {
                let key = VisualKey::Land {
                    palette: i as u8,
                    buildable,
                };
                map.insert(key, srgb(hex, 1.0));
            }
        }
        for east in [true, false] {
            for up in [true, false] {
                map.insert(VisualKey::Brace { up, east }, srgb(0xbe762e, 1.0));
            }
        }
        // Buildings and plants carry their own colours. The entries only mark them present.
        let building = VisualKey::Building {
            model: crate::models::Model::ALL[0],
            piece: 0,
            floor: 0,
            paint: Default::default(),
        };
        let distant = VisualKey::Distant {
            face: crate::scene::Face::Plain,
            colour: 0,
        };
        let plant = VisualKey::Plant {
            plant: crate::plants::Plant::ALL[0],
            leaf: 0,
            petal: 0,
        };
        for key in [building, distant, plant] {
            map.insert(key.material(), [1.0; 4]);
        }
        // The shader paints water. The entry only marks it present.
        map.insert(VisualKey::Water, srgb(0x2c5a72, 1.0));
        map.insert(VisualKey::Crane, srgb(0xe49f42, 1.0));
        map.insert(VisualKey::Paving, srgb(0xc7c5bb, 1.0));
        map.insert(VisualKey::Lawn, srgb(0x6f8f4e, 1.0));
        map.insert(VisualKey::Limestone, srgb(0xe4e2dc, 1.0));
        map.insert(VisualKey::Lamp, srgb(0xe4e2dc, 1.0));
        map.insert(VisualKey::Steel, srgb(0x485059, 1.0));
        map.insert(VisualKey::Balcony, srgb(0x566775, 1.0));
        map.insert(VisualKey::Foundation, srgb(0x8c8a86, 1.0));
        map.insert(VisualKey::Frame, srgb(0xb4b2ac, 1.0));
        map.insert(VisualKey::Scaffold, srgb(0xd96637, 1.0));
        map.insert(VisualKey::Apartment, srgb(0xd8c8b0, 1.0));
        map.insert(VisualKey::Workplace, srgb(0x9aa7b4, 1.0));
        for (steel, hex) in [(false, 0xc4c0b6), (true, 0xeceff0)] {
            map.insert(VisualKey::Bridge { steel, slope: 0 }, srgb(hex, 1.0));
        }
        map.insert(VisualKey::ContactShadow, [0.01, 0.018, 0.025, 0.34]);
        map.insert(VisualKey::Selection, srgb(0xf2f2ee, 1.0));
        map.insert(VisualKey::Road, srgb(0x5d5f61, 1.0));
        map.insert(VisualKey::Clinic, srgb(0xf4f4f0, 1.0));
        for (zone, hex) in ZONES {
            for (lit, alpha) in [(false, 0.42), (true, 0.78)] {
                // An open lot is an outline, which the shader draws firmer.
                let open = zone == Zone::Unzoned;
                let alpha = if open { alpha * 0.2 } else { alpha };
                map.insert(VisualKey::Lot { zone, lit }, srgb(hex, alpha));
            }
        }
        for (band, hex) in VALUE_RAMP.into_iter().enumerate() {
            map.insert(VisualKey::LandValue(band as u8), srgb(muted(hex), 1.0));
        }
        map.insert(VisualKey::Factory, srgb(0x8f6b5a, 1.0));
        map.insert(VisualKey::Preview, srgb(0xffffff, 0.4));
        map.insert(VisualKey::Marquee, srgb(0xffffff, 0.1));
        for (street, open) in [(false, 0x3fd9a0), (true, 0xffffff)] {
            for (fits, hex) in [(true, open), (false, 0xe5484d)] {
                let alpha = if street { 0.5 } else { 0.7 };
                map.insert(VisualKey::TownSite { street, fits }, srgb(hex, alpha));
            }
        }
        // Vehicles carry their own colours. The entry only marks them present.
        map.insert(VisualKey::Vehicle, srgb(0xd8d6d0, 1.0));
        // So do people.
        map.insert(VisualKey::Walker, srgb(0x8c8070, 1.0));
        Self(map)
    }

    pub fn resolve(&self, key: VisualKey) -> Rgba {
        self.0.get(&key.material()).copied().unwrap_or(FALLBACK)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_keys_fall_back_without_hiding_anything() {
        let empty = Palette::empty();
        let full = Palette::placeholder();
        for key in [
            VisualKey::Apartment,
            VisualKey::Workplace,
            VisualKey::Scaffold,
        ] {
            assert_eq!(empty.resolve(key), FALLBACK);
            assert_ne!(full.resolve(key), FALLBACK);
        }
        let unknown_nation = VisualKey::Land {
            palette: u8::MAX,
            buildable: true,
        };
        assert_eq!(full.resolve(unknown_nation), FALLBACK);
        for key in [VisualKey::Road, VisualKey::Vehicle, VisualKey::Walker] {
            assert_ne!(full.resolve(key), FALLBACK, "{key:?}");
            assert_eq!(empty.resolve(key), FALLBACK);
        }
    }
}
