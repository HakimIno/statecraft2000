//! Placeholder material table. A missing entry falls back to a visible colour
//! and never removes or reshapes geometry.
use crate::{
    roads::{Hop, Shape},
    scene::VisualKey,
};
use std::collections::HashMap;

pub type Rgba = [f32; 4];

/// Land value map, poorest to best: red through yellow to green.
pub const VALUE_RAMP: [u32; crate::land::VALUE_BANDS as usize] = [
    0xd73027, 0xf46d43, 0xfdae61, 0xfee08b, 0xd9ef8b, 0xa6d96a, 0x66bd63, 0x1a9850,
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
        // Buildings carry their own colours. The entries only mark them present.
        let (model, facing) = (crate::models::Model::ALL[0], crate::models::Facing::SOUTH);
        let building = VisualKey::Building {
            model,
            piece: 0,
            floor: 0,
            facing,
            paint: Default::default(),
        };
        let distant = VisualKey::Distant {
            face: crate::scene::Face::Plain,
            colour: 0,
        };
        for key in [building, distant] {
            map.insert(key.material(), [1.0; 4]);
        }
        map.insert(VisualKey::Crane, srgb(0xe49f42, 1.0));
        map.insert(VisualKey::Paving, srgb(0xc7c5bb, 1.0));
        map.insert(VisualKey::Lawn, srgb(0x6f8f4e, 1.0));
        map.insert(VisualKey::Limestone, srgb(0xe4e2dc, 1.0));
        map.insert(VisualKey::Steel, srgb(0x485059, 1.0));
        map.insert(VisualKey::Balcony, srgb(0x566775, 1.0));
        map.insert(VisualKey::Foundation, srgb(0x8c8a86, 1.0));
        map.insert(VisualKey::Frame, srgb(0xb4b2ac, 1.0));
        map.insert(VisualKey::Scaffold, srgb(0xd96637, 1.0));
        map.insert(VisualKey::Apartment, srgb(0xd8c8b0, 1.0));
        map.insert(VisualKey::Workplace, srgb(0x9aa7b4, 1.0));
        map.insert(VisualKey::Palm, srgb(0x5a7837, 1.0));
        map.insert(VisualKey::Tree, srgb(0x50753a, 1.0));
        map.insert(VisualKey::TreeShadow, [0.008, 0.019, 0.022, 0.24]);
        map.insert(VisualKey::ContactShadow, [0.01, 0.018, 0.025, 0.34]);
        map.insert(VisualKey::Selection, srgb(0xf2f2ee, 1.0));
        map.insert(VisualKey::Road(Shape::default()), srgb(0x5d5f61, 1.0));
        map.insert(VisualKey::RoadWorks(Shape::default()), srgb(0xa3815a, 1.0));
        map.insert(VisualKey::Clinic, srgb(0xf4f4f0, 1.0));
        map.insert(VisualKey::Residential, srgb(0xe0b84a, 0.17));
        map.insert(VisualKey::Commercial, srgb(0x4a8fe0, 0.17));
        map.insert(VisualKey::Industrial, srgb(0xa05ad0, 0.17));
        map.insert(VisualKey::NoRoad, srgb(0xd9503f, 0.3));
        for (band, hex) in VALUE_RAMP.into_iter().enumerate() {
            map.insert(VisualKey::LandValue(band as u8), srgb(muted(hex), 1.0));
        }
        map.insert(VisualKey::Factory, srgb(0x8f6b5a, 1.0));
        map.insert(VisualKey::Preview, srgb(0xffffff, 0.4));
        // Vehicles carry their own colours. The entry only marks them present.
        map.insert(VisualKey::Vehicle, srgb(0xd8d6d0, 1.0));
        // Base colours. The shader varies clothing per walker.
        let (hop, spacing) = (Hop::EASTWARD, 0);
        map.insert(VisualKey::Walker { hop, spacing }, srgb(0x8c8070, 1.0));
        map.insert(VisualKey::WalkerHead { hop, spacing }, srgb(0xb08a6a, 1.0));
        Self(map)
    }

    /// Streams and road shapes describe geometry, not material.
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
        let shape = Shape {
            arms: 7,
            slants: 0,
            country: true,
        };
        assert_ne!(full.resolve(VisualKey::Road(shape)), FALLBACK);
        for (hop, spacing) in Hop::pair(3).into_iter().zip([90, 20]) {
            for key in [
                VisualKey::Vehicle,
                VisualKey::Walker { hop, spacing },
                VisualKey::WalkerHead { hop, spacing },
            ] {
                assert_ne!(full.resolve(key), FALLBACK, "{key:?}");
                assert_eq!(empty.resolve(key), FALLBACK);
            }
        }
    }
}
