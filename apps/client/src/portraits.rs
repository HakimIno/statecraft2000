//! Pictures of buildings and works for the interface. The scene renderer
//! draws each one once, from the models and light the map uses.
use crate::{
    buildings,
    camera::{Camera, Vec3, add, normalize, scale},
    companies::{self, Paint},
    grounds,
    models::{Catalog, Country, Model},
    paving::Paving,
    roads::{Class, Passage, Patch, Plot, Road, Roads},
    scene::{self, Aabb, ChunkView, Detail, Drawing, Scene, Trees, VisualKey},
    street, terrain,
    traffic::{self, Driven},
    trips::Reason,
    vehicles::Vehicle,
};
use game_core::{
    NationId,
    commands::Store,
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
    /// A store that a governor may place, as its country builds it. Those of one country
    /// are held at a time.
    Store(Country, Store),
    /// A quarter of the map of a new game: the western two of the north, then of
    /// the south.
    Map(u8),
}

/// Pixels along each side of a picture.
pub const SIDE: u32 = 256;
/// Points along each side of the map of a new game.
pub const MAP_SIDE: usize = 2 * SIDE as usize;
/// Pictures show this much brighter than they are held, as `ui.wgsl` says.
const EXPOSURE: f32 = 1.7;
/// Where pictures are taken, or near it if the ground is not level there. Roads
/// lie on it.
const PLACE: [f32; 2] = [1112.0, 1400.0];
/// The camera looks down a little steeper than it does near a street.
const TILT_DEGREES: f32 = 9.0;

impl Picture {
    /// The garden, the site, the large building, the map and the stores come after the
    /// roads.
    pub const COUNT: u32 = Self::GARDEN + 7 + Store::ALL.len() as u32;
    const GARDEN: u32 = (Model::BUILT.len() + RoadKind::ALL.len()) as u32;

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
            Self::Garden => Self::GARDEN,
            Self::Site => Self::GARDEN + 1,
            Self::Made(..) => Self::GARDEN + 2,
            Self::Map(part) => Self::GARDEN + 3 + u32::from(part.min(3)),
            Self::Store(_, store) => Self::GARDEN + 7 + store as u32,
        }
    }

    /// Whether its layer shows other things at other times.
    pub fn changes(self) -> bool {
        matches!(self, Self::Made(..) | Self::Store(..))
    }

    /// The things to draw and the camera that frames them.
    pub fn compose(self, catalog: &Catalog) -> (Scene, Camera) {
        let [x, z] = terrain::level_near(PLACE);
        let ground = terrain::height(x, z);
        let mut instances = Vec::new();
        let mut parked = Vec::new();
        let (mut roads, mut shapes, mut bounds) = (Vec::new(), Vec::new(), Vec::new());
        match self {
            Self::Building(model) => {
                let look = companies::typical(model);
                scene::building(&mut instances, catalog, look, [x, z], true);
                // The plinth would show as a line under the building. It is the ground
                // of one that stands on that of its lot.
                let bare = catalog.design(model).sunk < 0.0;
                instances.retain(|i| bare || i.key != VisualKey::Foundation);
                for i in &mut instances {
                    if i.key == VisualKey::Foundation {
                        i.key = VisualKey::Terrace(Paving::default());
                    }
                    i.center[1] += ground;
                }
            }
            Self::Made(..) | Self::Store(..) => {
                let (shape, paint) = match self {
                    Self::Store(country, store) => buildings::showpiece(country, store),
                    Self::Made(shape, paint) => (shape, paint),
                    _ => unreachable!("one of the two"),
                };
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
                let whole = Roads::of(vec![Road::new(0, &own, class, Country::Korea)]);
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
                        let lamp = terrain::point(cx, z - class.tar() - 0.36);
                        street::lamp(&mut instances, Some(catalog), Country::Korea, (lamp, 0.0));
                    }
                    bounds.push(Aabb {
                        min: [cx - 8.0, ground, z - 8.0],
                        max: [cx + 8.0, ground + 0.06, z + 8.0],
                    });
                }
                let own = whole.local(cell(column).chunk_address().0);
                let here = own.passages.iter().filter(|(c, _)| *c == cell(column));
                parked.extend(here.filter_map(|(_, p)| passing(p)));
            }
            Self::Garden => {
                let pad = Plot::pad([x, z], 0.0);
                let view = ChunkView {
                    index: 0,
                    detail: Detail::Near,
                    trees: Trees::All,
                    grass: false,
                    beside: false,
                };
                let mut own = Drawing::default();
                let look = (Country::Japan, view);
                let relief = scene::relief(pad);
                grounds::stand(&mut own, catalog, Model::CourtGarden, pad, relief, look);
                instances = own.instances;
            }
            Self::Site => {
                let look = companies::Look::plain(Model::ChinaFrame);
                scene::building(&mut instances, catalog, look, [x, z], true);
                instances.retain(|i| i.key != VisualKey::Foundation);
                for i in &mut instances {
                    i.center[1] += ground;
                }
            }
            // It is no photograph.
            Self::Map(_) => {}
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
            streams: Default::default(),
            places: Default::default(),
            near: Vec::new(),
            parked,
            callers: Vec::new(),
            yards: Default::default(),
            ships: Default::default(),
            quays: Vec::new(),
            towers: Vec::new(),
            pickables: Vec::new(),
            chart: None,
            town: None,
        };
        (scene, framed(bounds))
    }
}

/// Someone who shows well what drives here: a bus one way and a taxi the other.
fn passing(passage: &Passage) -> Option<Driven> {
    let hop = &passage.hop;
    let reason = if hop.line[0][0] < hop.line[2][0] {
        Reason::Bus
    } else {
        Reason::Taxi
    };
    let wanted = [Vehicle::KoreaBus, Vehicle::KoreaTaxi];
    let who = |k| traffic::own(Country::Korea, reason, traffic::scramble(k));
    let who = (1..200).map(who).find(|w| wanted.contains(&w.0))?;
    let axle = |t: f32| {
        let ([x, z], way) = hop.course(t);
        let aside = hop.row(t).at[0];
        terrain::point(x - way[1] * aside, z + way[0] * aside)
    };
    // One stands in the middle of the picture, whichever cell of the three this is.
    let [x, _] = terrain::level_near(PLACE);
    let middle = (hop.course(0.0).0[0] + hop.course(1.0).0[0]) * 0.5;
    let shown = hop.lanes > 0 && (middle - x).abs() < hop.length * 0.5;
    shown.then(|| traffic::stand(who, [axle(0.65), axle(0.35)], false, 1.0))
}

/// One quarter of a map of [`MAP_SIDE`] points a side, as the texture holds it.
pub fn map_part(pixels: &[[u8; 3]], part: u8, blue_first: bool) -> Vec<u8> {
    let side = SIDE as usize;
    // What shows is brighter than what is held.
    let held: Vec<u8> = (0..=255_u8)
        .map(|v| {
            let v = f32::from(v) / 255.0;
            let light = if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            } / EXPOSURE;
            let v = if light <= 0.003_130_8 {
                light * 12.92
            } else {
                1.055 * light.powf(1.0 / 2.4) - 0.055
            };
            (v * 255.0).round() as u8
        })
        .collect();
    let (x, z) = (usize::from(part % 2) * side, usize::from(part / 2) * side);
    let mut out = Vec::with_capacity(side * side * 4);
    for row in pixels.as_chunks::<MAP_SIDE>().0.iter().skip(z).take(side) {
        for ink in &row[x..x + side] {
            let [r, g, b] = ink.map(|v| held[usize::from(v)]);
            out.extend(if blue_first {
                [b, g, r, 255]
            } else {
                [r, g, b, 255]
            });
        }
    }
    out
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
        // The large building of the moment, the map in four parts and the stores.
        let first = Picture::all().count() as u32 + 5;
        assert_eq!(Picture::Map(3).layer(), first - 1);
        for (store, layer) in Store::ALL.into_iter().zip(first..) {
            assert_eq!(Picture::Store(Country::Korea, store).layer(), layer);
        }
        assert_eq!(first + Store::ALL.len() as u32, Picture::COUNT);
    }

    #[test]
    fn a_map_is_held_in_four_parts_and_shows_as_bright_as_it_is() {
        let own =
            |x: usize, z: usize| [x / 256 * 200 + 20, z / 256 * 200 + 20, 128].map(|v| v as u8);
        let pixels: Vec<[u8; 3]> = (0..MAP_SIDE * MAP_SIDE)
            .map(|i| own(i % MAP_SIDE, i / MAP_SIDE))
            .collect();
        for part in 0..4_u8 {
            let held = map_part(&pixels, part, false);
            let turned = map_part(&pixels, part, true);
            assert_eq!(held.len(), (SIDE * SIDE * 4) as usize);
            let one = own(usize::from(part % 2) * 256, usize::from(part / 2) * 256);
            for (k, v) in one.into_iter().enumerate() {
                assert_eq!(held[k], turned[2 - k]);
                let light = crate::palette::srgb(u32::from(held[k]), 1.0)[2] * EXPOSURE;
                let wanted = crate::palette::srgb(u32::from(v), 1.0)[2];
                assert!((light - wanted).abs() < 0.02, "{light} for {wanted}");
            }
            assert!(held.chunks(4).all(|p| p == &held[..4]));
        }
    }
}
