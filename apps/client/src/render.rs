//! Instanced terrain patches, trees, structures and overlays. Owns no gameplay state.
mod afar;
mod crags;
mod crowd;
mod cull;
mod fall;
mod frame;
mod ground;
mod lamps;
mod materials;
pub mod meadow;
mod relief;
mod screens;
mod ships;
pub mod timing;
mod traffic;
mod waves;
use crate::{
    atlas::{Chart, MapLayer},
    buildings::{self, skin::Skin},
    camera::Camera,
    harbour::Footprint,
    models::{CATALOG, Model, ModelMesh, ModelVertex, PART_SIZES},
    palette::{COUNTRIES, FALLBACK, Palette, Rgba, heights_table, srgb, wealth_color},
    plants::{PLANTS, Plant},
    portraits::{self, Picture},
    roads::Shape,
    scene::{Face, Flat, Layer, Scene, VisualKey},
    shadows::{self, CASCADES, Cascade, Shadows},
    sky::{Look, Moment, Sky},
    terrain,
};
use bytemuck::{Pod, Zeroable};
use crags::Crags;
use crowd::Crowd;
pub use cull::Kind;
use cull::{CARD, Draw, Shown, Solids};
use fall::Fall;
pub use frame::Quality;
use frame::{Frame, LIGHT, SAMPLES};
use game_core::grid::CELLS_PER_SIDE;
use lamps::{Lamps, POOLS};
use materials::Materials;
use meadow::Meadow;
use relief::{Laid, Relief, Tools};
use screens::Screens;
use ships::{Ships, WAKES, Wake};
use std::{collections::HashMap, sync::Arc, thread};
use timing::Timing;
use traffic::Traffic;
use waves::Waves;
use wgpu::util::DeviceExt;

/// What one percent of glass adds to the number of a clip. Matches `boxes.wgsl`.
const GLASS: f32 = 256.0;
/// Patches of the road.
const ROAD: u32 = 64;
/// The road on a piece of a bridge.
const DECK: u32 = 65;
/// Boxes that climb along their length.
const SLOPING: u32 = 17;
/// A video wall from afar.
const SCREEN: u32 = 18;
/// Quays that the ground knows. Matches `globals.wgsl`.
const QUAYS: usize = 4;
/// The head of a street lamp.
const LANTERN: u32 = 19;
/// The slab under a building, which is paved as far as it shows.
const FORECOURT: u32 = 21;
/// Poured-concrete box primitives (outdoor house steps, parapets).
const CONCRETE_BOX: u32 = 22;
/// A model that bends along a piece of road: stretched to its width, or beside it.
const BENT: u32 = 23;
const BESIDE: u32 = 24;
/// The lawn and the beds within the walls of a garden.
const GARDEN: u32 = 25;
/// The squares of a zone, each with a firm edge.
const LOT: u32 = 20;
/// The road lies this far above the ground.
const ROAD_TOP: f32 = 0.06;
/// A planned road lies over those that are there.
const PLAN_TOP: f32 = 0.14;
/// Below this strength the shaders skip the sun. Matches `light.wgsl`.
const FAINT: f32 = 0.004;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// Reversed depth: zero is infinitely far.
const FAR_DEPTH: f32 = 0.0;
/// Seconds after which a frame has nothing to do with the last one.
const CUT: f32 = 0.5;
/// Seconds in which the exposure comes most of the way to what a view wants.
const ADAPT: f32 = 0.8;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vertex {
    position: [f32; 3],
    normal: [f32; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct GpuBox {
    pub center: [f32; 3],
    pub contact: f32,
    pub half: [f32; 3],
    pub color: [f32; 4],
    pub kind: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    view_proj: [[f32; 4]; 4],
    /// With metres per pixel for each metre from the eye after the light of the
    /// sky, and seconds for wind and water after that of the ground.
    look: Look,
    focus: [f32; 4],
    /// Eye position and haze distance.
    eye: [f32; 4],
    /// Scaled view axes for rebuilding rays, the focus's clip-space x,
    /// the view distance and the seconds of people and traffic.
    right: [f32; 4],
    up: [f32; 4],
    forward: [f32; 4],
    cascades: [Cascade; CASCADES],
    pools: [Cascade; POOLS],
    last_view_proj: [[f32; 4]; 4],
    /// How much of the new frame counts, and how far exposure moves.
    memory: [f32; 4],
    /// Whether borders are known, whether the ground shows whose it is, whether
    /// it shows what it holds, and how clear the lines of height are.
    chart: [f32; 4],
    /// The colour of what it holds, and of each country.
    wealth: [f32; 4],
    countries: [[f32; 4]; 4],
    /// The town from above and the light in its air.
    laid: Laid,
    /// Ships that move, the nearest first.
    wakes: [Wake; WAKES],
    quays: [Footprint; QUAYS],
}

/// Which mesh a building is drawn with.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum BuildingMesh {
    /// A design from a file, and the place of the mesh in it.
    Design(Model, u8),
    /// A shape that the client [made](crate::buildings).
    Made(u16),
}

// Boundaries between the fixed batches. Material numbers are shared with WGSL.
#[derive(Debug, Default, PartialEq)]
pub struct Batches {
    /// The end of one batch per building mesh, before the boxes.
    models: Vec<(BuildingMesh, u32)>,
    solid: u32,
    /// The end of one batch per plant, after the boxes.
    plants: Vec<(Plant, u32)>,
    /// The end of the squares of long grass, after the plants.
    meadows: u32,
    terrain: u32,
    overlays: u32,
    /// Roads that are there, among what is laid over the land.
    roads: std::ops::Range<u32>,
}

impl Batches {
    fn model_ranges(&self) -> impl Iterator<Item = (BuildingMesh, std::ops::Range<u32>)> {
        let mut start = 0;
        self.models.iter().map(move |&(mesh, end)| {
            let range = start..end;
            start = end;
            (mesh, range)
        })
    }

    fn plant_ranges(&self) -> impl Iterator<Item = (Plant, std::ops::Range<u32>)> {
        let mut start = self.solid;
        self.plants.iter().map(move |&(plant, end)| {
            let range = start..end;
            start = end;
            (plant, range)
        })
    }

    /// Where the boxes begin.
    fn boxes(&self) -> u32 {
        self.models.last().map_or(0, |m| m.1)
    }

    fn meadow_range(&self) -> std::ops::Range<u32> {
        let start = self.plants.last().map_or(self.solid, |p| p.1);
        start..self.meadows.max(start)
    }

    /// Where the land begins.
    fn land(&self) -> u32 {
        self.meadow_range().end
    }
}

/// A turn in 65,536ths of a circle.
fn quantized(turn: f32) -> u32 {
    let share = turn.rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU;
    (share * 65536.0).round() as u32 & 0xffff
}

pub fn gpu_instances(scene: &Scene, palette: &Palette) -> (Vec<GpuBox>, Batches) {
    // Neighbours mostly share a material, and looking one up is slow.
    let mut last: Option<(VisualKey, Rgba)> = None;
    let mut resolve = |key: VisualKey| {
        let key = key.material();
        match last {
            Some((held, colour)) if held == key => colour,
            _ => last.insert((key, palette.resolve(key))).1,
        }
    };
    // Many buildings in a row share a shape.
    let mut seen = (u16::MAX, 0);
    let mut glass = |key: VisualKey| match key {
        VisualKey::Made { shape, .. } => {
            if seen.0 != shape {
                seen = (shape, buildings::shape(shape).glass);
            }
            seen.1
        }
        _ => buildings::Shape::WINDOWS,
    };
    let mut convert = |i: &crate::scene::Instance| GpuBox {
        center: i.center,
        contact: match i.key {
            // Buildings carry the number of floors below the mesh.
            VisualKey::Building { floor, .. } => f32::from(floor),
            VisualKey::Made { .. } => 0.0,
            VisualKey::Frame | VisualKey::Scaffold | VisualKey::Apartment => 1.0,
            VisualKey::Bridge { slope, .. } | VisualKey::Wire { slope } => {
                f32::from(slope) / VisualKey::SLOPE
            }
            VisualKey::Bent { bend, .. } => f32::from(bend.slope) / VisualKey::SLOPE,
            // Twelve bits for each side, and one more than nothing. A float holds that
            // exactly.
            VisualKey::Wedge { lean, .. } => {
                let [east, west] = lean.map(|l| l as u32 & 0xfff);
                (1 + (east | west << 12)) as f32
            }
            _ => 0.0,
        },
        half: i.half,
        color: match (resolve(i.key), i.key) {
            (FALLBACK, _) => FALLBACK,
            // Three colours of 24 bits, which a float holds exactly. After the
            // number of the clip comes how much of the front is glass.
            (_, VisualKey::Building { paint, .. } | VisualKey::Made { paint, .. }) => [
                paint.wall as f32,
                paint.roof as f32,
                paint.accent as f32,
                f32::from(paint.show) + GLASS * f32::from(glass(i.key)),
            ],
            (_, VisualKey::Bent { bend, .. }) => {
                let [a, b] = bend.ends.map(|v| f32::from(v) / VisualKey::SLOPE);
                let [from, to] = bend.aside.map(|v| f32::from(v) / 1000.0);
                [a, b, from, to]
            }
            // Which clip runs on it.
            (
                _,
                VisualKey::Distant {
                    face: Face::Screen,
                    colour,
                },
            ) => [colour as f32, 0.0, 0.0, 1.0],
            (_, VisualKey::Distant { colour, .. }) => srgb(colour, 1.0),
            (
                _,
                VisualKey::Paving(own)
                | VisualKey::Wedge {
                    ground: Flat::Paving(own),
                    ..
                },
            ) => [f32::from(own.code()), 0.0, 0.0, 1.0],
            (
                _,
                VisualKey::Garden(own)
                | VisualKey::Wedge {
                    ground: Flat::Garden(own),
                    ..
                },
            ) => [f32::from(own.code()), 0.0, 0.0, 1.0],
            // One more, since zero stands for no paving of a lot.
            (_, VisualKey::Terrace(own)) => [f32::from(own.code()) + 1.0, 0.0, 0.0, 1.0],
            (_, VisualKey::Plant { plant, leaf, petal }) => {
                let autumn = f32::from(plant.autumn());
                [leaf as f32, petal as f32, autumn, 1.0]
            }
            (colour, _) => colour,
        },
        kind: match i.key.upright() {
            VisualKey::Land {
                buildable: true, ..
            } => 1,
            VisualKey::Land {
                buildable: false, ..
            } => 2,
            VisualKey::Water => 3,
            VisualKey::Paving(_) => 7,
            VisualKey::Lamp => LANTERN,
            VisualKey::Limestone => CONCRETE_BOX,
            VisualKey::Foundation | VisualKey::Terrace(_) => FORECOURT,
            VisualKey::Lawn => 14,
            VisualKey::Garden(_) => GARDEN,
            VisualKey::ContactShadow => 13,
            VisualKey::Lot { .. } => LOT,
            VisualKey::Apartment => 5,
            VisualKey::Workplace => 6,
            VisualKey::Bridge { .. } | VisualKey::Wire { .. } => SLOPING,
            VisualKey::Bent { bend, .. } => [BESIDE, BENT][usize::from(bend.stretch)],
            VisualKey::Plant { plant, .. } => afar::layer(plant).unwrap_or(0),
            VisualKey::Meadow { parts } => u32::from(parts),
            VisualKey::Distant { face, .. } => match face {
                Face::Homes => 5,
                Face::Work => 6,
                Face::Plain => 0,
                Face::Roof => 16,
                Face::Screen => SCREEN,
            },
            _ => 0,
        } | quantized(i.turn) << 16,
    };
    let group = |i: &crate::scene::Instance| match i.key.upright() {
        VisualKey::Building { .. } | VisualKey::Made { .. } | VisualKey::Bent { .. } => MODELS,
        VisualKey::Land { .. } | VisualKey::Water | VisualKey::Selection => 2,
        VisualKey::Lawn | VisualKey::Garden(_) => 4,
        VisualKey::Meadow { .. } => 1,
        VisualKey::Paving(_) => 6,
        VisualKey::ContactShadow | VisualKey::Lot { .. } => 9,
        VisualKey::Preview | VisualKey::Marquee => 9,
        VisualKey::TownSite { .. } | VisualKey::Razed => 9,
        _ if i.layer == Layer::Overlay => 3,
        _ => 0,
    };
    const MODELS: u8 = 20;
    // Every mesh is a batch of its own.
    let mut meshes = std::collections::BTreeMap::<BuildingMesh, Vec<GpuBox>>::new();
    let mut plants = std::collections::BTreeMap::<Plant, Vec<GpuBox>>::new();
    let mut groups: [Vec<GpuBox>; 10] = Default::default();
    for i in &scene.instances {
        let own = match i.key {
            // The crowd draws them.
            VisualKey::Person { .. } => continue,
            VisualKey::Building { model, piece, .. } => meshes
                .entry(BuildingMesh::Design(model, piece))
                .or_default(),
            VisualKey::Bent { model, .. } => {
                meshes.entry(BuildingMesh::Design(model, 0)).or_default()
            }
            VisualKey::Made { shape, .. } => meshes.entry(BuildingMesh::Made(shape)).or_default(),
            VisualKey::Plant { plant, .. } => plants.entry(plant).or_default(),
            _ => &mut groups[usize::from(group(i))],
        };
        own.push(convert(i));
    }
    let paint = palette.resolve(VisualKey::Road);
    let patch = |p: &crate::roads::Patch, top: f32| {
        let (x, z) = p.cell.coordinates();
        let place = |v: u32| v as f32 * 16.0 + 8.0;
        GpuBox {
            center: [place(x), top * 0.5, place(z)],
            contact: 0.0,
            half: [8.0, top * 0.5, 8.0],
            // The shapes of the patch in place of a colour.
            color: match paint {
                FALLBACK => FALLBACK,
                _ => [p.first as f32, p.count as f32, 0.0, 1.0],
            },
            kind: ROAD,
        }
    };
    let span = |s: &crate::roads::Span, top: f32| GpuBox {
        center: [s.middle[0], s.middle[1] + top, s.middle[2]],
        contact: s.slope,
        half: [s.half[0], 0.0, s.half[1]],
        color: match paint {
            FALLBACK => FALLBACK,
            // Its shapes, and which of them is its own.
            _ => [s.first as f32, s.count as f32, s.own as f32, 1.0],
        },
        kind: DECK | quantized(s.turn) << 16,
    };
    groups[8].extend(scene.roads.iter().map(|p| patch(p, ROAD_TOP)));
    groups[8].extend(scene.spans.iter().map(|s| span(s, ROAD_TOP)));
    groups[9].extend(scene.plan.iter().map(|p| patch(p, PLAN_TOP)));
    groups[9].extend(scene.plan_spans.iter().map(|s| span(s, PLAN_TOP)));
    let mut out = Vec::with_capacity(scene.instances.len());
    let models = meshes
        .into_iter()
        .map(|(mesh, own)| {
            out.extend(own);
            (mesh, out.len() as u32)
        })
        .collect();
    out.append(&mut groups[0]);
    let solid = out.len() as u32;
    let plants = plants
        .into_iter()
        .map(|(plant, own)| {
            out.extend(own);
            (plant, out.len() as u32)
        })
        .collect();
    let mut batch = |id: usize| {
        out.append(&mut groups[id]);
        out.len() as u32
    };
    let mut ends = Batches {
        models,
        solid,
        plants,
        meadows: batch(1),
        terrain: batch(2),
        overlays: batch(3),
        roads: 0..0,
    };
    // Patches of a few cells, laid over each other in this order: they blend
    // at their edges and write no depth.
    batch(4);
    ends.roads = batch(6)..batch(8);
    batch(9);
    (out, ends)
}

/// A scene as the graphics card wants it. Making it takes longer than sending it, and
/// needs no card.
pub struct Packed {
    solids: Solids,
    batches: Batches,
    /// The made buildings among it, by number.
    shapes: Vec<u16>,
    lamps: Vec<lamps::Lamp>,
}

pub fn pack(scene: &Scene, palette: &Palette) -> Packed {
    let (boxes, batches) = gpu_instances(scene, palette);
    let shapes = batches.model_ranges().filter_map(|(mesh, _)| match mesh {
        BuildingMesh::Made(shape) => Some(shape),
        BuildingMesh::Design(..) => None,
    });
    Packed {
        shapes: shapes.collect(),
        solids: Solids::new(boxes, &batches),
        batches,
        lamps: lamps::standing(scene),
    }
}

/// What each view of a frame would draw, without a device.
#[cfg(test)]
pub fn shown(scene: &Scene, camera: &Camera) -> Shown {
    let (boxes, batches) = gpu_instances(scene, &Palette::placeholder());
    let mut shown = Shown::default();
    let toward = Look::studio().toward();
    let cascades = shadows::fit(camera, 2048, toward);
    shown.find(&Solids::new(boxes, &batches), camera, &cascades, toward);
    shown
}

fn cube() -> (Vec<Vertex>, Vec<u16>) {
    let faces: [([f32; 3], [f32; 3], [f32; 3]); 6] = [
        ([1., 0., 0.], [0., 1., 0.], [0., 0., 1.]),
        ([-1., 0., 0.], [0., 0., 1.], [0., 1., 0.]),
        ([0., 1., 0.], [0., 0., 1.], [1., 0., 0.]),
        ([0., -1., 0.], [1., 0., 0.], [0., 0., 1.]),
        ([0., 0., 1.], [1., 0., 0.], [0., 1., 0.]),
        ([0., 0., -1.], [0., 1., 0.], [1., 0., 0.]),
    ];
    let mut vertices = Vec::with_capacity(24);
    let mut indices = Vec::with_capacity(36);
    for (n, u, v) in faces {
        let base = vertices.len() as u16;
        for (su, sv) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] {
            let position = [0, 1, 2].map(|a| n[a] + u[a] * su + v[a] * sv);
            vertices.push(Vertex {
                position,
                normal: n,
            });
        }
        indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
    }
    (vertices, indices)
}

/// The first 3 × 3 cells also drape roads, lots and small shadows.
fn grid() -> (Vec<Vertex>, Vec<u16>) {
    let n = game_core::grid::CHUNK_SIDE as u16;
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for z in 0..=n {
        for x in 0..=n {
            vertices.push(Vertex {
                position: [f32::from(x), 0.0, f32::from(z)],
                normal: [0.0, 1.0, 0.0],
            });
        }
    }
    for small in [true, false] {
        for z in 0..n {
            for x in 0..n {
                if (x < 3 && z < 3) == small {
                    let a = z * (n + 1) + x;
                    let c = a + n + 1;
                    indices.extend([a, c, a + 1, a + 1, c, c + 1]);
                }
            }
        }
    }
    (vertices, indices)
}

struct Mesh {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
}

impl Mesh {
    fn new<V: Pod>(device: &wgpu::Device, (v, i): (Vec<V>, Vec<u16>)) -> Self {
        let buffer = |label, contents, usage| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents,
                usage,
            })
        };
        Self {
            vertices: buffer(
                "vertices",
                bytemuck::cast_slice(&v),
                wgpu::BufferUsages::VERTEX,
            ),
            indices: buffer(
                "indices",
                bytemuck::cast_slice(&i),
                wgpu::BufferUsages::INDEX,
            ),
            count: i.len() as u32,
        }
    }

    fn bytes(&self) -> u64 {
        self.vertices.size() + self.indices.size()
    }

    fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        pipeline: &wgpu::RenderPipeline,
        instances: std::ops::Range<u32>,
    ) {
        pass.set_pipeline(pipeline);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        pass.draw_indexed(0..self.count, 0, instances);
    }
}

/// Where a mesh lies in the shared buffers.
struct Part {
    first: u32,
    base: i32,
    /// Indices to draw at each level: all of them, then fewer.
    counts: [u32; PART_SIZES.len() + 1],
}

/// The meshes of all designs in one pair of buffers.
struct Models {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    /// By design in `Model::ALL` order, then by piece. Empty if they failed to
    /// load.
    parts: Vec<Vec<Part>>,
}

/// Corners and indices that one page of made buildings holds. Every mesh fits.
const PAGE: [usize; 2] = [1 << 17, 1 << 18];
/// Pages beyond which shapes that the scene no longer shows are let go.
const PAGES: usize = 40;
/// Bytes of shapes to send in a frame before the scene shows them. The last
/// shape may exceed it.
const AHEAD: usize = 256 << 10;

struct Page {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    /// Corners and indices in use.
    used: [usize; 2],
}

/// The meshes of the made buildings that the scene shows, and of those it
/// showed before while there is room.
#[derive(Default)]
struct Made {
    pages: Vec<Page>,
    /// By number of the shape: its page and its place there.
    parts: HashMap<u16, (usize, Part)>,
    /// Shapes before this number were sent, or would have been.
    next: usize,
}

impl Made {
    /// Hold these shapes, and send the ones that are new.
    fn hold(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, shown: &[u16]) {
        let first = self.pages.len().saturating_sub(1);
        self.add(device, queue, shown, first);
        if self.pages.len() > PAGES && self.parts.len() > shown.len() {
            *self = Self {
                next: self.next,
                ..Self::default()
            };
            self.add(device, queue, shown, 0);
        }
    }

    /// Send some of these shapes, and tell whether all are held.
    fn approach(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, shown: &[u16]) -> bool {
        let missing: Vec<u16> = {
            let missing = shown.iter().filter(|s| !self.parts.contains_key(s));
            missing.copied().collect()
        };
        let mut bytes = 0;
        let some = missing.iter().take_while(|&&number| {
            let before = bytes;
            bytes += size_of_mesh(number);
            before < AHEAD
        });
        let some: Vec<u16> = some.copied().collect();
        if !some.is_empty() {
            self.add(device, queue, &some, self.pages.len().saturating_sub(1));
        }
        some.len() == missing.len()
    }

    /// Send a few of the shapes that were made ahead.
    fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let new = self.ahead();
        if !new.is_empty() {
            self.add(device, queue, &new, self.pages.len().saturating_sub(1));
        }
    }

    /// The next shapes to send ahead. Half of the pages stay free for what the
    /// scene shows.
    fn ahead(&mut self) -> Vec<u16> {
        let (made, mut bytes, mut out) = (buildings::shapes_made(), 0, Vec::new());
        while self.next < made && bytes < AHEAD && self.pages.len() < PAGES / 2 {
            let number = self.next as u16;
            self.next += 1;
            if !self.parts.contains_key(&number) {
                bytes += size_of_mesh(number);
                out.push(number);
            }
        }
        out
    }

    /// Add what is missing, from this page on.
    fn add(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, shown: &[u16], first: usize) {
        let missing = shown.iter().filter(|s| !self.parts.contains_key(s));
        let missing: Vec<u16> = missing.copied().collect();
        let mut missing = missing.into_iter().peekable();
        let mut page = first;
        while missing.peek().is_some() {
            if page == self.pages.len() {
                self.pages.push(Page::new(device));
            }
            let held = &mut self.pages[page];
            let start = held.used;
            let (mut vertices, mut indices) = (Vec::<ModelVertex>::new(), Vec::<u16>::new());
            while let Some(&number) = missing.peek() {
                let mesh = &buildings::shape(number).mesh;
                let used = [start[0] + vertices.len(), start[1] + indices.len()];
                // The end is rounded up to an even number below.
                if used[0] + mesh.vertices.len() > PAGE[0] || used[1] + mesh.indices.len() > PAGE[1]
                {
                    break;
                }
                let part = Part {
                    first: used[1] as u32,
                    base: used[0] as i32,
                    counts: counts(mesh),
                };
                self.parts.insert(number, (page, part));
                vertices.extend_from_slice(&mesh.vertices);
                indices.extend_from_slice(&mesh.indices);
                missing.next();
            }
            // A copy needs a multiple of four bytes.
            indices.resize(indices.len().next_multiple_of(2), 0);
            held.used = [start[0] + vertices.len(), start[1] + indices.len()];
            let at = [
                start[0] * size_of::<ModelVertex>(),
                start[1] * size_of::<u16>(),
            ];
            queue.write_buffer(
                &held.vertices,
                at[0] as u64,
                bytemuck::cast_slice(&vertices),
            );
            queue.write_buffer(&held.indices, at[1] as u64, bytemuck::cast_slice(&indices));
            page += 1;
        }
    }

    fn bytes(&self) -> u64 {
        let page = |p: &Page| p.vertices.size() + p.indices.size();
        self.pages.iter().map(page).sum()
    }
}

impl Page {
    fn new(device: &wgpu::Device) -> Self {
        let buffer = |size: usize, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("made buildings"),
                size: size as u64,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        Self {
            vertices: buffer(
                PAGE[0] * size_of::<ModelVertex>(),
                wgpu::BufferUsages::VERTEX,
            ),
            indices: buffer(PAGE[1] * size_of::<u16>(), wgpu::BufferUsages::INDEX),
            used: [0; 2],
        }
    }
}

/// Bytes of the mesh of a made building.
fn size_of_mesh(number: u16) -> usize {
    let mesh = &buildings::shape(number).mesh;
    size_of_val(&mesh.vertices[..]) + size_of_val(&mesh.indices[..])
}

/// The page that holds a building, its place there and the buffers of the page.
/// Designs from files have a page of their own.
fn held<'a>(
    models: &'a Models,
    made: &'a Made,
    mesh: BuildingMesh,
) -> (usize, &'a Part, &'a wgpu::Buffer, &'a wgpu::Buffer) {
    match mesh {
        BuildingMesh::Design(model, piece) => {
            let part = &models.parts[model as usize][usize::from(piece)];
            (usize::MAX, part, &models.vertices, &models.indices)
        }
        BuildingMesh::Made(shape) => {
            let (page, part) = &made.parts[&shape];
            let p = &made.pages[*page];
            (*page, part, &p.vertices, &p.indices)
        }
    }
}

/// How many indices each level of detail draws.
fn counts(mesh: &ModelMesh) -> [u32; PART_SIZES.len() + 1] {
    let mut counts = [mesh.indices.len() as u32; PART_SIZES.len() + 1];
    counts[1..].copy_from_slice(&mesh.parts);
    counts
}

impl Models {
    fn new(device: &wgpu::Device) -> Self {
        let (mut vertices, mut indices) = (Vec::<ModelVertex>::new(), Vec::<u16>::new());
        let mut add = |mesh: &ModelMesh| {
            let part = Part {
                first: indices.len() as u32,
                base: vertices.len() as i32,
                counts: counts(mesh),
            };
            vertices.extend_from_slice(&mesh.vertices);
            indices.extend_from_slice(&mesh.indices);
            part
        };
        let parts = CATALOG.as_ref().map_or_else(Vec::new, |catalog| {
            let design = |&m| catalog.design(m).meshes.iter().map(&mut add).collect();
            Model::ALL.iter().map(design).collect()
        });
        // A copy into a buffer needs a multiple of four bytes, and a binding
        // at least one element.
        indices.resize(indices.len().next_multiple_of(2).max(2), 0);
        vertices.resize(vertices.len().max(1), ModelVertex::zeroed());
        let buffer = |label, contents, usage| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents,
                usage,
            })
        };
        Self {
            vertices: buffer(
                "building vertices",
                bytemuck::cast_slice(&vertices),
                wgpu::BufferUsages::VERTEX,
            ),
            indices: buffer(
                "building indices",
                bytemuck::cast_slice(&indices),
                wgpu::BufferUsages::INDEX,
            ),
            parts,
        }
    }

    fn bytes(&self) -> u64 {
        self.vertices.size() + self.indices.size()
    }
}

pub struct Renderer {
    format: wgpu::TextureFormat,
    frame: Frame,
    pub timing: Timing,
    shadows: Shadows,
    /// Draw depth alone, before any colour.
    depth_box: wgpu::RenderPipeline,
    depth_plant: wgpu::RenderPipeline,
    /// What a plant has besides leaves needs no cutting to shape.
    depth_wood: wgpu::RenderPipeline,
    depth_terrain: wgpu::RenderPipeline,
    crag_pipeline: wgpu::RenderPipeline,
    shadow_crag: wgpu::RenderPipeline,
    depth_crag: wgpu::RenderPipeline,
    crags: Crags,
    depth_model: wgpu::RenderPipeline,
    depth_vehicle: wgpu::RenderPipeline,
    /// Pictures of plants in the distance, on cards.
    depth_afar: wgpu::RenderPipeline,
    shadow_afar: wgpu::RenderPipeline,
    afar_pipeline: wgpu::RenderPipeline,
    afar_bytes: u64,
    /// The card in the buffers of the plants.
    card: std::ops::Range<u32>,
    depth_meadow: wgpu::RenderPipeline,
    meadow_pipeline: wgpu::RenderPipeline,
    /// Squares of long grass, by how finely they are drawn.
    meadow: Mesh,
    blades: Vec<std::ops::Range<u32>>,
    materials: wgpu::BindGroup,
    screens: Screens,
    waves: Waves,
    shadow_solid: wgpu::RenderPipeline,
    shadow_plant: wgpu::RenderPipeline,
    shadow_wood: wgpu::RenderPipeline,
    sky_pipeline: wgpu::RenderPipeline,
    fall: Fall,
    lamps: Lamps,
    relief: Relief,
    /// What the sky does over the town.
    look: Look,
    opaque_pipeline: wgpu::RenderPipeline,
    overlay_pipeline: wgpu::RenderPipeline,
    terrain_pipeline: wgpu::RenderPipeline,
    plant_pipeline: wgpu::RenderPipeline,
    person_pipeline: wgpu::RenderPipeline,
    shadow_person: wgpu::RenderPipeline,
    depth_person: wgpu::RenderPipeline,
    model_pipeline: wgpu::RenderPipeline,
    shadow_model: wgpu::RenderPipeline,
    vehicle_pipeline: wgpu::RenderPipeline,
    shadow_vehicle: wgpu::RenderPipeline,
    ship_pipeline: wgpu::RenderPipeline,
    shadow_ship: wgpu::RenderPipeline,
    depth_ship: wgpu::RenderPipeline,
    traffic: Traffic,
    crowd: Crowd,
    ships: Ships,
    quays: [Footprint; QUAYS],
    models: Models,
    made: Made,
    /// The pictures of the interface, and the large building among them.
    portraits: Option<(wgpu::Texture, Vec<Picture>)>,
    cube: Mesh,
    grid: Mesh,
    /// All plants in one pair of buffers.
    plants: Mesh,
    globals: wgpu::Buffer,
    heights: wgpu::Buffer,
    /// What the road patches of the scene consist of.
    shapes: wgpu::Buffer,
    /// What it holds. Roads change far less often than the scene.
    paved: Vec<u8>,
    /// Borders and nature of each cell, and what they were sent for.
    facts: wgpu::Buffer,
    /// How close buildings stand in each cell, and what it holds.
    towns: wgpu::Buffer,
    poses: wgpu::Buffer,
    town: Option<Arc<Vec<u8>>>,
    /// The map whose ground is in `heights`.
    ground: u32,
    chart: Option<Chart>,
    layout: wgpu::BindGroupLayout,
    bind_group: wgpu::BindGroup,
    /// Land and overlays, each at its place in the whole scene. The places of
    /// solid things before them stay empty.
    instances: wgpu::Buffer,
    capacity: usize,
    batches: Batches,
    total: u32,
    /// Everything solid, and what the views of the last frame showed of it.
    solids: Solids,
    shown: Shown,
    /// The instances in `shown`.
    visible: wgpu::Buffer,
    room: usize,
    /// Seconds of presentation time for ambient animation. Never gameplay.
    clock: f32,
    weather: f32,
    /// The view of the last frame, and its seconds of wind and water.
    last: Option<([[f32; 4]; 4], f32)>,
}

#[derive(Clone, Copy, PartialEq)]
enum Bound {
    Page(usize),
    Plants,
}

impl Renderer {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        quality: Quality,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("boxes"),
            source: wgpu::ShaderSource::Wgsl(
                [
                    relief::switch(quality),
                    include_str!("render/globals.wgsl"),
                    include_str!("render/light.wgsl"),
                    include_str!("render/relief.wgsl"),
                    include_str!("render/water.wgsl"),
                    &heights_table(),
                    include_str!("render/land.wgsl"),
                    &Skin::table(),
                    include_str!("boxes.wgsl"),
                    include_str!("render/afar.wgsl"),
                    include_str!("render/meadow.wgsl"),
                    include_str!("render/crag.wgsl"),
                    include_str!("render/fall.wgsl"),
                    include_str!("render/uplift.wgsl"),
                ]
                .concat()
                .into(),
            ),
        });
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let heights = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("ground and water"),
            contents: bytemuck::cast_slice(&terrain::waters()),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("globals"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT | wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    // Lines of height are worked out where they are drawn.
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    // Grass asks them for the place where it stands.
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    // Grass asks them for the place where it stands.
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let shapes = Self::shape_buffer(device, 1024);
        // Empty until a scene brings a chart.
        let facts = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("borders and nature"),
            size: u64::from(CELLS_PER_SIDE * CELLS_PER_SIDE) * size_of::<u32>() as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let towns = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("towns"),
            size: u64::from(CELLS_PER_SIDE * CELLS_PER_SIDE),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let poses = Crowd::poses(device);
        let bind_group = Self::bind(
            device,
            &layout,
            [&globals, &heights, &shapes, &facts, &towns, &poses],
        );
        let shadows = Shadows::new(device, quality.shadow_size());
        let frame = Frame::new(device, &layout, format, quality);
        let screens = Screens::new(device);
        let waves = Waves::new(device, queue);
        let Materials {
            layout: surface_layout,
            group: materials,
            afar: distant,
        } = materials::upload(device, queue, &screens, &waves.view, quality);
        let depth_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("caster"),
            bind_group_layouts: &[
                Some(&layout),
                Some(&shadows.caster_layout),
                Some(&surface_layout),
            ],
            immediate_size: 0,
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("lit scene"),
            bind_group_layouts: &[
                Some(&layout),
                Some(&frame.scene_layout),
                Some(&surface_layout),
            ],
            immediate_size: 0,
        });
        let vertex_attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3];
        let model_attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 7 => Unorm8x4, 8 => Float32x2, 9 => Uint8x4];
        let instance_attrs = wgpu::vertex_attr_array![2 => Float32x3, 3 => Float32, 4 => Float32x3, 5 => Float32x4, 6 => Uint32];
        let (maker, shaders, lit) = (device.clone(), shader.clone(), pipeline_layout.clone());
        // Without a fragment shader a pipeline draws depth: the sun's with a
        // caster, and otherwise the eye's.
        let compile = move |vs: &str, fs: Option<&str>, overlay: bool| {
            let sun = vs.contains("caster") || vs == "vs_canopy";
            // Some fragment shaders only cut a mesh to shape.
            let cut = [
                "fs_cut",
                "fs_cut_plant",
                "fs_canopy",
                "fs_cut_afar",
                "fs_afar_caster",
            ];
            let colour = fs.is_some_and(|fs| !cut.contains(&fs));
            let boxes = size_of::<GpuBox>() as u64;
            // Bytes and attributes of a vertex and of an instance.
            let ([vertex, instance], [own, each]): (_, [&[_]; 2]) = if vs.starts_with("vs_vehicle")
            {
                (Traffic::STRIDES, [&Traffic::VERTEX, &Traffic::INSTANCE])
            } else if vs.starts_with("vs_crag") {
                (Crags::STRIDES, [&Crags::VERTEX, &Crags::INSTANCE])
            } else if vs.starts_with("vs_person") {
                (Crowd::STRIDES, [&Crowd::VERTEX, &Crowd::INSTANCE])
            } else if ["vs_model", "vs_plant", "vs_canopy", "vs_afar", "vs_meadow"]
                .iter()
                .any(|start| vs.starts_with(start))
            {
                let vertex = size_of::<ModelVertex>() as u64;
                ([vertex, boxes], [&model_attrs, &instance_attrs])
            } else {
                let vertex = size_of::<Vertex>() as u64;
                ([vertex, boxes], [&vertex_attrs, &instance_attrs])
            };
            let buffers = [
                Some(wgpu::VertexBufferLayout {
                    array_stride: vertex,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: own,
                }),
                Some(wgpu::VertexBufferLayout {
                    array_stride: instance,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: each,
                }),
            ];
            let targets = &[Some(wgpu::ColorTargetState {
                format: LIGHT,
                blend: Some(if overlay {
                    wgpu::BlendState::ALPHA_BLENDING
                } else {
                    wgpu::BlendState::REPLACE
                }),
                write_mask: wgpu::ColorWrites::ALL,
            })];
            maker.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(if overlay { "overlay" } else { "opaque" }),
                layout: Some(if sun { &depth_layout } else { &lit }),
                vertex: wgpu::VertexState {
                    module: &shaders,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers: &buffers,
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    // Colour finds the depth of its own surface in place.
                    depth_write_enabled: Some(!colour),
                    // The sun's depth pass keeps ordinary depth. The view
                    // uses reversed depth, so nearer is greater.
                    depth_compare: Some(match (sun, colour) {
                        (true, _) => wgpu::CompareFunction::Less,
                        (_, false) => wgpu::CompareFunction::Greater,
                        // Between leaves the depth is that of what lies behind.
                        (_, true) if ["vs_plant", "vs_afar"].contains(&vs) => {
                            wgpu::CompareFunction::Equal
                        }
                        (_, true) => wgpu::CompareFunction::GreaterEqual,
                    }),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: if sun { 1 } else { SAMPLES },
                    ..Default::default()
                },
                fragment: fs.map(|fs| wgpu::FragmentState {
                    module: &shaders,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: if colour { targets } else { &[] },
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let sky_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sky"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_sky"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                // Drawn after opaque geometry: only uncovered pixels shade.
                depth_compare: Some(wgpu::CompareFunction::Equal),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: SAMPLES,
                ..Default::default()
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_sky"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: LIGHT,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let lamps = Lamps::new(device, &layout);
        let corners = |array_stride, attributes| wgpu::VertexBufferLayout {
            array_stride,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes,
        };
        let relief = Relief::new(
            device,
            &shader,
            [&layout, &shadows.caster_layout, &surface_layout],
            (&lamps.view, &lamps.sampler),
            [
                corners(size_of::<Vertex>() as u64, &vertex_attrs),
                corners(size_of::<ModelVertex>() as u64, &model_attrs),
                wgpu::VertexBufferLayout {
                    step_mode: wgpu::VertexStepMode::Instance,
                    ..corners(size_of::<GpuBox>() as u64, &instance_attrs)
                },
            ],
            quality,
        );
        let capacity = 1024;
        let grass = Meadow::new();
        let (plants, card) = {
            let (mut vertices, mut indices) = (PLANTS.vertices.clone(), PLANTS.indices.clone());
            let first = indices.len() as u32;
            // After all plants, and drawn from the start of the corners behind them.
            let corner = |x: f32, y: f32| ModelVertex {
                position: [x, y, 0.0],
                ..ModelVertex::zeroed()
            };
            vertices.extend([
                corner(-1.0, -1.0),
                corner(1.0, -1.0),
                corner(1.0, 1.0),
                corner(-1.0, 1.0),
            ]);
            indices.extend([0, 1, 2, 0, 2, 3]);
            // A copy into a buffer needs a multiple of four bytes.
            indices.resize(indices.len().next_multiple_of(2), 0);
            (Mesh::new(device, (vertices, indices)), first..first + 6)
        };
        afar::portray(
            device,
            queue,
            &shader,
            (&surface_layout, &materials),
            (&plants.vertices, &plants.indices),
            &distant,
        );
        // The driver compiles the shaders of a pipeline in the call that creates it, unless it
        // finds them on disk. After an update of the game or the driver it finds none, and one
        // after another they take half a minute or more.
        let both = compile.clone();
        let pipeline = |vs: &'static str, fs: Option<&'static str>| {
            let compile = compile.clone();
            thread::spawn(move || compile(vs, fs, false))
        };
        let crag_pipeline = pipeline("vs_crag", Some("fs_ground"));
        // The driver knows the shader of the second one from the first.
        let flat =
            thread::spawn(move || [true, false].map(|o| both("vs_ground", Some("fs_ground"), o)));
        let ship_pipeline = pipeline("vs_model_afloat", Some("fs_afloat"));
        let model_pipeline = pipeline("vs_model", Some("fs_model"));
        let opaque_pipeline = pipeline("vs_main", Some("fs_main"));
        let depth_box = pipeline("vs_main", None);
        let depth_plant = pipeline("vs_plant", Some("fs_cut_plant"));
        let depth_wood = pipeline("vs_plant", None);
        let depth_afar = pipeline("vs_afar", Some("fs_cut_afar"));
        let shadow_afar = pipeline("vs_afar_caster", Some("fs_afar_caster"));
        let afar_pipeline = pipeline("vs_afar", Some("fs_afar"));
        let depth_meadow = pipeline("vs_meadow", None);
        let meadow_pipeline = pipeline("vs_meadow", Some("fs_meadow"));
        let depth_person = pipeline("vs_person", None);
        let person_pipeline = pipeline("vs_person", Some("fs_person"));
        let shadow_person = pipeline("vs_person_caster", None);
        let depth_terrain = pipeline("vs_ground", Some("fs_cut"));
        let shadow_crag = pipeline("vs_crag_caster", None);
        let depth_crag = pipeline("vs_crag", None);
        let depth_model = pipeline("vs_model", None);
        let depth_vehicle = pipeline("vs_vehicle", None);
        let plant_pipeline = pipeline("vs_plant", Some("fs_plant"));
        let shadow_solid = pipeline("vs_caster", None);
        let shadow_plant = pipeline("vs_canopy", Some("fs_canopy"));
        let shadow_wood = pipeline("vs_canopy", None);
        let shadow_model = pipeline("vs_model_caster", None);
        let vehicle_pipeline = pipeline("vs_vehicle", Some("fs_vehicle"));
        let shadow_vehicle = pipeline("vs_vehicle_caster", None);
        let shadow_ship = pipeline("vs_model_afloat_caster", None);
        let depth_ship = pipeline("vs_model_afloat", None);
        fn done<T>(work: thread::JoinHandle<T>) -> T {
            work.join().expect("pipelines are made")
        }
        let [overlay_pipeline, terrain_pipeline] = done(flat);
        Self {
            format,
            frame,
            timing: Timing::new(device, queue),
            depth_box: done(depth_box),
            depth_plant: done(depth_plant),
            depth_wood: done(depth_wood),
            depth_afar: done(depth_afar),
            shadow_afar: done(shadow_afar),
            afar_pipeline: done(afar_pipeline),
            afar_bytes: afar::bytes(&distant),
            card,
            depth_meadow: done(depth_meadow),
            meadow_pipeline: done(meadow_pipeline),
            blades: grass.levels.to_vec(),
            meadow: Mesh::new(device, (grass.vertices, grass.indices)),
            depth_person: done(depth_person),
            person_pipeline: done(person_pipeline),
            shadow_person: done(shadow_person),
            depth_terrain: done(depth_terrain),
            crag_pipeline: done(crag_pipeline),
            shadow_crag: done(shadow_crag),
            depth_crag: done(depth_crag),
            crags: Crags::new(device),
            depth_model: done(depth_model),
            depth_vehicle: done(depth_vehicle),
            sky_pipeline,
            fall: Fall::new(device, &shader, &pipeline_layout, quality),
            lamps,
            relief,
            look: Look::studio(),
            opaque_pipeline: done(opaque_pipeline),
            overlay_pipeline,
            terrain_pipeline,
            plant_pipeline: done(plant_pipeline),
            shadow_solid: done(shadow_solid),
            shadow_plant: done(shadow_plant),
            shadow_wood: done(shadow_wood),
            model_pipeline: done(model_pipeline),
            shadow_model: done(shadow_model),
            vehicle_pipeline: done(vehicle_pipeline),
            shadow_vehicle: done(shadow_vehicle),
            ship_pipeline: done(ship_pipeline),
            shadow_ship: done(shadow_ship),
            depth_ship: done(depth_ship),
            traffic: Traffic::new(device),
            crowd: Crowd::new(device),
            ships: Ships::new(device),
            quays: Default::default(),
            models: Models::new(device),
            made: Made::default(),
            portraits: None,
            shadows,
            materials,
            screens,
            waves,
            cube: Mesh::new(device, cube()),
            grid: Mesh::new(device, grid()),
            plants,
            globals,
            heights,
            shapes,
            paved: Vec::new(),
            facts,
            towns,
            poses,
            town: None,
            ground: terrain::turn(),
            chart: None,
            layout,
            bind_group,
            instances: Self::instance_buffer(device, capacity),
            capacity,
            batches: Batches::default(),
            total: 0,
            solids: Solids::default(),
            shown: Shown {
                plain_plants: quality == Quality::Light,
                no_grass: meadow::sunk(quality),
                ..Shown::default()
            },
            visible: Self::instance_buffer(device, capacity),
            room: capacity,
            clock: 0.0,
            weather: 0.0,
            last: None,
        }
    }

    /// Draw the next frame as if it were the first.
    pub fn forget(&mut self) {
        self.last = None;
    }

    /// Presentation seconds: of people and traffic, which stop with the game,
    /// and of wind and water, which never do.
    pub fn set_clocks(&mut self, town: f32, weather: f32) {
        (self.clock, self.weather) = (town, weather);
    }

    /// The light and the hour that people go by. Without a sky it is the late morning of
    /// the studio.
    pub fn set_sky(&mut self, sky: Option<&Sky>, clock: f32) {
        self.look = sky.map_or_else(Look::studio, |s| s.look(clock));
        let now = sky.map_or_else(Moment::studio, Sky::moment);
        self.traffic.set_moment(&now);
        self.crowd.set_moment(now);
    }

    /// The next picture does not follow the last one, so nobody has to stay in it.
    pub fn cut(&mut self) {
        self.traffic.cut();
        self.crowd.cut();
    }

    /// Of the last frame.
    pub fn draw_calls(&self, camera: &Camera) -> u32 {
        let squares = if camera.half_height() < shadows::MAX_HALF_HEIGHT {
            CASCADES as u32
        } else {
            0
        };
        // Depth and colour of the land, the sky and two batches of overlays.
        let moving = self.traffic.draw_calls() + self.crowd.draw_calls() + self.ships.count();
        let moving = moving + self.crags.draw_calls();
        self.shown.draw_calls() + 5 + moving * (2 + squares)
    }

    pub fn instances(&self) -> u32 {
        self.total + self.traffic.vehicles() + self.crowd.people() + self.ships.count()
    }

    /// Estimated GPU memory owned by the scene renderer, in bytes.
    pub fn gpu_bytes(&self) -> u64 {
        let instances = ((self.capacity + self.room) * size_of::<GpuBox>()) as u64;
        let mesh = self.cube.bytes()
            + self.grid.bytes()
            + self.plants.bytes()
            + self.afar_bytes
            + self.meadow.bytes()
            + self.models.bytes()
            + self.made.bytes()
            + self.traffic.bytes()
            + self.crowd.bytes()
            + self.ships.bytes()
            + self.crags.bytes()
            + self.shapes.size()
            + self.facts.size()
            + self.towns.size()
            + size_of::<Globals>() as u64
            + self.heights.size();
        instances
            + mesh
            + self.frame.bytes()
            + self.shadows.bytes()
            + self.lamps.bytes()
            + self.relief.bytes()
            + materials::BYTES
            + self.screens.bytes()
            + self.waves.bytes()
    }

    fn bind(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        buffers: [&wgpu::Buffer; 6],
    ) -> wgpu::BindGroup {
        let mut binding = 0..;
        let entries = buffers.map(|b| wgpu::BindGroupEntry {
            binding: binding.next().expect("without end"),
            resource: b.as_entire_binding(),
        });
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("globals"),
            layout,
            entries: &entries,
        })
    }

    fn shape_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("road shapes"),
            size: (capacity * size_of::<Shape>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    fn instance_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("instances"),
            size: (capacity * size_of::<GpuBox>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// Replace all instances. The scene is rebuilt from a snapshot, never patched.
    pub fn upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &Scene,
        palette: &Palette,
    ) {
        self.send(device, queue, (scene, pack(scene, palette)), palette);
    }

    /// Send some of the buildings that a scene needs and that are not here yet.
    /// Returns whether all of them are, so that `send` holds up no frame.
    pub fn approach(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        packed: &Packed,
    ) -> bool {
        self.made.approach(device, queue, &packed.shapes)
    }

    /// The same as `upload` for a scene that was packed before.
    pub fn send(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        (scene, packed): (&Scene, Packed),
        palette: &Palette,
    ) {
        let Packed {
            solids,
            batches,
            shapes: made,
            lamps,
        } = packed;
        self.made.hold(device, queue, &made);
        let boxes = &solids.boxes;
        if boxes.len() > self.capacity {
            self.capacity = boxes.len().next_power_of_two();
            self.instances = Self::instance_buffer(device, self.capacity);
        }
        // Each frame sends the solid things that it shows in `visible`.
        let first = batches.land() as usize;
        queue.write_buffer(
            &self.instances,
            (first * size_of::<GpuBox>()) as u64,
            bytemuck::cast_slice(&boxes[first..]),
        );
        let shapes: &[u8] = bytemuck::cast_slice(&scene.shapes);
        if shapes.len() as u64 > self.shapes.size() {
            self.shapes = Self::shape_buffer(device, scene.shapes.len().next_power_of_two());
            let buffers = [
                &self.globals,
                &self.heights,
                &self.shapes,
                &self.facts,
                &self.towns,
                &self.poses,
            ];
            self.bind_group = Self::bind(device, &self.layout, buffers);
        }
        if self.paved != shapes {
            queue.write_buffer(&self.shapes, 0, shapes);
            self.paved.clear();
            self.paved.extend_from_slice(shapes);
        }
        if self.ground != terrain::turn() {
            self.ground = terrain::turn();
            queue.write_buffer(&self.heights, 0, bytemuck::cast_slice(&terrain::waters()));
            self.crags.survey(device);
        }
        self.unroll(queue, scene.chart.as_ref());
        if let Some(town) = &scene.town
            && !self
                .town
                .as_ref()
                .is_some_and(|held| Arc::ptr_eq(held, town))
        {
            queue.write_buffer(&self.towns, 0, town);
            self.town = Some(town.clone());
        }
        self.quays = std::array::from_fn(|k| scene.quays.get(k).copied().unwrap_or_default());
        self.lamps.stand(device, queue, &lamps);
        self.relief.refresh();
        self.total = boxes.len() as u32;
        self.solids = solids;
        self.batches = batches;
        let painted = palette.resolve(VisualKey::Vehicle) != FALLBACK;
        self.traffic.upload(scene, self.clock, painted);
        self.ships.upload(&scene.ships, painted);
        let painted = palette.resolve(VisualKey::Walker) != FALLBACK;
        let staying = scene.instances.iter().filter_map(crate::crowd::staying);
        self.crowd
            .upload(&scene.walkers, &scene.streams, staying, painted);
    }

    /// Send what the ground is coloured for, if it is something else than before.
    fn unroll(&mut self, queue: &wgpu::Queue, chart: Option<&Chart>) {
        let held = self.chart.as_ref();
        let same = |a: &Chart, b: &Chart| {
            let wealth = |c: &Chart| c.layer.filter(|l| matches!(l, MapLayer::Wealth(_)));
            Arc::ptr_eq(&a.atlas, &b.atlas) && wealth(a) == wealth(b)
        };
        if let Some(chart) = chart
            && !held.is_some_and(|held| same(held, chart))
        {
            let facts = chart.atlas.facts(chart.layer);
            queue.write_buffer(&self.facts, 0, bytemuck::cast_slice(&facts));
        }
        self.chart = chart.cloned();
    }

    /// A picture of each subject, in the layers of one texture. What a picture
    /// does not cover stays transparent. Call it before the first upload: it
    /// uses the same buffers. Without building models the pictures stay empty.
    /// Layers that change wait for [`Self::portray`].
    pub fn portraits(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::Texture {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("portraits"),
            size: wgpu::Extent3d {
                width: portraits::SIDE,
                height: portraits::SIDE,
                depth_or_array_layers: Picture::COUNT,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        self.portraits = Some((texture.clone(), Vec::new()));
        for picture in Picture::all() {
            self.take(device, queue, &texture, picture);
        }
        self.batches = Batches::default();
        self.solids = Solids::default();
        self.total = 0;
        self.traffic
            .upload(&Scene::of(Vec::new(), Vec::new()), 0.0, true);
        self.crowd.upload(&[], &[], std::iter::empty(), true);
        self.ships.upload(&Arc::default(), true);
        texture
    }

    /// Hold the map of a new game, with [`portraits::MAP_SIDE`] points a side.
    pub fn show_map(&self, queue: &wgpu::Queue, pixels: &[[u8; 3]]) {
        let Some((texture, _)) = &self.portraits else {
            return;
        };
        let format = texture.format().remove_srgb_suffix();
        let blue_first = format == wgpu::TextureFormat::Bgra8Unorm;
        for part in 0..4 {
            let origin = wgpu::Origin3d {
                x: 0,
                y: 0,
                z: Picture::Map(part).layer(),
            };
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture,
                    mip_level: 0,
                    origin,
                    aspect: wgpu::TextureAspect::All,
                },
                &portraits::map_part(pixels, part, blue_first),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(portraits::SIDE * 4),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width: portraits::SIDE,
                    height: portraits::SIDE,
                    depth_or_array_layers: 1,
                },
            );
        }
    }

    /// Take a picture that changes, if its layer shows another one. Returns whether it
    /// did. Upload the scene after it.
    pub fn portray(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        picture: Picture,
    ) -> bool {
        let Some((texture, held)) = &mut self.portraits else {
            return false;
        };
        if !picture.changes() || held.contains(&picture) {
            return false;
        }
        held.retain(|p| p.layer() != picture.layer());
        held.push(picture);
        let texture = texture.clone();
        self.take(device, queue, &texture, picture);
        true
    }

    fn take(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        texture: &wgpu::Texture,
        picture: Picture,
    ) {
        let Some(catalog) = CATALOG.as_ref() else {
            return;
        };
        let (scene, camera) = picture.compose(catalog);
        self.upload(device, queue, &scene, &Palette::placeholder());
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2),
            base_array_layer: picture.layer(),
            array_layer_count: Some(1),
            ..Default::default()
        });
        self.draw(device, queue, &view, &camera, false);
    }

    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: &wgpu::TextureView,
        camera: &Camera,
    ) {
        self.made.prepare(device, queue);
        self.draw(device, queue, target, camera, true);
    }

    /// What one view shows, with a pipeline for each kind of mesh.
    fn draw_solid(&self, pass: &mut wgpu::RenderPass<'_>, by: &Solid<'_>, view: usize) {
        self.traffic.draw(pass, by.vehicle);
        self.crowd.draw(pass, by.person);
        self.crags.draw(pass, by.crag);
        self.ships.draw(pass, by.ship, &self.models, by.texel);
        pass.set_vertex_buffer(1, self.visible.slice(..));
        // Which buffers are bound: a page of buildings, or the plants.
        let mut last = None;
        for Draw { kind, level, range } in &self.shown.views[view] {
            let (mesh, pipeline) = match *kind {
                Kind::Model(mesh) => {
                    let (page, part, vertices, indices) = held(&self.models, &self.made, mesh);
                    if last != Some(Bound::Page(page)) {
                        pass.set_pipeline(by.model);
                        pass.set_vertex_buffer(0, vertices.slice(..));
                        pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint16);
                        last = Some(Bound::Page(page));
                    }
                    let end = part.first + part.counts[*level];
                    pass.draw_indexed(part.first..end, part.base, range.clone());
                    continue;
                }
                Kind::Plant(plant) => {
                    if last != Some(Bound::Plants) {
                        let Mesh {
                            vertices, indices, ..
                        } = &self.plants;
                        pass.set_vertex_buffer(0, vertices.slice(..));
                        pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint16);
                        last = Some(Bound::Plants);
                    }
                    if *level == CARD {
                        pass.set_pipeline(by.afar);
                        let base = PLANTS.vertices.len() as i32;
                        pass.draw_indexed(self.card.clone(), base, range.clone());
                        continue;
                    }
                    let shape = PLANTS.shape(plant);
                    let whole = [(by.plant, shape.levels[*level].clone())];
                    let [solid, leaves] = shape.parts(*level);
                    let apart = by.wood.map(|wood| [(wood, solid), (by.plant, leaves)]);
                    for (pipeline, part) in apart.as_ref().map_or(&whole[..], |a| &a[..]) {
                        if !part.is_empty() {
                            pass.set_pipeline(pipeline);
                            pass.draw_indexed(part.clone(), shape.base, range.clone());
                        }
                    }
                    continue;
                }
                Kind::Meadow => {
                    let Some(pipeline) = by.meadow else { continue };
                    pass.set_pipeline(pipeline);
                    pass.set_vertex_buffer(0, self.meadow.vertices.slice(..));
                    pass.set_index_buffer(self.meadow.indices.slice(..), wgpu::IndexFormat::Uint16);
                    pass.draw_indexed(self.blades[*level].clone(), 0, range.clone());
                    last = None;
                    continue;
                }
                Kind::Cube => (&self.cube, by.cube),
            };
            mesh.draw(pass, pipeline, range.clone());
            last = None;
        }
        if let Some(terrain) = by.terrain {
            pass.set_vertex_buffer(1, self.instances.slice(..));
            let land = self.batches.land()..self.batches.terrain;
            self.grid.draw(pass, terrain, land);
        }
    }

    fn depth_pass<'a>(
        encoder: &'a mut wgpu::CommandEncoder,
        label: &'static str,
        view: &wgpu::TextureView,
        clear: f32,
        timing: &Timing,
    ) -> wgpu::RenderPass<'a> {
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(label),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(clear),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: timing.stamp(label),
            occlusion_query_set: None,
            multiview_mask: None,
        })
    }

    /// Without a sky, uncovered pixels stay transparent and it is late morning.
    fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: &wgpu::TextureView,
        camera: &Camera,
        sky: bool,
    ) {
        let look = if sky { self.look } else { Look::studio() };
        let toward = look.toward();
        let view = camera.shader_view();
        let focus = camera.focus();
        // Light too weak to see casts no shadows either.
        let cascades = if look.sun[3] < FAINT {
            Default::default()
        } else {
            shadows::fit(camera, self.shadows.size, toward)
        };
        let resized = self.frame.fit(
            device,
            camera.viewport(),
            &self.shadows,
            &self.lamps,
            &self.relief,
        );
        let view_proj = camera.view_proj();
        // A cut, such as a picture of another time, remembers nothing.
        let past = self.last.take().filter(|&(_, at)| {
            let seconds = self.weather - at;
            sky && !resized && (0.0..CUT).contains(&seconds)
        });
        let memory = match past {
            Some((_, at)) if self.weather > at => [0.0, 1.0 - (-(self.weather - at) / ADAPT).exp()],
            Some(_) => [0.0, 1.0],
            None => [1.0, 1.0],
        };
        if sky {
            self.last = Some((view_proj, self.weather));
        }
        self.ships.sail(device, queue, camera, self.clock);
        // A portrait stands alone in a studio.
        let laid = if sky {
            self.relief.lay(camera)
        } else {
            Laid::default()
        };
        let globals = Globals {
            view_proj,
            look: Look {
                sky: [look.sky[0], look.sky[1], look.sky[2], camera.pixel_angle()],
                ground: [look.ground[0], look.ground[1], look.ground[2], self.weather],
                ..look
            },
            focus: [focus[0], focus[1], focus[2], camera.half_height()],
            eye: [
                view.eye[0],
                view.eye[1],
                view.eye[2],
                camera.haze_distance(),
            ],
            right: [view.right[0], view.right[1], view.right[2], view.centre_ndc],
            up: [view.up[0], view.up[1], view.up[2], camera.view_distance()],
            forward: [
                view.forward[0],
                view.forward[1],
                view.forward[2],
                self.clock,
            ],
            cascades,
            pools: lamps::squares(camera),
            last_view_proj: past.map_or(view_proj, |p| p.0),
            memory: [memory[0], memory[1], self.shown.no_grass, 0.0],
            chart: self.chart.as_ref().map_or([0.0; 4], |chart| {
                let lines = f32::from(u8::from(chart.lines));
                match chart.layer {
                    Some(MapLayer::Countries) => [1.0, 1.0, 0.0, lines],
                    Some(MapLayer::Wealth(_)) => [1.0, 0.0, 1.0, lines],
                    Some(MapLayer::Height) => [1.0, 0.0, 0.0, 2.0],
                    Some(MapLayer::LandValue) | None => [1.0, 0.0, 0.0, lines],
                }
            }),
            wealth: match self.chart.as_ref().and_then(|c| c.layer) {
                Some(MapLayer::Wealth(wealth)) => srgb(wealth_color(wealth), 1.0),
                _ => [0.0; 4],
            },
            countries: std::array::from_fn(|slot| {
                let all = self.chart.as_ref().map(|c| c.atlas.countries());
                let own = all
                    .and_then(|c| c.get(slot))
                    .map_or(0, |c| c.nation.get() as usize);
                srgb(COUNTRIES[own.saturating_sub(1) % COUNTRIES.len()], 1.0)
            }),
            laid,
            wakes: self.ships.wakes,
            quays: self.quays,
        };
        queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&globals));
        self.shadows.write(queue, &cascades);
        self.traffic
            .drive(device, queue, camera, [self.clock, self.weather]);
        self.crowd
            .walk(device, queue, camera, [self.clock, self.weather]);
        self.crags.look(camera);
        self.timing.begin();
        self.shown.find(&self.solids, camera, &cascades, toward);
        if self.shown.boxes.len() > self.room {
            self.room = self.shown.boxes.len().next_power_of_two();
            self.visible = Self::instance_buffer(device, self.room);
        }
        queue.write_buffer(&self.visible, 0, bytemuck::cast_slice(&self.shown.boxes));
        let mut encoder = device.create_command_encoder(&Default::default());
        self.screens.play(queue, &mut encoder, self.clock);
        self.waves
            .roll(queue, &mut encoder, self.weather, &self.timing);
        if look.dark() {
            let moving = [self.traffic.lamps(), self.ships.lamps()].concat();
            let globals = &self.bind_group;
            self.lamps
                .shine(device, queue, &mut encoder, globals, &moving, &self.timing);
        }
        if sky {
            let (models, made, cube) = (&self.models, &self.made, &self.cube);
            let tools = Tools {
                globals: &self.bind_group,
                materials: &self.materials,
                grid: (&self.grid.vertices, &self.grid.indices, 3 * 3 * 6),
                land: &self.instances,
                roads: self.batches.roads.clone(),
                solids: &self.solids,
            };
            self.relief.work(
                (device, queue),
                &mut encoder,
                &tools,
                (laid, toward, past.is_none()),
                |pass, draws, [model, block]| {
                    let mut last = None;
                    for Draw { kind, level, range } in draws {
                        let Kind::Model(mesh) = *kind else {
                            cube.draw(pass, block, range.clone());
                            last = None;
                            continue;
                        };
                        let (page, part, vertices, indices) = held(models, made, mesh);
                        if last != Some(page) {
                            pass.set_pipeline(model);
                            pass.set_vertex_buffer(0, vertices.slice(..));
                            pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint16);
                            last = Some(page);
                        }
                        let end = part.first + part.counts[*level];
                        pass.draw_indexed(part.first..end, part.base, range.clone());
                    }
                },
                &self.timing,
            );
        }
        for (i, square) in cascades.iter().enumerate().filter(|(_, c)| c.radius > 0.0) {
            let layer = &self.shadows.layers[i];
            let mut pass = Self::depth_pass(&mut encoder, "shadows", layer, 1.0, &self.timing);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_bind_group(1, self.shadows.square(i), &[]);
            pass.set_bind_group(2, &self.materials, &[]);
            let casters = Solid {
                vehicle: &self.shadow_vehicle,
                model: &self.shadow_model,
                cube: &self.shadow_solid,
                plant: &self.shadow_plant,
                afar: &self.shadow_afar,
                meadow: None,
                wood: Some(&self.shadow_wood),
                person: &self.shadow_person,
                ship: &self.shadow_ship,
                crag: &self.shadow_crag,
                texel: square.texel,
                terrain: None,
            };
            self.draw_solid(&mut pass, &casters, 1 + i);
        }
        {
            let depth = self.frame.depth();
            let mut pass = Self::depth_pass(&mut encoder, "depth", depth, FAR_DEPTH, &self.timing);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_bind_group(1, self.frame.surroundings(), &[]);
            pass.set_bind_group(2, &self.materials, &[]);
            let solid = Solid {
                vehicle: &self.depth_vehicle,
                model: &self.depth_model,
                cube: &self.depth_box,
                plant: &self.depth_plant,
                afar: &self.depth_afar,
                meadow: Some(&self.depth_meadow),
                wood: Some(&self.depth_wood),
                person: &self.depth_person,
                ship: &self.depth_ship,
                crag: &self.depth_crag,
                texel: 0.0,
                terrain: Some(&self.depth_terrain),
            };
            self.draw_solid(&mut pass, &solid, 0);
        }
        self.frame
            .find_openness(&mut encoder, &self.bind_group, &self.timing);
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: self.frame.samples(),
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: self.frame.depth(),
                    // Read only.
                    depth_ops: None,
                    stencil_ops: None,
                }),
                timestamp_writes: self.timing.stamp("scene"),
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_bind_group(1, self.frame.surroundings(), &[]);
            pass.set_bind_group(2, &self.materials, &[]);
            let solid = Solid {
                vehicle: &self.vehicle_pipeline,
                model: &self.model_pipeline,
                cube: &self.opaque_pipeline,
                plant: &self.plant_pipeline,
                afar: &self.afar_pipeline,
                meadow: Some(&self.meadow_pipeline),
                wood: None,
                person: &self.person_pipeline,
                ship: &self.ship_pipeline,
                crag: &self.crag_pipeline,
                texel: 0.0,
                terrain: Some(&self.terrain_pipeline),
            };
            self.draw_solid(&mut pass, &solid, 0);
            if sky {
                pass.set_pipeline(&self.sky_pipeline);
                pass.draw(0..3, 0..1);
            }
            let b = &self.batches;
            pass.set_pipeline(&self.overlay_pipeline);
            pass.set_vertex_buffer(0, self.grid.vertices.slice(..));
            pass.set_vertex_buffer(1, self.instances.slice(..));
            pass.set_index_buffer(self.grid.indices.slice(..), wgpu::IndexFormat::Uint16);
            pass.draw_indexed(0..self.grid.count, 0, b.terrain..b.overlays);
            pass.draw_indexed(0..3 * 3 * 6, 0, b.overlays..self.total);
            if sky {
                self.fall.draw(&mut pass, &look);
            }
        }
        self.frame
            .finish(&mut encoder, &self.bind_group, target, !sky, &self.timing);
        self.timing.finish(&mut encoder);
        queue.submit([encoder.finish()]);
    }
}

/// A pipeline for each kind of mesh, in one pass.
struct Solid<'a> {
    vehicle: &'a wgpu::RenderPipeline,
    model: &'a wgpu::RenderPipeline,
    cube: &'a wgpu::RenderPipeline,
    plant: &'a wgpu::RenderPipeline,
    afar: &'a wgpu::RenderPipeline,
    /// Long grass. It casts no shadow of its own: its foot is dark as it is.
    meadow: Option<&'a wgpu::RenderPipeline>,
    /// The solid part of plants, where leaves have a pipeline of their own.
    wood: Option<&'a wgpu::RenderPipeline>,
    person: &'a wgpu::RenderPipeline,
    ship: &'a wgpu::RenderPipeline,
    crag: &'a wgpu::RenderPipeline,
    /// Metres in a pixel of a shadow, or zero for the eye.
    texel: f32,
    /// Land casts no shadow of its own.
    terrain: Option<&'a wgpu::RenderPipeline>,
}

/// The fast graphics card where a machine has two. Without asking, wgpu takes
/// the one that saves power. `WGPU_POWER_PREF=low` still chooses that one.
pub fn power() -> wgpu::PowerPreference {
    wgpu::PowerPreference::from_env().unwrap_or(wgpu::PowerPreference::HighPerformance)
}

pub fn headless_device() -> Result<(wgpu::Adapter, wgpu::Device, wgpu::Queue), String> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let options = wgpu::RequestAdapterOptions {
        power_preference: power(),
        ..Default::default()
    };
    let adapter = pollster::block_on(instance.request_adapter(&options))
        .map_err(|e| format!("no GPU adapter: {e}"))?;
    let descriptor = wgpu::DeviceDescriptor {
        // For the profile, where the card can tell.
        required_features: adapter.features() & wgpu::Features::TIMESTAMP_QUERY,
        ..Default::default()
    };
    let (device, queue) = pollster::block_on(adapter.request_device(&descriptor))
        .map_err(|e| format!("no GPU device: {e}"))?;
    Ok((adapter, device, queue))
}

pub const CAPTURE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// Render one frame offscreen and return tightly packed RGBA rows. `overlay`
/// may draw over the scene, also through a view without sRGB conversion.
pub fn capture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &mut Renderer,
    camera: &Camera,
    overlay: impl FnOnce(&wgpu::Texture),
) -> Result<Vec<u8>, String> {
    renderer.forget();
    capture_next(device, queue, renderer, camera, overlay)
}

/// The same for a frame that follows the last one.
pub fn capture_next(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &mut Renderer,
    camera: &Camera,
    overlay: impl FnOnce(&wgpu::Texture),
) -> Result<Vec<u8>, String> {
    let (width, height) = camera.viewport();
    let extent = wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("capture"),
        size: extent,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: CAPTURE_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[CAPTURE_FORMAT.remove_srgb_suffix()],
    });
    let view = texture.create_view(&Default::default());
    renderer.render(device, queue, &view, camera);
    overlay(&texture);
    let row = width * 4;
    let padded =
        row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("capture readback"),
        size: u64::from(padded) * u64::from(height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(height),
            },
        },
        extent,
    );
    queue.submit([encoder.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    buffer.map_async(wgpu::MapMode::Read, .., move |r| {
        let _ = tx.send(r);
    });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|e| format!("GPU poll failed: {e}"))?;
    rx.recv()
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("readback failed: {e}"))?;
    let mapped = buffer
        .get_mapped_range(..)
        .map_err(|e| format!("readback failed: {e:?}"))?;
    let mut pixels = Vec::with_capacity((row * height) as usize);
    for line in mapped.chunks(padded as usize) {
        pixels.extend_from_slice(&line[..row as usize]);
    }
    Ok(pixels)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{Instance, Scene};

    #[test]
    fn shapes_are_sent_ahead_once_and_a_few_at_a_time() {
        let sim = simulation::Simulation::from_toml(simulation::TERM_SCENARIO, None).unwrap();
        let (snapshot, mut roads) = (sim.snapshot(), crate::roads::Roads::default());
        roads.refresh(&snapshot);
        let chunk = 52;
        let near = roads.around(chunk);
        let town = buildings::Sites::default().of(&snapshot, &roads, &near, chunk);
        let mut wanted: Vec<u16> = town.iter().map(|p| p.shape).collect();
        wanted.sort_unstable();
        wanted.dedup();
        assert!(wanted.len() > 20);
        let mut made = Made::default();
        // The scene showed one of them before its turn came.
        let shown = wanted.pop().unwrap();
        let part = Part {
            first: 0,
            base: 0,
            counts: [0; PART_SIZES.len() + 1],
        };
        made.parts.insert(shown, (0, part));
        let bytes = |&n: &u16| {
            let mesh = &buildings::shape(n).mesh;
            size_of_val(&mesh.vertices[..]) + size_of_val(&mesh.indices[..])
        };
        let (mut sent, mut frames) = (Vec::new(), 0);
        while made.next <= usize::from(shown) {
            let new = made.ahead();
            let before_the_last = new.iter().rev().skip(1).map(bytes).sum::<usize>();
            assert!(before_the_last < AHEAD);
            sent.extend(new);
            frames += 1;
        }
        assert!(frames > 3, "{frames} frames");
        assert!(sent.is_sorted_by(|a, b| a < b), "each one once");
        assert!(!sent.contains(&shown));
        assert!(wanted.iter().all(|n| sent.contains(n)));
    }

    #[test]
    fn terrain_indices_use_the_picking_diagonal_and_cover_each_cell() {
        let (vertices, indices) = grid();
        let n = game_core::grid::CHUNK_SIDE as usize;
        assert_eq!(vertices.len(), (n + 1) * (n + 1));
        let mut covered = vec![false; n * n];
        for &[a, c, b, b2, c2, d] in indices.as_chunks::<6>().0 {
            assert_eq!((b, c), (b2, c2));
            assert_eq!((b, c, d), (a + 1, a + n as u16 + 1, c + 1));
            let (x, z) = (a as usize % (n + 1), a as usize / (n + 1));
            assert!(!covered[z * n + x]);
            covered[z * n + x] = true;
        }
        assert!(covered.iter().all(|v| *v));
        assert!(
            indices[..54]
                .iter()
                .all(|&v| v as usize % (n + 1) <= 3 && v as usize / (n + 1) <= 3)
        );
    }

    #[test]
    fn cube_has_outward_normals_and_unit_extent() {
        let (v, i) = cube();
        assert_eq!((v.len(), i.len()), (24, 36));
        for vertex in &v {
            assert!(vertex.position.iter().all(|c| c.abs() == 1.0));
            assert_eq!(
                super::super::camera::dot(vertex.position, vertex.normal),
                1.0
            );
        }
    }

    #[test]
    fn the_shader_reads_how_the_sides_of_flat_ground_lean() {
        let mut pieces = Vec::new();
        for lot in crate::roads::leaning().iter().map(crate::roads::Plot::from) {
            crate::scene::drape(&mut pieces, &lot, [0.0, 0.1], VisualKey::Lawn);
        }
        for lean in [[-9.0, 9.0], [0.0; 2]] {
            let key = VisualKey::Lawn.leaning(lean);
            pieces.push(Instance { key, ..pieces[0] });
        }
        let boxes = |pieces: &[Instance]| {
            gpu_instances(&Scene::of(pieces.to_vec(), vec![]), &Palette::placeholder())
        };
        let upright = |piece: &Instance| Instance {
            key: piece.key.upright(),
            ..*piece
        };
        let plain: Vec<Instance> = pieces.iter().map(upright).collect();
        let ((own, batches), (plain, others)) = (boxes(&pieces), boxes(&plain));
        assert_eq!(batches, others);
        for ((own, plain), piece) in own.iter().zip(&plain).zip(&pieces) {
            assert_eq!((own.kind, own.color), (plain.kind, plain.color));
            assert_eq!(plain.contact, 0.0);
            let VisualKey::Wedge { lean, .. } = piece.key else {
                assert_eq!(own.contact, 0.0, "its sides are parallel");
                continue;
            };
            // As `room_in` does it.
            assert!(own.contact > 0.0);
            let packed = own.contact as u32 - 1;
            let read = [packed << 20, packed << 8].map(|bits| bits as i32 >> 20);
            assert_eq!(read, lean.map(i32::from));
        }
    }

    #[test]
    fn overlays_draw_after_opaque_and_missing_assets_keep_geometry() {
        let boxed = |key, layer| Instance {
            center: [1.0, 2.0, 3.0],
            half: [0.5, 0.5, 0.5],
            turn: 0.0,
            key,
            layer,
        };
        let scene = Scene::of(
            vec![
                boxed(VisualKey::ContactShadow, Layer::Overlay),
                boxed(VisualKey::Apartment, Layer::Opaque),
            ],
            vec![],
        );
        let (full, opaque) = gpu_instances(&scene, &Palette::placeholder());
        let (bare, bare_opaque) = gpu_instances(&scene, &Palette::empty());
        assert_eq!(opaque, bare_opaque);
        assert_eq!(opaque.solid, 1);
        assert_eq!(full[0].contact, 1.0);
        assert_eq!(full[1].contact, 0.0);
        for (a, b) in full.iter().zip(&bare) {
            assert_eq!((a.center, a.half), (b.center, b.half));
            assert_eq!(b.color, crate::palette::FALLBACK);
        }
    }
}
