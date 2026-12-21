//! Translate an immutable snapshot into structures, terrain patches and vegetation.
//! Visual keys and dimensions are presentation choices. They never feed back
//! into a footprint, tick or save.
use crate::{
    camera::{Camera, Ray, Vec3, normalize},
    land::LandCache,
    models::{CATALOG, Catalog, Facing, Model},
    terrain,
};
use game_core::{
    Tick,
    grid::{Area, CELL_METRES, CHUNK_SIDE, CHUNKS_PER_SIDE, Cell, CellUse, WorldPosition},
};
use simulation::{LandUse, Snapshot, StructureId, StructureState, WorldView};

/// Asset key. Independent of entity, nation and definition IDs.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum VisualKey {
    /// Territory colour by the nation's position in the snapshot, not its ID.
    Land {
        palette: u8,
        buildable: bool,
    },
    Limestone,
    Steel,
    Balcony,
    Crane,
    Brace {
        up: bool,
        east: bool,
    },
    Paving,
    Crossing(u8),
    Foundation,
    Frame,
    Scaffold,
    Apartment,
    /// A finished structure drawn with a building model. Its box is the model's
    /// bounds after the turn.
    Building {
        model: Model,
        facing: Facing,
    },
    Workplace,
    Tree,
    Palm,
    TreeShadow,
    ContactShadow,
    Selection,
    Road,
    /// A road under construction.
    RoadWorks,
    Clinic,
    /// A workplace industry built.
    Factory,
    /// Translucent tint over residential zones.
    Residential,
    Commercial,
    Industrial,
    /// The rectangle a map tool would change.
    Preview,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Layer {
    Opaque,
    /// Blended after opaque geometry without writing depth.
    Overlay,
}

/// Box bounds, draped rectangle, or tree base and scale in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Instance {
    pub center: Vec3,
    pub half: Vec3,
    pub key: VisualKey,
    pub layer: Layer,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    fn of(i: &Instance) -> Self {
        Self {
            min: [0, 1, 2].map(|a| i.center[a] - i.half[a]),
            max: [0, 1, 2].map(|a| i.center[a] + i.half[a]),
        }
    }

    fn union(self, o: Self) -> Self {
        Self {
            min: [0, 1, 2].map(|a| self.min[a].min(o.min[a])),
            max: [0, 1, 2].map(|a| self.max[a].max(o.max[a])),
        }
    }

    /// Slab test. Returns the entry distance along the ray.
    pub fn hit(&self, ray: &Ray) -> Option<f32> {
        let (mut near, mut far) = (0.0_f32, f32::INFINITY);
        for a in 0..3 {
            if ray.dir[a].abs() < 1e-9 {
                if ray.origin[a] < self.min[a] || ray.origin[a] > self.max[a] {
                    return None;
                }
                continue;
            }
            let inv = 1.0 / ray.dir[a];
            let (mut t0, mut t1) = (
                (self.min[a] - ray.origin[a]) * inv,
                (self.max[a] - ray.origin[a]) * inv,
            );
            if t0 > t1 {
                std::mem::swap(&mut t0, &mut t1);
            }
            near = near.max(t0);
            far = far.min(t1);
            if near > far {
                return None;
            }
        }
        Some(near)
    }
}

/// A selectable structure. Selection resolves to its parcel, not to a mesh.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pickable {
    pub bounds: Aabb,
    pub cell: Cell,
}

/// How much construction detail to draw at the current scale.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Detail {
    /// Slabs, columns, scaffold and contact shadows.
    Near,
    /// One block per structure and no shadows.
    Far,
}

/// Thin scaffold members stay above about one pixel at near detail.
const NEAR_METRES_PER_PIXEL: f32 = 0.40;
/// Structures can rise above ground outside the view and still be visible.
const CULL_MARGIN: f32 = 135.0;
const OUTLINE_PIXELS: f32 = 3.0;

/// Presentation inputs derived from the camera. Rebuild when they change.
#[derive(Clone, Debug, PartialEq)]
pub struct ViewParams {
    /// Visible chunks in row-major order.
    pub chunks: Vec<usize>,
    pub detail: Detail,
    pub trees: bool,
    /// Selection outline width in metres. Grows when zoomed out.
    pub outline: f32,
}

impl ViewParams {
    pub fn from_camera(camera: &Camera) -> Self {
        let scale = camera.metres_per_pixel();
        let [x0, z0, x1, z1] = camera.ground_bounds(CULL_MARGIN);
        Self {
            chunks: chunks_in(x0, z0, x1, z1),
            trees: scale < 2.5,
            detail: if scale <= NEAR_METRES_PER_PIXEL {
                Detail::Near
            } else {
                Detail::Far
            },
            outline: (scale * OUTLINE_PIXELS).max(OUTLINE),
        }
    }
}

/// Chunks overlapping a ground rectangle in metres, clamped to the map.
pub fn chunks_in(x0: f32, z0: f32, x1: f32, z1: f32) -> Vec<usize> {
    let size = (CHUNK_SIDE * CELL_METRES) as f32;
    let world = (CHUNKS_PER_SIDE * CHUNK_SIDE * CELL_METRES) as f32;
    if !(x1 >= 0.0 && z1 >= 0.0 && x0 < world && z0 < world) {
        return Vec::new();
    }
    let index = |v: f32| ((v.max(0.0) / size) as u32).min(CHUNKS_PER_SIDE - 1);
    let (cx0, cx1, cz0, cz1) = (index(x0), index(x1), index(z0), index(z1));
    (cz0..=cz1)
        .flat_map(|z| (cx0..=cx1).map(move |x| (z * CHUNKS_PER_SIDE + x) as usize))
        .collect()
}

const LOT: f32 = CELL_METRES as f32;
const FOOTPRINT_HALF: f32 = 7.0;
const FLOOR_HEIGHT: f32 = 3.0;
const FLOORS: u64 = 5;
const SLAB: f32 = 0.6;
const WORKPLACE_HALF: f32 = 7.0;
const WORKPLACE_FLOORS: u64 = 2;
const SCAFFOLD_DEPTH: f32 = 0.8;
const OUTLINE: f32 = 0.35;
/// Direction toward the sun, shared with the shader.
pub const SUN: Vec3 = [-0.72, 0.9, 0.48];
const SHADOW_REACH: f32 = 0.45;

#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    pub tick: Tick,
    pub instances: Vec<Instance>,
    pub pickables: Vec<Pickable>,
}

fn cell_origin(cell: Cell) -> (f32, f32) {
    let (x, z) = cell.origin().centimetres();
    (x as f32 / 100.0, z as f32 / 100.0)
}

pub(crate) fn boxed(min: Vec3, max: Vec3, key: VisualKey, layer: Layer) -> Instance {
    Instance {
        center: [0, 1, 2].map(|a| (min[a] + max[a]) * 0.5),
        half: [0, 1, 2].map(|a| (max[a] - min[a]) * 0.5),
        key,
        layer,
    }
}

/// Built floors, derived only from the view tick and project timestamps.
pub fn floors_built(tick: Tick, started_at: Tick, finish_at: Tick) -> u64 {
    let total = finish_at.get().saturating_sub(started_at.get()).max(1);
    let elapsed = tick.get().saturating_sub(started_at.get()).min(total);
    (FLOORS * elapsed).div_ceil(total).clamp(1, FLOORS)
}

/// Exposed floor slabs, columns and a stair core, with scaffold on the south
/// and east faces that look toward the fixed camera. Returns the top height.
fn construction(out: &mut Vec<Instance>, cx: f32, cz: f32, floors: u64) -> f32 {
    let f = FOOTPRINT_HALF;
    let frame = |out: &mut Vec<Instance>, min: Vec3, max: Vec3, key| {
        out.push(boxed(
            [cx + min[0], min[1], cz + min[2]],
            [cx + max[0], max[1], cz + max[2]],
            key,
            Layer::Opaque,
        ));
    };
    frame(out, [-f, 0.0, -f], [f, SLAB, f], VisualKey::Foundation);
    let i = f - 1.0;
    let h = floors as f32 * FLOOR_HEIGHT;
    for k in 1..=floors {
        let y = k as f32 * FLOOR_HEIGHT;
        frame(out, [-i, y - 0.35, -i], [i, y, i], VisualKey::Frame);
    }
    let c = 0.3;
    for x in [-i + c, 0.0, i - c] {
        for z in [-i + c, 0.0, i - c] {
            if x != 0.0 || z != 0.0 {
                frame(
                    out,
                    [x - c, SLAB, z - c],
                    [x + c, h, z + c],
                    VisualKey::Frame,
                );
            }
        }
    }
    frame(
        out,
        [-1.5, SLAB, -1.5],
        [1.5, h + 1.0, 1.5],
        VisualKey::Frame,
    );

    let s = i + SCAFFOLD_DEPTH + 0.3;
    let top = h + 1.2;
    let (post, rail) = (0.08, 0.05);
    for t in [-i, -i / 2.0, 0.0, i / 2.0, i, s] {
        frame(
            out,
            [t - post, SLAB, s - post],
            [t + post, top, s + post],
            VisualKey::Scaffold,
        );
        if t != s {
            frame(
                out,
                [s - post, SLAB, t - post],
                [s + post, top, t + post],
                VisualKey::Scaffold,
            );
        }
    }
    let inner = i + 0.3;
    for k in 1..=floors {
        let y = k as f32 * FLOOR_HEIGHT;
        frame(
            out,
            [-i, y - 0.15, inner],
            [s, y + 0.43, s],
            VisualKey::Scaffold,
        );
        frame(
            out,
            [inner, y - 0.15, -i],
            [s, y + 0.43, s],
            VisualKey::Scaffold,
        );
        let r = y + 1.0;
        frame(
            out,
            [-i, r - rail, s - rail],
            [s, r + rail, s + rail],
            VisualKey::Scaffold,
        );
        frame(
            out,
            [s - rail, r - rail, -i],
            [s + rail, r + rail, s],
            VisualKey::Scaffold,
        );
    }
    top
}

/// Simplified block for distant views: built height plus a scaffold band.
fn construction_far(out: &mut Vec<Instance>, cx: f32, cz: f32, floors: u64) -> f32 {
    let f = FOOTPRINT_HALF;
    let h = floors as f32 * FLOOR_HEIGHT;
    out.push(boxed(
        [cx - f, 0.0, cz - f],
        [cx + f, h, cz + f],
        VisualKey::Frame,
        Layer::Opaque,
    ));
    out.push(boxed(
        [cx - f, h, cz - f],
        [cx + f, h + 1.2, cz + f],
        VisualKey::Scaffold,
        Layer::Opaque,
    ));
    h + 1.2
}

/// Visual only: opening homes vary from 3 to 9 floors by cell, so the
/// skyline is stable across runs without any gameplay meaning.
fn opening_floors(cell: Cell) -> u64 {
    let (x, z) = cell.coordinates();
    let mixed = (x.wrapping_mul(73_856_093) ^ z.wrapping_mul(19_349_663)) >> 4;
    3 + u64::from(mixed % 7)
}

/// The models' glazed fronts must stay on the south and east faces the
/// fixed camera sees: their backs are plain. Face a road on either side,
/// south first. Otherwise a stable hash picks one.
fn facing(plan: &LandUse, cell: Cell) -> Facing {
    let (x, z) = cell.coordinates();
    let road = |x: u32, z: u32| {
        Cell::new(x, z).is_some_and(|c| matches!(plan.at(c), CellUse::Road | CellUse::RoadWorks))
    };
    if road(x, z + 1) {
        Facing::SOUTH
    } else if road(x + 1, z) {
        Facing::EAST
    } else if (x.wrapping_mul(31) ^ z.wrapping_mul(17)) & 4 == 0 {
        Facing::SOUTH
    } else {
        Facing::EAST
    }
}

fn structures(
    view: &WorldView,
    plan: &LandUse,
    catalog: Option<&Catalog>,
    chunk: usize,
    detail: Detail,
    scene: &mut Scene,
) {
    let instances = &mut scene.instances;
    for s in view.structures_in_chunk(chunk) {
        let (x, z) = cell_origin(s.cell);
        if detail == Detail::Near {
            crate::city::plaza(instances, x, z);
        }
        let start = instances.len();
        let (cx, cz) = (x + LOT / 2.0, z + LOT / 2.0);
        let f = FOOTPRINT_HALF;
        let mut finished = |style: Option<Model>, key, floors: u64| {
            let near = detail == Detail::Near;
            let Some((model, catalog)) = style.zip(catalog) else {
                let h = floors as f32 * FLOOR_HEIGHT;
                let shell = boxed(
                    [cx - f, 0., cz - f],
                    [cx + f, h, cz + f],
                    key,
                    Layer::Opaque,
                );
                crate::city::building(instances, s.cell, shell, near);
                return h;
            };
            let facing = facing(plan, s.cell);
            let half = facing.extents(catalog.mesh(model).half);
            let center = [cx, half[1], cz];
            let key = if near {
                // A plinth fills the slope under the model's level base.
                instances.push(Instance {
                    center: [cx, 0.01, cz],
                    half: [half[0], 0.01, half[2]],
                    key: VisualKey::Foundation,
                    layer: Layer::Opaque,
                });
                VisualKey::Building { model, facing }
            } else {
                key
            };
            instances.push(Instance {
                center,
                half,
                key,
                layer: Layer::Opaque,
            });
            2. * half[1]
        };
        let top = match s.state {
            StructureState::UnderConstruction {
                started_at,
                finish_at,
                ..
            } => {
                let floors = floors_built(view.tick(), started_at, finish_at);
                match detail {
                    Detail::Near => construction(instances, cx, cz, floors),
                    Detail::Far => construction_far(instances, cx, cz, floors),
                }
            }
            StructureState::Firm {
                sector: game_core::commands::Sector::Industry,
                ..
            } => {
                let h = 1.5 * FLOOR_HEIGHT;
                instances.push(boxed(
                    [cx - f, 0.0, cz - f],
                    [cx + f, h, cz + f],
                    VisualKey::Factory,
                    Layer::Opaque,
                ));
                h
            }
            StructureState::Clinic { .. } => {
                let (w, h) = (WORKPLACE_HALF, 2.0 * FLOOR_HEIGHT);
                instances.push(boxed(
                    [cx - w, 0.0, cz - w],
                    [cx + w, h, cz + w],
                    VisualKey::Clinic,
                    Layer::Opaque,
                ));
                h
            }
            StructureState::Completed { .. } => {
                let floors = match s.id {
                    StructureId::Opening(_) => opening_floors(s.cell),
                    StructureId::Request(_) => FLOORS,
                };
                finished(
                    Some(Model::home(floors, s.cell)),
                    VisualKey::Apartment,
                    floors,
                )
            }
            StructureState::Workplace { .. } => {
                let floors = opening_floors(s.cell) - 1;
                let style = match floors {
                    2 | 3 => Some(Model::Arcade),
                    6 | 7 => Some(Model::Office),
                    // Keep the original individually sized office blocks too.
                    _ => None,
                };
                finished(style, VisualKey::Workplace, floors)
            }
            StructureState::Firm {
                sector: game_core::commands::Sector::Commerce,
                ..
            } => finished(Some(Model::Arcade), VisualKey::Workplace, WORKPLACE_FLOORS),
        };
        let (low, high) = terrain::pad(cx, cz);
        for part in &mut instances[start..] {
            part.center[1] += high;
            let model = matches!(part.key, VisualKey::Building { .. });
            if !model && (part.center[1] - part.half[1] - high).abs() < 0.001 {
                part.center[1] -= (high - low) * 0.5;
                part.half[1] += (high - low) * 0.5;
            }
        }
        let bounds = instances[start..]
            .iter()
            .map(Aabb::of)
            .reduce(Aabb::union)
            .expect("structure emits geometry");
        scene.pickables.push(Pickable {
            bounds,
            cell: s.cell,
        });
        if detail == Detail::Near {
            if matches!(s.state, StructureState::UnderConstruction { .. }) {
                crate::city::crane(instances, cx, high, cz, top);
            }
            let sun = normalize(SUN);
            let reach = top * SHADOW_REACH / sun[1];
            let (ox, oz) = (-sun[0] * reach, -sun[2] * reach);
            instances.push(boxed(
                [cx - f + ox.min(0.0), 0.01, cz - f + oz.min(0.0)],
                [cx + f + ox.max(0.0), 0.03, cz + f + oz.max(0.0)],
                VisualKey::ContactShadow,
                Layer::Overlay,
            ));
        }
    }
}

/// Visible chunks only. Land comes from the cache; structures are rebuilt from
/// the snapshot, so a restored or skipped history draws the same result.
pub fn build(
    snapshot: &Snapshot,
    land: &mut LandCache,
    params: &ViewParams,
    selected: Option<Cell>,
) -> Scene {
    build_with(snapshot, land, params, selected, CATALOG.as_ref())
}

/// `catalog` is `None` when the building models failed to load: completed
/// buildings then fall back to detailed boxes.
pub fn build_with(
    snapshot: &Snapshot,
    land: &mut LandCache,
    params: &ViewParams,
    selected: Option<Cell>,
    catalog: Option<&Catalog>,
) -> Scene {
    let view = snapshot.world_view();
    let mut scene = Scene {
        tick: view.tick(),
        instances: Vec::new(),
        pickables: Vec::new(),
    };
    for &chunk in &params.chunks {
        let tiles = land.chunk(snapshot.map(), snapshot.nations(), chunk);
        scene.instances.extend_from_slice(tiles);
        let plan = land.plan(snapshot.land_use(), chunk);
        scene.instances.extend_from_slice(plan);
        if params.detail == Detail::Near {
            crate::city::streets(&mut scene.instances, snapshot.land_use(), chunk);
        }
        let first = scene.pickables.len();
        structures(
            &view,
            snapshot.land_use(),
            catalog,
            chunk,
            params.detail,
            &mut scene,
        );
        if params.trees {
            crate::woods::populate(
                snapshot,
                chunk,
                &scene.pickables[first..],
                selected,
                &mut scene.instances,
            );
        }
    }
    if let Some(cell) = selected {
        // The ring grows outward so it never covers the parcel it marks.
        let (x, z) = cell_origin(cell);
        let (y0, y1, w) = (0.0, 0.08, params.outline);
        let (a, b) = (x - w, x + LOT + w);
        let (c, d) = (z - w, z + LOT + w);
        for (min, max) in [
            ([a, y0, c], [b, y1, z]),
            ([a, y0, z + LOT], [b, y1, d]),
            ([a, y0, z], [x, y1, z + LOT]),
            ([x + LOT, y0, z], [b, y1, z + LOT]),
        ] {
            scene
                .instances
                .push(boxed(min, max, VisualKey::Selection, Layer::Opaque));
        }
    }
    scene
}

/// Outline and tint the cells a map tool is about to change.
pub fn preview(scene: &mut Scene, area: Area) {
    let (x0, z0) = cell_origin(area.min());
    let (x1, z1) = cell_origin(area.max());
    // Each draped rectangle uses the same grid as a chunk.
    let span = LOT * CHUNK_SIDE as f32;
    let mut z = z0;
    while z <= z1 {
        let mut x = x0;
        while x <= x1 {
            scene.instances.push(boxed(
                [x, 0.07, z],
                [(x + span).min(x1 + LOT), 0.09, (z + span).min(z1 + LOT)],
                VisualKey::Preview,
                Layer::Overlay,
            ));
            x += span;
        }
        z += span;
    }
}

/// Convert a ground point in metres to a cell. Off-map points are rejected.
pub fn cell_at(x_m: f32, z_m: f32) -> Option<Cell> {
    let to_cm = |m: f32| {
        let cm = (f64::from(m) * 100.0).floor();
        (cm >= f64::from(i32::MIN) && cm <= f64::from(i32::MAX)).then_some(cm as i32)
    };
    Some(WorldPosition::from_cm(to_cm(x_m)?, to_cm(z_m)?)?.cell())
}

/// The closest visible structure wins. Ignore buried parts of foundations.
pub fn pick(scene: &Scene, ray: &Ray, ground: Vec3) -> Option<Cell> {
    scene
        .pickables
        .iter()
        .filter_map(|p| p.bounds.hit(ray).map(|t| (t, p.cell)))
        .filter(|(t, _)| ray.origin[1] + ray.dir[1] * t >= ground[1] - 0.01)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, cell)| cell)
        .or_else(|| cell_at(ground[0], ground[2]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::Camera;

    #[test]
    fn cell_and_chunk_boundaries_and_off_map_points() {
        let c = |x, z| cell_at(x, z).map(|c| c.coordinates());
        assert_eq!(c(15.999, 0.0), Some((0, 0)));
        assert_eq!(c(16.0, 16.0), Some((1, 1)));
        assert_eq!(c(639.99, 0.0), Some((39, 0)));
        assert_eq!(cell_at(640.0, 0.0).unwrap().chunk_address(), (1, 0));
        assert_eq!(cell_at(0.0, 640.0).unwrap().chunk_address(), (25, 0));
        assert_eq!(c(15_999.99, 15_999.99), Some((999, 999)));
        for (x, z) in [(-0.01, 5.0), (5.0, -0.01), (16_000.0, 5.0), (5.0, 16_000.0)] {
            assert_eq!(cell_at(x, z), None);
        }
        assert_eq!(cell_at(f32::NAN, 0.0), None);
        assert_eq!(cell_at(f32::INFINITY, 0.0), None);
    }

    #[test]
    fn ground_picking_through_the_camera_respects_boundaries() {
        let scene = Scene {
            tick: Tick::ZERO,
            instances: vec![],
            pickables: vec![],
        };
        let cam = Camera::new(terrain::point(640.0, 640.0), 30.0, 1200, 800);
        for (p, expect) in [
            ([639.95, 0.0, 639.95], (39, 39)),
            ([640.05, 0.0, 639.95], (40, 39)),
            ([640.05, 0.0, 640.05], (40, 40)),
            ([623.95, 0.0, 630.0], (38, 39)),
        ] {
            let (px, py) = cam.project(terrain::point(p[0], p[2]));
            let cell = pick(&scene, &cam.ray(px, py), cam.ground_point(px, py)).unwrap();
            assert_eq!(cell.coordinates(), expect, "{p:?}");
        }
        let edge = Camera::new(terrain::point(0.0, 0.0), 30.0, 1200, 800);
        let (px, py) = edge.project(terrain::point(-1.0, 3.0));
        assert_eq!(
            pick(&scene, &edge.ray(px, py), edge.ground_point(px, py)),
            None
        );
    }

    #[test]
    fn roof_occludes_the_ground_behind_it() {
        // A tall box on (101, 101). Its roof hides ground that belongs to a cell further north-west.
        let h = terrain::height(1624.0, 1624.0);
        let tall = boxed(
            [1617.0, h, 1617.0],
            [1631.0, h + 15.0, 1631.0],
            VisualKey::Apartment,
            Layer::Opaque,
        );
        let scene = Scene {
            tick: Tick::ZERO,
            instances: vec![tall],
            pickables: vec![Pickable {
                bounds: Aabb::of(&tall),
                cell: Cell::new(101, 101).unwrap(),
            }],
        };
        let cam = Camera::new([1624.0, h, 1624.0], 40.0, 1200, 800);
        let (px, py) = cam.project([1618.0, h + 15.0, 1618.0]);
        let ground = cam.ground_point(px, py);
        assert_ne!(
            cell_at(ground[0], ground[2]).unwrap().coordinates(),
            (101, 101)
        );
        let hit = pick(&scene, &cam.ray(px, py), ground).unwrap();
        assert_eq!(hit.coordinates(), (101, 101));
        // A nearer box in front wins over the roof.
        let front = boxed(
            [1633.0, h, 1633.0],
            [1647.0, h + 15.0, 1647.0],
            VisualKey::Apartment,
            Layer::Opaque,
        );
        let mut scene = scene;
        scene.pickables.push(Pickable {
            bounds: Aabb::of(&front),
            cell: Cell::new(102, 102).unwrap(),
        });
        let (px, py) = cam.project([1634.0, h + 5.0, 1634.0]);
        let ray = cam.ray(px, py);
        let behind = scene.pickables[0].bounds.hit(&ray);
        assert!(behind.is_some(), "ray also crosses the far box");
        assert_eq!(
            pick(&scene, &ray, cam.ground_point(px, py))
                .unwrap()
                .coordinates(),
            (102, 102)
        );
    }

    #[test]
    fn construction_height_comes_from_ticks() {
        let t = |n| Tick::ZERO.checked_add(n).unwrap();
        assert_eq!(floors_built(t(61), t(61), t(141)), 1);
        assert_eq!(floors_built(t(100), t(61), t(141)), 3);
        assert_eq!(floors_built(t(141), t(61), t(141)), FLOORS);
        assert_eq!(floors_built(t(500), t(61), t(141)), FLOORS);
        assert_eq!(floors_built(t(5), t(5), t(5)), 1);
    }

    #[test]
    fn chunk_ranges_cover_borders_and_reject_off_map() {
        assert_eq!(chunks_in(639.0, 639.0, 641.0, 641.0), vec![0, 1, 25, 26]);
        assert_eq!(chunks_in(-50.0, -50.0, 10.0, 10.0), vec![0]);
        assert_eq!(chunks_in(15_990.0, 0.0, 20_000.0, 1.0), vec![24]);
        assert!(chunks_in(-100.0, 0.0, -1.0, 10.0).is_empty());
        assert!(chunks_in(16_000.0, 0.0, 16_100.0, 10.0).is_empty());
        assert_eq!(chunks_in(0.0, 0.0, 16_000.0, 16_000.0).len(), 625);
    }

    #[test]
    fn preview_tiles_a_long_road_without_exceeding_the_mesh() {
        let mut scene = Scene {
            tick: Tick::ZERO,
            instances: vec![],
            pickables: vec![],
        };
        let area = Area::new(Cell::new(5, 30).unwrap(), Cell::new(205, 30).unwrap()).unwrap();
        preview(&mut scene, area);
        let mut next = 5.0 * LOT;
        for patch in scene.instances {
            let b = Aabb::of(&patch);
            assert_eq!(b.min[0], next);
            assert!(b.max[0] - b.min[0] <= CHUNK_SIDE as f32 * LOT);
            assert_eq!(b.max[2] - b.min[2], LOT);
            next = b.max[0];
        }
        assert_eq!(next, 206.0 * LOT);
    }

    #[test]
    fn trees_keep_clear_of_plans_buildings_and_selection() {
        let sim = simulation::Simulation::from_toml(simulation::TERM_SCENARIO, None).unwrap();
        let snapshot = sim.snapshot();
        let c = Camera::new(terrain::point(1450.0, 1550.0), 220.0, 1600, 900);
        let params = ViewParams::from_camera(&c);
        let mut cache = LandCache::default();
        let original = build(&snapshot, &mut cache, &params, None);
        let mut first = None;
        for tree in original
            .instances
            .iter()
            .filter(|v| v.key == VisualKey::Tree)
        {
            let [x, y, z] = tree.center;
            let cell = cell_at(x, z).unwrap();
            assert_eq!(terrain::height(x, z), y);
            assert_eq!(
                snapshot.land_use().at(cell),
                game_core::grid::CellUse::Unzoned
            );
            assert!(snapshot.world_view().parcel(cell).occupant.is_none());
            first.get_or_insert(cell);
        }
        let selected = first.expect("wooded outskirts");
        let after = build(&snapshot, &mut cache, &params, Some(selected));
        assert!(!after.instances.iter().any(
            |v| v.key == VisualKey::Tree && cell_at(v.center[0], v.center[2]) == Some(selected)
        ));
        assert_eq!(original, build(&snapshot, &mut cache, &params, None));
    }

    #[test]
    fn finished_buildings_use_models_inside_their_lots_facing_the_street() {
        let sim = simulation::Simulation::from_toml(simulation::TERM_SCENARIO, None).unwrap();
        let snapshot = sim.snapshot();
        let home = snapshot.nations()[0];
        let town = snapshot.town(home).unwrap();
        let first = town.iter().next().unwrap().cell;
        let (x, z) = cell_origin(first);
        let camera = Camera::new(terrain::point(x + 8.0, z + 8.0), 60.0, 1600, 900);
        let near = ViewParams::from_camera(&camera);
        assert_eq!(near.detail, Detail::Near);
        let catalog = crate::models::Catalog::load().unwrap();
        let mut cache = LandCache::default();
        let scene = build_with(&snapshot, &mut cache, &near, None, Some(&catalog));
        let plan = snapshot.land_use();
        let mut seen = std::collections::BTreeSet::new();
        let mut facings = std::collections::BTreeSet::new();
        for i in &scene.instances {
            let VisualKey::Building { model, facing } = i.key else {
                continue;
            };
            seen.insert(model);
            let b = Aabb::of(i);
            let cell = cell_at(i.center[0], i.center[2]).unwrap();
            let (x, z) = cell_origin(cell);
            assert!(b.min[0] >= x && b.max[0] <= x + LOT, "{cell:?}");
            assert!(b.min[2] >= z && b.max[2] <= z + LOT, "{cell:?}");
            assert_eq!(i.half, facing.extents(catalog.mesh(model).half));
            assert!((b.min[1] - terrain::pad(x + 8.0, z + 8.0).1).abs() < 1e-3);
            // The glazed front faces the camera, toward a road on that side.
            let front = facing.rotate([0.0, 0.0, 1.0]);
            assert!(
                front[0] >= 0.0 && front[2] >= 0.0,
                "{cell:?} turns its back"
            );
            let road = |dx: f32, dz: f32| {
                cell_at(x + 8.0 + dx * LOT, z + 8.0 + dz * LOT)
                    .is_some_and(|c| matches!(plan.at(c), CellUse::Road | CellUse::RoadWorks))
            };
            if road(0.0, 1.0) || road(1.0, 0.0) {
                assert!(
                    road(front[0], front[2]),
                    "{cell:?} faces away from its road"
                );
            }
            facings.insert(facing);
            let pick = scene.pickables.iter().find(|p| p.cell == cell).unwrap();
            assert!(pick.bounds.max[1] >= b.max[1] && pick.bounds.min[1] <= b.min[1]);
        }
        assert_eq!(seen, Model::ALL.into_iter().collect());
        assert_eq!(
            facings.into_iter().collect::<Vec<_>>(),
            [Facing::SOUTH, Facing::EAST]
        );
        let boxes = build_with(&snapshot, &mut cache, &near, None, None);
        assert!(
            !boxes
                .instances
                .iter()
                .any(|i| matches!(i.key, VisualKey::Building { .. }))
        );
        assert_eq!(boxes.pickables.len(), scene.pickables.len());
        // From afar each model is one block with the model's height.
        let far = ViewParams {
            detail: Detail::Far,
            ..near
        };
        let blocks = build_with(&snapshot, &mut cache, &far, None, Some(&catalog));
        let top = |s: &Scene, cell| {
            s.pickables
                .iter()
                .find(|p| p.cell == cell)
                .map(|p| p.bounds.max[1])
                .unwrap()
        };
        for i in &scene.instances {
            if matches!(i.key, VisualKey::Building { .. }) {
                let cell = cell_at(i.center[0], i.center[2]).unwrap();
                assert!((top(&blocks, cell) - top(&scene, cell)).abs() < 1e-3);
            }
        }
    }

    #[test]
    fn camera_culls_chunks_and_switches_detail() {
        let home = Camera::new(terrain::point(1608.0, 1608.0), 28.0, 1600, 900);
        let near = ViewParams::from_camera(&home);
        assert_eq!(near.detail, Detail::Near);
        assert!(near.chunks.contains(&52) && near.chunks.len() <= 4);
        let whole = Camera::new([8000.0, 0.0, 8000.0], 7000.0, 1600, 900);
        let far = ViewParams::from_camera(&whole);
        assert_eq!(far.detail, Detail::Far);
        assert_eq!(far.chunks.len(), 625);
        assert!(far.outline > 16.0, "selection stays visible from afar");
    }
}
