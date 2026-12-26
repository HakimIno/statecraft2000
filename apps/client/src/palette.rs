//! Placeholder material table. A missing entry falls back to a visible colour
//! and never removes or reshapes geometry.
use crate::{
    paving::{Garden, Paving},
    scene::VisualKey,
};
use game_core::{commands::Zone, grid::Density};
use simulation::{RESOURCES, Wealth};
use std::collections::HashMap;

pub type Rgba = [f32; 4];

/// The colours of the ground by height, and the metres above the sea at which each
/// of them is whole.
pub const HEIGHTS: [u32; 8] = [
    0x3f7f5c, 0x6f9a55, 0xa5ad58, 0xc9b05c, 0xb98a4a, 0x9a6440, 0x8f7264, 0xd9d4cf,
];
pub const HEIGHT_STEPS: [f32; 8] = [0.0, 10.0, 25.0, 50.0, 90.0, 150.0, 240.0, 380.0];

/// Both for the shader of the ground.
pub fn heights_table() -> String {
    let list = |all: Vec<String>| all.join(", ");
    let tones = HEIGHTS.map(|hex| {
        let [r, g, b, _] = srgb(hex, 1.0);
        format!("vec3({r:.4}, {g:.4}, {b:.4})")
    });
    let steps = HEIGHT_STEPS.map(|m| format!("{m:.1}"));
    format!(
        "const HEIGHT_TONES = array<vec3<f32>, 8>({});\nconst HEIGHT_STEPS = array<f32, 8>({});\n",
        list(tones.to_vec()),
        list(steps.to_vec()),
    )
}

/// Land value map, poorest to best: red through yellow to green.
pub const VALUE_RAMP: [u32; crate::land::VALUE_BANDS as usize] = [
    0xd73027, 0xf46d43, 0xfdae61, 0xfee08b, 0xd9ef8b, 0xa6d96a, 0x66bd63, 0x1a9850,
];

/// What the squares of each zone look like on the map: greens for homes, darker
/// where more families share a lot.
pub const ZONES: [(Zone, u32); 9] = [
    (Zone::Unzoned, 0xffffff),
    (Zone::Residential(Density::Low), 0xa9dd7f),
    (Zone::Residential(Density::Medium), 0x55bd68),
    (Zone::Residential(Density::High), 0x1f8f5b),
    (Zone::Mixed, 0x9a78e0),
    (Zone::Commercial, 0x4f86ea),
    (Zone::Offices, 0x58c6d2),
    (Zone::Industrial, 0xe8b53c),
    (Zone::Park, 0x2f6b39),
];

/// Loud magenta so a missing key is obvious in review captures.
pub const FALLBACK: Rgba = [0.8, 0.0, 0.8, 1.0];

pub fn srgb(hex: u32, alpha: f32) -> Rgba {
    let c = |shift: u32| ((((hex >> shift) & 0xff) as f32) / 255.0).powf(2.2);
    [c(16), c(8), c(0), alpha]
}

/// The colours of the countries on the map, in the order of their numbers.
pub const COUNTRIES: [u32; 4] = [0xe0405f, 0x67b52a, 0xe8841f, 0x9a63e6];

/// What the ground holds, as the map and the interface show it.
pub fn wealth_color(wealth: Wealth) -> u32 {
    let key = |id| RESOURCES.get(id).map(|r| r.key.as_str());
    match wealth {
        Wealth::Forest => 0x3fbf62,
        Wealth::Soil => 0xe2b23c,
        Wealth::FreshWater => 0x45b9ef,
        Wealth::Fish => 0x36d9c4,
        Wealth::Deposit(id) => match key(id) {
            Some("stone") => 0xff86b4,
            Some("iron_ore") => 0xf0683c,
            Some("coal") => 0xb48cf2,
            _ => 0xffd84a,
        },
    }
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

#[derive(Clone)]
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
        for key in [building, distant, plant, VisualKey::Meadow { parts: 0 }] {
            map.insert(key.material(), [1.0; 4]);
        }
        // The shader paints water. The entry only marks it present.
        map.insert(VisualKey::Water, srgb(0x2c5a72, 1.0));
        map.insert(VisualKey::Paving(Paving::default()), srgb(0xc7c5bb, 1.0));
        map.insert(VisualKey::Lawn, srgb(0x6f8f4e, 1.0));
        map.insert(VisualKey::Garden(Garden::default()), srgb(0x64884a, 1.0));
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
        map.insert(VisualKey::Wire { slope: 0 }, srgb(0x1c1e20, 1.0));
        map.insert(VisualKey::ContactShadow, [0.01, 0.018, 0.025, 0.34]);
        map.insert(VisualKey::Selection, srgb(0xf2f2ee, 1.0));
        map.insert(VisualKey::Road, srgb(0x5d5f61, 1.0));
        map.insert(VisualKey::Clinic, srgb(0xf4f4f0, 1.0));
        for (zone, hex) in ZONES {
            for (lit, alpha) in [(false, 0.5), (true, 0.8)] {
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
        for (fits, hex) in [(true, 0x3fd9a0), (false, 0xe5484d)] {
            map.insert(VisualKey::TownSite { fits }, srgb(hex, 0.7));
        }
        map.insert(VisualKey::Razed, srgb(0xe5484d, 0.75));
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
