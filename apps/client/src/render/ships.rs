//! The ships in view, placed afresh for every frame with the meshes of their
//! designs, and the wakes that they draw through the water.
use super::{GpuBox, Models, lamps::Lamp, quantized};
use crate::{
    camera::{self, Camera},
    models::{CATALOG, Catalog, Model, PART_SIZES},
    palette::FALLBACK,
    ships::{Line, Sailing, build},
};
use bytemuck::{Pod, Zeroable};
use std::sync::Arc;

/// Ships whose wakes the water shows. Matches `globals.wgsl`.
pub(super) const WAKES: usize = 12;
/// Metres around a ship from which its shadow or its flags reach into view.
const MARGIN: f32 = 45.0;
/// Metres that a wake is long at most. The same in `water.wgsl`.
const TRAIL: f32 = 420.0;
/// Parts below this share of a pixel are left out, as `cull.rs` has it.
const SMALLEST: f32 = 0.8;
/// Metres a second from which a ship counts as one that moves.
const UNDER_WAY: f32 = 0.3;

/// A ship as the water knows it. Matches `Wake` in `globals.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub(super) struct Wake {
    at: [f32; 2],
    /// Where the bow points.
    way: [f32; 2],
    /// Half of its length and of its width, or zero for none.
    half: [f32; 2],
    speed: f32,
    /// How far its way bends to the right, as one over the radius in metres.
    bend: f32,
}

/// One ship in view and how finely it is drawn.
struct Shown {
    model: Model,
    level: usize,
}

pub(super) struct Ships {
    lines: Arc<Vec<Line>>,
    painted: bool,
    instances: wgpu::Buffer,
    capacity: usize,
    shown: Vec<Shown>,
    pub(super) wakes: [Wake; WAKES],
    lamps: Vec<Lamp>,
}

impl Ships {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        let capacity = 32;
        Self {
            lines: Arc::default(),
            painted: true,
            instances: super::Renderer::instance_buffer(device, capacity),
            capacity,
            shown: Vec::new(),
            wakes: [Wake::default(); WAKES],
            lamps: Vec::new(),
        }
    }

    pub(super) fn upload(&mut self, lines: &Arc<Vec<Line>>, painted: bool) {
        self.lines = lines.clone();
        self.painted = painted;
    }

    /// Place every ship for one frame.
    pub(super) fn sail(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        camera: &Camera,
        clock: f32,
    ) {
        let ships: Vec<Sailing> = self.lines.iter().flat_map(|l| l.sailing(clock)).collect();
        self.wakes = wakes(&ships, camera);
        let Some(catalog) = CATALOG.as_ref() else {
            return;
        };
        let (boxes, shown) = place(catalog, &ships, camera, self.painted);
        self.shown = shown;
        self.lamps.clear();
        self.lamps.extend(
            ships
                .iter()
                .map(|s| Lamp::ship(s.at, build(s.model).half[0])),
        );
        if boxes.len() > self.capacity {
            self.capacity = boxes.len().next_power_of_two();
            self.instances = super::Renderer::instance_buffer(device, self.capacity);
        }
        queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(&boxes));
    }

    /// `texel` is how many metres a pixel of a shadow holds, or zero for the eye.
    pub(super) fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        pipeline: &wgpu::RenderPipeline,
        models: &Models,
        texel: f32,
    ) {
        if self.shown.is_empty() {
            return;
        }
        pass.set_pipeline(pipeline);
        pass.set_vertex_buffer(0, models.vertices.slice(..));
        pass.set_vertex_buffer(1, self.instances.slice(..));
        pass.set_index_buffer(models.indices.slice(..), wgpu::IndexFormat::Uint16);
        for (k, ship) in (0..).zip(&self.shown) {
            let part = &models.parts[ship.model as usize][0];
            let end = part.first + part.counts[ship.level.max(level(texel))];
            pass.draw_indexed(part.first..end, part.base, k..k + 1);
        }
    }

    pub(super) fn lamps(&self) -> &[Lamp] {
        &self.lamps
    }

    pub(super) fn count(&self) -> u32 {
        self.shown.len() as u32
    }

    pub(super) fn bytes(&self) -> u64 {
        self.instances.size()
    }
}

/// How many kinds of small parts to leave out where a pixel holds so many metres.
fn level(scale: f32) -> usize {
    PART_SIZES.partition_point(|&s| s <= scale * SMALLEST)
}

/// The ships that the camera can show, or the shadows of.
fn place(
    catalog: &Catalog,
    ships: &[Sailing],
    camera: &Camera,
    painted: bool,
) -> (Vec<GpuBox>, Vec<Shown>) {
    let frustum = camera.frustum();
    let seen = ships.iter().filter_map(|ship| {
        let [x, z] = ship.at;
        let half = catalog.mesh(ship.model, 0).half;
        let reach = half[0] + MARGIN;
        let (min, max) = ([x - reach, -5.0, z - reach], [x + reach, 32.0, z + reach]);
        if !frustum.intersects(min, max) {
            return None;
        }
        let away = camera::sub([x, 0.0, z], camera.eye());
        let near = camera::dot(away, away).sqrt() - half[0];
        let scale = near.max(1.0) * camera.pixel_angle();
        // Too small to tell from a wave.
        if scale > half[0] {
            return None;
        }
        // The water lifts and tilts it in the shader, which knows the swell.
        let own = GpuBox {
            center: [x, half[1] - build(ship.model).draught, z],
            contact: ship.number as f32,
            half,
            color: if painted {
                [
                    ship.paint.wall as f32,
                    ship.paint.roof as f32,
                    ship.paint.accent as f32,
                    f32::from(u8::from(!ship.moored)),
                ]
            } else {
                FALLBACK
            },
            kind: quantized(ship.turn) << 16,
        };
        let shown = Shown {
            model: ship.model,
            level: level(scale),
        };
        Some((own, shown))
    });
    seen.unzip()
}

/// The wakes nearest to where the camera looks.
fn wakes(ships: &[Sailing], camera: &Camera) -> [Wake; WAKES] {
    let focus = camera.focus();
    let reach = TRAIL + 4.0 * camera.distance();
    let mut near: Vec<(f32, &Sailing)> = ships
        .iter()
        .filter(|s| s.speed > UNDER_WAY)
        .map(|s| ((s.at[0] - focus[0]).hypot(s.at[1] - focus[2]), s))
        .filter(|&(far, _)| far < reach)
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = [Wake::default(); WAKES];
    for (wake, (_, ship)) in out.iter_mut().zip(near) {
        let (s, c) = ship.turn.sin_cos();
        *wake = Wake {
            at: ship.at,
            way: [c, -s],
            half: build(ship.model).half,
            speed: ship.speed,
            bend: ship.bend,
        };
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::companies::Paint;

    fn ship(model: Model, at: [f32; 2], speed: f32) -> Sailing {
        Sailing {
            model,
            number: 3,
            paint: Paint::default(),
            at,
            turn: 0.4,
            speed,
            bend: 0.0,
            moored: speed == 0.0,
        }
    }

    #[test]
    fn ships_in_view_float_at_their_draught_and_get_plainer_far_off() {
        let catalog = CATALOG.as_ref().expect("the models load");
        let ships = [
            ship(Model::Freighter, [4000.0, 4000.0], 8.0),
            ship(Model::HarbourBoat, [4030.0, 4000.0], 0.0),
            ship(Model::Ferry, [12000.0, 12000.0], 8.0),
        ];
        let look = |half_height| {
            let camera = Camera::new([4000.0, 0.0, 4000.0], half_height, 1600, 900);
            place(catalog, &ships, &camera, true)
        };
        let (boxes, near) = look(60.0);
        assert_eq!(boxes.len(), 2, "the third is far away");
        for (own, shown) in boxes.iter().zip(&near) {
            let keel = own.center[1] - own.half[1];
            assert!((keel + build(shown.model).draught).abs() < 0.05);
        }
        assert_eq!([boxes[0].color[3], boxes[1].color[3]], [1.0, 0.0]);
        let (_, far) = look(1200.0);
        assert!(far[0].level > near[0].level);
    }

    #[test]
    fn only_ships_that_move_leave_a_wake() {
        let camera = Camera::new([4000.0, 0.0, 4000.0], 100.0, 1600, 900);
        let ships: Vec<_> = (0..20)
            .map(|k| {
                ship(
                    Model::Ferry,
                    [4000.0 + 30.0 * k as f32, 4000.0],
                    (k % 3) as f32,
                )
            })
            .collect();
        let wakes = wakes(&ships, &camera);
        assert!(wakes.iter().all(|w| w.speed > 0.0 && w.half[0] > 0.0));
        assert_eq!(wakes[0].at[0], 4030.0, "the nearest comes first");
    }
}
