//! Pictures of buildings and works for the interface. The scene renderer
//! draws each one once, from the models and light the map uses.
use crate::{
    camera::{Camera, Vec3, add, normalize, scale},
    city, companies,
    models::{Catalog, Country, Facing, Model},
    roads::{Hop, Shape},
    scene::{self, Aabb, Layer, Scene, VisualKey, boxed},
    terrain,
    traffic::Slot,
};

/// What a picture shows.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Picture {
    Building(Model),
    Road,
    /// A building under construction.
    Site,
}

/// Pixels along each side of a picture.
pub const SIDE: u32 = 256;
/// A stretch of road with a bus and a taxi in the middle of the picture.
const STRETCH: i32 = 978;
/// Where pictures are taken. Roads lie on the ground there.
const PLACE: [f32; 2] = [1112.0, 1400.0];
/// A straight street from west to east.
const ROAD: Shape = Shape {
    arms: 3,
    slants: 0,
    country: false,
};
/// The camera looks down a little steeper than it does near a street.
const TILT_DEGREES: f32 = 9.0;

impl Picture {
    pub const COUNT: u32 = Model::BUILT.len() as u32 + 2;

    pub fn all() -> impl Iterator<Item = Picture> {
        let buildings = Model::BUILT.iter().copied().map(Picture::Building);
        buildings.chain([Picture::Road, Picture::Site])
    }

    /// Its place among [`Picture::all`], and its layer in the texture.
    pub fn layer(self) -> u32 {
        match self {
            Self::Building(m) => m as u32,
            Self::Road => Self::COUNT - 2,
            Self::Site => Self::COUNT - 1,
        }
    }

    /// The things to draw and the camera that frames them.
    pub fn compose(self, catalog: &Catalog) -> (Scene, Camera) {
        let [x, z] = PLACE;
        let ground = terrain::height(x, z);
        let mut instances = Vec::new();
        let mut traffic = Vec::new();
        match self {
            Self::Building(model) => {
                let look = companies::typical(model);
                scene::building(&mut instances, catalog, look, Facing::SOUTH, [x, z], true);
                // The plinth would show as a line under the building.
                instances.retain(|i| i.key != VisualKey::Foundation);
                for i in &mut instances {
                    i.center[1] += ground;
                }
            }
            Self::Road => {
                for i in -1..=1 {
                    let cx = x + i as f32 * 16.0;
                    instances.push(boxed(
                        [cx - 8.0, 0.0, z - 8.0],
                        [cx + 8.0, 0.06, z + 8.0],
                        VisualKey::Road(ROAD),
                        Layer::Opaque,
                    ));
                    traffic.extend(Hop::pair(STRETCH + i).map(|hop| Slot {
                        center: [cx, z],
                        hop,
                        before: None,
                        after: None,
                        country: Country::Korea,
                        busy: 256,
                    }));
                    city::street_light(&mut instances, cx, z - 4.9, true);
                }
            }
            Self::Site => {
                scene::construction(&mut instances, x, z, 3);
                for i in &mut instances {
                    i.center[1] += ground;
                }
            }
        }
        let bounds = instances
            .iter()
            .map(|i| {
                let mut b = Aabb::of(i);
                // Roads are placed above the ground, not above the sea.
                if matches!(i.key, VisualKey::Road(_)) {
                    b.min[1] += ground;
                    b.max[1] += ground;
                }
                b
            })
            .reduce(Aabb::union)
            .expect("every picture shows something");
        let scene = Scene {
            tick: game_core::Tick::ZERO,
            instances,
            traffic,
            parked: Vec::new(),
            pickables: Vec::new(),
        };
        (scene, framed(bounds))
    }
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
    use crate::scene::Instance;

    #[test]
    fn every_picture_has_its_own_layer_and_fills_its_frame() {
        let catalog = Catalog::load().unwrap();
        for (i, p) in Picture::all().enumerate() {
            assert_eq!(p.layer(), i as u32);
            let (scene, camera) = p.compose(&catalog);
            let mut reach = 0.0_f32;
            let placed = |i: &&Instance| !matches!(i.key, VisualKey::Road(_));
            for i in scene.instances.iter().filter(placed) {
                let (x, y) = camera.project(i.center);
                for v in [x, y] {
                    assert!((0.0..=SIDE as f32).contains(&v), "{p:?} {v}");
                    reach = reach.max(v);
                }
            }
            assert!(reach > SIDE as f32 * 0.4, "{p:?} is not a speck");
        }
        assert_eq!(Picture::all().count() as u32, Picture::COUNT);
    }
}
