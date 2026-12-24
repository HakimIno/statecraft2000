//! Pictures of buildings and works for the interface. The scene renderer
//! draws each one once, from the models and light the map uses.
use crate::{
    buildings,
    camera::{Camera, Vec3, add, normalize, scale},
    city,
    companies::{self, Paint},
    grounds,
    models::{Catalog, Country, Model},
    roads::{Class, Passage, Patch, Plot, Road, Roads},
    scene::{self, Aabb, ChunkView, Detail, Drawing, Scene, Trees, VisualKey},
    terrain,
    traffic::Slot,
    vehicles::Vehicle,
};
use game_core::{
    NationId,
    curve::{Curve, Point},
    grid::Cell,
    net::Segment,
    road::RoadKind,
};

/// What a picture shows.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Picture {
    Building(Model),
    Road(RoadKind),
    /// A garden, for ground that is kept green.
    Garden,
    /// A building under construction.
    Site,
    /// The large building of the chosen lot, by the number of its shape. Only
    /// one such picture is held at a time.
    Made(u16, Paint),
}

/// Pixels along each side of a picture.
pub const SIDE: u32 = 256;
/// Where pictures are taken. Roads lie on the ground there.
const PLACE: [f32; 2] = [1112.0, 1400.0];
/// The camera looks down a little steeper than it does near a street.
const TILT_DEGREES: f32 = 9.0;

impl Picture {
    /// The garden, the site and the large building come after the roads.
    pub const COUNT: u32 = (Model::BUILT.len() + RoadKind::ALL.len()) as u32 + 3;

    /// Every picture that never changes.
    pub fn all() -> impl Iterator<Item = Picture> {
        let buildings = Model::BUILT.iter().copied().map(Picture::Building);
        let roads = RoadKind::ALL.map(Picture::Road);
        buildings
            .chain(roads)
            .chain([Picture::Garden, Picture::Site])
    }

    /// Its place among [`Picture::all`], and its layer in the texture.
    pub fn layer(self) -> u32 {
        match self {
            Self::Building(m) => m as u32,
            Self::Road(kind) => Model::BUILT.len() as u32 + kind as u32,
            Self::Garden => Self::COUNT - 3,
            Self::Site => Self::COUNT - 2,
            Self::Made(..) => Self::COUNT - 1,
        }
    }

    /// The things to draw and the camera that frames them.
    pub fn compose(self, catalog: &Catalog) -> (Scene, Camera) {
        let [x, z] = PLACE;
        let ground = terrain::height(x, z);
        let mut instances = Vec::new();
        let mut traffic = Vec::new();
        let (mut roads, mut shapes, mut bounds) = (Vec::new(), Vec::new(), Vec::new());
        match self {
            Self::Building(model) => {
                let look = companies::typical(model);
                scene::building(&mut instances, catalog, look, [x, z], true);
                // The plinth would show as a line under the building.
                instances.retain(|i| i.key != VisualKey::Foundation);
                for i in &mut instances {
                    i.center[1] += ground;
                }
            }
            Self::Made(shape, paint) => {
                let mesh = &buildings::shape(shape).mesh;
                instances.push(scene::Instance {
                    center: [x, ground + mesh.rise, z],
                    half: mesh.half,
                    turn: 0.0,
                    key: VisualKey::Made { shape, paint },
                    layer: scene::Layer::Opaque,
                });
            }
            Self::Road(kind) => {
                let class = Class::town(kind);
                let (column, row) = ((x / 16.0) as u32, (z / 16.0) as u32);
                let cell = |x| Cell::new(x, row).expect("the place is on the map");
                let z_cm = (z * 100.0) as i32;
                let end = |x: u32| Point::new(x as i32 * 1_600, z_cm);
                let own = Segment {
                    owner: NationId::new(1).expect("one is a number"),
                    kind,
                    curve: Curve::straight(end(column - 40), end(column + 40)),
                    rise: [0, 0],
                    laid: 0,
                };
                let whole = Roads::of(vec![Road::new(0, &own, class, false)]);
                for c in [column - 1, column, column + 1].map(cell) {
                    let own = whole.local(c.chunk_address().0);
                    for p in own.patches.iter().filter(|p| p.cell == c) {
                        let range = p.first as usize..(p.first + p.count) as usize;
                        roads.push(Patch {
                            first: shapes.len() as u32,
                            ..*p
                        });
                        shapes.extend_from_slice(&own.shapes[range]);
                    }
                    let cx = (c.coordinates().0 as f32 + 0.5) * 16.0;
                    if class.has_sidewalk() {
                        let lamp = terrain::point(cx, z - class.tar() - 0.9);
                        city::street_light(&mut instances, lamp, 0.0);
                    }
                    bounds.push(Aabb {
                        min: [cx - 8.0, ground, z - 8.0],
                        max: [cx + 8.0, ground + 0.06, z + 8.0],
                    });
                }
                let own = whole.local(cell(column).chunk_address().0);
                let here = own.passages.iter().filter(|(c, _)| *c == cell(column));
                traffic.extend(here.map(|&(_, p)| passing(p)));
            }
            Self::Garden => {
                let pad = Plot::pad([x, z], 0.0);
                let view = ChunkView {
                    index: 0,
                    detail: Detail::Near,
                    trees: Trees::All,
                };
                let mut own = Drawing::default();
                let look = (Country::Japan, view);
                let relief = scene::relief(pad);
                grounds::stand(&mut own, catalog, Model::CourtGarden, pad, relief, look);
                instances = own.instances;
            }
            Self::Site => {
                scene::construction(&mut instances, [x, z], [7.0; 2], 3);
                for i in &mut instances {
                    i.center[1] += ground;
                }
            }
        }
        bounds.extend(instances.iter().map(Aabb::of));
        let bounds = bounds.into_iter().reduce(Aabb::union);
        let bounds = bounds.expect("every picture shows something");
        let scene = Scene {
            tick: game_core::Tick::ZERO,
            instances,
            roads,
            spans: Vec::new(),
            plan: Vec::new(),
            plan_spans: Vec::new(),
            shapes,
            walkers: Vec::new(),
            traffic,
            parked: Vec::new(),
            pickables: Vec::new(),
            chart: None,
        };
        (scene, framed(bounds))
    }
}

/// Someone who shows well what drives here: a bus one way and a taxi the other.
fn passing(mut passage: Passage) -> Slot {
    let wanted = if passage.hop.line[0][0] < passage.hop.line[2][0] {
        Vehicle::KoreaBus
    } else {
        Vehicle::KoreaTaxi
    };
    let slot = |passage| Slot {
        passage,
        country: Country::Korea,
        busy: 256,
        row: 0,
    };
    passage.hop.start = (0..4000)
        .map(|k| k as f32 * 8.0)
        .find(|&start| {
            passage.hop.start = start;
            let there = slot(passage).at(0.0, |_| 2.0);
            there.is_some_and(|d| d.vehicle == wanted && (d.position[0] - PLACE[0]).abs() < 4.0)
        })
        .unwrap_or_default();
    slot(passage)
}

/// A camera that fits the bounds into a square picture, with a thin margin.
fn framed(b: Aabb) -> Camera {
    let corners: Vec<Vec3> = (0..8)
        .map(|i| [0, 1, 2].map(|a| if i >> a & 1 == 1 { b.max[a] } else { b.min[a] }))
        .collect();
    let mut focus = [0, 1, 2].map(|a| (b.min[a] + b.max[a]) * 0.5);
    let mut half_height = 20.0;
    let half = SIDE as f32 * 0.5;
    let shoot = |focus, half_height| {
        let mut camera = Camera::new(focus, half_height, SIDE, SIDE);
        camera.orbit(0.0, TILT_DEGREES.to_radians());
        camera
    };
    for _ in 0..6 {
        let camera = shoot(focus, half_height);
        let mut low = [f32::MAX; 2];
        let mut high = [f32::MIN; 2];
        for &c in &corners {
            let (x, y) = camera.project(c);
            for (a, v) in [x, y].into_iter().enumerate() {
                let v = v / half - 1.0;
                low[a] = low[a].min(v);
                high[a] = high[a].max(v);
            }
        }
        let view = camera.shader_view();
        let [dx, dy] = [0, 1].map(|a| (low[a] + high[a]) * 0.5 * half_height);
        focus = add(focus, scale(normalize(view.right), dx));
        focus = add(focus, scale(normalize(view.up), -dy));
        let reach = (0..2).map(|a| (high[a] - low[a]) * 0.5).fold(0.0, f32::max);
        half_height *= reach / 0.97;
    }
    shoot(focus, half_height)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_picture_has_its_own_layer_and_fills_its_frame() {
        let catalog = Catalog::load().unwrap();
        for (i, p) in Picture::all().enumerate() {
            assert_eq!(p.layer(), i as u32);
            let (scene, camera) = p.compose(&catalog);
            let mut reach = 0.0_f32;
            for i in &scene.instances {
                let (x, y) = camera.project(i.center);
                for v in [x, y] {
                    assert!((0.0..=SIDE as f32).contains(&v), "{p:?} {v}");
                    reach = reach.max(v);
                }
            }
            // A track has nothing beside it, and is painted on the ground.
            let bare = scene.instances.is_empty();
            assert!(bare || reach > SIDE as f32 * 0.4, "{p:?} is a speck");
        }
        assert_eq!(Picture::all().count() as u32 + 1, Picture::COUNT);
    }
}
