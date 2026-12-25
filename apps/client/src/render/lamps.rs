//! The light of the town after dark: street lamps, headlights, shops and video
//! walls. Each adds a pool to two maps that look straight down, one of what is
//! close to the focus and one of the land around it. Surfaces read the map once,
//! so a thousand lamps cost as much as one.
use super::frame::LIGHT;
use crate::{
    buildings,
    camera::{Camera, Vec3},
    models::{CATALOG, Item, Part},
    scene::{Scene, VisualKey},
    shadows::Cascade,
    terrain,
};
use bytemuck::{Pod, Zeroable};
use std::collections::HashSet;

/// Matches `globals.wgsl`.
pub const POOLS: usize = 2;
/// Texels along a side of each map.
const SIZE: u32 = 1024;
/// How much more land the second map holds.
const WIDER: f32 = 5.0;
/// A street lamp's head over the road, as `street::plain` hangs it.
const HEAD: f32 = 5.62;
/// How bright the lamps of a street are against the colour that their design gives.
const BRIGHT: f32 = 2.1;

const STREET: Vec3 = [2.10, 1.45, 0.80];
const HEADLIGHT: Vec3 = [1.25, 1.20, 1.05];
const TAIL_LIGHT: Vec3 = [0.60, 0.03, 0.02];
/// Doors, shops and windows on the ground floor.
const HOUSE: Vec3 = [0.34, 0.235, 0.13];
/// By what a building that is one screen shows, as `show_at` in `boxes.wgsl`.
const SHOWS: [Vec3; 8] = [
    [1.0, 0.35, 0.75],
    [0.9, 0.55, 0.50],
    [0.15, 0.55, 1.0],
    [0.75, 0.25, 1.0],
    [1.0, 0.42, 0.15],
    [0.45, 0.75, 0.90],
    [0.20, 0.50, 1.0],
    [0.65, 0.65, 0.80],
];

/// Matches `Lamp` in `lamps.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub(super) struct Lamp {
    /// The ground below, and how many metres the light reaches.
    at: [f32; 4],
    /// The last number is one for a beam and zero for a pool.
    colour: [f32; 4],
    way: [f32; 2],
}

impl Lamp {
    fn pool([x, y, z]: Vec3, reach: f32, [r, g, b]: Vec3, share: f32) -> Self {
        Self {
            at: [x, y, z, reach],
            colour: [r * share, g * share, b * share, 0.0],
            way: [0.0, 1.0],
        }
    }

    /// Headlights and tail lights of a vehicle so many metres long.
    pub(super) fn vehicle([x, y, z]: Vec3, forward: Vec3, half: f32) -> [Self; 2] {
        let long = forward[0].hypot(forward[2]).max(1e-3);
        let way = [forward[0] / long, forward[2] / long];
        let at = |along: f32| [x + way[0] * along, y, z + way[1] * along];
        let ahead = Self::pool(at(half * 0.9), 17.0, HEADLIGHT, 1.0);
        let [r, g, b, _] = ahead.colour;
        [
            Self {
                colour: [r, g, b, 1.0],
                way,
                ..ahead
            },
            Self::pool(at(-half - 0.4), 3.2, TAIL_LIGHT, 1.0),
        ]
    }

    /// The windows and the deck lights of a ship half so many metres long.
    pub(super) fn ship([x, z]: [f32; 2], half: f32) -> Self {
        Self::pool([x, 0.0, z], half * 1.1 + 9.0, HOUSE, 1.3)
    }
}

/// The lamps that stand still in a scene.
pub(super) fn standing(scene: &Scene) -> Vec<Lamp> {
    let chunk = |x: f32, z: f32| crate::scene::cell_at(x, z).map(|c| c.chunk_address().0);
    let mut out: Vec<Lamp> = Vec::new();
    let mut detailed = HashSet::new();
    let mut last = None;
    for i in &scene.instances {
        let [x, y, z] = i.center;
        let foot = y - i.half[1];
        let reach = i.half[0].max(i.half[2]) * 1.15 + 8.0;
        match i.key {
            VisualKey::Lamp => {
                detailed.extend(chunk(x, z));
                out.push(Lamp::pool([x, y - HEAD, z], 18.0, STREET, 1.0));
            }
            VisualKey::Made { shape, paint } => {
                let screen = |b: &crate::models::Block| b.part == Part::Screen;
                let shape = buildings::shape(shape);
                // Garden walls and what else stands in a yard have no windows.
                if shape.mesh.far.is_empty() {
                    continue;
                }
                if shape.mesh.far.iter().any(screen) {
                    let colour = SHOWS[usize::from(paint.show) % SHOWS.len()];
                    out.push(Lamp::pool([x, foot, z], reach + 45.0, colour, 0.75));
                } else {
                    out.push(Lamp::pool([x, foot, z], reach + 4.0, HOUSE, 1.0));
                }
            }
            VisualKey::Building { model, .. } if model.is_street() => {
                let design = CATALOG.as_ref().map(|c| c.design(model));
                for mark in design.iter().flat_map(|d| &d.marks) {
                    let Item::Lamp { reach, colour } = mark.item else {
                        continue;
                    };
                    detailed.extend(chunk(x, z));
                    let (s, c) = i.turn.sin_cos();
                    let [mx, _, mz] = mark.at;
                    let at = [x + mx * c + mz * s, foot, z - mx * s + mz * c];
                    let light = [16, 8, 0].map(|shift| {
                        let byte = (colour >> shift & 255) as f32 / 255.0;
                        BRIGHT * byte.powf(2.2)
                    });
                    out.push(Lamp::pool(at, reach, light, 1.0));
                }
            }
            // One for all the pieces of a house.
            VisualKey::Building { floor: 0, .. } if last != Some([x, z]) => {
                last = Some([x, z]);
                out.push(Lamp::pool([x, foot, z], reach, HOUSE, 0.7));
            }
            _ => {}
        }
    }
    // Where lamps are too small to be drawn, the road shines as much as they
    // would make it on average.
    for p in &scene.roads {
        let (x, z) = p.cell.coordinates();
        let [x, z] = [x, z].map(|v| v as f32 * 16.0 + 8.0);
        if !detailed.contains(&p.cell.chunk_address().0) {
            let at = [x, terrain::height(x, z), z];
            out.push(Lamp::pool(at, 13.5, STREET, 0.7));
        }
    }
    out
}

/// The squares of land in the maps, the finer one first.
pub(super) fn squares(camera: &Camera) -> [Cascade; POOLS] {
    let focus = camera.focus();
    let forward = camera.shader_view().forward;
    let long = forward[0].hypot(forward[2]).max(1e-3);
    let near = (camera.distance() * 1.1).max(70.0);
    [1.0, WIDER].map(|wider| {
        // Sizes come in steps and the middle moves by whole texels, or light
        // would swim while the view glides.
        let radius = 2.0_f32.powf(((near * wider).log2() * 4.0).ceil() / 4.0);
        let texel = 2.0 * radius / SIZE as f32;
        // More of the far land is in view than of what lies behind the eye.
        let middle = [0, 2].map(|a| {
            let at = focus[a] + forward[a] / long * radius * 0.35;
            (at / texel).round() * texel
        });
        Cascade {
            middle,
            radius,
            texel,
        }
    })
}

/// Lamps in a buffer that grows.
struct Held {
    buffer: wgpu::Buffer,
    capacity: usize,
    count: u32,
}

impl Held {
    fn new(device: &wgpu::Device, capacity: usize) -> Self {
        Self {
            buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("lamps"),
                size: (capacity * size_of::<Lamp>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            capacity,
            count: 0,
        }
    }

    fn write(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, lamps: &[Lamp]) {
        if lamps.len() > self.capacity {
            *self = Self::new(device, lamps.len().next_power_of_two());
        }
        self.count = lamps.len() as u32;
        queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(lamps));
    }
}

pub(super) struct Lamps {
    /// Both maps, for reading.
    pub(super) view: wgpu::TextureView,
    pub(super) sampler: wgpu::Sampler,
    layers: [(wgpu::TextureView, wgpu::RenderPipeline); POOLS],
    standing: Held,
    moving: Held,
}

impl Lamps {
    /// `globals` is the layout of the first group.
    pub(super) fn new(device: &wgpu::Device, globals: &wgpu::BindGroupLayout) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("lamplight"),
            size: wgpu::Extent3d {
                width: SIZE,
                height: SIZE,
                depth_or_array_layers: POOLS as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: LIGHT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("lamplight"),
            source: wgpu::ShaderSource::Wgsl(
                concat!(include_str!("globals.wgsl"), include_str!("lamps.wgsl")).into(),
            ),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("lamplight"),
            bind_group_layouts: &[Some(globals)],
            immediate_size: 0,
        });
        let added = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let pipeline = |layer: usize| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("lamplight"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs"),
                    compilation_options: wgpu::PipelineCompilationOptions {
                        constants: &[("LAYER", layer as f64)],
                        ..Default::default()
                    },
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: size_of::<Lamp>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &wgpu::vertex_attr_array![
                            0 => Float32x4, 1 => Float32x4, 2 => Float32x2
                        ],
                    })],
                },
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleStrip,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: LIGHT,
                        blend: Some(wgpu::BlendState {
                            color: added,
                            alpha: added,
                        }),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let layer = |i: usize| {
            let view = texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_array_layer: i as u32,
                array_layer_count: Some(1),
                ..Default::default()
            });
            (view, pipeline(i))
        };
        Self {
            view: texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            }),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("lamplight"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            layers: std::array::from_fn(layer),
            standing: Held::new(device, 256),
            moving: Held::new(device, 256),
        }
    }

    /// Send what `standing` found.
    pub(super) fn stand(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, lamps: &[Lamp]) {
        self.standing.write(device, queue, lamps);
    }

    /// Fill both maps for a frame, with the lamps of vehicles as they are now.
    pub(super) fn shine(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        globals: &wgpu::BindGroup,
        moving: &[Lamp],
        timing: &super::Timing,
    ) {
        self.moving.write(device, queue, moving);
        for (view, pipeline) in &self.layers {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("lamplight"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: timing.stamp("lamplight"),
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, globals, &[]);
            for held in [&self.standing, &self.moving] {
                pass.set_vertex_buffer(0, held.buffer.slice(..));
                pass.draw(0..4, 0..held.count);
            }
        }
    }

    pub(super) fn bytes(&self) -> u64 {
        let maps = u64::from(SIZE) * u64::from(SIZE) * 8 * POOLS as u64;
        maps + self.standing.buffer.size() + self.moving.buffer.size()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        models::CATALOG,
        scene::{Instance, Layer},
    };

    #[test]
    fn a_street_lamp_lights_the_ground_below_its_head() {
        for country in crate::models::Country::ALL {
            let mut parts = Vec::new();
            crate::street::lamp(
                &mut parts,
                CATALOG.as_ref(),
                country,
                ([100.0, 7.0, 200.0], 0.0),
            );
            let lamps = standing(&Scene::of(parts, Vec::new()));
            assert_eq!(lamps.len(), 1);
            let [x, y, z, reach] = lamps[0].at;
            assert!((x - 100.0).abs() < 0.1 && (y - 7.0).abs() < 0.02);
            assert!(z > 201.0 && reach > 10.0);
        }
    }

    #[test]
    fn roads_shine_by_themselves_only_where_their_lamps_are_left_out() {
        let sim = simulation::Simulation::from_toml(simulation::TERM_SCENARIO, None).unwrap();
        let mut land = crate::land::LandCache::default();
        let mut lit = |half_height| {
            let focus = terrain::point(1300.0, 1500.0);
            let camera = Camera::new(focus, half_height, 1600, 900);
            let params = crate::scene::ViewParams::from_camera(&camera);
            let scene = crate::scene::build(&sim.snapshot(), &mut land, &params, None);
            let lamp = |i: &&Instance| match i.key {
                VisualKey::Building { model, .. } if model.is_street() => {
                    let design = CATALOG.as_ref().unwrap().design(model);
                    let lit = |m: &crate::models::Mark| matches!(m.item, Item::Lamp { .. });
                    design.marks.iter().any(lit)
                }
                _ => false,
            };
            let heads = scene.instances.iter().filter(lamp);
            (heads.count(), standing(&scene).len(), scene.roads.len())
        };
        let (heads, lamps, _) = lit(40.0);
        assert!(heads > 20 && lamps >= heads);
        let (heads, lamps, roads) = lit(1500.0);
        assert!(heads == 0 && roads > 100 && lamps >= roads);
    }

    #[test]
    fn a_house_of_many_pieces_shines_once() {
        let piece = |piece| Instance {
            center: [50.0, 4.0, 50.0],
            half: [5.0, 4.0, 5.0],
            turn: 0.0,
            key: VisualKey::Building {
                model: crate::models::Model::ALL[0],
                piece,
                floor: 0,
                paint: Default::default(),
            },
            layer: Layer::Opaque,
        };
        let scene = Scene::of(vec![piece(0), piece(1)], Vec::new());
        assert_eq!(standing(&scene).len(), 1);
    }

    #[test]
    fn the_maps_hold_the_focus_and_move_by_whole_texels() {
        for half_height in [10.0, 60.0, 400.0] {
            let mut camera = Camera::new(terrain::point(1300.0, 1500.0), half_height, 1600, 900);
            let before = squares(&camera);
            assert!(before[1].radius > 4.0 * before[0].radius);
            for s in before {
                let focus = camera.focus();
                let gap = |a: usize| (focus[2 * a] - s.middle[a]).abs();
                assert!(gap(0) < 0.5 * s.radius && gap(1) < 0.5 * s.radius);
            }
            camera.look_at(terrain::point(1301.3, 1500.9));
            camera.settle();
            for (a, b) in before.iter().zip(squares(&camera)) {
                if a.radius == b.radius {
                    let steps = (a.middle[0] - b.middle[0]) / a.texel;
                    assert!((steps - steps.round()).abs() < 0.02);
                }
            }
        }
    }

    #[test]
    fn headlights_point_where_a_vehicle_drives() {
        let [ahead, behind] = Lamp::vehicle([10.0, 3.0, 10.0], [0.0, 0.1, -1.0], 2.2);
        assert_eq!((ahead.colour[3], behind.colour[3]), (1.0, 0.0));
        assert!(ahead.at[2] < 10.0 && behind.at[2] > 10.0);
        assert!(ahead.way[1] < -0.99 && ahead.at[1] == 3.0);
    }
}
