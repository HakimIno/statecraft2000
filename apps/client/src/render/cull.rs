//! What each view of a frame draws: the eye and every square of the sun. Only
//! instances that the view can show are sent, each with as many of its parts as
//! are large enough to see there.
use super::{Batches, BuildingMesh, GpuBox, afar, meadow};
use crate::{
    camera::{Camera, Frustum, Vec3},
    models::PART_SIZES,
    plants::{self, PLANTS, Plant},
    scene::extents,
    shadows::{CASCADES, Cascade},
};
use std::ops::Range;

/// The eye first, then the squares of the sun.
pub const VIEWS: usize = 1 + CASCADES;
/// Parts below this share of a pixel, or of a texel of a shadow, are left out.
const SMALLEST: f32 = 0.8;
/// Pixels of height down to which a plant keeps all its twigs, and then some.
const PLANT_PIXELS: [f32; 2] = [110.0, 34.0];
/// The same down to which a plant with [pictures](super::afar) is a model at all.
const CARD_PIXELS: f32 = 84.0;
/// And a palm. Its trunk is so thin that two pictures of it do not meet.
const PALM_PIXELS: f32 = 30.0;
/// Draws a plant as a picture. The levels of its model come before.
pub const CARD: usize = plants::LEVELS;
/// Metres before the eye that are kept free of trees.
const CLEARING: f32 = 3.0;
/// How much sooner a plant gets simpler in a shadow than in the picture.
const SHADOW_PLANT: f32 = 4.0;
/// Instances that are tested as one before each is on its own.
const BLOCK: usize = 48;
/// The most that `level` tells apart: parts of buildings, or shapes of plants.
const LEVELS: usize = 9;
const _: () = assert!(LEVELS > PART_SIZES.len() && LEVELS > CARD);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// A mesh of a design, by its place in it.
    Model(BuildingMesh),
    Cube,
    Plant(Plant),
    /// Squares of long grass.
    Meadow,
}

/// Instances of one mesh in one view.
#[derive(Clone, Debug, PartialEq)]
pub struct Draw {
    pub kind: Kind,
    /// Zero draws the whole mesh. A model draws the parts of at least
    /// `PART_SIZES[level - 1]`, and a plant one of its shapes.
    pub level: usize,
    pub range: Range<u32>,
}

/// Space that an instance may fill.
#[derive(Clone, Copy, Debug)]
struct Bounds {
    center: Vec3,
    half: Vec3,
}

/// The solid instances of a scene in the order of their batches.
#[derive(Default)]
pub struct Solids {
    /// All instances. What lies after the solid ones has no bounds.
    pub(super) boxes: Vec<GpuBox>,
    bounds: Vec<Bounds>,
    groups: Vec<(Kind, Range<usize>)>,
    /// What every `BLOCK` instances of a group fill together, group by group.
    blocks: Vec<Bounds>,
}

impl Solids {
    pub fn new(boxes: Vec<GpuBox>, batches: &Batches) -> Self {
        let models = batches
            .model_ranges()
            .map(|(mesh, r)| (Kind::Model(mesh), r));
        let plants = batches
            .plant_ranges()
            .map(|(plant, r)| (Kind::Plant(plant), r));
        let groups: Vec<_> = models
            .chain([(Kind::Cube, batches.boxes()..batches.solid)])
            .chain(plants)
            .chain([(Kind::Meadow, batches.meadow_range())])
            .map(|(kind, r)| (kind, r.start as usize..r.end as usize))
            .filter(|(_, r)| !r.is_empty())
            .collect();
        let bounds: Vec<Bounds> = groups
            .iter()
            .flat_map(|(kind, r)| boxes[r.clone()].iter().map(|b| bounds(*kind, b)))
            .collect();
        let blocks = groups
            .iter()
            .flat_map(|(_, r)| bounds[r.clone()].chunks(BLOCK).map(Bounds::around))
            .collect();
        Self {
            blocks,
            boxes,
            bounds,
            groups,
        }
    }
}

impl Bounds {
    fn around(all: &[Self]) -> Self {
        let (mut min, mut max) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for b in all {
            for a in 0..3 {
                min[a] = min[a].min(b.center[a] - b.half[a]);
                max[a] = max[a].max(b.center[a] + b.half[a]);
            }
        }
        Self {
            center: [0, 1, 2].map(|a| (min[a] + max[a]) * 0.5),
            half: [0, 1, 2].map(|a| (max[a] - min[a]) * 0.5),
        }
    }
}

/// How far a flag at the edge of its lot may blow out of it, in metres.
const BLOWN: f32 = 0.8;

fn bounds(kind: Kind, b: &GpuBox) -> Bounds {
    // A shape turned inside out by mistake is still only a wrong shape.
    let [w, h, d] = b.half.map(f32::abs);
    // Crowns are round, and lean a little in the wind.
    if let Kind::Plant(..) = kind {
        let w = w.max(d) + 0.08 * h;
        return Bounds {
            center: b.center,
            half: [w, h * 1.02, w],
        };
    }
    let turn = (b.kind >> 16) as f32 / 65536.0 * std::f32::consts::TAU;
    if let kind @ (super::BENT | super::BESIDE) = b.kind & 0xffff {
        // Where it goes to the side, and how far its ends lead on there.
        let [a, z, from, to] = b.color;
        let side = from.abs().max(to.abs()) + if kind == super::BESIDE { w } else { 0.0 };
        let long = d + side * a.abs().max(z.abs());
        let [w, h, d] = extents([side, h + b.contact.abs() * long, long], turn);
        return Bounds {
            center: b.center,
            half: [w, h, d],
        };
    }
    // Slanting braces reach out of their box.
    let h = match b.kind & 255 {
        8..=11 => h + 0.8,
        super::SLOPING => h + b.contact.abs() * d,
        _ => h,
    };
    let [w, h, d] = extents([w, h, d], turn);
    let blown = if let Kind::Model(..) = kind {
        BLOWN
    } else {
        0.0
    };
    Bounds {
        center: b.center,
        half: [w + blown, h, d + blown],
    }
}

/// What one view can show, and how finely.
enum View<'a> {
    Eye {
        frustum: Frustum,
        eye: Vec3,
        pixel_angle: f32,
    },
    Sun {
        square: Cascade,
        /// Points in this one take their shadows from it.
        finer: Option<&'a Cascade>,
        toward: Vec3,
    },
}

impl View<'_> {
    /// Metres per pixel at the nearest point, or `None` out of view.
    fn scale(&self, b: &Bounds) -> Option<f32> {
        match self {
            Self::Eye {
                frustum,
                eye,
                pixel_angle,
            } => {
                let min = [0, 1, 2].map(|a| b.center[a] - b.half[a]);
                let max = [0, 1, 2].map(|a| b.center[a] + b.half[a]);
                frustum.intersects(min, max).then(|| {
                    let gap = [0, 1, 2].map(|a| eye[a].clamp(min[a], max[a]) - eye[a]);
                    (gap[0] * gap[0] + gap[1] * gap[1] + gap[2] * gap[2]).sqrt() * pixel_angle
                })
            }
            Self::Sun {
                square,
                finer,
                toward,
            } => {
                let slope = [0, 2].map(|a| toward[a] / toward[1]);
                let at = [
                    b.center[0] - b.center[1] * slope[0],
                    b.center[2] - b.center[1] * slope[1],
                ];
                let reach = [
                    b.half[0] + b.half[1] * slope[0].abs(),
                    b.half[2] + b.half[1] * slope[1].abs(),
                ];
                let gap = |c: &Cascade, a: usize| (at[a] - c.middle[a]).abs();
                let outside = (0..2).any(|a| gap(square, a) > square.radius + reach[a]);
                // A shadow lies where its caster lies in the sun's view.
                let spare =
                    finer.is_some_and(|f| (0..2).all(|a| gap(f, a) + reach[a] < 0.95 * f.radius));
                (!outside && !spare).then_some(square.texel)
            }
        }
    }
}

fn level(kind: Kind, scale: f32, b: &GpuBox) -> usize {
    match kind {
        Kind::Model(..) => PART_SIZES.partition_point(|&s| s <= scale * SMALLEST),
        Kind::Plant(plant) => {
            let pixels = 2.0 * b.half[1] / scale.max(1e-6);
            let least = if plant.is_palm() {
                PALM_PIXELS
            } else {
                CARD_PIXELS
            };
            match afar::layer(plant) {
                Some(_) if pixels < least => CARD,
                Some(_) => 0,
                None => PLANT_PIXELS.partition_point(|&least| least > pixels),
            }
        }
        Kind::Meadow => meadow::level(scale),
        Kind::Cube => 0,
    }
}

/// The instances to send, and for each view its draws of them.
#[derive(Default)]
pub struct Shown {
    pub boxes: Vec<GpuBox>,
    pub views: [Vec<Draw>; VIEWS],
    /// Plants never get all their twigs, which are costly to cut out.
    pub plain_plants: bool,
    /// Metres per pixel from which long grass is not drawn.
    pub no_grass: f32,
}

impl Shown {
    /// Find what every view shows, with the sun `toward` this way. Keeps the
    /// memory of the last frame.
    pub fn find(
        &mut self,
        solids: &Solids,
        camera: &Camera,
        cascades: &[Cascade; CASCADES],
        toward: Vec3,
    ) {
        self.boxes.clear();
        for i in 0..VIEWS {
            self.views[i].clear();
            let view = match i {
                0 => View::Eye {
                    frustum: camera.frustum(),
                    eye: camera.eye(),
                    pixel_angle: camera.pixel_angle(),
                },
                _ if cascades[i - 1].radius <= 0.0 => continue,
                _ => View::Sun {
                    square: cascades[i - 1],
                    finer: (i > 1).then(|| &cascades[i - 2]),
                    toward,
                },
            };
            self.show(solids, i, &view, |kind| {
                // Grass casts no shadow.
                i == 0 || kind != Kind::Meadow
            });
        }
    }

    /// Find what stands in some squares of land, seen from straight above. Plants
    /// are left out.
    pub fn find_above(&mut self, solids: &Solids, squares: &[Cascade]) {
        self.boxes.clear();
        for (i, &square) in squares.iter().enumerate() {
            self.views[i].clear();
            let view = View::Sun {
                square,
                finer: None,
                toward: [0.0, 1.0, 0.0],
            };
            self.show(solids, i, &view, |kind| {
                matches!(kind, Kind::Model(_) | Kind::Cube)
            });
        }
    }

    /// Add what one view shows of the kinds that it asks for.
    fn show(&mut self, solids: &Solids, i: usize, view: &View<'_>, wanted: impl Fn(Kind) -> bool) {
        let from_eye = match view {
            View::Eye { pixel_angle, .. } => Some(*pixel_angle),
            View::Sun { .. } => None,
        };
        let mut found: [Vec<u32>; LEVELS] = Default::default();
        let mut blocks = solids.blocks.iter();
        for (kind, range) in &solids.groups {
            let shown = range.clone().step_by(BLOCK).zip(&mut blocks);
            if !wanted(*kind) {
                // Its blocks have to be passed over.
                shown.for_each(drop);
                continue;
            }
            let shown = shown.filter(|(_, block)| view.scale(block).is_some());
            for at in shown.flat_map(|(at, _)| at..(at + BLOCK).min(range.end)) {
                let b = &solids.bounds[at];
                let Some(scale) = view.scale(b) else { continue };
                let size = b.half[0].max(b.half[1]).max(b.half[2]);
                // The shadow of a flower pot is lost sooner than the pot.
                let least = match kind {
                    Kind::Plant(..) if from_eye.is_none() => SMALLEST * SHADOW_PLANT,
                    _ => SMALLEST,
                };
                let sunk = *kind == Kind::Meadow && scale > self.no_grass;
                let speck = sunk || 2.0 * size < scale * least;
                let veil = matches!(kind, Kind::Plant(p) if p.is_tree())
                    && from_eye.is_some_and(|angle| scale < CLEARING * angle);
                if !speck && !veil {
                    let own = &solids.boxes[at];
                    let level = match kind {
                        Kind::Plant(..) if from_eye.is_none() => {
                            level(*kind, scale * SHADOW_PLANT, own)
                        }
                        Kind::Plant(..) if self.plain_plants => level(*kind, scale, own).max(1),
                        // Half of the blades still close to a field.
                        Kind::Meadow if self.plain_plants => level(*kind, scale, own).max(2),
                        _ => level(*kind, scale, own),
                    };
                    found[level].push(at as u32);
                }
            }
            for (level, own) in found.iter_mut().enumerate() {
                if own.is_empty() {
                    continue;
                }
                let start = self.boxes.len() as u32;
                self.boxes
                    .extend(own.drain(..).map(|at| solids.boxes[at as usize]));
                self.views[i].push(Draw {
                    kind: *kind,
                    level,
                    range: start..self.boxes.len() as u32,
                });
            }
        }
    }

    pub fn draw_calls(&self) -> u32 {
        // Depth and colour both draw what the eye sees. Depth alone draws the
        // solid part of a plant and its leaves apart.
        let depth = |d: &Draw| match d.kind {
            Kind::Plant(_) if d.level == CARD => 1,
            Kind::Plant(p) => PLANTS
                .shape(p)
                .parts(d.level)
                .iter()
                .filter(|r| !r.is_empty())
                .count(),
            _ => 1,
        };
        let depths: usize = self.views.iter().flatten().map(depth).sum();
        (self.views[0].len() + depths) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{scene::SUN, shadows, terrain};

    fn cube(center: Vec3, half: f32) -> GpuBox {
        GpuBox {
            center,
            contact: 0.0,
            half: [half; 3],
            color: [1.0; 4],
            kind: 0,
        }
    }

    fn solids(boxes: Vec<GpuBox>) -> Solids {
        let end = boxes.len() as u32;
        let batches = Batches {
            solid: end,
            ..Default::default()
        };
        Solids::new(boxes, &batches)
    }

    #[test]
    fn views_draw_what_they_show_and_shadows_come_from_outside() {
        let focus = terrain::point(1300.0, 1500.0);
        let camera = Camera::new(focus, 30.0, 1600, 900);
        let cascades = shadows::fit(&camera, 2048, SUN);
        let toward_sun = [0, 1, 2].map(|a| focus[a] + SUN[a] * 90.0);
        let behind = [0, 1, 2].map(|a| 2.0 * camera.eye()[a] - focus[a] + [90., 0., 90.][a]);
        let all = solids(vec![
            cube(focus, 1.0),
            cube(toward_sun, 4.0),
            cube(behind, 1.0),
            cube(focus, 0.001),
        ]);
        let mut shown = Shown::default();
        shown.find(&all, &camera, &cascades, SUN);
        let held = |view: usize, center: Vec3| {
            shown.views[view]
                .iter()
                .flat_map(|d| &shown.boxes[d.range.start as usize..d.range.end as usize])
                .filter(|b| b.center == center)
                .count()
        };
        assert_eq!(held(0, focus), 1, "a speck below a pixel is left out");
        assert_eq!(held(0, behind), 0);
        // It hangs above the view, and its shadow falls on the focus.
        assert_eq!(held(0, toward_sun), 0);
        assert!((1..VIEWS).any(|v| held(v, toward_sun) == 1));
        // The coarser squares do not repeat what the finest one holds.
        assert_eq!((1..VIEWS).map(|v| held(v, focus)).sum::<usize>(), 1);
    }

    #[test]
    fn the_town_from_above_holds_what_the_eye_does_not_see() {
        let focus = terrain::point(1300.0, 1500.0);
        let camera = Camera::new(focus, 30.0, 1600, 900);
        let behind = [0, 1, 2].map(|a| 2.0 * camera.eye()[a] - focus[a] + [90., 0., 90.][a]);
        let far = [focus[0] + 900.0, focus[1], focus[2]];
        let all = solids(vec![cube(focus, 4.0), cube(behind, 4.0), cube(far, 4.0)]);
        let square = |radius: f32| Cascade {
            middle: [focus[0], focus[2]],
            radius,
            texel: radius / 640.0,
        };
        let mut shown = Shown::default();
        shown.find_above(&all, &[square(480.0), square(1920.0)]);
        let held = |view: usize| {
            let own = shown.views[view].iter();
            own.map(|d| d.range.len()).sum::<usize>()
        };
        assert_eq!((held(0), held(1)), (2, 3));
    }

    #[test]
    fn a_box_turned_inside_out_does_not_stop_the_game() {
        let focus = terrain::point(1300.0, 1500.0);
        let camera = Camera::new(focus, 30.0, 1600, 900);
        let mut b = cube(focus, 0.5);
        b.half[1] = -0.1;
        let mut shown = Shown::default();
        shown.find(
            &solids(vec![b]),
            &camera,
            &shadows::fit(&camera, 2048, SUN),
            SUN,
        );
        assert_eq!(shown.views[0].len(), 1);
    }

    #[test]
    fn far_models_leave_out_small_parts() {
        let model = Kind::Model(BuildingMesh::Made(0));
        let any = cube([0.0; 3], 1.0);
        assert_eq!(level(model, 0.0, &any), 0);
        let last = PART_SIZES[PART_SIZES.len() - 1];
        assert_eq!(level(model, last * 2.0, &any), PART_SIZES.len());
        let levels = |plant| [0.0, 0.05, 1.0].map(|s| level(Kind::Plant(plant), s, &any));
        assert_eq!(levels(Plant::Fern), [0, 1, 2]);
        assert_eq!(levels(Plant::Fern).len(), plants::LEVELS);
        // Trees are pictures as soon as nobody sees the difference.
        assert_eq!(levels(Plant::Pine), [0, CARD, CARD]);
        assert_eq!(levels(Plant::Coconut), [0, 0, CARD]);
        assert!(PART_SIZES.is_sorted());
    }
}
