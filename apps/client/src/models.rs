//! Building meshes, including the [Downtown City pack](../../../assets/README.md).
//! Shared materials follow the GLB image references. Assemblies keep the
//! original module pivots until the whole building is centred for placement.
use crate::camera::Vec3;
use std::sync::LazyLock;

mod buildings;
mod homes;
mod kit;
mod services;

/// Visual model key. Independent of entity, structure and definition IDs.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, PartialOrd, Ord)]
pub enum Model {
    /// About five floors on a 12 m footprint.
    LowRise,
    /// About eight floors on a 15 × 13 m footprint.
    MidRise,
    Villas,
    Garden,
    Crescent,
    TwinTower,
    Arcade,
    Office,
    Mansard,
    Lofts,
    Exchange,
    /// Industrial works with a chimney and silos.
    Factory,
    Clinic,
    Hospital,
    /// Houses for one or two households.
    Cottage,
    Bungalow,
    Pair,
    /// Rows as wide as the lot, for a few households.
    Terrace,
    TownHouses,
    /// A small shop with a home above it.
    Shop,
    /// Fourteen floors, for the dearest land.
    Tower,
}

impl Model {
    pub const ALL: [Model; 21] = [
        Self::LowRise,
        Self::MidRise,
        Self::Villas,
        Self::Garden,
        Self::Crescent,
        Self::TwinTower,
        Self::Arcade,
        Self::Office,
        Self::Mansard,
        Self::Lofts,
        Self::Exchange,
        Self::Factory,
        Self::Clinic,
        Self::Hospital,
        Self::Cottage,
        Self::Bungalow,
        Self::Pair,
        Self::Terrace,
        Self::TownHouses,
        Self::Shop,
        Self::Tower,
    ];

    /// The building for this many households. Styles of one size mix along a
    /// street.
    pub fn home(slots: u32, cell: game_core::grid::Cell) -> Self {
        let (x, z) = cell.coordinates();
        let hash = x.wrapping_mul(0x9e3779b9) ^ z.wrapping_mul(0x85ebca6b);
        let styles: &[Self] = match slots {
            0..=1 => &[Self::Cottage, Self::Bungalow],
            2 => &[Self::Pair],
            3..=7 => &[Self::Terrace, Self::TownHouses],
            8..=14 => &[Self::LowRise, Self::Mansard, Self::Garden, Self::Villas],
            15..=29 => &[Self::MidRise, Self::Crescent, Self::TwinTower, Self::Lofts],
            _ => &[Self::Tower],
        };
        styles[(hash >> 8) as usize % styles.len()]
    }

    /// Homes on a lawn. Everything else stands on paving.
    pub fn has_garden(self) -> bool {
        matches!(
            self,
            Self::Cottage | Self::Bungalow | Self::Pair | Self::Terrace | Self::Villas
        )
    }

    fn load(self) -> Result<ModelMesh, String> {
        match self {
            Self::LowRise => mesh(include_bytes!(
                "../../../assets/runtime/downtown-city/buildings/building_small_1.glb"
            )),
            Self::MidRise => mesh(include_bytes!(
                "../../../assets/runtime/downtown-city/buildings/building_medium_2_001.glb"
            )),
            Self::Villas => buildings::villas(),
            Self::Garden => buildings::garden(),
            Self::Crescent => buildings::crescent(),
            Self::TwinTower => buildings::twin_tower(),
            Self::Arcade => buildings::arcade(),
            Self::Office => buildings::office(),
            Self::Mansard => kit::mansard(),
            Self::Lofts => kit::lofts(),
            Self::Exchange => kit::exchange(),
            Self::Factory => services::factory(),
            Self::Clinic => services::clinic(),
            Self::Hospital => services::hospital(),
            Self::Cottage => homes::cottage(),
            Self::Bungalow => homes::bungalow(),
            Self::Pair => homes::pair(),
            Self::Terrace => homes::terrace(),
            Self::TownHouses => homes::town_houses(),
            Self::Shop => homes::shop(),
            Self::Tower => homes::tower(),
        }
    }

    /// Styles the opening towns show. Works, clinics and hospitals come later,
    /// like the homes only developers build.
    #[cfg(test)]
    pub fn opening() -> impl Iterator<Item = Model> {
        Self::ALL.into_iter().filter(|m| {
            !matches!(
                m,
                Self::Factory | Self::Clinic | Self::Hospital | Self::Pair | Self::Tower
            )
        })
    }

    /// Height of the eaves under a pitched roof, in metres.
    pub fn eaves(self) -> Option<f32> {
        match self {
            Self::Bungalow => Some(3.2),
            Self::Cottage | Self::Pair => Some(5.6),
            Self::Terrace => Some(6.),
            _ => None,
        }
    }

    /// Boxes that stand for the model from afar, as centres and half extents in
    /// model space. Together they reach the model's bounds in height. The
    /// second box of a model with eaves is its roof.
    pub fn massing(self, half: Vec3) -> [Option<(Vec3, Vec3)>; 2] {
        if let Some(eaves) = self.eaves() {
            let [w, h, d] = half;
            let rise = h - eaves * 0.5;
            return [
                Some(([0., eaves * 0.5 - h, 0.], [w * 0.85, eaves * 0.5, d * 0.7])),
                Some(([0., h - rise, 0.], [w * 0.72, rise, d * 0.38])),
            ];
        }
        let blocks = match self {
            Self::Factory => services::FACTORY_MASSING,
            Self::Clinic => services::CLINIC_MASSING,
            _ => return [Some(([0.; 3], half)), None],
        };
        blocks.map(|(low, high)| {
            let middle = |a: usize| (low[a] + high[a]) * 0.5;
            Some((
                [middle(0), middle(1) - half[1], middle(2)],
                [0, 1, 2].map(|a| (high[a] - low[a]) * 0.5),
            ))
        })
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

    /// Half extents after the turn. Quarter turns keep boxes axis aligned.
    pub fn extents(self, [x, y, z]: Vec3) -> Vec3 {
        self.rotate([x, y, z]).map(f32::abs)
    }
}

/// Shading class per vertex, shared with WGSL.
pub const PLAIN: f32 = 0.0;
/// Facade walls take a per-building tint.
pub const WALL: f32 = 1.0;
pub const GLASS: f32 = 2.0;
const MODULAR_BRICK: f32 = 7.;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ModelVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    /// Linear RGB and the shading class in alpha.
    pub color: [f32; 4],
    /// TEXCOORD_0 and shared layer (-1 for an untextured finish).
    pub uv_layer: [f32; 3],
    pub tangent: [f32; 4],
}

/// Centred on its bounds, so an instance's box is also its placement.
#[derive(Debug)]
pub struct ModelMesh {
    pub vertices: Vec<ModelVertex>,
    pub indices: Vec<u16>,
    pub half: Vec3,
    /// A box just inside the walls and roof, in the same model space. It casts
    /// the model's sun shadow without darkening the facades it encloses.
    pub core: (Vec3, Vec3),
}

/// How far the shadow box stays inside the outer walls and roof, in metres.
const CORE_INSET: f32 = 0.35;

pub struct Catalog {
    meshes: Vec<ModelMesh>,
}

impl Catalog {
    pub fn load() -> Result<Self, String> {
        let meshes = Model::ALL
            .iter()
            .map(|m| m.load().map_err(|e| format!("{m:?}: {e}")))
            .collect::<Result<_, _>>()?;
        let catalog = Self { meshes };
        for model in Model::ALL {
            let mesh = catalog.mesh(model);
            let (center, half) = mesh.core;
            if (0..3).any(|a| half[a] <= 0. || center[a].abs() + half[a] > mesh.half[a] + 1e-4) {
                return Err(format!("{model:?}: invalid shadow bounds"));
            }
        }
        Ok(catalog)
    }

    pub fn mesh(&self, model: Model) -> &ModelMesh {
        &self.meshes[model as usize]
    }
}

/// Parsed once from the embedded pack. A broken model falls back to the
/// box geometry instead of stopping the client.
pub static CATALOG: LazyLock<Option<Catalog>> = LazyLock::new(|| {
    Catalog::load()
        .inspect_err(|e| eprintln!("building models unavailable, drawing boxes: {e}"))
        .ok()
});

fn srgb(hex: u32) -> [f32; 3] {
    let c = |shift: u32| ((((hex >> shift) & 0xff) as f32) / 255.0).powf(2.2);
    [c(16), c(8), c(0)]
}

/// Tint and class by glTF material name. `None` drops the primitive:
/// interiors sit behind glass that the client draws opaque.
fn material(name: &str) -> Option<([f32; 3], f32)> {
    Some(match name {
        "MI_RedBrick" | "MI_RedBrick_Pale" => (srgb(0xd9c7ab), WALL),
        "MI_Trim" => (srgb(0xe2ded4), PLAIN),
        "MI_Trim_MetalConcrete" | "MI_Concrete" => (srgb(0xb9b5ab), PLAIN),
        "MI_Trim_Dark" => (srgb(0x4b525a), PLAIN),
        "MI_Trim_Green" => (srgb(0x56645c), PLAIN),
        "MI_Ornaments" => (srgb(0xbdbfba), PLAIN),
        "MI_Roof_Slate" => (srgb(0x485b67), PLAIN),
        "MI_Asphalt" => (srgb(0x5b5c5a), PLAIN),
        "MI_Glass" => (srgb(0x1d2a33), GLASS),
        n if n.starts_with("MI_FakeInterior") || n.starts_with("MI_Interior") => return None,
        // Unknown materials stay visible in the fallback colour.
        _ => ([0.8, 0.0, 0.8], PLAIN),
    })
}

/// Match each material's URI triplet to the baked arrays, independent of
/// the module directory depth and local texture indices.
fn texture_layer(material: &gltf::Material) -> Result<f32, String> {
    let pbr = material.pbr_metallic_roughness();
    let Some(color) = pbr.base_color_texture() else {
        return Ok(-1.);
    };
    let normal = material.normal_texture().ok_or("missing normal texture")?;
    let orm = pbr
        .metallic_roughness_texture()
        .ok_or("missing ORM texture")?;
    if [color.tex_coord(), normal.tex_coord(), orm.tex_coord()] != [0; 3] {
        return Err("unsupported UV set".into());
    }
    let maps = [color.texture(), normal.texture(), orm.texture()];
    crate::material_maps::SETS
        .iter()
        .position(|(base, detail)| {
            let names = [
                format!("t_{base}_basecolor.png"),
                format!("t_{detail}_normal.png"),
                format!("t_{detail}_orm.png"),
            ];
            maps.iter().zip(names).all(|(tex, name)| {
                matches!(tex.source().source(),
            gltf::image::Source::Uri {uri,..} if uri.rsplit('/').next()==Some(name.as_str()))
            })
        })
        .map(|i| i as f32)
        .ok_or_else(|| format!("unknown texture set for {:?}", material.name()))
}

#[derive(Default)]
struct Part {
    vertices: Vec<ModelVertex>,
    indices: Vec<u16>,
}

fn mesh(bytes: &[u8]) -> Result<ModelMesh, String> {
    let part = read_part(bytes)?;
    centred(part.vertices, part.indices)
}

fn read_part(bytes: &[u8]) -> Result<Part, String> {
    let gltf = gltf::Gltf::from_slice(bytes).map_err(|e| e.to_string())?;
    let blob = gltf.blob.as_deref().ok_or("no binary chunk")?;
    let mut nodes = gltf.nodes().filter(|n| n.mesh().is_some());
    let node = nodes.next().ok_or("no mesh node")?;
    if nodes.next().is_some() {
        return Err("more than one mesh node".into());
    }
    let identity = gltf::scene::Transform::Decomposed {
        translation: [0.0; 3],
        rotation: [0.0, 0.0, 0.0, 1.0],
        scale: [1.0; 3],
    };
    if node.transform().matrix() != identity.matrix() {
        return Err("node transform is not identity".into());
    }
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for primitive in node.mesh().expect("filtered").primitives() {
        if primitive.mode() != gltf::mesh::Mode::Triangles {
            return Err("non-triangle primitive".into());
        }
        let name = primitive.material().name().unwrap_or_default();
        let Some((rgb, class)) = material(name) else {
            continue;
        };
        let reader = primitive.reader(|buffer| match buffer.source() {
            gltf::buffer::Source::Bin => Some(blob),
            gltf::buffer::Source::Uri(_) => None,
        });
        let positions = reader.read_positions().ok_or("missing positions")?;
        let normals = reader.read_normals().ok_or("missing normals")?;
        let layer = texture_layer(&primitive.material())?;
        let uv = reader.read_tex_coords(0).ok_or("missing UVs")?.into_f32();
        let mut tangents = reader.read_tangents();
        let base = vertices.len() as u32;
        for ((position, normal), [u, v]) in positions.zip(normals).zip(uv) {
            let tangent = if layer < 0. {
                [0.; 4]
            } else {
                tangents
                    .as_mut()
                    .and_then(Iterator::next)
                    .ok_or("missing tangent frame")?
            };
            vertices.push(ModelVertex {
                position,
                normal,
                color: [rgb[0], rgb[1], rgb[2], class],
                uv_layer: [u, v, layer],
                tangent,
            });
        }
        let read = reader.read_indices().ok_or("missing indices")?;
        for i in read.into_u32() {
            let index = u16::try_from(base + i).map_err(|_| "over 65,535 vertices")?;
            if usize::from(index) >= vertices.len() {
                return Err("index out of range".into());
            }
            indices.push(index);
        }
    }
    Ok(Part { vertices, indices })
}

fn centred(mut vertices: Vec<ModelVertex>, indices: Vec<u16>) -> Result<ModelMesh, String> {
    if indices.is_empty() {
        return Err("no visible triangles".into());
    }
    let (mut min, mut max) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    for v in &vertices {
        for a in 0..3 {
            min[a] = min[a].min(v.position[a]);
            max[a] = max[a].max(v.position[a]);
        }
    }
    let centre: Vec3 = [0, 1, 2].map(|a| (min[a] + max[a]) * 0.5);
    let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    for v in vertices.iter().filter(|v| {
        matches!(
            v.color[3],
            WALL | MODULAR_BRICK
                | buildings::PLASTER
                | buildings::STUCCO
                | buildings::PAINTED
                | GLASS
        )
    }) {
        for a in 0..3 {
            lo[a] = lo[a].min(v.position[a]);
            hi[a] = hi[a].max(v.position[a]);
        }
    }
    if lo[0] > hi[0] {
        return Err("no wall surfaces".into());
    }
    let (lo, hi) = (
        [lo[0] + CORE_INSET, min[1], lo[2] + CORE_INSET],
        [hi[0] - CORE_INSET, max[1] - CORE_INSET, hi[2] - CORE_INSET],
    );
    for v in &mut vertices {
        v.position = [0, 1, 2].map(|a| v.position[a] - centre[a]);
    }
    Ok(ModelMesh {
        vertices,
        indices,
        half: [0, 1, 2].map(|a| (max[a] - min[a]) * 0.5),
        core: (
            [0, 1, 2].map(|a| (lo[a] + hi[a]) * 0.5 - centre[a]),
            [0, 1, 2].map(|a| (hi[a] - lo[a]) * 0.5),
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_model_loads_inside_a_lot_with_known_materials() {
        let catalog = Catalog::load().unwrap();
        for model in Model::ALL {
            let mesh = catalog.mesh(model);
            let kit = matches!(
                model,
                Model::LowRise | Model::MidRise | Model::Mansard | Model::Lofts | Model::Exchange
            );
            let min_triangles = if kit { 1000 } else { 500 };
            assert!(mesh.indices.len() >= 3 * min_triangles, "{model:?}");
            assert_eq!(mesh.indices.len() % 3, 0);
            for facing in 0..4 {
                let [x, _, z] = Facing(facing).extents(mesh.half);
                assert!(x <= 8.0 && z <= 8.0, "{model:?} leaves its 16 m lot");
            }
            let min_height = if matches!(model, Model::Arcade | Model::Shop | Model::Bungalow) {
                6.
            } else if matches!(
                model,
                Model::Villas
                    | Model::Clinic
                    | Model::Cottage
                    | Model::Pair
                    | Model::Terrace
                    | Model::TownHouses
            ) {
                9.
            } else {
                12.
            };
            assert!(mesh.half[1] * 2. > min_height, "{model:?}");
            for v in &mesh.vertices {
                assert_ne!(
                    &v.color[..3],
                    &[0.8, 0.0, 0.8],
                    "{model:?} has an unknown material"
                );
                assert!((0..3).all(|a| v.position[a].abs() <= mesh.half[a] + 1e-4));
            }
            assert!(mesh.vertices.iter().any(|v| v.color[3] == GLASS));
            assert!(mesh.vertices.iter().any(|v| matches!(
                v.color[3],
                WALL | MODULAR_BRICK | buildings::PLASTER | buildings::STUCCO | buildings::PAINTED
            )));
            if kit {
                continue;
            }
            for tri in mesh.indices.as_chunks::<3>().0 {
                let [a, b, c] = [0, 1, 2].map(|i| mesh.vertices[usize::from(tri[i])]);
                let normal = crate::camera::cross(
                    crate::camera::sub(b.position, a.position),
                    crate::camera::sub(c.position, a.position),
                );
                assert!(
                    crate::camera::dot(normal, a.normal) > 0.,
                    "{model:?} invalid triangle"
                );
            }
        }
        let (low, mid) = (catalog.mesh(Model::LowRise), catalog.mesh(Model::MidRise));
        assert!(low.half[1] < mid.half[1]);
    }

    #[test]
    fn each_size_of_home_has_its_own_mix_of_styles() {
        use game_core::grid::Cell;
        use std::collections::BTreeSet;
        let styles = |slots| {
            (75..79)
                .flat_map(|x| (100..104).map(move |z| Model::home(slots, Cell::new(x, z).unwrap())))
                .collect::<BTreeSet<_>>()
        };
        assert_eq!(styles(1), BTreeSet::from([Model::Cottage, Model::Bungalow]));
        assert_eq!(styles(2), BTreeSet::from([Model::Pair]));
        assert_eq!(
            styles(4),
            BTreeSet::from([Model::Terrace, Model::TownHouses])
        );
        assert_eq!(styles(40), BTreeSet::from([Model::Tower]));
        assert_eq!(
            styles(10),
            BTreeSet::from([Model::LowRise, Model::Villas, Model::Garden, Model::Mansard])
        );
        assert_eq!(
            styles(20),
            BTreeSet::from([
                Model::MidRise,
                Model::Crescent,
                Model::TwinTower,
                Model::Lofts
            ])
        );
    }

    #[test]
    fn interiors_behind_glass_are_dropped() {
        assert_eq!(material("MI_FakeInterior_3"), None);
        assert_eq!(material("MI_InteriorWall"), None);
        assert_eq!(material("MI_InteriorFloor"), None);
        assert_eq!(material("MI_Something_New").unwrap().0, [0.8, 0.0, 0.8]);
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
