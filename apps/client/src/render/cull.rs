//! What each view of a frame draws: the eye and every square of the sun. Only
//! instances that the view can show are sent, each with as many of its parts as
//! are large enough to see there.
use super::{Batches, BuildingMesh, GpuBox, foliage::SPECIES};
use crate::{
    camera::{Camera, Frustum, Vec3},
    models::PART_SIZES,
    scene::{SUN, extents},
    shadows::{CASCADES, Cascade},
    terrain,
};
use std::ops::Range;

/// The eye first, then the squares of the sun.
pub const VIEWS: usize = 1 + CASCADES;
/// Parts below this share of a pixel, or of a texel of a shadow, are left out.
const SMALLEST: f32 = 0.8;
/// Metres per pixel up to which trees keep their twigs, and then their lumps.
const TREE_SCALES: [f32; 2] = [0.17, 0.5];
/// Metres before the eye that are kept free of leaves.
const CLEARING: f32 = 3.0;
/// How much sooner a tree gets simpler in a shadow than in the picture.
const SHADOW_TREE: f32 = 2.5;
/// Instances that are tested as one before each is on its own.
const BLOCK: usize = 48;
/// Metres per pixel beyond which people are specks.
const PERSON_SCALE: f32 = 0.22;
/// The most that `level` tells apart: parts of buildings, or shapes of trees.
const LEVELS: usize = 9;
const _: () = assert!(LEVELS > PART_SIZES.len() && LEVELS >= 3 * SPECIES);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// A mesh of a design, by its place in it.
    Model(BuildingMesh),
    Cube,
    Tree,
    Palm,
    Person,
}

/// Instances of one mesh in one view.
#[derive(Clone, Debug, PartialEq)]
pub struct Draw {
    pub kind: Kind,
    /// Zero draws the whole mesh. A model draws the parts of at least
    /// `PART_SIZES[level - 1]`, and a tree one of its shapes.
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
    boxes: Vec<GpuBox>,
    bounds: Vec<Bounds>,
    groups: Vec<(Kind, Range<usize>)>,
    /// What every `BLOCK` instances of a group fill together, group by group.
    blocks: Vec<Bounds>,
}

impl Solids {
    pub fn new(boxes: &[GpuBox], batches: &Batches) -> Self {
        let models = batches
            .model_ranges()
            .map(|(mesh, r)| (Kind::Model(mesh), r));
        let rest = [
            (Kind::Cube, batches.boxes()..batches.solid),
            (Kind::Tree, batches.solid..batches.trees),
            (Kind::Palm, batches.trees..batches.palms),
            (Kind::Person, batches.palms..batches.people),
        ];
        let groups: Vec<_> = models
            .chain(rest)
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
            boxes: boxes[..batches.people as usize].to_vec(),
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

fn bounds(kind: Kind, b: &GpuBox) -> Bounds {
    let [x, y, z] = b.center;
    // A shape turned inside out by mistake is still only a wrong shape.
    let [w, h, d] = b.half.map(f32::abs);
    if let Kind::Model(..) | Kind::Cube = kind {
        let turn = (b.kind >> 16) as f32 / 65536.0 * std::f32::consts::TAU;
        // Slanting braces reach out of their box.
        let h = match b.kind & 255 {
            8..=11 => h + 0.8,
            super::SLOPING => h + b.contact.abs() * d,
            _ => h,
        };
        return Bounds {
            center: b.center,
            half: extents([w, h, d], turn),
        };
    }
    match kind {
        // Unit crowns are wider than one and stand on their centre.
        Kind::Tree | Kind::Palm => Bounds {
            center: [x, y + 0.65 * h, z],
            half: [1.4 * w.max(d), 0.8 * h, 1.4 * w.max(d)],
        },
        // Someone who stays, with room for the arms and a step.
        Kind::Person if b.kind & 255 == super::PERSON => Bounds {
            center: [x, y + 1.0, z],
            half: [1.2, 1.2, 1.2],
        },
        // The shader moves walkers through their cell and drapes them.
        Kind::Person => {
            let (x, z) = (x + b.color[0] * 0.5, z + b.color[1] * 0.5);
            Bounds {
                // Up to the road of a bridge.
                center: [x, terrain::height(x, z) + 3.0, z],
                half: [16.0, 9.0, 16.0],
            }
        }
        _ => Bounds {
            center: b.center,
            half: [w, h, d],
        },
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
            Self::Sun { square, finer } => {
                let slope = [SUN[0] / SUN[1], SUN[2] / SUN[1]];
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
        Kind::Tree => {
            let [x, _, z] = b.center.map(|c| (c * 8.0) as u32);
            let mixed = x.wrapping_mul(0x9e37_79b9) ^ z.wrapping_mul(0x85eb_ca6b);
            // Two broad trees for every slender one, and firs in between.
            let species = [0, 1, 0, 2, 0, 1, 0, 1][(mixed >> 13) as usize % 8];
            // Slim ones were planted along a street.
            let species = if b.half[0] < 0.3 * b.half[1] {
                1
            } else {
                species
            };
            species + SPECIES * TREE_SCALES.partition_point(|&s| s < scale)
        }
        Kind::Cube | Kind::Palm | Kind::Person => 0,
    }
}

/// The instances to send, and for each view its draws of them.
#[derive(Default)]
pub struct Shown {
    pub boxes: Vec<GpuBox>,
    pub views: [Vec<Draw>; VIEWS],
    /// Trees never get twigs, which are costly to cut out.
    pub plain_trees: bool,
}

impl Shown {
    /// Find what every view shows. Keeps the memory of the last frame.
    pub fn find(&mut self, solids: &Solids, camera: &Camera, cascades: &[Cascade; CASCADES]) {
        self.boxes.clear();
        for (i, draws) in self.views.iter_mut().enumerate() {
            draws.clear();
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
                },
            };
            let mut found: [Vec<u32>; LEVELS] = Default::default();
            let mut blocks = solids.blocks.iter();
            for (kind, range) in &solids.groups {
                let shown = range.clone().step_by(BLOCK).zip(&mut blocks);
                let shown = shown.filter(|(_, block)| view.scale(block).is_some());
                for at in shown.flat_map(|(at, _)| at..(at + BLOCK).min(range.end)) {
                    let b = &solids.bounds[at];
                    let Some(scale) = view.scale(b) else { continue };
                    let size = b.half[0].max(b.half[1]).max(b.half[2]);
                    let speck = match kind {
                        Kind::Person => scale > PERSON_SCALE,
                        _ => 2.0 * size < scale * SMALLEST,
                    };
                    let veil = i == 0
                        && matches!(kind, Kind::Tree | Kind::Palm)
                        && scale < CLEARING * camera.pixel_angle();
                    if !speck && !veil {
                        let scale = match kind {
                            Kind::Tree if i > 0 => scale * SHADOW_TREE,
                            Kind::Tree if self.plain_trees => scale.max(TREE_SCALES[0] * 1.01),
                            _ => scale,
                        };
                        found[level(*kind, scale, &solids.boxes[at])].push(at as u32);
                    }
                }
                for (level, own) in found.iter_mut().enumerate() {
                    if own.is_empty() {
                        continue;
                    }
                    let start = self.boxes.len() as u32;
                    self.boxes
                        .extend(own.drain(..).map(|at| solids.boxes[at as usize]));
                    draws.push(Draw {
                        kind: *kind,
                        level,
                        range: start..self.boxes.len() as u32,
                    });
                }
            }
        }
    }

    pub fn draw_calls(&self) -> u32 {
        // Depth and colour both draw what the eye sees.
        let [eye, sun @ ..] = &self.views;
        2 * eye.len() as u32 + sun.iter().map(|d| d.len() as u32).sum::<u32>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shadows;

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
            trees: end,
            palms: end,
            people: end,
            ..Default::default()
        };
        Solids::new(&boxes, &batches)
    }

    #[test]
    fn views_draw_what_they_show_and_shadows_come_from_outside() {
        let focus = terrain::point(1300.0, 1500.0);
        let camera = Camera::new(focus, 30.0, 1600, 900);
        let cascades = shadows::fit(&camera, 2048);
        let toward_sun = [0, 1, 2].map(|a| focus[a] + SUN[a] * 90.0);
        let behind = [0, 1, 2].map(|a| 2.0 * camera.eye()[a] - focus[a] + [90., 0., 90.][a]);
        let all = solids(vec![
            cube(focus, 1.0),
            cube(toward_sun, 4.0),
            cube(behind, 1.0),
            cube(focus, 0.001),
        ]);
        let mut shown = Shown::default();
        shown.find(&all, &camera, &cascades);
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
    fn a_box_turned_inside_out_does_not_stop_the_game() {
        let focus = terrain::point(1300.0, 1500.0);
        let camera = Camera::new(focus, 30.0, 1600, 900);
        let mut b = cube(focus, 0.5);
        b.half[1] = -0.1;
        let mut shown = Shown::default();
        shown.find(&solids(vec![b]), &camera, &shadows::fit(&camera, 2048));
        assert_eq!(shown.views[0].len(), 1);
    }

    #[test]
    fn far_models_leave_out_small_parts() {
        let model = Kind::Model(BuildingMesh::Made(0));
        let any = cube([0.0; 3], 1.0);
        assert_eq!(level(model, 0.0, &any), 0);
        let last = PART_SIZES[PART_SIZES.len() - 1];
        assert_eq!(level(model, last * 2.0, &any), PART_SIZES.len());
        assert!(level(Kind::Tree, 0.0, &any) < SPECIES);
        assert!((2 * SPECIES..3 * SPECIES).contains(&level(Kind::Tree, 1.0, &any)));
        assert!(PART_SIZES.is_sorted());
    }
}
