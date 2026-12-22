//! Pictures of buildings and works for the interface. The scene renderer
//! draws each one once, from the models and light the map uses.
use crate::{
    camera::{Camera, Vec3, add, normalize, scale},
    city,
    models::{Catalog, Facing, Model},
    roads::{Hop, Shape},
    scene::{self, Aabb, Instance, Layer, Scene, VisualKey, boxed},
    terrain,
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
    pub const COUNT: u32 = Model::ALL.len() as u32 + 2;

    pub fn all() -> impl Iterator<Item = Picture> {
        let buildings = Model::ALL.into_iter().map(Picture::Building);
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
        match self {
            Self::Building(model) => {
                let half = catalog.mesh(model).half;
                instances.push(Instance {
                    center: [x, ground + half[1], z],
                    half,
                    key: VisualKey::Building {
                        model,
                        facing: Facing::SOUTH,
                    },
                    layer: Layer::Opaque,
                });
                if model.has_garden() || matches!(model, Model::Garden | Model::Mansard) {
                    for (dx, dz, tall) in [(-1.0, 1.15, 6.0), (1.05, 1.2, 4.6)] {
                        instances.push(Instance {
                            center: [x + dx * half[0], ground, z + dz * half[2]],
                            half: [tall * 0.38, tall, tall * 0.38],
                            key: VisualKey::Tree,
                            layer: Layer::Opaque,
                        });
                    }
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
                    for hop in Hop::pair(i) {
                        city::movers(&mut instances, [cx, z], hop, false, (18, 16));
                    }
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
                // Roads and cars are placed above the ground, not above the sea.
                if matches!(i.key, VisualKey::Road(_)) || i.key.motion().is_some() {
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

    #[test]
    fn every_picture_has_its_own_layer_and_fills_its_frame() {
        let catalog = Catalog::load().unwrap();
        for (i, p) in Picture::all().enumerate() {
            assert_eq!(p.layer(), i as u32);
            let (scene, camera) = p.compose(&catalog);
            let mut reach = 0.0_f32;
            let placed =
                |i: &&Instance| !matches!(i.key, VisualKey::Road(_)) && i.key.motion().is_none();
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
