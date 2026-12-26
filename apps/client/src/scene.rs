//! Translate an immutable snapshot into structures, terrain patches and vegetation.
//! Visual keys and dimensions are presentation choices. They never feed back
//! into a footprint, tick or save.
use crate::{
    atlas::{Atlas, Chart},
    buildings::{self, site::Ground},
    camera::{Camera, Ray, Vec3},
    companies::{self, Look, Paint},
    construction::{self, Tower, Works},
    crowd,
    drafting::Marks,
    flora,
    harbour::{Footprint, Harbour, Lorries, Rounds},
    homes::place::Home,
    land::{self, LandCache, Neighbourhood},
    models::{CATALOG, Catalog, Country, Item, Model, Part, Pose, Use},
    paving::{Garden, Paving},
    plants::Plant,
    queues::Stream,
    roads::{self, Hop, Local, Patch, Plot, Shape, Span},
    ships::Line,
    terrain,
    traffic::Driven,
    trips::Town,
    woods::Lot,
    yard::Yard,
};
use game_core::{
    Tick,
    commands::Zone,
    grid::{CELL_METRES, CELLS_PER_CHUNK, CHUNK_SIDE, CHUNKS_PER_SIDE, Cell, WorldPosition},
    net::Piece as Stretch,
    road::{Course, RoadKind},
};
use simulation::{Snapshot, Structure, StructureState};
use std::{collections::HashMap, ops::Range, sync::Arc};

/// Asset key. Independent of entity, nation and definition IDs.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum VisualKey {
    /// Territory colour by the nation's position in the snapshot, not its ID.
    Land {
        palette: u8,
        buildable: bool,
    },
    /// The sea, lakes and rivers of a chunk, in one sheet.
    Water,
    Limestone,
    Steel,
    /// The head of a street lamp.
    Lamp,
    Balcony,
    /// The ground of a lot. It reaches under the verge of the road beside it.
    Paving(Paving),
    Lawn,
    /// The lawn and the beds within the walls of a garden.
    Garden(Garden),
    Foundation,
    /// The same under a building whose lot slopes, with the ground of the lot on it.
    Terrace(Paving),
    Frame,
    Scaffold,
    Apartment,
    /// A finished structure drawn with a building model, or one storey of it.
    /// Its box is the mesh's bounds.
    Building {
        model: Model,
        /// The mesh, by its place in the design.
        piece: u8,
        /// Floors below it.
        floor: u8,
        paint: Paint,
    },
    /// A large [building](crate::buildings) that the client makes itself, by the
    /// number of its shape. The roof's colour is that of its glass.
    Made {
        shape: u16,
        paint: Paint,
    },
    /// A plain block of a distant building, in the building's colour.
    Distant {
        face: Face,
        colour: u32,
    },
    Workplace,
    /// A wire between two poles, with a slope as a part of a bridge has.
    Wire {
        slope: i16,
    },
    /// A concrete or steel part of a [bridge](crate::bridgework). It climbs
    /// along its length by its slope over [`Self::SLOPE`].
    Bridge {
        steel: bool,
        slope: i16,
    },
    /// A design that [bends](crate::bridgework) along a piece of road.
    Bent {
        model: Model,
        bend: Bend,
    },
    /// One of our [plants](crate::plants), in the colours of its leaves and
    /// flowers. Its box stands on the ground.
    Plant {
        plant: Plant,
        leaf: u32,
        petal: u32,
    },
    /// Long [grass](crate::render) in a square of a meadow. Its box lies level around
    /// the ground, and each bit is a part of it where grass may stand.
    Meadow {
        parts: u16,
    },
    ContactShadow,
    Selection,
    /// The paint of a [road](crate::roads). Its shapes are not instances.
    Road,
    Clinic,
    /// A workplace industry built.
    Factory,
    /// The square of a lot beside a road, in the colour of its zone. It is lit
    /// where a zone tool would paint it.
    Lot {
        zone: Zone,
        lit: bool,
    },
    /// Land value map band, from 0, the poorest, to `VALUE_BANDS - 1`.
    LandValue(u8),
    /// The lot that a building would take.
    Preview,
    /// The harbour of a town that would be founded here. Red where it cannot be.
    TownSite {
        fits: bool,
    },
    /// Over a building that goes when the order is given.
    Razed,
    /// Ground between two sides that lean, as along a bend. On the east and on the
    /// west of ground that faces south they lead outward from the front to the back,
    /// by `lean` over [`Self::LEAN`] for each metre.
    Wedge {
        ground: Flat,
        lean: [i16; 2],
    },
    /// The rectangle of a drag that paints zones.
    Marquee,
    /// The paint of [traffic](crate::traffic). Vehicles are not instances of
    /// the scene: the renderer finds where they are for each frame.
    Vehicle,
    /// The skin and clothes of [the crowd](crate::crowd). Like vehicles, people
    /// are placed by the renderer for each frame.
    Walker,
    /// Someone on open ground, who stays there. `turn` is in 256ths of a
    /// circle from the south toward the east. Ambient only.
    Person {
        pose: Pose,
        turn: u8,
        country: Country,
    },
}

/// How a piece of a bridge follows its road from one end to the other. Its box is as
/// long as the piece, and its slope is that of the road.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Bend {
    /// Metres up for each one along, over [`VisualKey::SLOPE`].
    pub slope: i16,
    /// Metres that each end leads on for each one to the side, over the same.
    pub ends: [i16; 2],
    /// Millimetres at both ends: half of the width that it is stretched to, or how far
    /// to the side it stands if it keeps its shape.
    pub aside: [i16; 2],
    pub stretch: bool,
}

/// The ground that may lie between sides that lean.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Flat {
    Paving(Paving),
    Lawn,
    Garden(Garden),
    Lot { zone: Zone, lit: bool },
    Preview,
    Razed,
}

/// What the shader draws on a distant block.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Face {
    /// Windows of homes.
    Homes,
    /// Windows of offices and shops.
    Work,
    Plain,
    /// A pitched roof.
    Roof,
    /// A video wall. The number of its clip stands in place of a colour, and
    /// from 256 what a whole wall of lamps shows.
    Screen,
}

impl VisualKey {
    pub const SLOPE: f32 = 8192.0;
    pub const LEAN: f32 = 2048.0;

    /// The same ground between sides that lead outward by so many metres for each
    /// metre from its front to its back.
    pub fn leaning(self, lean: [f32; 2]) -> Self {
        let ground = match self {
            Self::Paving(own) => Flat::Paving(own),
            Self::Lawn => Flat::Lawn,
            Self::Garden(own) => Flat::Garden(own),
            Self::Lot { zone, lit } => Flat::Lot { zone, lit },
            Self::Preview => Flat::Preview,
            Self::Razed => Flat::Razed,
            _ => return self,
        };
        // Twelve bits for each side reach the shader.
        let lean = lean.map(|l| (l * Self::LEAN).round().clamp(-2047.0, 2047.0) as i16);
        Self::Wedge { ground, lean }
    }

    /// The same ground between parallel sides.
    pub fn upright(self) -> Self {
        match self {
            Self::Wedge { ground, .. } => match ground {
                Flat::Paving(own) => Self::Paving(own),
                Flat::Lawn => Self::Lawn,
                Flat::Garden(own) => Self::Garden(own),
                Flat::Lot { zone, lit } => Self::Lot { zone, lit },
                Flat::Preview => Self::Preview,
                Flat::Razed => Self::Razed,
            },
            key => key,
        }
    }

    /// The key without what only the shader needs, such as its colours.
    pub fn material(self) -> Self {
        match self {
            Self::Wedge { .. } => self.upright().material(),
            Self::Paving(_) => Self::Paving(Paving::default()),
            Self::Garden(_) => Self::Garden(Garden::default()),
            Self::Terrace(_) => Self::Foundation,
            Self::Person { .. } => Self::Walker,
            Self::Building { .. } | Self::Made { .. } | Self::Bent { .. } => Self::Building {
                model: Model::ALL[0],
                piece: 0,
                floor: 0,
                paint: Paint::default(),
            },
            Self::Distant { .. } => Self::Distant {
                face: Face::Plain,
                colour: 0,
            },
            Self::Bridge { steel, .. } => Self::Bridge { steel, slope: 0 },
            Self::Wire { .. } => Self::Wire { slope: 0 },
            Self::Plant { .. } => Self::Plant {
                plant: Plant::ALL[0],
                leaf: 0,
                petal: 0,
            },
            Self::Meadow { .. } => Self::Meadow { parts: 0 },
            key => key,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Layer {
    Opaque,
    /// Blended after opaque geometry without writing depth.
    Overlay,
}

/// Box bounds, or a draped rectangle, in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Instance {
    pub center: Vec3,
    pub half: Vec3,
    /// How far it is turned about the vertical, from the south toward the
    /// east, in radians. `half` is measured before the turn.
    pub turn: f32,
    pub key: VisualKey,
    pub layer: Layer,
}

/// Turn a vector about the vertical as `turn` in WGSL does.
pub fn turned([x, y, z]: Vec3, turn: f32) -> Vec3 {
    let (s, c) = turn.sin_cos();
    [x * c + z * s, y, z * c - x * s]
}

/// Half of the upright box around a turned one.
pub fn extents([x, y, z]: Vec3, turn: f32) -> Vec3 {
    let (s, c) = turn.sin_cos();
    let (s, c) = (s.abs(), c.abs());
    [x * c + z * s, y, z * c + x * s]
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    pub fn of(i: &Instance) -> Self {
        let half = extents(i.half, i.turn);
        Self {
            min: [0, 1, 2].map(|a| i.center[a] - half[a]),
            max: [0, 1, 2].map(|a| i.center[a] + half[a]),
        }
    }

    pub fn union(self, o: Self) -> Self {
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
#[derive(Clone, Debug, PartialEq)]
pub struct Pickable {
    pub bounds: Aabb,
    pub cell: Cell,
    /// All lots under a building that covers several. The one nearest to where
    /// a ray meets it is picked.
    pub lots: Vec<(Cell, [f32; 2])>,
    /// Its instances in the scene. Domes, masts and setbacks leave much of the
    /// box empty, so a ray must meet a building model itself.
    pub parts: Range<usize>,
}

impl Pickable {
    fn hit(&self, ray: &Ray, instances: &[Instance]) -> Option<f32> {
        let outer = self.bounds.hit(ray)?;
        let Some(catalog) = CATALOG.as_ref() else {
            return Some(outer);
        };
        let mut models = instances[self.parts.clone()]
            .iter()
            .filter(|i| {
                let key = i.key;
                matches!(key, VisualKey::Building { .. } | VisualKey::Made { .. })
            })
            .peekable();
        if models.peek().is_none() {
            return Some(outer);
        }
        models
            .filter_map(|i| {
                Aabb::of(i).hit(ray)?;
                let from = [0, 1, 2].map(|a| ray.origin[a] - i.center[a]);
                let own = Ray {
                    origin: turned(from, -i.turn),
                    dir: turned(ray.dir, -i.turn),
                };
                match i.key {
                    VisualKey::Building { model, piece, .. } => {
                        catalog.mesh(model, piece).hit(&own)
                    }
                    VisualKey::Made { shape, .. } => buildings::shape(shape).mesh.hit(&own),
                    _ => None,
                }
            })
            .min_by(f32::total_cmp)
    }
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
/// Beyond this scale a tuft of grass is a speck, and the ground alone shows it.
const GRASS_METRES_PER_PIXEL: f32 = 0.10;
/// Beyond this scale a tree stands for a few.
const WOODS_METRES_PER_PIXEL: f32 = 0.9;
/// Beyond this scale terrain shading alone represents the forest.
const TREE_METRES_PER_PIXEL: f32 = 2.5;
/// Structures can rise above the ground of their chunk and still be visible.
pub const CULL_MARGIN: f32 = 135.0;
/// Metres around the focus within which chunks count though they are out of view.
const BESIDE: f32 = 170.0;
/// The same only while half the height of the view is less than this.
const BESIDE_HALF_HEIGHT: f32 = 160.0;
const OUTLINE_PIXELS: f32 = 3.0;
/// Outline widths step by this ratio so zooming rebuilds the scene rarely.
const OUTLINE_STEP: f32 = 1.25;

/// One visible chunk and how much to draw in it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ChunkView {
    pub index: usize,
    pub detail: Detail,
    pub trees: Trees,
    /// Whether wild grass is large enough to see.
    pub grass: bool,
    /// Out of view, and there only for mirrors and shadows.
    pub beside: bool,
}

/// How many trees to draw in a chunk.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Trees {
    None,
    /// One for the few on a lot.
    Few,
    All,
}

/// Presentation inputs derived from the camera. Rebuild when they change.
#[derive(Clone, Debug, PartialEq)]
pub struct ViewParams {
    /// Chunks in the view and within haze range, in row-major order, and those
    /// just outside it that glass in the view may mirror and whose shadows reach
    /// it. Detail follows the scale at each chunk's nearest point to the eye.
    pub chunks: Vec<ChunkView>,
    /// The finest detail in view.
    pub detail: Detail,
    /// Selection outline width in metres. Grows when zoomed out.
    pub outline: f32,
}

impl ViewParams {
    pub fn from_camera(camera: &Camera) -> Self {
        let frustum = camera.frustum();
        let eye = camera.eye();
        let (angle, reach) = (camera.pixel_angle(), camera.view_distance());
        let steepest = camera.steepest_sine();
        let size = (CHUNK_SIDE * CELL_METRES) as f32;
        let per_side = CHUNKS_PER_SIDE as usize;
        // From high above nobody sees what a window mirrors.
        let near = if camera.half_height() < BESIDE_HALF_HEIGHT {
            BESIDE
        } else {
            0.0
        };
        let focus = camera.focus();
        let beside = |min: Vec3, max: Vec3| {
            near > 0.0
                && [0, 2]
                    .iter()
                    .all(|&a| focus[a] > min[a] - near && focus[a] < max[a] + near)
        };
        let chunks: Vec<_> = (0..per_side * per_side)
            .filter_map(|index| {
                let (low, high) = terrain::chunk_range(index);
                let min = [
                    (index % per_side) as f32 * size,
                    low,
                    (index / per_side) as f32 * size,
                ];
                let max = [min[0] + size, high + CULL_MARGIN, min[2] + size];
                let in_view = frustum.intersects(min, max);
                if !in_view && !beside(min, max) {
                    return None;
                }
                let ground = [max[0], high, max[2]];
                let nearest: Vec3 = [0, 1, 2].map(|a| eye[a].clamp(min[a], ground[a]));
                let gap = [0, 1, 2].map(|a| nearest[a] - eye[a]);
                let distance = (gap[0] * gap[0] + gap[1] * gap[1] + gap[2] * gap[2]).sqrt();
                if distance > reach {
                    return None;
                }
                // Ground right below the eye is out of view: nothing in the
                // chunk is seen closer than its drop along the steepest ray.
                let seen = distance.max((eye[1] - high) / steepest);
                let scale = seen * angle;
                if !in_view {
                    // Plain blocks do for a mirror and a shadow.
                    return Some(ChunkView {
                        index,
                        detail: Detail::Far,
                        trees: Trees::None,
                        grass: false,
                        beside: true,
                    });
                }
                Some(ChunkView {
                    index,
                    detail: if scale <= NEAR_METRES_PER_PIXEL {
                        Detail::Near
                    } else {
                        Detail::Far
                    },
                    trees: match scale {
                        ..WOODS_METRES_PER_PIXEL => Trees::All,
                        ..TREE_METRES_PER_PIXEL => Trees::Few,
                        _ => Trees::None,
                    },
                    grass: scale <= GRASS_METRES_PER_PIXEL,
                    beside: false,
                })
            })
            .collect();
        let detail = if chunks.iter().any(|c| c.detail == Detail::Near) {
            Detail::Near
        } else {
            Detail::Far
        };
        let wide = (camera.metres_per_pixel() * OUTLINE_PIXELS / OUTLINE).max(1.0);
        let steps = (wide.ln() / OUTLINE_STEP.ln() - 1e-4).ceil().max(0.0);
        Self {
            chunks,
            detail,
            outline: OUTLINE * OUTLINE_STEP.powi(steps as i32),
        }
    }
}

pub const LOT: f32 = CELL_METRES as f32;
const FOOTPRINT_HALF: f32 = 7.0;
const FLOOR_HEIGHT: f32 = 3.0;
const WORKPLACE_FLOORS: u64 = 2;
const OUTLINE: f32 = 0.35;
/// Direction toward the sun, shared with the shader.
/// It lights both sides of a building that the opening view shows.
pub const SUN: Vec3 = [0.27, 0.80, 0.66];

#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    pub tick: Tick,
    pub instances: Vec<Instance>,
    /// The surface of the roads, and what the patches of it consist of.
    pub roads: Vec<Patch>,
    /// The surface on bridges.
    pub spans: Vec<Span>,
    /// The same of roads that the player is drawing.
    pub plan: Vec<Patch>,
    pub plan_spans: Vec<Span>,
    pub shapes: Vec<Shape>,
    pub walkers: Vec<Walker>,
    /// The streams of all roads.
    pub streams: Arc<Vec<Stream>>,
    /// The places between which people drive, and the chunks drawn with all on their lots.
    pub places: Arc<Town>,
    pub near: Vec<usize>,
    /// Cars that stand still.
    pub parked: Vec<Driven>,
    /// Those who call at a harbour, one for each in view.
    pub callers: Vec<Arc<Rounds>>,
    /// The ships of all harbours, in view or not: they come from afar.
    pub ships: Arc<Vec<Line>>,
    /// The lorries of all harbours, and how many of each there is work for.
    pub yards: Arc<Vec<(Arc<Lorries>, usize)>>,
    /// The ground under the harbours in view.
    pub quays: Vec<Footprint>,
    /// The cranes of the building sites.
    pub towers: Vec<Tower>,
    pub pickables: Vec<Pickable>,
    /// Borders and what the ground is coloured for. None without a map.
    pub chart: Option<Chart>,
    /// How close buildings stand, as [`crate::town::Town`] has it. None in a picture.
    pub town: Option<Arc<Vec<u8>>>,
}

impl Scene {
    /// A still scene of these things alone, without roads or people.
    pub fn of(instances: Vec<Instance>, pickables: Vec<Pickable>) -> Self {
        Self {
            tick: Tick::ZERO,
            instances,
            roads: Vec::new(),
            spans: Vec::new(),
            plan: Vec::new(),
            plan_spans: Vec::new(),
            shapes: Vec::new(),
            walkers: Vec::new(),
            streams: Arc::default(),
            places: Arc::default(),
            near: Vec::new(),
            parked: Vec::new(),
            callers: Vec::new(),
            ships: Arc::default(),
            yards: Arc::default(),
            quays: Vec::new(),
            towers: Vec::new(),
            pickables,
            chart: None,
            town: None,
        }
    }
}

/// Those who walk through one road cell on one side of the road. They move
/// with the presentation clock. Ambient only.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Walker {
    pub hop: Hop,
    /// Metres from one to the next on a usual late morning.
    pub spacing: u8,
    pub country: Country,
    /// Where others stay beside it.
    pub narrows: crowd::Narrows,
}

pub fn cell_origin(cell: Cell) -> (f32, f32) {
    let (x, z) = cell.origin().centimetres();
    (x as f32 / 100.0, z as f32 / 100.0)
}

pub(crate) fn boxed(min: Vec3, max: Vec3, key: VisualKey, layer: Layer) -> Instance {
    Instance {
        center: [0, 1, 2].map(|a| (min[a] + max[a]) * 0.5),
        half: [0, 1, 2].map(|a| (max[a] - min[a]) * 0.5),
        turn: 0.0,
        key,
        layer,
    }
}

/// Floors of a plain block of offices, without a model. They vary by cell.
fn opening_floors(cell: Cell) -> u64 {
    let (x, z) = cell.coordinates();
    let mixed = (x.wrapping_mul(73_856_093) ^ z.wrapping_mul(19_349_663)) >> 4;
    3 + u64::from(mixed % 7)
}

/// Where a lot lies: turned to the road beside it, or square to the map behind
/// the houses, where a stable hash picks one of the two sides that the camera
/// sees by default.
pub fn plot(roads: &crate::roads::Roads, cell: Cell) -> Plot {
    roads.plot(cell).unwrap_or_else(|| {
        let (x, z) = cell.coordinates();
        let east = (x.wrapping_mul(31) ^ z.wrapping_mul(17)) >> 2 & 1;
        let (left, top) = cell_origin(cell);
        let at = [left + LOT / 2.0, top + LOT / 2.0];
        Plot::pad(at, east as f32 * std::f32::consts::FRAC_PI_2)
    })
}

/// The cells up to `reach` away from one, and itself.
pub fn neighbours(cell: Cell, reach: u32) -> impl Iterator<Item = Cell> {
    let (x, z) = cell.coordinates();
    let side = move |a: u32| a.saturating_sub(reach)..=a + reach;
    side(z).flat_map(move |z| side(x).filter_map(move |x| Cell::new(x, z)))
}

/// Turn what was built square to the map around the middle of its lot.
pub fn turn(parts: &mut [Instance], plot: Plot) {
    let [x, z] = plot.at;
    for part in parts {
        let [cx, y, cz] = part.center;
        let [dx, _, dz] = turned([cx - x, 0.0, cz - z], plot.turn);
        part.center = [x + dx, y, z + dz];
        part.turn += plot.turn;
    }
}

/// Floors of a plain block of homes, without a model.
fn home_floors(slots: u32) -> u64 {
    match slots {
        0..=2 => 2,
        3..=7 => 3,
        8..=14 => 5,
        15..=29 => 8,
        _ => 14,
    }
}

/// A finished building on level ground at height zero, with its front to the
/// south: its meshes, or the plain blocks that stand for them from afar.
pub fn building(
    out: &mut Vec<Instance>,
    catalog: &Catalog,
    look: Look,
    [cx, cz]: [f32; 2],
    near: bool,
) {
    let design = catalog.design(look.model);
    let mut stand = |[dx, y, dz]: Vec3, half, key| {
        out.push(Instance {
            center: [cx + dx, y, cz + dz],
            half,
            turn: 0.0,
            key,
            layer: Layer::Opaque,
        });
    };
    if !near {
        for block in design.far(look.floors) {
            let face = match look.model.use_() {
                _ if block.part == Part::Roof => Face::Roof,
                _ if block.part == Part::Screen => Face::Screen,
                Use::Homes => Face::Homes,
                Use::Work => Face::Work,
                Use::Service => Face::Plain,
            };
            let colour = match block.part {
                Part::Screen => look.paint.show.into(),
                _ => look.paint.of(block.coat),
            };
            stand(
                block.center,
                block.half,
                VisualKey::Distant { face, colour },
            );
        }
        return;
    }
    // A plinth fills the slope under the model's level base.
    let [x, _, z] = design.meshes[0].half;
    stand([0., 0.01, 0.], [x, 0.01, z], VisualKey::Foundation);
    for place in design.place(look.floors, look.first) {
        let mesh = catalog.mesh(look.model, place.piece);
        let key = VisualKey::Building {
            model: look.model,
            piece: place.piece,
            floor: place.floor,
            paint: look.paint,
        };
        stand([0., place.height + mesh.rise, 0.], mesh.half, key);
    }
    for place in design.place(look.floors, look.first) {
        for mark in design.marks.iter().filter(|m| m.piece == place.piece) {
            if let Item::Plant(grown) = mark.item {
                let [x, y, z] = mark.at;
                out.push(grown.stand([cx + x, place.height + y, cz + z], mark.turn));
            }
        }
    }
}

/// The lowest and highest ground under a lot.
pub fn relief(plot: Plot) -> (f32, f32) {
    relief_within(plot, plot.size.map(|s| 0.48 * s))
}

/// The lowest and highest ground up to `half` metres from the middle, along the
/// road and away from it.
pub fn relief_within(plot: Plot, half: [f32; 2]) -> (f32, f32) {
    let step = |i: usize, a: usize| (i as f32 / 2.0 - 1.0) * half[a];
    let points = (0..25).map(|i| plot.place([step(i % 5, 0), step(i / 5, 1)]));
    points
        .map(|[x, z]| terrain::height(x, z))
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), h| {
            (low.min(h), high.max(h))
        })
}

/// A lot that falls less than this, in metres, is level ground.
const LEVEL: f32 = 0.03;

/// The soft shade where walls meet the ground, around `[west, north, east, south]` of
/// a middle.
pub fn contact([x, z]: [f32; 2], [x0, z0, x1, z1]: [f32; 4]) -> Instance {
    boxed(
        [x + x0 - 1.5, 0.01, z + z0 - 1.5],
        [x + x1 + 1.5, 0.03, z + z1 + 1.5],
        VisualKey::ContactShadow,
        Layer::Overlay,
    )
}

/// Raise the parts of a lot to its level pad and fill the slope below it.
/// Returns the height of the pad.
pub fn settle(parts: &mut [Instance], plot: Plot) -> f32 {
    let (low, high) = relief(plot);
    lift(parts, low, high);
    high
}

/// Raise the parts from the ground at zero to `high`, and fill the slope below
/// them down to `low`.
pub fn lift(parts: &mut [Instance], low: f32, high: f32) {
    for part in parts {
        part.center[1] += high;
        let model = matches!(
            part.key,
            VisualKey::Building { .. } | VisualKey::Made { .. } | VisualKey::Plant { .. }
        );
        if !model && (part.center[1] - part.half[1] - high).abs() < 0.001 {
            part.center[1] -= (high - low) * 0.5;
            part.half[1] += (high - low) * 0.5;
        }
    }
}

/// A large building on its site, with its lots, trees and what a click finds.
pub fn large(
    site: &buildings::Placed,
    ChunkView { detail, trees, .. }: ChunkView,
    instances: &mut Vec<Instance>,
    pickables: &mut Vec<Pickable>,
) {
    let plot = site.ground.plot();
    let [x, z] = plot.at;
    let [w, d] = site.ground.size.map(|s| s * 0.5);
    if let (Some(lot), true) = (site.lot, trees != Trees::None) {
        crate::city::lot(instances, lot, site.blueprint.form.homes());
    } else if trees != Trees::None {
        let start = instances.len();
        instances.push(boxed(
            [x - w - site.plaza, 0.0, z - d - site.plaza],
            [x + w + site.plaza, 0.024, z + d + 7.5_f32.max(site.plaza)],
            VisualKey::Paving(Paving::lot(plot.at)),
            Layer::Overlay,
        ));
        turn(&mut instances[start..], plot);
    }
    let shape = buildings::shape(site.shape);
    let start = instances.len();
    let (low, high) = site.relief;
    let foot = Instance {
        center: [x, 0.01, z],
        half: [w - 0.4, 0.01, d - 0.4],
        turn: 0.0,
        key: VisualKey::Foundation,
        layer: Layer::Opaque,
    };
    if trees == Trees::None {
        // Towers are a few pixels wide. Plain blocks need no mesh of their own.
        let face = if site.blueprint.form.homes() {
            Face::Homes
        } else {
            Face::Work
        };
        let colour = site.paint.wall;
        instances.extend(shape.mesh.far.iter().map(|b| Instance {
            center: [x + b.center[0], b.center[1], z + b.center[2]],
            half: b.half,
            key: if b.part == Part::Screen {
                // Past every clip: a building that is one screen.
                let colour = 256 + u32::from(site.paint.show);
                VisualKey::Distant {
                    face: Face::Screen,
                    colour,
                }
            } else {
                VisualKey::Distant { face, colour }
            },
            ..foot
        }));
    } else {
        instances.push(foot);
        instances.push(Instance {
            center: [x, shape.mesh.rise, z],
            half: shape.mesh.half,
            key: VisualKey::Made {
                shape: site.shape,
                paint: site.paint,
            },
            ..foot
        });
    }
    lift(&mut instances[start..], low, high);
    turn(&mut instances[start..], plot);
    let bounds = instances[start..].iter().map(Aabb::of).reduce(Aabb::union);
    pickables.push(Pickable {
        bounds: bounds.expect("a building has parts"),
        cell: site.lots[0].0,
        lots: site.lots.clone(),
        parts: start..instances.len(),
    });
    if detail == Detail::Far {
        return;
    }
    for mark in &shape.marks {
        let [tx, ty, tz] = mark.at;
        let [tx, tz] = plot.place([tx, tz]);
        let at = [tx, high + ty, tz];
        match mark.item {
            Item::Tree { height, radius } => {
                let country = site.blueprint.country;
                instances.push(flora::garden_tree(country, at, height, radius));
            }
            Item::Plant(grown) => instances.push(grown.stand(at, mark.turn + plot.turn)),
            // Before the building, where the ground is not level.
            Item::Person(pose) => {
                let at = [tx, terrain::height(tx, tz) + 0.045, tz];
                let turn = mark.turn + plot.turn;
                instances.push(crowd::stand(pose, at, turn, site.blueprint.country));
            }
            _ => {}
        }
    }
    let start = instances.len();
    instances.push(boxed(
        [x - w - 1.5, 0.01, z - d - 1.5],
        [x + w + 1.5, 0.03, z + d + 1.5],
        VisualKey::ContactShadow,
        Layer::Overlay,
    ));
    turn(&mut instances[start..], plot);
}

/// How many halls stand side by side on a lot.
pub fn halls(lot: Plot) -> u32 {
    // Their walls end this far behind the front of a lot, and half a metre from the
    // sides of their ground.
    let [_, wide] = lot.room(15.0);
    ((wide + 1.0) / Plot::PAD).floor().max(1.0) as u32
}

/// The box around these parts of a building.
pub fn around(parts: &[Instance]) -> Aabb {
    let bounds = parts.iter().map(Aabb::of).reduce(Aabb::union);
    bounds.expect("structure emits geometry")
}

fn structures(
    roads: &crate::roads::Roads,
    catalog: Option<&Catalog>,
    made_from: &Inputs,
    out: &mut Drawing,
) {
    let view = made_from.view;
    let ChunkView { detail, trees, .. } = view;
    // Empty without the catalog.
    let sites = &made_from.sites;
    for site in sites.iter() {
        large(site, view, &mut out.instances, &mut out.pickables);
    }
    let held = |cell| sites.iter().any(|s| s.lots.iter().any(|l| l.0 == cell));
    let homes = made_from.homes_on(roads);
    let mut yards: Vec<Yard> = sites.iter().filter_map(Yard::behind).collect();
    let standing = made_from.standing.iter().filter(|(s, _, _)| !held(s.cell));
    for &(s, works, _) in standing {
        if let (Some(works), Some(catalog)) = (works, catalog) {
            construction::draw(out, catalog, roads, &s, works, view);
            continue;
        }
        let Drawing {
            instances,
            pickables,
            parked,
            ..
        } = &mut *out;
        let lot = plot(roads, s.cell);
        // A house and its yard follow the size of the lot and its tier.
        if let Some(home) = homes.iter().find(|h| h.cell == s.cell) {
            let depth = crate::homes::place::draw(out, home, &homes, view);
            if trees != Trees::None {
                yards.push(Yard::of(&s, lot, depth));
            }
            continue;
        }
        // Works and shops fill the width of their lot with halls side by side.
        let halls = match s.state {
            StructureState::Firm { .. } => halls(lot),
            _ => 1,
        };
        // A house covers what is at the road.
        let plot = lot.front(halls);
        let [cx, cz] = plot.at;
        // Too small to see from where the woods merge into the land.
        if trees != Trees::None {
            let look = companies::look(&s);
            let lawn = look.is_some_and(|l| l.model.has_lawn());
            crate::city::lot(instances, lot, lawn);
            if lawn && let Some((look, catalog)) = look.zip(catalog) {
                let design = catalog.design(look.model);
                for k in 0..halls {
                    let aside = (k as f32 - (halls - 1) as f32 / 2.0) * Plot::PAD;
                    for mark in design.marks.iter().filter(|m| m.piece == 0) {
                        if let Item::Approach { width } = mark.item {
                            crate::city::approach(
                                instances,
                                plot,
                                aside + mark.at[0],
                                mark.at[2],
                                width,
                            );
                        }
                    }
                }
            }
            if works.is_none() {
                yards.push(Yard::of(&s, lot, plot.size[1]));
            }
        }
        let start = instances.len();
        let f = FOOTPRINT_HALF;
        let mut placed_look = None;
        let mut finished = |key, floors: u64| {
            let near = detail == Detail::Near;
            let Some((look, catalog)) = companies::look(&s).zip(catalog) else {
                let h = floors as f32 * FLOOR_HEIGHT;
                let shell = boxed(
                    [cx - f, 0., cz - f],
                    [cx + f, h, cz + f],
                    key,
                    Layer::Opaque,
                );
                crate::city::building(instances, s.cell, shell, near);
                return;
            };
            placed_look = Some(look);
            for k in 0..halls {
                let aside = (k as f32 - (halls - 1) as f32 / 2.0) * Plot::PAD;
                building(instances, catalog, look, [cx + aside, cz], near);
            }
        };
        match s.state {
            StructureState::UnderConstruction { .. } => {
                if let Some(works) = works {
                    construction::boxes(instances, Plot::pad(plot.at, 0.0), works);
                }
            }
            StructureState::Firm {
                sector: game_core::commands::Sector::Industry,
                ..
            } => finished(VisualKey::Factory, 2),
            StructureState::Firm {
                sector: game_core::commands::Sector::Commerce,
                ..
            } => finished(VisualKey::Workplace, WORKPLACE_FLOORS),
            StructureState::Clinic { service, .. } => {
                let floors = match service {
                    game_core::commands::Service::Clinic => 2,
                    game_core::commands::Service::Hospital => 6,
                };
                finished(VisualKey::Clinic, floors)
            }
            StructureState::Completed { slots, .. } => {
                finished(VisualKey::Apartment, home_floors(slots))
            }
            StructureState::Workplace { .. } => {
                finished(VisualKey::Workplace, opening_floors(s.cell) - 1)
            }
        }
        let (low, high) = relief(plot);
        lift(&mut instances[start..], low, high);
        // On level ground nothing but the ground of the lot lies around the walls.
        let mut parts = instances.split_off(start);
        parts.retain_mut(|part| {
            let slab = part.key == VisualKey::Foundation;
            if slab {
                part.key = VisualKey::Terrace(Paving::lot(lot.at));
            }
            !slab || high - low > LEVEL
        });
        instances.append(&mut parts);
        turn(&mut instances[start..], plot);
        let bounds = around(&instances[start..]);
        pickables.push(Pickable {
            bounds,
            cell: s.cell,
            lots: Vec::new(),
            parts: start..instances.len(),
        });
        if detail == Detail::Near {
            if let (Some(look), Some(catalog)) = (placed_look, catalog) {
                let design = catalog.design(look.model);
                let country = Country::of(s.owner);
                let residential = matches!(s.state, StructureState::Completed { .. });
                let (cx_cell, cz_cell) = s.cell.coordinates();
                for k in 0..halls {
                    let aside = (k as f32 - (halls - 1) as f32 / 2.0) * Plot::PAD;
                    for place in design.place(look.floors, look.first) {
                        for (idx, mark) in design
                            .marks
                            .iter()
                            .filter(|m| m.piece == place.piece)
                            .enumerate()
                        {
                            let [mx, my, mz] = mark.at;
                            let [wx, wz] = plot.place([aside + mx, mz]);
                            let at = [wx, high + place.height + my, wz];
                            let heading = mark.turn + plot.turn;
                            match mark.item {
                                Item::Car { compact } => {
                                    let own = cx_cell.wrapping_mul(0x9e37_79b9)
                                        ^ cz_cell.wrapping_mul(0x85eb_ca6b)
                                        ^ (k.wrapping_mul(31) + idx as u32)
                                            .wrapping_mul(0xc2b2_ae35);
                                    // Leave ~18% of home driveways naturally empty.
                                    if residential && own % 11 < 2 {
                                        continue;
                                    }
                                    let flip = if (own >> 8).is_multiple_of(3) {
                                        std::f32::consts::PI
                                    } else {
                                        0.0
                                    };
                                    let car = if compact {
                                        crate::traffic::parked_compact(
                                            country,
                                            own,
                                            at,
                                            heading + flip,
                                        )
                                    } else {
                                        crate::traffic::parked(country, own, at, heading + flip)
                                    };
                                    parked.push(car);
                                }
                                Item::Tree { height, radius } => {
                                    instances.push(flora::garden_tree(country, at, height, radius));
                                }
                                Item::Person(pose) => {
                                    instances.push(crowd::stand(pose, at, heading, country));
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
            let start = instances.len();
            // The sun pass supplies the cast shadow. Only soften the joint
            // between the building footprint and the pavement here.
            if let Some((look, catalog)) = placed_look.zip(catalog) {
                let walls = catalog.design(look.model).walls();
                for k in 0..halls {
                    let aside = (k as f32 - (halls - 1) as f32 / 2.0) * Plot::PAD;
                    instances.push(contact([cx + aside, cz], walls));
                }
            }
            turn(&mut instances[start..], plot);
        }
    }
    if trees == Trees::None {
        return;
    }
    for yard in yards {
        yard.draw(view, roads, out);
    }
}

/// How many homes are in a small house that is done.
fn home_slots(s: &Structure) -> Option<u32> {
    match s.state {
        StructureState::Completed { slots, .. } if slots <= 7 => Some(slots),
        _ => None,
    }
}

/// Some of what is drawn in one chunk.
#[derive(Default)]
pub struct Drawing {
    pub instances: Vec<Instance>,
    pub walkers: Vec<Walker>,
    pub parked: Vec<Driven>,
    pub callers: Vec<Arc<Rounds>>,
    pub towers: Vec<Tower>,
    pub pickables: Vec<Pickable>,
}

/// Everything drawn in one chunk, and what it was made from. Each part is made
/// again only if something that it depends on has changed, so a building that
/// grows by a storey leaves the streets and trees around it alone.
pub struct Piece {
    pub made_from: Inputs,
    /// Land, zones, streets and bridges.
    streets: Drawing,
    buildings: Drawing,
    /// What fills empty lots, and how each lot is used.
    open: (Drawing, [Lot; CELLS_PER_CHUNK]),
    woods: Drawing,
}

impl Piece {
    /// In the order in which they are drawn.
    fn parts(&self) -> [&Drawing; 4] {
        [&self.streets, &self.buildings, &self.open.0, &self.woods]
    }

    #[cfg(test)]
    pub fn sites(&self) -> &[buildings::Placed] {
        self.made_from.sites()
    }
}

/// All that a piece depends on. Land and the opening towns never change.
pub struct Inputs {
    view: ChunkView,
    models: bool,
    zones: bool,
    /// The land value tint, while it is shown.
    value: Option<Vec<Instance>>,
    /// Which cells are road, here and around.
    plan: Neighbourhood,
    /// The zones that are painted here and around.
    painted: land::Around<simulation::PaintChunk>,
    /// The roads and the lots that face them, here and around.
    roads: [Option<Arc<Local>>; 9],
    selected: Option<Cell>,
    /// What stands here, how far the building sites are, and residential level (`1..=3`).
    standing: Vec<(Structure, Option<Works>, u8)>,
    /// Built lots of other chunks that may reach into this one.
    beside: Vec<Cell>,
    /// The small houses among them, with their level.
    next: Vec<(Structure, u8)>,
    /// The large buildings.
    sites: Arc<[buildings::Placed]>,
    /// The harbours that reach into it.
    harbours: Vec<Harbour>,
    /// Which cells are [paved](Town::plan).
    paved: u64,
}

impl Inputs {
    pub fn view(&self) -> ChunkView {
        self.view
    }

    /// The harbours that reach into the chunk.
    pub fn harbours(&self) -> &[Harbour] {
        &self.harbours
    }

    /// The large buildings of the chunk, which may cover more than their lots.
    pub fn sites(&self) -> &[buildings::Placed] {
        &self.sites
    }

    /// Built lots of other chunks that may reach into this one.
    pub fn beside(&self) -> &[Cell] {
        &self.beside
    }

    pub fn standing(&self) -> impl Iterator<Item = &Structure> {
        self.standing.iter().map(|(s, _, _)| s)
    }

    /// The small houses here and on lots beside the chunk.
    fn homes(&self) -> impl Iterator<Item = (Structure, u8)> + '_ {
        let here = self.standing.iter().map(|&(s, _, level)| (s, level));
        here.chain(self.next.iter().copied())
            .filter(|(s, _)| home_slots(s).is_some())
    }

    /// The same with their lots. Empty without the models.
    pub fn homes_on(&self, roads: &crate::roads::Roads) -> Vec<Home> {
        let all = self.homes().filter(|_| self.models);
        let home = |(s, level): (Structure, u8)| {
            let own = (Country::of(s.owner), level, home_slots(&s)?);
            Some(Home::new(plot(roads, s.cell), s.cell, own))
        };
        all.filter_map(home).collect()
    }

    /// What every part depends on.
    fn same_place(&self, other: &Self) -> bool {
        // Grass changes nothing but the woods.
        let view = |i: &Self| (i.view.index, i.view.detail, i.view.trees);
        view(self) == view(other)
            && self.models == other.models
            && (Arc::ptr_eq(&self.sites, &other.sites) || self.sites == other.sites)
            && land::same(&self.plan, &other.plan)
            && land::same(&self.painted, &other.painted)
            && land::same(&self.roads, &other.roads)
    }

    fn same(&self, other: &Self) -> bool {
        self.same_place(other)
            && self.same_streets(other)
            && self.same_buildings(other)
            && self.same_lots(other)
            && self.view.grass == other.view.grass
    }

    /// For [`Piece::streets`], besides the place.
    fn same_streets(&self, other: &Self) -> bool {
        let bustle = |i: &Self| crate::city::spacing(i.standing.len());
        self.zones == other.zones
            && self.value == other.value
            && bustle(self) == bustle(other)
            // A square goes when something stands on its lot.
            && (!self.zones || self.standing.len() == other.standing.len())
            // Nothing stands before the drive of a house.
            && self.homes().eq(other.homes())
    }

    /// For [`Piece::buildings`], besides the place.
    fn same_buildings(&self, other: &Self) -> bool {
        self.standing == other.standing
            && self.next == other.next
            && self.harbours == other.harbours
    }

    /// For [`Piece::open`] and the woods, besides the place. Lots do not care
    /// how many storeys of a building site stand.
    fn same_lots(&self, other: &Self) -> bool {
        let own = |s: &Structure| (s.cell, crate::grounds::part_in_town(s));
        self.selected == other.selected
            && self.paved == other.paved
            && self.harbours.len() == other.harbours.len()
            && (self.harbours.iter().zip(&other.harbours)).all(|(a, b)| a.lies_as(b))
            && self.beside == other.beside
            && self.standing.len() == other.standing.len()
            && self.standing().map(own).eq(other.standing().map(own))
    }
}

/// A piece from its inputs. Parts of the one before stay if they still hold.
fn piece(
    snapshot: &Snapshot,
    land: &mut LandCache,
    made_from: Inputs,
    catalog: Option<&Catalog>,
    before: Option<Piece>,
) -> Piece {
    let before = before.filter(|p| p.made_from.same_place(&made_from));
    let (mut streets, mut buildings, mut open, mut woods) = (None, None, None, None);
    if let Some(p) = before {
        streets = p.made_from.same_streets(&made_from).then_some(p.streets);
        buildings = p
            .made_from
            .same_buildings(&made_from)
            .then_some(p.buildings);
        if p.made_from.same_lots(&made_from) {
            let same = p.made_from.view.grass == made_from.view.grass;
            (open, woods) = (Some(p.open), same.then_some(p.woods));
        }
    }
    if streets.is_none() || buildings.is_none() {
        // They take most of the time of a place that nobody has seen yet.
        let homes = made_from.homes_on(&land.roads);
        buildings::make_homes(homes.iter().map(|h| h.blueprint), buildings::hands());
    }
    let streets = streets.unwrap_or_else(|| ground(snapshot, land, &made_from, catalog));
    let (roads, town) = (&land.roads, &land.town);
    let buildings = buildings.unwrap_or_else(|| {
        let mut out = Drawing::default();
        structures(roads, catalog, &made_from, &mut out);
        for harbour in &made_from.harbours {
            harbour.draw(&mut out, catalog, made_from.view);
            let streets = |gate| roads::lanes_at(&made_from.roads, gate);
            out.callers.push(harbour.callers(streets));
        }
        out
    });
    let trees = made_from.view.trees;
    let selected = made_from.selected;
    let open = open.unwrap_or_else(|| {
        let mut out = Drawing::default();
        let lots = if trees == Trees::None {
            [Lot::Open; CELLS_PER_CHUNK]
        } else {
            crate::parks::draw(snapshot, made_from.view, &mut out);
            let lots =
                crate::grounds::fill(snapshot, catalog, roads, selected, &made_from, &mut out);
            if let Some(catalog) = catalog {
                crate::margins::draw(&made_from, catalog, roads, town, &lots, &mut out);
            }
            lots
        };
        (out, lots)
    });
    let woods = woods.unwrap_or_else(|| {
        let mut out = Drawing::default();
        if trees != Trees::None {
            crate::woods::populate(
                snapshot,
                made_from.view.index,
                (trees == Trees::All, made_from.view.grass),
                crate::woods::Ground {
                    lots: &open.1,
                    beside: &made_from.beside,
                    roads,
                    sites: &made_from.sites,
                    harbours: &made_from.harbours,
                    town,
                },
                selected,
                &mut out.instances,
            );
        }
        out
    });
    Piece {
        made_from,
        streets,
        buildings,
        open,
        woods,
    }
}

/// Land, zones, streets and bridges of a chunk.
fn ground(
    snapshot: &Snapshot,
    land: &mut LandCache,
    made_from: &Inputs,
    catalog: Option<&Catalog>,
) -> Drawing {
    let ChunkView { index, detail, .. } = made_from.view;
    let mut out = Drawing {
        instances: land
            .chunk(snapshot.map(), snapshot.nations(), index)
            .to_vec(),
        ..Drawing::default()
    };
    if made_from.zones {
        let squares = crate::zones::squares(snapshot, index);
        out.instances.extend(squares);
    }
    out.instances.extend(made_from.value.iter().flatten());
    let country = |cell| Country::of(snapshot.map().land(cell).owner);
    if detail == Detail::Near {
        crate::city::streets(&mut out, catalog, &land.roads, made_from, country);
    }
    for bridge in &land.roads.local(index).bridges {
        let here = |[x, z]: [f32; 2]| cell_at(x, z).is_some_and(|c| c.chunk_address().0 == index);
        let [x, z] = bridge.line[0].at;
        let own = cell_at(x, z).map_or(Country::China, country);
        crate::bridgework::build(&mut out.instances, bridge, (catalog, own), detail, here);
    }
    out
}

/// How much goes on along every stream, and who may drive there. Returns whether it is
/// something else than before.
fn listen(snapshot: &Snapshot, land: &mut LandCache) -> bool {
    let world = snapshot.world_view();
    let mut known: HashMap<usize, usize> = HashMap::new();
    let mut around = |chunk| {
        let count = || world.structures_in_chunk(chunk).count();
        *known.entry(chunk).or_insert_with(count) as f32
    };
    let before = land.survey.town().clone();
    let moved = !Arc::ptr_eq(&before, land.survey.refresh(snapshot, &land.roads));
    let all = land.roads.flows().map(|flow| {
        let long: f32 = flow.chunks.iter().map(|c| c.1).sum();
        let own = flow
            .chunks
            .iter()
            .map(|&(chunk, metres)| around(chunk) * metres);
        let mean = own.sum::<f32>() / long.max(1.0);
        Stream {
            flow: flow.clone(),
            // In steps, so that not every new house changes who drives.
            activity: mean as u16 & !7,
        }
    });
    let all: Vec<Stream> = all.collect();
    let same =
        |(a, b): (&Stream, &Stream)| a.activity == b.activity && Arc::ptr_eq(&a.flow, &b.flow);
    if land.streams.len() == all.len() && land.streams.iter().zip(&all).all(same) {
        return moved;
    }
    land.streams = Arc::new(all);
    true
}

/// The level of a house, from 1 to 5.
fn home_level(snapshot: &Snapshot, s: &Structure) -> u8 {
    match s.state {
        StructureState::Completed {
            completed_at,
            level,
            ..
        } if completed_at.get() > 0 => level,
        // Houses of a town that was there before follow their land.
        _ => snapshot.land_value(s.cell).map_or(3, |lv| {
            let steps = [840_000, 900_000, 980_000, 1_100_000];
            1 + steps.iter().filter(|&&least| lv.value_ppm >= least).count() as u8
        }),
    }
}

/// Make the pieces in view that are missing or out of date. Returns whether
/// there were any.
pub fn gather(
    snapshot: &Snapshot,
    land: &mut LandCache,
    params: &ViewParams,
    selected: Option<Cell>,
    catalog: Option<&Catalog>,
) -> bool {
    let world = snapshot.world_view();
    land.atlas.get_or_insert_with(|| Atlas::new(snapshot));
    let paved = !land.roads.are_of(snapshot) && Arc::make_mut(&mut land.roads).refresh(snapshot);
    land.sites.receive();
    let mut changed = land.ships.refresh(snapshot, &land.roads, paved);
    changed |= land.yards.refresh(snapshot, &land.roads, paved);
    changed |= listen(snapshot, land);
    changed |= land
        .town
        .survey(snapshot, params.chunks.iter().map(|v| v.index));
    for &view in &params.chunks {
        let chunk = view.index;
        let roads = land.roads.around(chunk);
        let sites = match catalog {
            Some(_) => land.sites.of(snapshot, &land.roads, &roads, chunk),
            None => Default::default(),
        };
        let beside: Vec<Structure> = {
            let near = land.roads.beside(chunk).iter();
            near.filter_map(|&c| world.parcel(c).occupant).collect()
        };
        let inputs = Inputs {
            // It looks the same from the side.
            view: ChunkView {
                beside: false,
                ..view
            },
            sites,
            models: catalog.is_some(),
            // The value map replaces zone tints; roads stay.
            zones: land.zones && !land.land_value(),
            value: land
                .land_value()
                .then(|| land.value(snapshot, chunk).to_vec()),
            plan: land::neighbourhood(chunk, |i| snapshot.land_use().chunk(i).cloned()),
            painted: land::neighbourhood(chunk, |i| snapshot.land_use().painted(i).cloned()),
            roads,
            selected: selected.filter(|c| c.chunk_address().0 == chunk),
            beside: beside.iter().map(|s| s.cell).collect(),
            next: {
                let homes = beside.iter().filter(|s| home_slots(s).is_some());
                homes.map(|&s| (s, home_level(snapshot, &s))).collect()
            },
            harbours: Harbour::of(snapshot, chunk),
            paved: land.town.plan(chunk),
            standing: world
                .structures_in_chunk(chunk)
                .map(|s| (s, Works::of(snapshot, &s), home_level(snapshot, &s)))
                .collect(),
        };
        let held = land.pieces.get(&chunk);
        if held.is_none_or(|p| !p.made_from.same(&inputs)) {
            let before = land.pieces.remove(&chunk);
            let piece = piece(snapshot, land, inputs, catalog, before);
            land.pieces.insert(chunk, piece);
            changed = true;
        }
    }
    if paved && land.ahead {
        look_ahead(snapshot, land, params);
    }
    changed
}

/// Work out the large buildings that are not in view yet, in the background.
pub fn look_ahead(snapshot: &Snapshot, land: &mut LandCache, params: &ViewParams) {
    let middle = params.chunks.get(params.chunks.len() / 2);
    let from = middle.map_or(0, |v| v.index);
    land.sites.look_ahead(snapshot, &land.roads, from);
}

/// The pieces in view as one scene. Call `gather` first.
pub fn join(tick: Tick, land: &LandCache, params: &ViewParams, selected: Option<Cell>) -> Scene {
    let pieces = || {
        params
            .chunks
            .iter()
            .filter_map(|v| land.pieces.get(&v.index))
    };
    let mut scene = Scene {
        tick,
        instances: Vec::with_capacity(
            pieces()
                .flat_map(Piece::parts)
                .map(|p| p.instances.len())
                .sum::<usize>()
                + 4,
        ),
        roads: Vec::new(),
        spans: Vec::new(),
        plan: Vec::new(),
        plan_spans: Vec::new(),
        shapes: Vec::new(),
        walkers: Vec::new(),
        streams: land.streams.clone(),
        places: land.survey.town().clone(),
        near: {
            let near = params.chunks.iter().filter(|c| c.detail == Detail::Near);
            near.map(|c| c.index).collect()
        },
        parked: Vec::new(),
        callers: Vec::new(),
        ships: land.ships.lines().clone(),
        yards: land.yards.all().clone(),
        quays: Vec::new(),
        towers: Vec::new(),
        pickables: Vec::new(),
        chart: land.atlas.clone().map(|atlas| Chart {
            atlas,
            layer: land.layer,
            lines: land.zones,
        }),
        town: Some(land.town.cells().clone()),
    };
    for p in pieces() {
        for own in p.made_from.harbours.iter().map(Harbour::footprint) {
            if !scene.quays.contains(&own) {
                scene.quays.push(own);
            }
        }
        for part in p.parts() {
            let start = scene.instances.len();
            scene.instances.extend_from_slice(&part.instances);
            scene.walkers.extend_from_slice(&part.walkers);
            scene.parked.extend_from_slice(&part.parked);
            scene.towers.extend_from_slice(&part.towers);
            // Every chunk that a harbour reaches into has all of them.
            for own in &part.callers {
                if !scene.callers.iter().any(|c| c.gate() == own.gate()) {
                    scene.callers.push(own.clone());
                }
            }
            scene
                .pickables
                .extend(part.pickables.iter().map(|own| Pickable {
                    parts: own.parts.start + start..own.parts.end + start,
                    ..own.clone()
                }));
        }
        if let [.., Some(own), _, _, _, _] = &p.made_from.roads {
            let first = scene.shapes.len() as u32;
            scene.shapes.extend_from_slice(&own.shapes);
            scene.roads.extend(own.patches.iter().map(|p| Patch {
                first: p.first + first,
                ..*p
            }));
            scene.spans.extend(own.spans.iter().map(|s| Span {
                first: s.first + first,
                ..*s
            }));
        }
    }
    // Only here all their neighbours are known.
    let masts: Vec<Vec3> = scene.towers.iter().map(|t| t.at).collect();
    for tower in &mut scene.towers {
        tower.clear_of(&scene.pickables, &masts);
    }
    let harbour = |cell| {
        let mut all = pieces().flat_map(|p| &p.made_from.harbours);
        all.find(|h| h.holds(cell))
    };
    if let Some(whole) = selected.and_then(harbour) {
        scene.instances.extend(whole.outline(params.outline));
    } else if let Some(cell) = selected {
        // The ring grows outward so it never covers the parcel it marks.
        let plot = plot(&land.roads, cell);
        // Long grass would hide one on the ground.
        let long = land.town.is_wild(cell) && params.chunks.iter().any(|c| c.grass);
        let y0 = if long { 0.42 } else { 0.0 };
        let (y1, w) = (y0 + 0.08, params.outline);
        let corners = plot.corners(0.0);
        for (i, from) in corners.iter().enumerate() {
            let to = corners[(i + 1) % 4];
            let way = [to[0] - from[0], to[1] - from[1]];
            let long = way[0].hypot(way[1]);
            let out = [way[1] / long, -way[0] / long];
            // Before and behind the lot it goes on around the corners. A side that
            // leans reaches a little into that.
            let more = match i {
                0 | 2 => w,
                1 => w * plot.lean[1].abs() / plot.size[1],
                _ => w * plot.lean[0].abs() / plot.size[1],
            };
            let [x, z] = [0, 1].map(|a| (from[a] + to[a] + out[a] * w) / 2.0);
            scene.instances.push(Instance {
                center: [x, (y0 + y1) / 2.0, z],
                half: [long / 2.0 + more, (y1 - y0) / 2.0, w / 2.0],
                turn: out[0].atan2(out[1]),
                key: VisualKey::Selection,
                layer: Layer::Opaque,
            });
        }
    }
    scene
}

/// Visible chunks only. What has not changed since the last call with the same
/// cache is reused, so a restored or skipped history draws the same result.
#[cfg(test)]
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
#[cfg(test)]
pub fn build_with(
    snapshot: &Snapshot,
    land: &mut LandCache,
    params: &ViewParams,
    selected: Option<Cell>,
    catalog: Option<&Catalog>,
) -> Scene {
    gather(snapshot, land, params, selected, catalog);
    join(snapshot.tick(), land, params, selected)
}

/// What a map tool is about to change, as the map shows it.
#[derive(Clone, Debug, PartialEq)]
pub enum Shown {
    /// Squares that are painted, and the rectangle of the drag around them.
    Zone {
        zone: Zone,
        squares: Vec<Plot>,
        frame: Option<Ground>,
    },
    /// One lot, as it lies beside its road.
    Site(Cell),
    /// A store on its lot, as it will stand there, and whether it can.
    Store {
        lot: Plot,
        building: Option<buildings::Placed>,
        fits: bool,
    },
    Road(Marks),
    /// The harbour of a town and its road, and whether it can be there. The
    /// ground at the pointer alone where no harbour fits.
    Town {
        at: Cell,
        harbour: Option<Harbour>,
        roads: Vec<Course>,
        fits: bool,
    },
}

/// Roads that are not there yet, joined with those that are.
fn planned_roads(
    scene: &mut Scene,
    roads: &crate::roads::Roads,
    pieces: &[(Stretch, RoadKind, roads::Look)],
) {
    let roads::Planned {
        patches,
        spans,
        shapes,
        bridges,
        country,
    } = roads.planned(pieces);
    let first = scene.shapes.len() as u32;
    scene.plan.extend(patches.iter().map(|p| Patch {
        first: p.first + first,
        ..*p
    }));
    scene.plan_spans.extend(spans.iter().map(|s| Span {
        first: s.first + first,
        ..*s
    }));
    scene.shapes.extend(shapes);
    // With what will carry them, so that one sees where the piers stand.
    for bridge in &bridges {
        let own = (CATALOG.as_ref(), country);
        let here = |at| bridge.is_plan(at);
        crate::bridgework::build(&mut scene.instances, bridge, own, Detail::Near, here);
    }
}

/// Show on the ground what a map tool is about to change.
pub fn preview(scene: &mut Scene, roads: &crate::roads::Roads, params: &ViewParams, plan: &Shown) {
    let frame = match plan {
        Shown::Site(cell) => {
            let lot = plot(roads, *cell);
            cover(&mut scene.instances, lot, VisualKey::Preview);
            return;
        }
        Shown::Store {
            lot,
            building,
            fits,
        } => {
            let ground = [VisualKey::Razed, VisualKey::Preview][usize::from(*fits)];
            if let Some(own) = building {
                let view = ChunkView {
                    index: 0,
                    detail: params.detail,
                    trees: Trees::All,
                    grass: false,
                    beside: false,
                };
                large(own, view, &mut scene.instances, &mut Vec::new());
            }
            // Over the paving that comes with the building.
            cover(&mut scene.instances, *lot, ground);
            return;
        }
        Shown::Zone {
            zone,
            squares,
            frame,
        } => {
            let key = VisualKey::Lot {
                zone: *zone,
                lit: true,
            };
            let squares = squares.iter().map(|&p| crate::zones::marked(p, key));
            scene.instances.extend(squares);
            let Some(frame) = frame else { return };
            *frame
        }
        Shown::Road(marks) => {
            let open = VisualKey::Lot {
                zone: Zone::Unzoned,
                lit: true,
            };
            for &lot in &marks.razed {
                cover(&mut scene.instances, lot, VisualKey::Razed);
            }
            let faint = VisualKey::Lot {
                zone: Zone::Unzoned,
                lit: false,
            };
            for (squares, key) in [(&marks.squares, open), (&marks.faint, faint)] {
                let squares = squares.iter().map(|&p| crate::zones::marked(p, key));
                scene.instances.extend(squares);
            }
            planned_roads(scene, roads, &marks.pieces);
            return;
        }
        Shown::Town {
            at,
            harbour,
            roads: ways,
            fits,
        } => {
            let key = VisualKey::TownSite { fits: *fits };
            if let Some(harbour) = harbour {
                scene.instances.extend(harbour.ground(key));
                let whole = harbour.whole(CATALOG.as_ref(), &params.chunks);
                scene.instances.extend(whole.instances);
                scene.parked.extend(whole.parked);
            } else {
                let bare = neighbours(*at, 1).map(|cell| {
                    let (x, z) = cell_origin(cell);
                    // Over the zones, and under nothing else.
                    let (low, high) = ([x, 0.07, z], [x + LOT, 0.09, z + LOT]);
                    boxed(low, high, key, Layer::Overlay)
                });
                scene.instances.extend(bare);
            }
            let look = if *fits {
                roads::Look::New
            } else {
                roads::Look::Refused
            };
            let curves = ways.iter().flat_map(Course::curves);
            let pieces = curves.map(|curve| Stretch {
                curve,
                rise: [0, 0],
                kept: false,
            });
            let pieces: Vec<_> = pieces.map(|p| (p, RoadKind::Street, look)).collect();
            planned_roads(scene, roads, &pieces);
            return;
        }
    };
    let layer = [0.07, 0.09];
    drape(
        &mut scene.instances,
        &frame.plot(),
        layer,
        VisualKey::Marquee,
    );
}

/// Colour the ground of a whole lot.
fn cover(out: &mut Vec<Instance>, lot: Plot, key: VisualKey) {
    drape(out, &lot, crate::zones::LAYER, key);
}

/// Lay some ground on the land. Each part of it fits the small corner of the shared
/// grid however it is turned.
pub fn drape(out: &mut Vec<Instance>, ground: &Plot, layer: [f32; 2], key: VisualKey) {
    out.extend(pieces(ground).map(|(_, piece)| flat(&piece, layer, key)));
}

/// The pieces that ground is drawn in, and which sides of each are sides of the whole,
/// as [`Paving::open`] counts them.
pub fn pieces(ground: &Plot) -> impl Iterator<Item = (u8, Plot)> {
    let [wide, deep] = ground.size;
    let aside = ground.lean.map(f32::abs);
    // A part whose sides lean reaches aside as well.
    let most = if aside == [0.0; 2] {
        [20.0, 24.0]
    } else {
        [20.0, 15.0]
    };
    let count = [(wide + aside[0] + aside[1]) / most[0], deep / most[1]];
    let count = count.map(|parts| (parts - 0.01).ceil().max(1.0));
    let share = move |i: u32, a: usize| i as f32 / count[a];
    let [columns, rows] = count.map(|n| n as u32);
    let ground = *ground;
    (0..rows * columns).map(move |n| {
        let (k, i) = (n / columns, n % columns);
        let across = [i, i + 1].map(|i| share(i, 0));
        let ahead = [k, k + 1].map(|k| (share(k, 1) - 0.5) * deep);
        let sides = [
            (i + 1 == columns, Paving::EAST),
            (i == 0, Paving::WEST),
            (k == 0, Paving::BEHIND),
        ];
        let open = sides.iter().map(|&(on, side)| u8::from(on) * side).sum();
        (open, ground.part(across, ahead))
    })
}

/// One piece of flat ground. Its box holds all of it, however its sides lean.
pub fn flat(ground: &Plot, [bottom, top]: [f32; 2], key: VisualKey) -> Instance {
    let deep = ground.size[1];
    let [front, back] = [0.5, -0.5].map(|part| ground.sides(part * deep));
    let [east, west] = [0, 1].map(|side| front[side].max(back[side]));
    let [x, z] = ground.place([(east - west) / 2.0, 0.0]);
    Instance {
        center: [x, (bottom + top) / 2.0, z],
        half: [(east + west) / 2.0, (top - bottom) / 2.0, deep / 2.0],
        turn: ground.turn,
        key: if ground.lean == [0.0; 2] {
            key
        } else {
            key.leaning(ground.lean.map(|lean| lean / deep))
        },
        layer: Layer::Overlay,
    }
}

/// The ground that a piece made by [`flat`] shows.
#[cfg(test)]
pub fn shown(piece: &Instance) -> Plot {
    let [wide, deep] = [piece.half[0], piece.half[2]].map(|s| s * 2.0);
    let lean = match piece.key {
        VisualKey::Wedge { lean, .. } => lean.map(|l| f32::from(l) / VisualKey::LEAN * deep),
        _ => [0.0; 2],
    };
    let [east, west] = lean.map(f32::abs);
    let box_ = Plot::pad([piece.center[0], piece.center[2]], piece.turn);
    Plot {
        at: box_.place([(west - east) / 2.0, 0.0]),
        size: [wide - east - west, deep],
        lean,
        ..box_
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

/// Highest structure top over a ground position, for keeping the camera out
/// of buildings. Negative infinity over open ground.
pub fn roof_at(pickables: &[Pickable], x: f32, z: f32) -> f32 {
    const MARGIN: f32 = 2.0;
    pickables
        .iter()
        .filter(|p| {
            let b = &p.bounds;
            (b.min[0] - MARGIN..=b.max[0] + MARGIN).contains(&x)
                && (b.min[2] - MARGIN..=b.max[2] + MARGIN).contains(&z)
        })
        .map(|p| p.bounds.max[1])
        .fold(f32::NEG_INFINITY, f32::max)
}

/// The closest visible structure wins. Ground in front of a structure hides
/// it, including the buried parts of foundations. `ground` is `None` when the
/// ray meets the sky.
pub fn pick(
    scene: &Scene,
    roads: &crate::roads::Roads,
    ray: &Ray,
    ground: Option<Vec3>,
) -> Option<Cell> {
    let limit = ground.map_or(f32::INFINITY, |g| {
        let d = [0, 1, 2].map(|a| g[a] - ray.origin[a]);
        (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() + 0.01
    });
    scene
        .pickables
        .iter()
        .filter_map(|p| p.hit(ray, &scene.instances).map(|t| (t, p)))
        .filter(|&(t, _)| t <= limit)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(t, p)| {
            let [x, z] = [0, 2].map(|a| ray.origin[a] + ray.dir[a] * t);
            let away = |at: &[f32; 2]| (at[0] - x).hypot(at[1] - z);
            let lots = p.lots.iter();
            let nearest = lots.min_by(|a, b| away(&a.1).total_cmp(&away(&b.1)));
            nearest.map_or(p.cell, |l| l.0)
        })
        .or_else(|| ground.and_then(|g| roads.cell_at(g[0], g[2])))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::Camera;
    use crate::models::{Country, Street};
    use game_core::grid::CellUse;

    #[test]
    fn a_growing_town_looks_as_if_made_at_once_and_keeps_what_stays_the_same() {
        let mut live = simulation::Simulation::from_toml(simulation::TERM_SCENARIO, None).unwrap();
        let camera = Camera::new(terrain::point(1310.0, 1540.0), 60.0, 1600, 900);
        let view = ViewParams::from_camera(&camera);
        let (mut town, mut fresh) = (LandCache::default(), LandCache::default());
        // New buildings may take the memory that the old ones gave back, so what
        // they look like counts too.
        type Kept = (
            [*const Instance; 4],
            Vec<(Cell, (bool, bool))>,
            (Vec<Cell>, u64, Vec<(Structure, u8)>),
            Vec<Instance>,
        );
        let kept = |land: &LandCache| -> Vec<Kept> {
            let of = |v: &ChunkView| {
                let p = &land.pieces[&v.index];
                let uses = |s: &Structure| (s.cell, crate::grounds::part_in_town(s));
                (
                    p.parts().map(|part| part.instances.as_ptr()),
                    p.made_from.standing().map(uses).collect(),
                    // A tower next door may pave the ground here, and a house that gets
                    // better may have its drive elsewhere.
                    (
                        p.made_from.beside.clone(),
                        p.made_from.paved,
                        p.made_from.homes().collect(),
                    ),
                    p.buildings.instances.clone(),
                )
            };
            view.chunks.iter().map(of).collect()
        };
        build(&live.snapshot(), &mut town, &view, None);
        let (mut grown, mut joined) = (0, 0);
        for step in 0..160 {
            // Every storey at first, then until houses are finished.
            for _ in 0..if step < 120 { 1 } else { 20 } {
                live.step().unwrap();
            }
            let (snapshot, before) = (live.snapshot(), kept(&town));
            if !gather(&snapshot, &mut town, &view, None, CATALOG.as_ref()) {
                continue;
            }
            for (old, new) in before.iter().zip(kept(&town)) {
                if (&old.1, &old.2) != (&new.1, &new.2) {
                    joined += 1;
                } else if old.0 != new.0 || old.3 != new.3 {
                    // A storey more, and nothing else is made again.
                    let same = [0, 2, 3].map(|i| old.0[i] == new.0[i]);
                    assert_eq!(same, [true; 3], "step {step}");
                    grown += 1;
                }
            }
            fresh.pieces.clear();
            assert!(
                join(snapshot.tick(), &town, &view, None)
                    == build(&snapshot, &mut fresh, &view, None),
                "step {step}"
            );
        }
        assert!(grown > 3 && joined > 3, "{grown} grew, {joined} joined");
        // Selecting a lot and letting go of it changes only what fills it.
        let snapshot = live.snapshot();
        for selected in [Cell::new(80, 95), None, Cell::new(84, 87), None] {
            fresh.pieces.clear();
            assert!(
                build(&snapshot, &mut town, &view, selected)
                    == build(&snapshot, &mut fresh, &view, selected),
                "{selected:?}"
            );
        }
    }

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
        let scene = Scene::of(vec![], vec![]);
        let cam = Camera::new(terrain::point(640.0, 640.0), 30.0, 1200, 800);
        let bare = crate::roads::Roads::default();
        for (p, expect) in [
            ([639.95, 0.0, 639.95], (39, 39)),
            ([640.05, 0.0, 639.95], (40, 39)),
            ([640.05, 0.0, 640.05], (40, 40)),
            ([623.95, 0.0, 630.0], (38, 39)),
        ] {
            let (px, py) = cam.project(terrain::point(p[0], p[2]));
            let cell = pick(&scene, &bare, &cam.ray(px, py), cam.ground_point(px, py)).unwrap();
            assert_eq!(cell.coordinates(), expect, "{p:?}");
        }
        let edge = Camera::new(terrain::point(0.0, 0.0), 30.0, 1200, 800);
        let (px, py) = edge.project(terrain::point(-1.0, 3.0));
        assert_eq!(
            pick(&scene, &bare, &edge.ray(px, py), edge.ground_point(px, py)),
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
        let own = Pickable {
            bounds: Aabb::of(&tall),
            cell: Cell::new(101, 101).unwrap(),
            lots: Vec::new(),
            parts: 0..1,
        };
        let scene = Scene::of(vec![tall], vec![own]);
        let cam = Camera::new([1624.0, h, 1624.0], 40.0, 1200, 800);
        let bare = crate::roads::Roads::default();
        let (px, py) = cam.project([1618.0, h + 15.0, 1618.0]);
        let ground = cam.ground_point(px, py);
        let g = ground.unwrap();
        assert_ne!(cell_at(g[0], g[2]).unwrap().coordinates(), (101, 101));
        let hit = pick(&scene, &bare, &cam.ray(px, py), ground).unwrap();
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
            lots: Vec::new(),
            parts: 0..1,
        });
        let (px, py) = cam.project([1634.0, h + 5.0, 1634.0]);
        let ray = cam.ray(px, py);
        let behind = scene.pickables[0].bounds.hit(&ray);
        assert!(behind.is_some(), "ray also crosses the far box");
        assert_eq!(
            pick(&scene, &bare, &ray, cam.ground_point(px, py))
                .unwrap()
                .coordinates(),
            (102, 102)
        );
    }

    #[test]
    fn the_camera_rises_over_a_building_in_its_way() {
        let h = terrain::height(1624.0, 1624.0);
        let tower = Pickable {
            bounds: Aabb {
                min: [1500.0, h, 1500.0],
                max: [1800.0, h + 120.0, 1800.0],
            },
            cell: Cell::new(101, 101).unwrap(),
            lots: Vec::new(),
            parts: 0..0,
        };
        let tower = [tower];
        assert_eq!(roof_at(&tower, 1499.0, 1650.0), h + 120.0);
        assert_eq!(roof_at(&tower, 1400.0, 1650.0), f32::NEG_INFINITY);
        let mut cam = Camera::new([1624.0, h, 1624.0], 20.0, 1200, 800);
        assert!(cam.eye()[1] < h + 120.0, "starts inside the tower");
        cam.clear_of(|x, z| roof_at(&tower, x, z));
        let eye = cam.eye();
        let inside = (1498.0..=1802.0).contains(&eye[0]) && (1498.0..=1802.0).contains(&eye[2]);
        assert!(!inside || eye[1] >= h + 120.0, "{eye:?}");
    }

    #[test]
    fn the_rectangle_of_a_drag_is_laid_out_in_parts_that_fit_the_mesh() {
        let mut scene = Scene::of(vec![], vec![]);
        let frame = Ground {
            at: [1_600.0, 480.0],
            turn: 0.0,
            size: [320.0, 16.0],
        };
        let drag = Shown::Zone {
            zone: Zone::Commercial,
            squares: Vec::new(),
            frame: Some(frame),
        };
        let camera = Camera::new(terrain::point(0.0, 0.0), 90.0, 1600, 900);
        let params = ViewParams::from_camera(&camera);
        preview(&mut scene, &Default::default(), &params, &drag);
        let mut next = 1_440.0;
        for patch in scene.instances {
            let b = Aabb::of(&patch);
            assert!((b.min[0] - next).abs() < 0.01);
            // However it is turned, it fits three cells of the shared grid.
            assert!((b.max[0] - b.min[0]).hypot(b.max[2] - b.min[2]) < 2.0 * LOT);
            next = b.max[0];
        }
        assert!((next - 1_760.0).abs() < 0.01);
    }

    #[test]
    fn a_click_on_a_wide_building_finds_the_lot_below_it() {
        let snapshot = simulation::Simulation::from_toml(simulation::TERM_SCENARIO, None)
            .unwrap()
            .snapshot();
        let camera = Camera::new(terrain::point(1296.0, 1584.0), 60.0, 1600, 900);
        let mut cache = LandCache::default();
        let params = ViewParams::from_camera(&camera);
        let scene = build(&snapshot, &mut cache, &params, None);
        let shared = scene.pickables.iter().filter(|p| p.lots.len() > 1);
        let mut found = 0;
        for &(cell, [x, z]) in shared.flat_map(|p| &p.lots) {
            let down = Ray {
                origin: [x, 900.0, z],
                dir: [0.0, -1.0, 0.0],
            };
            let hit = pick(&scene, &cache.roads, &down, Some(terrain::point(x, z)));
            assert_eq!(hit, Some(cell));
            found += 1;
        }
        assert!(found >= 10, "only {found} lots share a building");
    }

    fn grows(i: &Instance) -> bool {
        matches!(i.key, VisualKey::Plant { plant, .. } if plant.is_tree())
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
        let ground =
            |i: &&Instance| matches!(i.key, VisualKey::Building { model, .. } if model.is_ground());
        let filled = original.instances.iter().filter(ground);
        let filled: Vec<Plot> = filled
            .map(|i| Plot::pad([i.center[0], i.center[2]], i.turn))
            .collect();
        let made: Vec<(buildings::site::Ground, Vec<Cell>)> = params
            .chunks
            .iter()
            .flat_map(|v| cache.pieces[&v.index].sites().iter())
            .map(|s| (s.ground, s.lots.iter().map(|l| l.0).collect()))
            .collect();
        let mut trees = [0; 3];
        // Houses keep trees of their own on their lots.
        let houses = params
            .chunks
            .iter()
            .flat_map(|v| &cache.pieces[&v.index].buildings.instances);
        let own: Vec<Vec3> = houses
            .filter(|i| grows(i))
            .map(|i| i.center)
            .filter(|c| !made.iter().any(|m| m.0.covers([c[0], c[2]], 0.0)))
            .collect();
        assert!(own.len() > 20, "{} trees beside houses", own.len());
        for tree in original.instances.iter().filter(|v| grows(v)) {
            let [x, y, z] = tree.center;
            if own.contains(&tree.center) {
                continue;
            }
            let y = y - tree.half[1];
            let cell = cell_at(x, z).unwrap();
            // Large buildings carry their own trees, on terraces only.
            let near = neighbours(cell, 2).filter(|&c| {
                !made.iter().any(|m| m.1.contains(&c))
                    && snapshot.world_view().parcel(c).occupant.is_some()
                    && plot(&cache.roads, c).covers([x, z], -1.5)
            });
            assert_eq!(near.count(), 0, "in a building near {cell:?}");
            // Off the carriageway, though it may stand on the sidewalk.
            assert!(cache.roads.free(x, z, -1.7), "on a road at {cell:?}");
            if made.iter().any(|m| m.0.covers([x, z], 0.0)) {
                assert!(y > terrain::height(x, z), "below a roof garden");
                continue;
            }
            if filled.iter().any(|p| p.covers([x, z], 0.0)) {
                // On level ground or in a raised bed.
                assert!((-0.01..2.4).contains(&(y - terrain::height(x, z))));
                trees[0] += 1;
                continue;
            }
            assert!((terrain::height(x, z) - y).abs() < 1e-3);
            if !cache.roads.free(x, z, 0.0) {
                trees[1] += 1;
                continue;
            }
            trees[2] += 1;
            if snapshot.land_use().at(cell) == CellUse::Unzoned && cache.roads.plot(cell).is_none()
            {
                first.get_or_insert(cell);
            }
        }
        assert!(trees[1] > 50 && trees[2] > 50, "{trees:?}");
        let selected = first.expect("wooded outskirts");
        let after = build(&snapshot, &mut cache, &params, Some(selected));
        assert!(
            !after
                .instances
                .iter()
                .any(|v| grows(v) && cell_at(v.center[0], v.center[2]) == Some(selected))
        );
        assert_eq!(original, build(&snapshot, &mut cache, &params, None));
    }

    #[test]
    fn long_grass_keeps_off_roads_and_lots_and_out_of_sight_from_afar() {
        use crate::render::meadow::{PARTS, SIDE};
        let sim = simulation::Simulation::from_toml(simulation::TERM_SCENARIO, None).unwrap();
        let snapshot = sim.snapshot();
        let mut cache = LandCache::default();
        let mut look = |zoom: f32, selected| {
            let c = Camera::new(terrain::point(9600.0, 10_100.0), zoom, 1600, 900);
            let scene = build(
                &snapshot,
                &mut cache,
                &ViewParams::from_camera(&c),
                selected,
            );
            let grass = |i: Instance| match i.key {
                VisualKey::Meadow { parts } => Some((i, parts)),
                _ => None,
            };
            scene.instances.into_iter().filter_map(grass).collect()
        };
        let near: Vec<(Instance, u16)> = look(30.0, None);
        let chosen = Cell::new(600, 625).unwrap();
        assert_eq!(near, look(30.0, Some(chosen)), "stands on the chosen lot");
        assert_eq!(look(1000.0, None), []);
        let on = |i: &&(Instance, u16)| cell_at(i.0.center[0], i.0.center[2]) == Some(chosen);
        assert_eq!(near.iter().filter(on).count(), 4);
        // Whole squares in the open, and parts of them along roads.
        let whole = near.iter().filter(|i| i.1 == u16::MAX).count();
        assert!(whole > near.len() / 2 && whole < near.len(), "{whole}");
        let world = snapshot.world_view();
        for (i, parts) in near {
            let cell = cell_at(i.center[0], i.center[2]).unwrap();
            let built = neighbours(cell, 1).filter(|&c| world.parcel(c).occupant.is_some());
            let lots: Vec<Plot> = built.filter_map(|c| cache.roads.plot(c)).collect();
            let part = |n: u32, a: usize| {
                i.center[a] - SIDE / 2.0 + (n as f32 + 0.5) * SIDE / PARTS as f32
            };
            for n in (0..PARTS * PARTS).filter(|n| parts >> n & 1 == 1) {
                let at = [part(n % PARTS, 0), part(n / PARTS, 2)];
                assert!(cache.roads.free(at[0], at[1], 1.0), "on a road at {at:?}");
                let ground = terrain::height(at[0], at[1]);
                assert!(
                    (ground - i.center[1]).abs() < i.half[1] + 1e-3,
                    "off the ground"
                );
                assert!(
                    !lots.iter().any(|p| p.covers(at, 0.0)),
                    "on a lot at {at:?}"
                );
            }
        }
    }

    #[test]
    fn the_land_value_map_replaces_zone_tints_and_keeps_roads() {
        let sim = simulation::Simulation::from_toml(simulation::TERM_SCENARIO, None).unwrap();
        let snapshot = sim.snapshot();
        let c = Camera::new(terrain::point(1280.0, 1650.0), 220.0, 1600, 900);
        let params = ViewParams::from_camera(&c);
        let mut cache = LandCache::default();
        let count = |scene: &Scene, f: fn(VisualKey) -> bool| {
            scene.instances.iter().filter(|i| f(i.key)).count()
        };
        let zone = |k| matches!(k, VisualKey::Lot { .. });
        let value = |k| matches!(k, VisualKey::LandValue(_));
        // Zones show only while the player plans.
        let plain = build(&snapshot, &mut cache, &params, None);
        assert_eq!(count(&plain, zone), 0);
        cache.zones = true;
        let zones = build(&snapshot, &mut cache, &params, None);
        assert!(count(&zones, zone) > 0);
        assert_eq!(count(&zones, value), 0);
        cache.layer = Some(crate::atlas::MapLayer::LandValue);
        let values = build(&snapshot, &mut cache, &params, None);
        assert_eq!(count(&values, zone), 0);
        assert!(count(&values, value) > 0);
        assert!(!values.roads.is_empty());
        assert_eq!((values.roads, values.shapes), (zones.roads, zones.shapes));
    }

    /// The same view with every chunk at far detail.
    fn from_afar(near: &ViewParams) -> ViewParams {
        let mut far = near.clone();
        far.detail = Detail::Far;
        for chunk in &mut far.chunks {
            chunk.detail = Detail::Far;
        }
        far
    }

    #[test]
    fn flat_ground_covers_a_lot_along_a_bend_once_and_fits_the_shared_grid() {
        for lot in crate::roads::leaning().iter().map(Plot::from) {
            let mut parts = Vec::new();
            drape(&mut parts, &lot, [0.0, 0.1], VisualKey::Lawn);
            for part in &parts {
                assert!(part.half[0].hypot(part.half[2]) < 16.0, "{part:?}");
            }
            let parts: Vec<Plot> = parts.iter().map(shown).collect();
            for i in 0..2_500 {
                let [x, z] = [i % 50, i / 50].map(|v| (v as f32 - 24.5) * 1.07);
                let p = [lot.at[0] + x, lot.at[1] + z];
                // The edge between two parts is known to a centimetre.
                let on = |room: f32| parts.iter().filter(|part| part.covers(p, room)).count();
                assert!(on(-0.02) <= 1, "{lot:?} is covered twice at {p:?}");
                if lot.covers(p, -0.02) {
                    assert!(on(0.02) > 0, "{lot:?} is bare at {p:?}");
                } else if !lot.covers(p, 0.02) {
                    assert_eq!(on(-0.02), 0, "{lot:?} is left at {p:?}");
                }
            }
        }
    }

    #[test]
    fn halls_stand_between_the_sides_of_a_lot_along_a_bend() {
        let mut seen = 0;
        for lot in crate::roads::leaning().iter().map(Plot::from) {
            let count = halls(lot);
            let front = lot.front(count);
            seen += u32::from(count > 1);
            // Their walls, which no model has any wider.
            let [w, d] = [f32::from(count as u16) * Plot::PAD / 2.0 - 0.5, 7.5];
            let room = lot.room(15.0)[1];
            for corner in [[-w, -d], [w, -d], [-w, d], [w, d]] {
                let near = lot.covers(front.place(corner), 0.1);
                assert!(near || room < 15.0, "{lot:?} {corner:?}");
            }
        }
        assert!(seen > 0);
        for wide in [16.0, 24.0, 32.0, 40.0, 48.0] {
            let even = Plot {
                size: [wide, 24.0],
                ..Plot::pad([500.0; 2], 1.0)
            };
            assert_eq!(halls(even), (wide / Plot::PAD) as u32);
        }
    }

    #[test]
    fn ground_is_open_only_along_the_sides_of_the_whole() {
        let all = Paving::EAST | Paving::WEST | Paving::BEHIND;
        let ground = |size| Plot {
            size,
            ..Plot::pad([500.0; 2], 0.4)
        };
        let open = |size| pieces(&ground(size)).map(|p| p.0).collect::<Vec<_>>();
        assert_eq!(open([16.0, 23.0]), [all]);
        let west = Paving::WEST | Paving::BEHIND;
        let east = Paving::EAST | Paving::BEHIND;
        let front = [Paving::WEST, Paving::EAST];
        assert_eq!(open([32.0, 31.0]), [west, east, front[0], front[1]]);
    }

    #[test]
    fn the_ground_of_a_shop_is_one_piece_unless_its_lot_slopes() {
        let sim = simulation::Simulation::from_toml(simulation::TERM_SCENARIO, None).unwrap();
        let snapshot = sim.snapshot();
        let catalog = crate::models::Catalog::load().unwrap();
        // A village of each country with four shops.
        for (x, z) in [(80, 128), (568, 140), (49, 613), (569, 559)] {
            let (x, z) = cell_origin(Cell::new(x, z).unwrap());
            let camera = Camera::new(terrain::point(x + 8.0, z + 8.0), 60.0, 1600, 900);
            let near = ViewParams::from_camera(&camera);
            let mut cache = LandCache::default();
            let scene = build_with(&snapshot, &mut cache, &near, None, Some(&catalog));
            let mut shops = 0;
            for p in &scene.pickables {
                let parts = &scene.instances[p.parts.clone()];
                let stands = |i: &&Instance| matches!(i.key, VisualKey::Building { .. });
                if parts.iter().find(stands).is_none() {
                    continue;
                }
                shops += 1;
                let lot = plot(&cache.roads, p.cell);
                let (low, high) = relief(lot.front(1));
                let slabs = parts.iter().filter(|i| match i.key {
                    VisualKey::Terrace(own) => {
                        assert_eq!(own, Paving::lot(lot.at));
                        true
                    }
                    VisualKey::Foundation => panic!("{:?} stands on a mat", p.cell),
                    _ => false,
                });
                assert_eq!(slabs.count() > 0, high - low > LEVEL, "{:?}", p.cell);
            }
            assert!(shops > 0, "no shop at {x} {z}");
        }
    }

    #[test]
    fn finished_buildings_use_models_inside_their_lots_facing_the_street() {
        let sim = simulation::Simulation::from_toml(simulation::TERM_SCENARIO, None).unwrap();
        let snapshot = sim.snapshot();
        let catalog = crate::models::Catalog::load().unwrap();
        for &nation in snapshot.nations() {
            let town = snapshot.town(nation).unwrap();
            let first = town.iter().next().unwrap().cell;
            let (x, z) = cell_origin(first);
            let camera = Camera::new(terrain::point(x + 8.0, z + 8.0), 60.0, 1600, 900);
            let near = ViewParams::from_camera(&camera);
            assert_eq!(near.detail, Detail::Near);
            let mut cache = LandCache::default();
            let scene = build_with(&snapshot, &mut cache, &near, None, Some(&catalog));
            let mut seen = std::collections::BTreeSet::new();
            let mut modular_homes = std::collections::BTreeSet::new();
            let mut sides = std::collections::BTreeSet::new();
            let mut squeezed = std::collections::BTreeSet::new();
            for (p, i) in scene
                .pickables
                .iter()
                .flat_map(|p| scene.instances[p.parts.clone()].iter().map(move |i| (p, i)))
            {
                match i.key {
                    VisualKey::Building {
                        model,
                        piece,
                        floor,
                        ..
                    } => {
                        seen.insert(model);
                        let own = plot(&cache.roads, p.cell).front(1);
                        assert_eq!(([i.center[0], i.center[2]], i.turn), (own.at, own.turn));
                        assert_eq!(i.half, catalog.mesh(model, piece).half);
                        assert!(
                            i.half[0] <= LOT / 2.0 && i.half[2] <= LOT / 2.0,
                            "{model:?}"
                        );
                        let b = Aabb::of(i);
                        // Walls that were drawn on a yard go on a little below the ground.
                        let mesh = catalog.mesh(model, piece);
                        let foot = mesh.rise - mesh.half[1];
                        assert!(
                            floor > 0 || (-0.18..1e-3).contains(&foot),
                            "{model:?} {foot}"
                        );
                        let stands = b.min[1] - relief(own).1 - foot;
                        assert!(floor > 0 || stands.abs() < 1e-3, "{model:?} {stands}");
                        assert!(p.bounds.max[1] >= b.max[1] && p.bounds.min[1] <= b.min[1]);
                        let free = |at: [f32; 2], room| {
                            let [x, z] = own.place(at);
                            cache.roads.free(x, z, room)
                        };
                        let ahead = (8..24).any(|d| !free([0.0, d as f32], -1.7));
                        assert!(ahead, "{:?} faces away", p.cell);
                        let [w, _, d] = i.half;
                        let walls = [[w, d], [-w, d], [w, -d], [-w, -d], [0.0, d]];
                        if !walls.into_iter().all(|at| free(at, -3.0)) {
                            squeezed.insert(p.cell.coordinates());
                        }
                        sides.insert(
                            (own.turn / std::f32::consts::FRAC_PI_4)
                                .round()
                                .rem_euclid(8.0) as u8,
                        );
                    }
                    VisualKey::Made { shape, .. } if p.lots.is_empty() => {
                        modular_homes.insert(shape);
                        let own = plot(&cache.roads, p.cell);
                        let free = |at: [f32; 2], room| {
                            let [x, z] = own.place(at);
                            cache.roads.free(x, z, room)
                        };
                        let ahead = (8..24).any(|d| !free([0.0, d as f32], -1.7));
                        assert!(ahead, "{:?} faces away", p.cell);
                        sides.insert(
                            (own.turn / std::f32::consts::FRAC_PI_4)
                                .round()
                                .rem_euclid(8.0) as u8,
                        );
                    }
                    _ => {}
                }
            }
            // Roads on all four sides may leave less room than a house needs.
            assert!(squeezed.len() <= 1, "{squeezed:?}");
            // A town mixes many designs: shops/halls from files, modular homes,
            // and large buildings of many forms and skins.
            assert!(
                seen.len() + modular_homes.len() >= 4,
                "seen={seen:?} modular={modular_homes:?}"
            );
            let made = near
                .chunks
                .iter()
                .flat_map(|v| cache.pieces[&v.index].sites().iter());
            let made: std::collections::BTreeSet<_> =
                made.map(|s| (s.blueprint.form, s.blueprint.skin)).collect();
            assert!(made.len() >= 12, "{made:?}");
            let own = Country::of(nation);
            let foreign = |m: &Model| {
                let name = format!("{m:?}");
                let of = |c: &Country| name.starts_with(&format!("{c:?}"));
                Country::ALL.iter().any(|c| *c != own && of(c))
            };
            assert!(!seen.iter().any(foreign), "{seen:?}");
            assert_eq!(sides.len(), 8, "streets run in every direction");
            let boxes = build_with(&snapshot, &mut cache, &near, None, None);
            assert!(
                !boxes
                    .instances
                    .iter()
                    .any(|i| matches!(i.key, VisualKey::Building { .. }))
            );
            // Lots that share a large building share what a click finds.
            let lots = |p: &Pickable| p.lots.len().max(1);
            let found: usize = scene.pickables.iter().map(lots).sum();
            assert_eq!(boxes.pickables.len(), found);
            // From afar plain blocks stand for each model, which keeps most of its height.
            let far = from_afar(&near);
            let blocks = build_with(&snapshot, &mut cache, &far, None, Some(&catalog));
            let top = |s: &Scene, cell| {
                s.pickables
                    .iter()
                    .find(|p| p.cell == cell)
                    .map(|p| p.bounds.max[1])
                    .unwrap()
            };
            for p in &scene.pickables {
                for i in &scene.instances[p.parts.clone()] {
                    if !matches!(i.key, VisualKey::Building { floor: 0, .. }) {
                        continue;
                    }
                    let (near, far) = (top(&scene, p.cell), top(&blocks, p.cell));
                    let ground = i.center[1] - i.half[1];
                    let share = (far - ground) / (near - ground);
                    assert!((0.6..1.001).contains(&share), "{:?} {share}", i.key);
                }
            }
        }
    }

    #[test]
    fn a_click_meets_the_model_and_not_the_empty_part_of_its_box() {
        let mesh = |model| CATALOG.as_ref().unwrap().mesh(model, 0);
        for turn in [0.0, 0.4, std::f32::consts::FRAC_PI_2, 2.9, 5.0] {
            for model in [Model::JapanSpire, Model::ChinaHouse, Model::SingaporeShop] {
                let half = mesh(model).half;
                let i = Instance {
                    center: [1608., half[1], 1608.],
                    half,
                    turn,
                    key: VisualKey::Building {
                        model,
                        piece: 0,
                        floor: 0,
                        paint: Paint::default(),
                    },
                    layer: Layer::Opaque,
                };
                let p = Pickable {
                    bounds: Aabb::of(&i),
                    cell: Cell::new(100, 100).unwrap(),
                    lots: Vec::new(),
                    parts: 0..1,
                };
                // Straight down onto the middle of faces that look up.
                let v = &mesh(model).vertices;
                let up = |t: &&[u16; 3]| v[usize::from(t[0])].normal[1] > 100;
                let faces = mesh(model).indices.as_chunks::<3>().0.iter().filter(up);
                for t in faces.step_by(23) {
                    let [a, b, c] = t.map(|k| v[usize::from(k)].position);
                    let middle = [0, 1, 2].map(|k| (a[k] + b[k] + c[k]) / 3.);
                    let [x, y, z] = turned(middle, turn);
                    let origin = [1608. + x, 200., 1608. + z];
                    let ray = Ray {
                        origin,
                        dir: [0., -1., 0.],
                    };
                    let drop = p.hit(&ray, &[i]).expect("a face that looks up");
                    assert!(200. - drop >= half[1] + y - 0.01, "{model:?} {turn}");
                }
            }
        }
        // Beside the mast there is only air, though its box is there.
        let half = mesh(Model::JapanSpire).half;
        let across = |y: f32, z: f32| Ray {
            origin: [-50., y, z],
            dir: [1., 0., 0.],
        };
        let hit = |ray: &Ray| mesh(Model::JapanSpire).hit(ray);
        assert!(hit(&across(half[1] - 2., half[2] * 0.7)).is_none());
        assert!(hit(&across(0., 0.)).is_some());
    }

    #[test]
    fn works_clinics_and_hospitals_have_their_own_models() {
        use game_core::commands::{ActorId, Command, Request, Service, Zone};
        // Hospitals from the start, and industry that builds at the first use
        // of material.
        let text = simulation::GRID_SCENARIO
            .replacen("unlocks = \"hospital\"\n", "", 1)
            .replacen(
                "target_cover_months = 60",
                "target_cover_months = 100000",
                1,
            );
        let mut sim = simulation::Simulation::from_toml(&text, None).unwrap();
        let nation = sim.snapshot().nations()[0];
        let governor = ActorId(sim.snapshot().nation(nation).unwrap().governor.unwrap());
        let cell = |x, z| Cell::new(x, z).unwrap();
        let build = |service, cell| Command::BuildService {
            nation,
            service,
            cell,
        };
        let (clinic, hospital) = (cell(90, 110), cell(92, 110));
        let orders = [
            (
                1,
                Command::SetZone {
                    nation,
                    lots: game_core::lots::Lots::between(cell(60, 110), cell(68, 113)).unwrap(),
                    zone: Zone::Industrial,
                },
            ),
            (2, build(Service::Clinic, clinic)),
            (1_900, build(Service::Hospital, hospital)),
        ];
        for (tick, command) in orders {
            while sim.snapshot().tick().get() + 1 < tick {
                sim.step().unwrap();
            }
            let request = Request {
                sequence: sim.next_sequence(governor).unwrap(),
                execute_at: sim.snapshot().tick().next().unwrap(),
                command,
            };
            sim.submit(governor, request).unwrap();
        }
        while sim.snapshot().tick().get() < 5_600 {
            sim.step().unwrap();
        }
        let s = sim.snapshot();
        let works: Vec<_> = s
            .nation(nation)
            .unwrap()
            .workplaces
            .iter()
            .filter(|w| w.sector == game_core::commands::Sector::Industry)
            .map(|w| w.cell)
            .collect();
        assert!(!works.is_empty());

        let catalog = crate::models::Catalog::load().unwrap();
        let mut cache = LandCache::default();
        let camera = Camera::new(terrain::point(76. * LOT, 110. * LOT), 135.0, 1600, 900);
        let near = ViewParams::from_camera(&camera);
        let far = from_afar(&near);
        let scenes = [near, far].map(|v| build_with(&s, &mut cache, &v, None, Some(&catalog)));
        let on = |scene: &Scene, cell| -> Vec<Instance> {
            let own = scene.pickables.iter().find(|p| p.cell == cell).unwrap();
            scene.instances[own.parts.clone()].to_vec()
        };
        let looks = |cell: Cell| {
            let view = s.world_view();
            let mut built = view.structures_in_chunk(cell.chunk_address().0);
            companies::look(&built.find(|s| s.cell == cell).unwrap()).unwrap()
        };
        let industry = looks(works[0]).model;
        assert!(matches!(industry, Model::Factory | Model::Plant));
        for (cell, expected) in [
            (works[0], industry),
            (clinic, Model::Clinic),
            (hospital, Model::Hospital),
        ] {
            let model = |i: &&Instance| matches!(i.key, VisualKey::Building { .. });
            let near = on(&scenes[0], cell);
            let shown: Vec<_> = near.iter().filter(model).collect();
            assert_eq!(shown.len(), 1, "{expected:?}");
            assert!(matches!(shown[0].key, VisualKey::Building { model, .. } if model == expected));
            // From afar plain blocks take its place, inside its bounds. Masts
            // and railings may rise a little above them.
            let far = on(&scenes[1], cell);
            let far: Vec<_> = far
                .iter()
                .filter(|i| matches!(i.key, VisualKey::Distant { .. }))
                .map(Aabb::of)
                .collect();
            assert_eq!(
                far.len(),
                catalog.mesh(expected, 0).far.len(),
                "{expected:?}"
            );
            let (whole, bounds) = (
                far.into_iter().reduce(Aabb::union).unwrap(),
                Aabb::of(shown[0]),
            );
            let missing = bounds.max[1] - whole.max[1];
            assert!((-0.01..4.0).contains(&missing), "{expected:?} {missing}");
            for a in [0, 2] {
                assert!(whole.min[a] >= bounds.min[a] - 0.01, "{expected:?}");
                assert!(whole.max[a] <= bounds.max[a] + 0.01, "{expected:?}");
            }
        }
    }

    #[test]
    fn a_turn_goes_from_the_south_toward_the_east() {
        let quarter = std::f32::consts::FRAC_PI_2;
        let near = |a: Vec3, b: Vec3| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-5);
        let front = [0.0, 0.0, 1.0];
        assert_eq!(turned(front, 0.0), front);
        assert!(near(turned(front, quarter), [1.0, 0.0, 0.0]));
        assert!(near(turned(front, 2.0 * quarter), [0.0, 0.0, -1.0]));
        assert!(near(
            turned(turned([1.0, 2.0, 3.0], 0.7), -0.7),
            [1.0, 2.0, 3.0]
        ));
        assert!(near(extents([1.0, 2.0, 3.0], quarter), [3.0, 2.0, 1.0]));
        let half = extents([1.0, 2.0, 1.0], 0.5 * quarter);
        assert!(near(half, [2.0_f32.sqrt(), 2.0, 2.0_f32.sqrt()]));
        // A lot and what stands on it turn the same way.
        let lot = Plot::pad([10.0, 20.0], 0.7);
        let mut part = boxed(
            [12.0, 0.0, 23.0],
            [14.0, 1.0, 25.0],
            VisualKey::Frame,
            Layer::Opaque,
        );
        turn(std::slice::from_mut(&mut part), lot);
        let [x, z] = lot.place([3.0, 4.0]);
        assert!(near(part.center, [x, 0.5, z]) && part.turn == 0.7);
    }

    #[test]
    fn camera_culls_chunks_and_switches_detail() {
        let home = Camera::new(terrain::point(1608.0, 1608.0), 28.0, 1600, 900);
        let near = ViewParams::from_camera(&home);
        assert_eq!(near.detail, Detail::Near);
        let focus = near.chunks.iter().find(|c| c.index == 52).unwrap();
        assert_eq!((focus.detail, focus.trees), (Detail::Near, Trees::All));
        assert!(near.chunks.len() <= 12, "{:?}", near.chunks);
        let mut whole = Camera::new([8000.0, 0.0, 8000.0], 7000.0, 1600, 900);
        whole.overview();
        whole.settle();
        let far = ViewParams::from_camera(&whole);
        assert_eq!(far.detail, Detail::Far);
        assert_eq!(far.chunks.len(), 625);
        assert!(far.chunks.iter().all(|c| c.trees == Trees::None));
        assert!(far.outline > 16.0, "selection stays visible from afar");
    }

    #[test]
    fn glass_and_shadows_get_what_stands_just_out_of_view() {
        // The corner of four chunks lies 100 m behind what the camera looks at.
        let camera = |half: f32| Camera::new(terrain::point(4380.0, 4380.0), half, 1600, 900);
        let near = ViewParams::from_camera(&camera(20.0));
        for index in [156, 157, 181, 182] {
            let own = near.chunks.iter().find(|c| c.index == index);
            assert!(own.is_some(), "chunk {index} is 170 m away or less");
        }
        let beside: Vec<_> = near.chunks.iter().filter(|c| c.beside).collect();
        assert!(!beside.is_empty(), "{:?}", near.chunks);
        for c in beside {
            let plain = (Detail::Far, Trees::None, false);
            assert_eq!((c.detail, c.trees, c.grass), plain, "{c:?}");
        }
        let order: Vec<_> = near.chunks.iter().map(|c| c.index).collect();
        assert!(order.is_sorted(), "the same order as on the map");
        // From high above there is no telling what a window shows.
        let far = ViewParams::from_camera(&camera(400.0));
        assert!(far.chunks.iter().all(|c| !c.beside));
    }

    #[test]
    fn a_view_toward_the_horizon_simplifies_with_distance_and_haze() {
        let mut c = Camera::new(terrain::point(8000.0, 4000.0), 28.0, 1600, 900);
        c.orbit(0.0, -0.5);
        c.settle();
        let params = ViewParams::from_camera(&c);
        let eye = c.eye();
        let reach = c.view_distance();
        for chunk in &params.chunks {
            let (x, z) = (chunk.index % 25, chunk.index / 25);
            let centre = [(x as f32 + 0.5) * 640.0, (z as f32 + 0.5) * 640.0];
            let d = ((centre[0] - eye[0]).powi(2) + (centre[1] - eye[2]).powi(2)).sqrt();
            assert!(d < reach + 640.0, "{chunk:?} beyond the haze");
            if d > 4_000.0 {
                assert!(
                    chunk.trees == Trees::None && chunk.detail == Detail::Far,
                    "{chunk:?} at {d}"
                );
            }
        }
        assert!(params.chunks.iter().any(|c| c.detail == Detail::Near));
        assert!(params.chunks.iter().any(|c| c.detail == Detail::Far));
        assert!(params.chunks.len() < 300, "{}", params.chunks.len());
    }

    #[test]
    fn houses_park_real_cars_on_their_lots() {
        let sim = simulation::Simulation::from_toml(simulation::TERM_SCENARIO, None).unwrap();
        let snapshot = sim.snapshot();
        let catalog = Catalog::load().unwrap();
        let mut cache = LandCache::default();
        // Inspect a residential suburb near Tokyo/Japan houses in term_2000.
        let view = snapshot.world_view();
        let house_cell = (0..game_core::grid::CHUNK_COUNT)
            .flat_map(|c| view.structures_in_chunk(c))
            .find(|s| {
                companies::look(s).is_some_and(|l| {
                    matches!(
                        l.model,
                        Model::JapanHouse
                            | Model::JapanPrefab
                            | Model::JapanGable
                            | Model::JapanMinimal
                            | Model::JapanCottage
                            | Model::JapanUrban
                    ) && catalog
                        .design(l.model)
                        .marks
                        .iter()
                        .any(|m| matches!(m.item, crate::models::Item::Car { .. }))
                })
            })
            .expect("term scenario has residential houses with car marks")
            .cell;
        let (x, z) = house_cell.coordinates();
        let camera = Camera::new(
            terrain::point((x as f32 + 0.5) * LOT, (z as f32 + 0.5) * LOT),
            90.0,
            1600,
            900,
        );
        let params = ViewParams::from_camera(&camera);
        let scene = build_with(&snapshot, &mut cache, &params, None, Some(&catalog));
        // Count real parked vehicles resting directly on built house lots (not CarPark grounds).
        let on_houses = scene
            .parked
            .iter()
            .filter(|car| {
                let Some(cell) = cell_at(car.position[0], car.position[2]) else {
                    return false;
                };
                view.structures_in_chunk(cell.chunk_address().0)
                    .any(|s| s.cell == cell && companies::look(&s).is_some())
            })
            .count();
        assert!(
            on_houses > 0,
            "expected real parked vehicles on house driveways near {house_cell:?}"
        );
        // No tree grows through a car, on a lot or beside a road.
        let trees: Vec<_> = scene
            .instances
            .iter()
            .filter(|i| matches!(i.key, VisualKey::Plant { plant, .. } if plant.is_tree()))
            .collect();
        for car in &scene.parked {
            let [x, _, z] = car.position;
            for tree in &trees {
                let [tx, _, tz] = tree.center;
                let ahead = (tx - x) * car.forward[0] + (tz - z) * car.forward[2];
                let aside = (tx - x) * car.forward[2] - (tz - z) * car.forward[0];
                assert!(
                    ahead.abs() > 2.4 || aside.abs() > 1.1,
                    "a tree stands in the car at {:?}",
                    car.position
                );
            }
        }
        // Nothing that may stand elsewhere is in the way of a drive.
        let mut drives = 0;
        for piece in cache.pieces.values() {
            let homes = piece.made_from.homes_on(&cache.roads);
            let ways: Vec<_> = homes.iter().flat_map(Home::ways).collect();
            drives += ways.len();
            for i in &piece.streets.instances {
                let VisualKey::Building { model, .. } = i.key else {
                    continue;
                };
                let movable = |c: Country| {
                    [Street::Shelter, Street::Bench, Street::Kiosk].map(|what| c.street(what))
                };
                if Country::ALL
                    .into_iter()
                    .any(|c| movable(c).contains(&model))
                {
                    let at = [i.center[0], i.center[2]];
                    assert!(
                        !ways.iter().any(|w| w.covers(at, 0.0)),
                        "{model:?} at {at:?} stands before a drive"
                    );
                }
            }
        }
        assert!(drives > 0);
        // Lawn houses also drape paved approach aprons connecting their driveways
        // and front walkways across the front verge out to the street sidewalk.
        let approaches = scene
            .instances
            .iter()
            .filter(|i| matches!(i.key, VisualKey::Paving(_)) && i.half[0].min(i.half[2]) < 3.0)
            .count();
        assert!(
            approaches > 0,
            "expected driveway/walkway approach aprons near {house_cell:?}"
        );
    }
}
