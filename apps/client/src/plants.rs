//! Models of plants made by our own [Blender scripts](../../../tools/plants):
//! trees, shrubs, beds of flowers and pots. Each GLB holds one plant three
//! times: in detail, with fewer twigs, and as a plain shape for the distance.
//! Materials name what a surface is and the picture of its leaves.
//! [Flora](crate::flora) says what grows where, and in which colours.
use crate::{material_maps::MATERIALS, models::ModelVertex, vehicles::find};
use std::{ops::Range, sync::LazyLock};

/// List every plant once: its key and its file.
macro_rules! designs {
    ($($(#[$note:meta])* $plant:ident $file:literal,)*) => {
        /// Visual key of a plant. Presentation only.
        #[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, PartialOrd, Ord)]
        pub enum Plant {
            $($(#[$note])* $plant,)*
        }

        impl Plant {
            pub const ALL: [Plant; [$($file),*].len()] = [$(Self::$plant),*];

            /// What its file and the marks of building models call it.
            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$plant => $file,)*
                }
            }

            fn file(self) -> &'static [u8] {
                match self {
                    $(Self::$plant => include_bytes!(concat!(
                        "../../../assets/runtime/plants/",
                        $file,
                        ".glb"
                    )),)*
                }
            }
        }
    };
}

designs! {
    Camphor "camphor",
    Plane "plane",
    Ginkgo "ginkgo",
    Cherry "cherry",
    Maple "maple",
    Zelkova "zelkova",
    Willow "willow",
    Pine "pine",
    Cedar "cedar",
    Bamboo "bamboo",
    Raintree "raintree",
    Magnolia "magnolia",
    Poplar "poplar",
    Coconut "coconut",
    RoyalPalm "royalpalm",
    Bush "bush",
    /// Clipped into a ball.
    Boxwood "boxwood",
    Azalea "azalea",
    Hydrangea "hydrangea",
    SilverGrass "silvergrass",
    Strelitzia "strelitzia",
    Fern "fern",
    /// Hangs over an edge, toward its front.
    Bougainvillea "bougainvillea",
    /// A clipped piece to set in a row.
    Hedge "hedge",
    /// A clipped bed, more than twice as long as it is deep.
    Hedgerow "hedgerow",
    /// Shrubs and flowers that lean into each other, in a bed of the same shape.
    Border "border",
    Tulips "tulips",
    Lavender "lavender",
    Daisies "daisies",
    Cabbage "cabbage",
    GeraniumPot "geranium_pot",
    KumquatPot "kumquat_pot",
    BonsaiPot "bonsai_pot",
    BoxwoodPot "boxwood_pot",
    SnakePot "snake_pot",
    HydrangeaPot "hydrangea_pot",
    ArecaPot "areca_pot",
    /// Stones, which stand where plants do and are drawn with them.
    Boulder "boulder",
    Slab "slab",
    Stones "stones",
    /// A pillar in the sea.
    Stack "stack",
    /// Undergrowth: shrubs and young trees that have grown into each other.
    Thicket "thicket",
}

impl Plant {
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.name() == name)
    }

    /// A tree or a palm, and not one of the smaller plants.
    pub fn is_tree(self) -> bool {
        self <= Self::RoyalPalm
    }

    /// One long bare trunk with its leaves on top.
    pub fn is_palm(self) -> bool {
        matches!(self, Self::Coconut | Self::RoyalPalm)
    }

    #[cfg(test)]
    pub fn is_rock(self) -> bool {
        (Self::Boulder..=Self::Stack).contains(&self)
    }

    /// How its leaves turn in autumn before they fall, as `AUTUMN` in
    /// `boxes.wgsl` lists it: golden, red, rusty, or as those that blossom in
    /// spring do. Zero for a plant that keeps its leaves.
    pub fn autumn(self) -> u8 {
        use Plant::*;
        match self {
            Ginkgo | Poplar | Willow => 1,
            Maple => 2,
            Plane | Zelkova => 3,
            Cherry | Magnolia => 4,
            _ => 0,
        }
    }
}

/// How much there is to see of a plant: in detail, with fewer twigs, and plain.
pub const LEVELS: usize = 3;

/// What a corner belongs to, by the first word of its material. Matches
/// `boxes.wgsl`.
const PARTS: [&str; 5] = ["bark", "crown", "leaf", "pot", "rock"];
const CROWN: u8 = 1;
const LEAF: u8 = 2;
const ROCK: u8 = 4;

#[derive(Clone, Debug)]
pub struct Shape {
    /// How it was modelled, in metres.
    pub radius: f32,
    pub height: f32,
    pub base: i32,
    pub levels: [Range<u32>; LEVELS],
    /// Where the leaves of each level start, which a picture cuts to shape.
    /// What comes before them is solid.
    leaves: [u32; LEVELS],
}

impl Shape {
    /// The solid part of a level, and its leaves. Either may be empty.
    pub fn parts(&self, level: usize) -> [Range<u32>; 2] {
        let Range { start, end } = self.levels[level];
        [start..self.leaves[level], self.leaves[level]..end]
    }
}

/// Every plant around zero, from -1 to 1 along the ground and from 0 to 1
/// above it. The two first bytes of a corner's finish are the layer of its
/// picture and its part. In place of a colour, leaves carry how bright they are
/// and how warm.
#[derive(Debug, Default)]
pub struct Plants {
    pub vertices: Vec<ModelVertex>,
    pub indices: Vec<u16>,
    shapes: Vec<Shape>,
}

impl Plants {
    pub fn load() -> Result<Self, String> {
        let mut plants = Self::default();
        for p in Plant::ALL {
            let shape = plants.read(p.file()).map_err(|e| format!("{p:?}: {e}"))?;
            plants.shapes.push(shape);
        }
        Ok(plants)
    }

    /// Nothing to see, so the land never depends on a file.
    fn bare() -> Self {
        let shape = Shape {
            radius: 0.4,
            height: 1.0,
            base: 0,
            levels: [0..0, 0..0, 0..0],
            leaves: [0; LEVELS],
        };
        Self {
            shapes: vec![shape; Plant::ALL.len()],
            ..Self::default()
        }
    }

    pub fn shape(&self, plant: Plant) -> &Shape {
        &self.shapes[plant as usize]
    }

    fn read(&mut self, bytes: &[u8]) -> Result<Shape, String> {
        let gltf = gltf::Gltf::from_slice(bytes).map_err(|e| e.to_string())?;
        let blob = gltf.blob.as_deref().ok_or("no binary chunk")?;
        let base = self.vertices.len();
        let mut levels = [0..0, 0..0, 0..0];
        let mut leaves = [0; LEVELS];
        for (i, name) in ["near", "mid", "far"].into_iter().enumerate() {
            let node = find(&gltf, name)?;
            let first = self.indices.len() as u32;
            for cut in [false, true] {
                leaves[i] = self.indices.len() as u32;
                let is_leaf = |p: &gltf::Primitive| {
                    p.material().name().is_some_and(|n| n.starts_with("leaf"))
                };
                for primitive in node.primitives().filter(|p| is_leaf(p) == cut) {
                    self.add(&primitive, blob, base)?;
                }
            }
            levels[i] = first..self.indices.len() as u32;
        }
        // All levels share one scale, or a plant would jump between them.
        let own = &mut self.vertices[base..];
        let far = |a: usize| own.iter().map(|v| v.position[a].abs()).fold(0.0, f32::max);
        let (radius, height) = (far(0).max(far(2)), far(1));
        if radius <= 0.0 || height <= 0.0 {
            return Err("it is flat".into());
        }
        for v in own {
            let [x, y, z] = v.position;
            v.position = [x / radius, y / height, z / radius];
        }
        Ok(Shape {
            radius,
            height,
            base: base as i32,
            levels,
            leaves,
        })
    }

    fn add(&mut self, primitive: &gltf::Primitive, blob: &[u8], base: usize) -> Result<(), String> {
        if primitive.mode() != gltf::mesh::Mode::Triangles {
            return Err("non-triangle primitive".into());
        }
        let name = primitive.material().name().unwrap_or_default().to_owned();
        // Only solid parts do without a picture.
        let (part, picture) = match name.split_once(' ') {
            Some(both) => both,
            None if ["bark", "pot", "rock"].contains(&&*name) => (&*name, "smooth"),
            None => return Err(format!("no picture of {name:?}")),
        };
        let place = |all: &[&str], wanted: &str| all.iter().position(|m| *m == wanted);
        let part = place(&PARTS, part).ok_or_else(|| format!("unknown material {name:?}"))? as u8;
        let layer = place(&MATERIALS, picture).ok_or_else(|| format!("no picture of {name:?}"))?;
        // Shares stay linear. Colours keep more dark steps.
        let gamma = if matches!(part, CROWN | LEAF | ROCK) {
            1.0
        } else {
            1.0 / 2.2
        };
        let reader = primitive.reader(|buffer| match buffer.source() {
            gltf::buffer::Source::Bin => Some(blob),
            gltf::buffer::Source::Uri(_) => None,
        });
        let positions = reader.read_positions().ok_or("missing positions")?;
        let normals = reader.read_normals().ok_or("missing normals")?;
        let uvs = reader.read_tex_coords(0).ok_or("missing UVs")?.into_f32();
        let colors = reader.read_colors(0).ok_or("missing colours")?;
        let start = self.vertices.len();
        let byte = |v: f32| (v.clamp(0., 1.) * 255.).round() as u8;
        let corners = positions.zip(normals).zip(uvs).zip(colors.into_rgba_f32());
        self.vertices
            .extend(corners.map(|(((position, normal), uv), [r, g, b, open])| {
                let [r, g, b] = [r, g, b].map(|v| byte(v.powf(gamma)));
                let [x, y, z] = normal.map(|v| (v * 127.).round() as i8);
                ModelVertex {
                    position,
                    normal: [x, y, z, 0],
                    color: [r, g, b, byte(open)],
                    uv,
                    finish: [layer as u8, part, 0, 0],
                }
            }));
        for i in reader.read_indices().ok_or("missing indices")?.into_u32() {
            let index = start + i as usize;
            if index >= self.vertices.len() {
                return Err("index out of range".into());
            }
            let index = u16::try_from(index - base).map_err(|_| "over 65,536 vertices")?;
            self.indices.push(index);
        }
        Ok(())
    }
}

/// Parsed once from the embedded files.
pub static PLANTS: LazyLock<Plants> = LazyLock::new(|| {
    Plants::load().unwrap_or_else(|e| {
        eprintln!("models of plants unavailable, nothing grows: {e}");
        Plants::bare()
    })
});

#[cfg(test)]
mod tests {
    use super::*;

    fn corners(plants: &Plants, plant: Plant, level: usize) -> Vec<&ModelVertex> {
        let Shape { base, levels, .. } = plants.shape(plant);
        let Range { start, end } = levels[level];
        plants.indices[start as usize..end as usize]
            .iter()
            .map(|&i| &plants.vertices[*base as usize + usize::from(i)])
            .collect()
    }

    #[test]
    fn every_plant_loads_stands_on_the_ground_and_gets_simpler() {
        let plants = Plants::load().unwrap();
        for plant in Plant::ALL {
            assert_eq!(Plant::named(plant.name()), Some(plant));
            let [near, mid, far] = [0, 1, 2].map(|l| corners(&plants, plant, l));
            // A bed is a few cards, or from afar a ball, which needs no cutting out.
            assert!(near.len() >= mid.len().max(far.len()), "{plant:?}");
            assert!(near.len() <= 3 * 3300 && far.len() <= 3 * 280, "{plant:?}");
            for own in [near, mid, far] {
                assert!(!own.is_empty() && own.len().is_multiple_of(3));
                let side = |a: usize| {
                    let all = own.iter().map(|v| v.position[a]);
                    all.fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(v), h.max(v)))
                };
                let (foot, top) = side(1);
                // Low shrubs and drooping ferns reach into the soil.
                assert!((-0.5..0.12).contains(&foot), "{plant:?} {foot}");
                // It keeps its size when it gets simpler.
                assert!((0.70..=1.001).contains(&top), "{plant:?} {top}");
                let [x, z] = [side(0), side(2)];
                let wide = (x.1 - x.0).max(z.1 - z.0);
                assert!((1.0..=2.001).contains(&wide), "{plant:?} {wide}");
            }
        }
    }

    #[test]
    fn trees_are_as_large_as_trees_and_leaves_have_their_pictures() {
        let plants = Plants::load().unwrap();
        for plant in Plant::ALL {
            let shape = plants.shape(plant);
            let tall = match plant {
                Plant::Stack => 10.0..16.0,
                Plant::Thicket => 2.5..5.5,
                _ if plant.is_tree() => 4.0..14.0,
                _ => 0.1..2.1,
            };
            assert!(tall.contains(&shape.height), "{plant:?} {}", shape.height);
            let near = corners(&plants, plant, 0);
            let pictures = ["sprigs", "boughs", "strands", "blooms", "beds", "wild"];
            for level in 0..LEVELS {
                let [solid, cut] = shape.parts(level);
                assert_eq!((solid.start, cut.end), {
                    let Range { start, end } = shape.levels[level];
                    (start, end)
                });
                let is_leaf = |i: u32| {
                    let v = usize::from(plants.indices[i as usize]) + shape.base as usize;
                    plants.vertices[v].finish[1] == LEAF
                };
                assert!(!solid.clone().any(is_leaf) && cut.clone().all(is_leaf));
            }
            let mut leaves = 0;
            for v in &near {
                let [layer, part, ..] = v.finish;
                if part == LEAF {
                    leaves += 1;
                    assert!(pictures.contains(&MATERIALS[usize::from(layer)]));
                    assert!(v.uv.iter().all(|c| (-0.001..=1.001).contains(c)));
                }
            }
            let rock = near.iter().all(|v| v.finish[1] == ROCK);
            assert_eq!(rock, plant.is_rock(), "{plant:?}");
            assert_eq!(leaves == 0, rock, "{plant:?}");
        }
    }
}
