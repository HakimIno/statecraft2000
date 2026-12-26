//! How walls are laid out: bays, storeys, piers and panes. The shader draws them
//! on plain walls, so a tower needs few triangles and stays crisp from afar.
//! What stands out of the wall, such as fins and balconies, is built.

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[repr(u8)]
pub enum Skin {
    /// Glass from floor to floor in thin frames.
    Curtain,
    /// Bands of metal between long windows.
    Ribbon,
    /// Upright blades before dark glass.
    Fins,
    /// Deep windows in stone.
    Stone,
    /// Large frames, two floors high.
    Frame,
    /// Windows of flats in a tiled wall.
    Homes,
    /// Glass doors behind balconies.
    Doors,
    /// Shop windows under a sign.
    Shops,
    /// Tall narrow windows.
    Slots,
    /// Close bars before the glass.
    Louvre,
    /// Wide windows of many panes in brick.
    Loft,
    /// The high glass hall at the foot of a tower.
    Lobby,
    /// Lit boards above each other.
    Signs,
    /// Windows with round heads.
    Arch,
    /// Tall windows that change places from floor to floor.
    Stagger,
    /// Panes and closed panels in the second colour, mixed.
    Mosaic,
    /// Floors of a store behind glass, without boards of their own.
    Display,
}

/// Sizes in metres.
pub struct Layout {
    pub bay: f32,
    pub storey: f32,
    /// Solid wall on each side of a bay.
    pier: f32,
    /// Solid wall below and above the glass.
    sill: f32,
    head: f32,
    bar: f32,
    panes: f32,
    rows: f32,
    /// How far the glass lies behind the wall.
    deep: f32,
    /// The wall below the glass is glass as well.
    glassy: bool,
    /// Lamps behind the glass.
    glow: f32,
}

impl Skin {
    pub const ALL: [Self; 17] = [
        Self::Curtain,
        Self::Ribbon,
        Self::Fins,
        Self::Stone,
        Self::Frame,
        Self::Homes,
        Self::Doors,
        Self::Shops,
        Self::Slots,
        Self::Louvre,
        Self::Loft,
        Self::Lobby,
        Self::Signs,
        Self::Arch,
        Self::Stagger,
        Self::Mosaic,
        Self::Display,
    ];

    /// Its number as the corners of a wall carry it: four bits, then one that tells of
    /// the second colour, then the fifth. `facade` in `boxes.wgsl` reads it.
    pub const fn code(self) -> u8 {
        let n = self as u8;
        n & 15 | (n & 16) << 1
    }

    pub const fn coded(code: u8) -> Self {
        Self::ALL[(code & 15 | code >> 1 & 16) as usize]
    }

    /// Metres from floor to floor.
    pub const fn storey(self) -> f32 {
        match self {
            // Its frames hold two floors each.
            Self::Frame => 4.0,
            _ => self.layout().storey,
        }
    }

    pub const fn layout(self) -> Layout {
        let (sizes, panes, rows, deep, glassy, glow) = match self {
            Self::Curtain => ([3.0, 4.0, 0.0, 0.95, 0.0, 0.07], 2., 1., 0.06, true, 0.0),
            Self::Ribbon => ([3.0, 4.0, 0.0, 1.0, 0.35, 0.06], 2., 1., 0.30, false, 0.0),
            Self::Fins => ([1.5, 4.0, 0.14, 0.8, 0.0, 0.0], 1., 1., 0.35, true, 0.0),
            Self::Stone => ([3.2, 3.9, 0.62, 0.95, 0.35, 0.06], 2., 1., 0.45, false, 0.0),
            Self::Frame => ([6.0, 8.0, 0.42, 0.45, 0.4, 0.08], 4., 2., 0.70, false, 0.0),
            Self::Homes => ([3.2, 3.0, 0.62, 0.62, 0.38, 0.06], 2., 1., 0.20, false, 0.0),
            Self::Doors => ([3.6, 3.0, 0.16, 0.06, 0.42, 0.07], 3., 1., 0.12, false, 0.0),
            Self::Shops => (
                [5.0, 5.0, 0.22, 0.25, 1.15, 0.07],
                3.,
                1.,
                0.45,
                false,
                0.30,
            ),
            Self::Slots => ([2.4, 3.6, 0.72, 0.3, 0.35, 0.05], 1., 1., 0.40, false, 0.0),
            Self::Louvre => ([0.5, 4.0, 0.14, 0.0, 0.40, 0.0], 1., 1., 0.35, false, 0.0),
            Self::Loft => ([4.2, 3.8, 0.55, 0.85, 0.45, 0.06], 3., 2., 0.28, false, 0.0),
            Self::Lobby => ([3.0, 7.0, 0.0, 0.2, 0.5, 0.09], 2., 2., 0.15, false, 0.22),
            Self::Signs => ([1.0, 3.0, 0.03, 0.05, 0.05, 0.0], 1., 1., 0.05, false, 1.0),
            Self::Arch => ([3.6, 3.9, 0.70, 0.55, 0.45, 0.07], 2., 1., 0.50, false, 0.0),
            Self::Stagger => ([3.0, 3.6, 0.78, 0.25, 0.30, 0.05], 1., 1., 0.38, false, 0.0),
            Self::Mosaic => ([1.5, 3.6, 0.05, 0.08, 0.08, 0.0], 1., 1., 0.16, false, 0.0),
            Self::Display => ([4.0, 5.0, 0.0, 0.10, 0.50, 0.06], 2., 1., 0.12, false, 0.30),
        };
        let [bay, storey, pier, sill, head, bar] = sizes;
        Layout {
            bay,
            storey,
            pier,
            sill,
            head,
            bar,
            panes,
            rows,
            deep,
            glassy,
            glow,
        }
    }

    /// How much of a wall is glass, in percent.
    pub fn glass(self) -> u8 {
        let l = self.layout();
        let across = 1.0 - 2.0 * l.pier / l.bay;
        // Before its floors a glass front has dark panes too.
        let solid = if l.glassy { l.head } else { l.sill + l.head };
        (across * (1.0 - solid / l.storey) * 100.0).round() as u8
    }

    /// The table that the shader reads.
    pub fn table() -> String {
        let rows: Vec<String> = Self::ALL
            .iter()
            .map(|s| {
                let l = s.layout();
                let glassy = f32::from(u8::from(l.glassy));
                let all = [
                    l.bay, l.storey, l.pier, l.sill, l.head, l.bar, l.panes, l.rows, l.deep,
                    glassy, l.glow,
                ];
                let all: Vec<String> = all.iter().map(|v| format!("{v:?}")).collect();
                format!("Skin({})", all.join(","))
            })
            .collect();
        format!(
            "struct Skin {{ bay: f32, storey: f32, pier: f32, sill: f32, head: f32, bar: f32, \
             panes: f32, rows: f32, deep: f32, glassy: f32, glow: f32 }};\n\
             const SKINS = array<Skin, {}>({});\n",
            rows.len(),
            rows.join(",\n")
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_skin_has_its_place_and_leaves_room_for_glass() {
        for (i, skin) in Skin::ALL.into_iter().enumerate() {
            assert_eq!(skin as usize, i);
            assert_eq!(Skin::coded(skin.code()), skin);
            assert_eq!(skin.code() & 16, 0, "that bit tells of the second colour");
            let l = skin.layout();
            assert!(
                l.bay - 2.0 * l.pier > 0.2 && l.storey - l.sill - l.head > 1.0,
                "{skin:?}"
            );
            assert!((25..=100).contains(&skin.glass()), "{skin:?}");
            assert!(l.deep > 0.0 && l.panes >= 1.0 && l.rows >= 1.0);
        }
        assert_eq!(Skin::table().matches("Skin(").count(), Skin::ALL.len());
    }
}
