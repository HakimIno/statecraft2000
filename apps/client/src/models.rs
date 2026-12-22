//! Building models made by our own [Blender scripts](../../../tools/buildings).
//! Each GLB holds one detailed mesh, whose materials name a shared texture and
//! a finish, and a few plain blocks that stand for the building from afar.
use crate::{
    camera::{Ray, Vec3, cross, dot, sub},
    material_maps::MATERIALS,
};
use std::sync::LazyLock;

/// List every design once: its key and its file.
macro_rules! designs {
    ($($(#[$note:meta])* $model:ident $file:literal,)*) => {
        /// Visual model key. Independent of entity, structure and definition IDs.
        #[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, PartialOrd, Ord)]
        pub enum Model {
            $($(#[$note])* $model,)*
        }

        impl Model {
            pub const ALL: [Model; [$($file),*].len()] = [$(Self::$model),*];

            fn file(self) -> &'static [u8] {
                match self {
                    $(Self::$model => include_bytes!(concat!(
                        "../../../assets/runtime/buildings/",
                        $file,
                        ".glb"
                    )),)*
                }
            }
        }
    };
}

designs! {
    // China: a courtyard house, a lane row, work-unit flats, a teahouse.
    ChinaHouse "china_house",
    /// Three tiled storeys that a family built for itself.
    ChinaVilla "china_villa",
    ChinaRow "china_row",
    ChinaBlock "china_block",
    ChinaTower "china_tower",
    ChinaShop "china_shop",
    ChinaHall "china_hall",
    ChinaSpire "china_spire",
    // Japan: a tiled house, town houses, a housing slab, stacked signs.
    JapanHouse "japan_house",
    /// A maker's house with panels on its one slope.
    JapanPrefab "japan_prefab",
    JapanRow "japan_row",
    JapanBlock "japan_block",
    JapanTower "japan_tower",
    JapanShop "japan_shop",
    JapanHall "japan_hall",
    JapanSpire "japan_spire",
    // South Korea: a hanok, brick villas with green roofs, an estate tower.
    KoreaHouse "korea_house",
    /// A brick house of the 1980s with a terrace.
    KoreaBrick "korea_brick",
    KoreaRow "korea_row",
    KoreaBlock "korea_block",
    KoreaTower "korea_tower",
    KoreaShop "korea_shop",
    KoreaHall "korea_hall",
    KoreaSpire "korea_spire",
    // Singapore: a black-and-white bungalow, shophouses, public housing.
    SingaporeHouse "singapore_house",
    /// Two houses under one ridge, each with a car porch.
    SingaporeSemi "singapore_semi",
    SingaporeRow "singapore_row",
    SingaporeBlock "singapore_block",
    SingaporeTower "singapore_tower",
    SingaporeShop "singapore_shop",
    SingaporeHall "singapore_hall",
    SingaporeSpire "singapore_spire",
    // Modern buildings that every nation puts up.
    Crescent "crescent",
    TwinTower "twin",
    /// Fourteen floors and more, for the dearest land.
    Tower "tower",
    Office "office",
    Bureau "bureau",
    /// Brick works with a chimney and silos.
    Factory "factory",
    /// A steel-clad hall with tanks.
    Plant "plant",
    Clinic "clinic",
    Hospital "hospital",
}

/// Whose architecture a nation builds in. Presentation only.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Country {
    China,
    Japan,
    Korea,
    Singapore,
}

/// A country's own designs.
pub struct Style {
    pub houses: [Model; 2],
    pub row: Model,
    pub block: Model,
    pub tower: Model,
    pub shop: Model,
    pub hall: Model,
    /// The tallest offices, a landmark that names the country.
    pub spire: Model,
}

impl Country {
    pub const ALL: [Self; 4] = [Self::China, Self::Japan, Self::Korea, Self::Singapore];

    /// Nations take the countries in turn, by their number.
    pub fn of(nation: game_core::NationId) -> Self {
        Self::ALL[(nation.get() as usize - 1) % Self::ALL.len()]
    }

    pub fn style(self) -> Style {
        use Model::*;
        let (houses, [row, block, tower, shop, hall, spire]) = match self {
            Self::China => (
                [ChinaHouse, ChinaVilla],
                [
                    ChinaRow, ChinaBlock, ChinaTower, ChinaShop, ChinaHall, ChinaSpire,
                ],
            ),
            Self::Japan => (
                [JapanHouse, JapanPrefab],
                [
                    JapanRow, JapanBlock, JapanTower, JapanShop, JapanHall, JapanSpire,
                ],
            ),
            Self::Korea => (
                [KoreaHouse, KoreaBrick],
                [
                    KoreaRow, KoreaBlock, KoreaTower, KoreaShop, KoreaHall, KoreaSpire,
                ],
            ),
            Self::Singapore => (
                [SingaporeHouse, SingaporeSemi],
                [
                    SingaporeRow,
                    SingaporeBlock,
                    SingaporeTower,
                    SingaporeShop,
                    SingaporeHall,
                    SingaporeSpire,
                ],
            ),
        };
        Style {
            houses,
            row,
            block,
            tower,
            shop,
            hall,
            spire,
        }
    }
}

/// A stable pick that mixes styles along a street.
fn pick(styles: &[Model], cell: game_core::grid::Cell) -> Model {
    let (x, z) = cell.coordinates();
    let hash = x.wrapping_mul(0x9e3779b9) ^ z.wrapping_mul(0x85ebca6b);
    // Fold the high bits down, so neighbours differ whatever the list's length.
    let hash = (hash ^ (hash >> 15)).wrapping_mul(0x2c1b3c6d);
    styles[(hash >> 12) as usize % styles.len()]
}

impl Model {
    /// The building for this many households.
    pub fn home(country: Country, slots: u32, cell: game_core::grid::Cell) -> Self {
        let own = country.style();
        match slots {
            0..=2 => pick(&own.houses, cell),
            3..=7 => own.row,
            8..=14 => own.block,
            // A country's own towers outnumber those found everywhere.
            15..=29 => pick(
                &[
                    own.tower,
                    own.tower,
                    own.tower,
                    Self::Crescent,
                    Self::TwinTower,
                ],
                cell,
            ),
            _ => pick(&[own.tower, Self::Tower], cell),
        }
    }

    /// The building for an opening workplace of this many floors. Those with
    /// few jobs are shops, whatever their floors.
    pub fn workplace(
        country: Country,
        jobs: u32,
        floors: u64,
        cell: game_core::grid::Cell,
    ) -> Self {
        let own = country.style();
        match (jobs, floors) {
            (0..=20, _) => own.shop,
            (_, 0..=6) => own.hall,
            (_, 7..=8) => pick(&[Self::Office, Self::Bureau], cell),
            _ => own.spire,
        }
    }

    pub fn firm(
        country: Country,
        sector: game_core::commands::Sector,
        cell: game_core::grid::Cell,
    ) -> Self {
        let own = country.style();
        match sector {
            game_core::commands::Sector::Industry => pick(&[Self::Factory, Self::Plant], cell),
            game_core::commands::Sector::Commerce => pick(&[own.shop, own.hall], cell),
        }
    }

    /// Styles a nation's opening towns show. Works, clinics, hospitals and the
    /// tallest homes come later.
    #[cfg(test)]
    pub fn opening(country: Country) -> impl Iterator<Item = Model> {
        let own = country.style();
        own.houses.into_iter().chain([
            own.row,
            own.block,
            own.tower,
            own.shop,
            own.hall,
            own.spire,
            Self::Crescent,
            Self::TwinTower,
            Self::Office,
            Self::Bureau,
        ])
    }

    /// Buildings on a lawn. Everything else stands on paving.
    pub fn has_lawn(self) -> bool {
        matches!(
            self,
            Self::SingaporeHouse
                | Self::SingaporeSemi
                | Self::SingaporeBlock
                | Self::SingaporeTower
        )
    }
}

/// Quarter turns about the vertical axis. The model's front faces +Z
/// (south) at zero and turns toward east, north and west.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, PartialOrd, Ord)]
pub struct Facing(pub u8);

impl Facing {
    pub const SOUTH: Facing = Facing(0);
    #[cfg(test)]
    pub const EAST: Facing = Facing(1);

    /// Rotate a model-space offset into world space, as `turn` in WGSL does.
    pub fn rotate(self, [x, y, z]: Vec3) -> Vec3 {
        match self.0 % 4 {
            0 => [x, y, z],
            1 => [z, y, -x],
            2 => [-x, y, -z],
            _ => [-z, y, x],
        }
    }

    /// The turn that undoes this one.
    pub fn inverse(self) -> Self {
        Self((4 - self.0 % 4) % 4)
    }

    /// Half extents after the turn. Quarter turns keep boxes axis aligned.
    pub fn extents(self, [x, y, z]: Vec3) -> Vec3 {
        self.rotate([x, y, z]).map(f32::abs)
    }
}

/// How the client colours a surface, shared with WGSL. A plain one keeps its
/// own colour. The next three multiply it by a colour picked for each lot.
pub const PLAIN: u8 = 0;
pub const WALL: u8 = 1;
pub const ROOF: u8 = 2;
pub const ACCENT: u8 = 3;
/// Colours hold a room number and the pane's size over 16 m instead.
pub const GLASS: u8 = 4;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ModelVertex {
    pub position: [f32; 3],
    /// Signed and normalized. The last byte is unused.
    pub normal: [i8; 4],
    /// Gamma-encoded colour, and how open the corner is to the sky in alpha.
    pub color: [u8; 4],
    pub uv: [f32; 2],
    /// Texture layer and surface class.
    pub finish: [u8; 4],
}

/// One plain block of a distant building, in the model's space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub center: Vec3,
    pub half: Vec3,
    pub roof: bool,
}

/// Centred on its bounds, so an instance's box is also its placement.
#[derive(Debug)]
pub struct ModelMesh {
    pub vertices: Vec<ModelVertex>,
    pub indices: Vec<u16>,
    pub half: Vec3,
    pub far: Vec<Block>,
}

impl ModelMesh {
    /// Distance along a ray in the model's space to the nearest surface, seen
    /// from either side.
    pub fn hit(&self, ray: &Ray) -> Option<f32> {
        let corner = |i: u16| self.vertices[usize::from(i)].position;
        self.indices
            .as_chunks::<3>()
            .0
            .iter()
            .filter_map(|t| {
                let [a, b, c] = t.map(corner);
                let (ab, ac, to) = (sub(b, a), sub(c, a), sub(ray.origin, a));
                let p = cross(ray.dir, ac);
                let area = dot(ab, p);
                if area.abs() < 1e-9 {
                    return None;
                }
                let q = cross(to, ab);
                let (u, v) = (dot(to, p) / area, dot(ray.dir, q) / area);
                let distance = dot(ac, q) / area;
                (u >= 0. && v >= 0. && u + v <= 1. && distance >= 0.).then_some(distance)
            })
            .min_by(f32::total_cmp)
    }
}

pub struct Catalog {
    meshes: Vec<ModelMesh>,
}

impl Catalog {
    pub fn load() -> Result<Self, String> {
        let meshes = Model::ALL
            .iter()
            .map(|m| read(m.file()).map_err(|e| format!("{m:?}: {e}")))
            .collect::<Result<_, _>>()?;
        Ok(Self { meshes })
    }

    pub fn mesh(&self, model: Model) -> &ModelMesh {
        &self.meshes[model as usize]
    }
}

/// Parsed once from the embedded files. A broken model falls back to the
/// box geometry instead of stopping the client.
pub static CATALOG: LazyLock<Option<Catalog>> = LazyLock::new(|| {
    Catalog::load()
        .inspect_err(|e| eprintln!("building models unavailable, drawing boxes: {e}"))
        .ok()
});

/// Texture layer and class of a material such as `plaster.wall`.
fn finish(name: &str) -> Result<[u8; 4], String> {
    if name == "glass" {
        return Ok([0, GLASS, 0, 0]);
    }
    let (texture, class) = name.split_once('.').unwrap_or((name, ""));
    let layer = MATERIALS.iter().position(|m| *m == texture);
    let class = match class {
        "" => PLAIN,
        "wall" => WALL,
        "roof" => ROOF,
        "accent" => ACCENT,
        _ => return Err(format!("unknown class of material {name:?}")),
    };
    let layer = layer.ok_or_else(|| format!("unknown material {name:?}"))?;
    Ok([layer as u8, class, 0, 0])
}

fn read(bytes: &[u8]) -> Result<ModelMesh, String> {
    let gltf = gltf::Gltf::from_slice(bytes).map_err(|e| e.to_string())?;
    let blob = gltf.blob.as_deref().ok_or("no binary chunk")?;
    let (mut vertices, mut indices, mut far) = (Vec::new(), Vec::new(), Vec::new());
    let (mut min, mut max) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    for node in gltf.nodes() {
        let Some(mesh) = node.mesh() else { continue };
        let name = node.name().unwrap_or_default();
        for primitive in mesh.primitives() {
            let bounds = primitive.bounding_box();
            if let Some(kind) = name.strip_prefix("far ") {
                far.push(Block {
                    center: [0, 1, 2].map(|a| (bounds.min[a] + bounds.max[a]) * 0.5),
                    half: [0, 1, 2].map(|a| (bounds.max[a] - bounds.min[a]) * 0.5),
                    roof: kind.starts_with("roof"),
                });
                continue;
            }
            for a in 0..3 {
                min[a] = min[a].min(bounds.min[a]);
                max[a] = max[a].max(bounds.max[a]);
            }
            if primitive.mode() != gltf::mesh::Mode::Triangles {
                return Err("non-triangle primitive".into());
            }
            let finish = finish(primitive.material().name().unwrap_or_default())?;
            // Room numbers and sizes stay linear. Colours keep more dark steps.
            let gamma = if finish[1] == GLASS { 1. } else { 1. / 2.2 };
            let reader = primitive.reader(|buffer| match buffer.source() {
                gltf::buffer::Source::Bin => Some(blob),
                gltf::buffer::Source::Uri(_) => None,
            });
            let positions = reader.read_positions().ok_or("missing positions")?;
            let normals = reader.read_normals().ok_or("missing normals")?;
            let uvs = reader.read_tex_coords(0).ok_or("missing UVs")?.into_f32();
            let colors = reader.read_colors(0).ok_or("missing colours")?;
            let base = vertices.len();
            for (((position, normal), uv), [r, g, b, open]) in
                positions.zip(normals).zip(uvs).zip(colors.into_rgba_f32())
            {
                let byte = |v: f32| (v.clamp(0., 1.) * 255.).round() as u8;
                let [r, g, b] = [r, g, b].map(|v| byte(v.powf(gamma)));
                let [x, y, z] = normal.map(|v| (v * 127.).round() as i8);
                vertices.push(ModelVertex {
                    position,
                    normal: [x, y, z, 0],
                    color: [r, g, b, byte(open)],
                    uv,
                    finish,
                });
            }
            for i in reader.read_indices().ok_or("missing indices")?.into_u32() {
                let index = base + i as usize;
                if index >= vertices.len() {
                    return Err("index out of range".into());
                }
                indices.push(u16::try_from(index).map_err(|_| "over 65,536 vertices")?);
            }
        }
    }
    if indices.is_empty() || far.is_empty() {
        return Err("no visible triangles or no distant blocks".into());
    }
    let centre: Vec3 = [0, 1, 2].map(|a| (min[a] + max[a]) * 0.5);
    for v in &mut vertices {
        v.position = [0, 1, 2].map(|a| v.position[a] - centre[a]);
    }
    for block in &mut far {
        block.center = [0, 1, 2].map(|a| block.center[a] - centre[a]);
    }
    Ok(ModelMesh {
        vertices,
        indices,
        half: [0, 1, 2].map(|a| (max[a] - min[a]) * 0.5),
        far,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::{NationId, commands::Sector, grid::Cell};
    use std::collections::BTreeSet;

    fn styles(of: impl Fn(Cell) -> Model) -> BTreeSet<Model> {
        (75..83)
            .flat_map(|x| (100..108).map(move |z| Cell::new(x, z).unwrap()))
            .map(of)
            .collect()
    }

    #[test]
    fn every_model_loads_inside_a_lot_with_known_materials() {
        let catalog = Catalog::load().unwrap();
        for model in Model::ALL {
            let mesh = catalog.mesh(model);
            assert_eq!(mesh.indices.len() % 3, 0);
            let triangles = mesh.indices.len() / 3;
            assert!(
                (1500..=26_000).contains(&triangles),
                "{model:?} {triangles}"
            );
            let [x, y, z] = mesh.half;
            assert!(x <= 8.001 && z <= 8.001, "{model:?} leaves its 16 m lot");
            assert!(
                (6.0..=65.0).contains(&(y * 2.)),
                "{model:?} is {} m",
                y * 2.
            );
            for v in &mesh.vertices {
                assert!((0..3).all(|a| v.position[a].abs() <= mesh.half[a] + 1e-3));
                assert!(v.normal != [0; 4], "{model:?} has a face without a normal");
            }
            // The hanok has paper windows, the coffee shop shutters.
            let glazed = mesh.vertices.iter().any(|v| v.finish[1] == GLASS);
            let bare = matches!(model, Model::KoreaHouse | Model::SingaporeShop);
            assert_eq!(glazed, !bare, "{model:?}");
            // The distant blocks stand on the ground, inside the building.
            let low = |b: &Block| b.center[1] - b.half[1];
            assert!(mesh.far.iter().any(|b| low(b) < 3. - y), "{model:?} floats");
            for block in &mesh.far {
                for a in 0..3 {
                    let reach = block.center[a].abs() + block.half[a];
                    assert!(reach <= mesh.half[a] + 0.05, "{model:?} {block:?}");
                }
            }
        }
    }

    #[test]
    fn each_size_of_building_has_its_own_mix_of_styles() {
        use Model::*;
        for country in Country::ALL {
            let own = country.style();
            let homes = |slots| styles(|cell| Model::home(country, slots, cell));
            for (slots, expected) in [
                (1, own.houses.to_vec()),
                (2, own.houses.to_vec()),
                (4, vec![own.row]),
                (10, vec![own.block]),
                (20, vec![own.tower, Crescent, TwinTower]),
                (40, vec![own.tower, Tower]),
            ] {
                assert_eq!(homes(slots), expected.into_iter().collect(), "{slots}");
            }
            let work = |jobs, floors| styles(|cell| Model::workplace(country, jobs, floors, cell));
            assert_eq!(work(12, 9), BTreeSet::from([own.shop]));
            assert_eq!(work(60, 3), BTreeSet::from([own.hall]));
            assert_eq!(work(60, 7), BTreeSet::from([Office, Bureau]));
            assert_eq!(work(60, 9), BTreeSet::from([own.spire]));
            let firms = |sector| styles(|cell| Model::firm(country, sector, cell));
            assert_eq!(firms(Sector::Industry), BTreeSet::from([Factory, Plant]));
            assert_eq!(
                firms(Sector::Commerce),
                BTreeSet::from([own.shop, own.hall])
            );
        }
    }

    #[test]
    fn four_nations_build_in_four_countries_with_nothing_in_common_but_the_modern() {
        let countries = [1, 2, 3, 4].map(|n| Country::of(NationId::new(n).unwrap()));
        assert_eq!(countries, Country::ALL);
        assert_eq!(Country::of(NationId::new(5).unwrap()), Country::China);
        let own: BTreeSet<Model> = Country::ALL
            .into_iter()
            .flat_map(|c| Model::opening(c).take(8))
            .collect();
        assert_eq!(own.len(), 32);
    }

    #[test]
    fn materials_name_a_texture_and_a_class() {
        assert_eq!(finish("smooth").unwrap(), [0, PLAIN, 0, 0]);
        assert_eq!(finish("plaster.wall").unwrap(), [1, WALL, 0, 0]);
        assert_eq!(finish("tiles.roof").unwrap(), [6, ROOF, 0, 0]);
        assert_eq!(finish("ceramic.accent").unwrap(), [15, ACCENT, 0, 0]);
        assert_eq!(finish("glass").unwrap()[1], GLASS);
        assert!(finish("marble").is_err() && finish("brick.floor").is_err());
    }

    #[test]
    fn facings_turn_the_front_toward_each_side() {
        let front = [0.0, 0.0, 1.0];
        assert_eq!(Facing::SOUTH.rotate(front), [0.0, 0.0, 1.0]);
        assert_eq!(Facing::EAST.rotate(front), [1.0, 0.0, 0.0]);
        assert_eq!(Facing(2).rotate(front), [-0.0, 0.0, -1.0]);
        assert_eq!(Facing(3).rotate(front), [-1.0, 0.0, 0.0]);
        assert_eq!(Facing::EAST.extents([1.0, 2.0, 3.0]), [3.0, 2.0, 1.0]);
    }
}
