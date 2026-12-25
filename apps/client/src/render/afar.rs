//! Plants in the distance. When the game starts, the graphics card takes pictures
//! of our own detailed models from all sides. A plant that is small on the screen
//! is one of them on a flat card: it keeps its twigs and gaps, and costs less than
//! any plain shape. `afar.wgsl` draws the cards.
use super::{Quality, materials::Afar};
use crate::{
    models::ModelVertex,
    plants::{PLANTS, Plant, Shape},
};
use bytemuck::{Pod, Zeroable};
use wgpu::{util::DeviceExt, *};

/// Pictures around a plant, and from beside it to far above it. Match `afar.wgsl`.
pub const SIDES: u32 = 8;
pub const RISES: u32 = 4;
/// Radians between two of the latter.
const RISE: f32 = 27.0 * std::f32::consts::PI / 180.0;
/// How many times larger a picture is taken than it is kept.
const FINE: u32 = 4;
/// Halvings that still keep the pictures apart.
const LEVELS: u32 = 6;
const TONES: TextureFormat = TextureFormat::Rgba8Unorm;
const DEPTH: TextureFormat = TextureFormat::Depth32Float;
/// The share of a picture that stays empty around the plant.
const RIM: f32 = 0.04;

/// Plants that stand in the distance in numbers.
fn portrayed(plant: Plant) -> bool {
    plant.is_tree() || matches!(plant, Plant::Bush | Plant::Thicket)
}

/// The pictures of a plant, or none. Those without leaves follow the last one of
/// all plants.
pub fn layer(plant: Plant) -> Option<u32> {
    let before = Plant::ALL.into_iter().take_while(|p| *p != plant);
    portrayed(plant).then(|| before.filter(|p| portrayed(*p)).count() as u32)
}

/// Every layer: a plant, and whether it has shed its leaves.
fn layers() -> Vec<(Plant, bool)> {
    let all = || Plant::ALL.into_iter().filter(|p| portrayed(*p));
    let bare = all()
        .filter(|p| p.is_tree() && p.autumn() > 0)
        .map(|p| (p, true));
    all().map(|p| (p, false)).chain(bare).collect()
}

/// How large the pictures of a layer are, in metres of the model.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Card {
    /// Radius and height of the model, how deep a picture is from its middle, and
    /// the layer without leaves.
    size: [f32; 4],
    /// For each rise: half as wide as it is, and its lower and upper end.
    rows: [[f32; 4]; RISES as usize],
}

/// Right, up and toward the eye, for a picture.
fn basis(side: u32, rise: u32) -> [[f32; 3]; 3] {
    let (s, c) = (side as f32 * std::f32::consts::TAU / SIDES as f32).sin_cos();
    let (sr, cr) = (rise as f32 * RISE).sin_cos();
    [[c, 0.0, -s], [-s * sr, cr, -c * sr], [s * cr, sr, c * cr]]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

impl Card {
    fn of(shape: &Shape, bare: u32) -> Self {
        let near = shape.levels[0].clone();
        let mut places: Vec<_> = PLANTS.indices[near.start as usize..near.end as usize].to_vec();
        places.sort_unstable();
        places.dedup();
        let places: Vec<[f32; 3]> = places
            .into_iter()
            .map(|i| {
                let [x, y, z] = PLANTS.vertices[shape.base as usize + usize::from(i)].position;
                let (r, h) = (shape.radius, shape.height);
                [x * r, (y - 0.5) * h, z * r]
            })
            .collect();
        let mut deep = 0.01_f32;
        let rows = std::array::from_fn(|rise| {
            let (mut wide, mut low, mut high) = (0.01_f32, f32::MAX, f32::MIN);
            for side in 0..SIDES {
                let [right, up, toward] = basis(side, rise as u32);
                for &p in &places {
                    wide = wide.max(dot(p, right).abs());
                    let y = dot(p, up);
                    (low, high) = (low.min(y), high.max(y));
                    deep = deep.max(dot(p, toward).abs());
                }
            }
            if low > high {
                (low, high) = (-0.5, 0.5);
            }
            let rim = RIM * (high - low);
            [wide * (1.0 + 2.0 * RIM), low - rim, high + rim, 0.0]
        });
        Self {
            size: [shape.radius, shape.height, deep, bare as f32],
            rows,
        }
    }
}

/// What `materials` binds for all pipelines.
pub fn hold(device: &Device, quality: Quality) -> Afar {
    let side = match quality {
        Quality::High => 128,
        Quality::Light => 64,
    };
    let all = layers();
    let cards: Vec<Card> = all
        .iter()
        .enumerate()
        .map(|(i, &(plant, _))| {
            let own = all.iter().position(|l| *l == (plant, true));
            Card::of(PLANTS.shape(plant), own.unwrap_or(i) as u32)
        })
        .collect();
    let array = |label| {
        device.create_texture(&TextureDescriptor {
            label: Some(label),
            size: Extent3d {
                width: SIDES * side,
                height: RISES * side,
                depth_or_array_layers: all.len() as u32,
            },
            mip_level_count: LEVELS,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TONES,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
    };
    Afar {
        tones: array("plants in the distance"),
        shape: array("shape of plants in the distance"),
        cards: device.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("sizes of plants in the distance"),
            contents: bytemuck::cast_slice(&cards),
            usage: BufferUsages::STORAGE,
        }),
    }
}

pub fn bytes(afar: &Afar) -> u64 {
    let texels = |t: &Texture| {
        let of = |l| u64::from(t.width() >> l) * u64::from(t.height() >> l);
        (0..t.mip_level_count()).map(of).sum::<u64>() * u64::from(t.depth_or_array_layers())
    };
    4 * (texels(&afar.tones) + texels(&afar.shape)) + afar.cards.size()
}

/// One picture of a plant, as the shader takes it.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Shot {
    right: [f32; 4],
    up: [f32; 4],
    toward: [f32; 4],
    /// Radius and height of the model, and whether it is bare.
    size: [f32; 4],
}

fn shots(card: &Card, bare: bool) -> Vec<Shot> {
    let [radius, height, deep, _] = card.size;
    let one = |i: u32| {
        let (side, rise) = (i % SIDES, i / SIDES);
        let [r, u, t] = basis(side, rise);
        let [wide, low, high, _] = card.rows[rise as usize];
        // Places in the whole sheet, from -1 to 1 with y up.
        let (w, h) = (1.0 / SIDES as f32, 1.0 / RISES as f32);
        let across = w / wide;
        let along = 2.0 * h / (high - low);
        let left = (2.0 * side as f32 + 1.0) * w - 1.0;
        let foot = 1.0 - 2.0 * (rise as f32 + 1.0) * h - low * along;
        let scaled = |v: [f32; 3], by: f32, at: f32| [v[0] * by, v[1] * by, v[2] * by, at];
        Shot {
            right: scaled(r, across, left),
            up: scaled(u, along, foot),
            toward: scaled(t, 1.0 / deep, 0.0),
            size: [radius, height, f32::from(u8::from(bare)), 0.0],
        }
    };
    (0..SIDES * RISES).map(one).collect()
}

fn attach(view: &TextureView, clear: Color) -> Option<RenderPassColorAttachment<'_>> {
    Some(RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: Operations {
            load: LoadOp::Clear(clear),
            store: StoreOp::Store,
        },
    })
}

/// Take all pictures. `plants` holds the corners and indices of [`PLANTS`], and
/// `materials` the pictures of their leaves.
pub fn portray(
    device: &Device,
    queue: &Queue,
    shader: &ShaderModule,
    (layout, materials): (&BindGroupLayout, &BindGroup),
    (vertices, indices): (&Buffer, &Buffer),
    afar: &Afar,
) {
    let (width, height) = (afar.tones.width() * FINE, afar.tones.height() * FINE);
    let large = |label, format| {
        let texture = device.create_texture(&TextureDescriptor {
            label: Some(label),
            size: Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        texture.create_view(&Default::default())
    };
    let sheets = [large("sheet", TONES), large("sheet of shapes", TONES)];
    let depth = large("depth of a sheet", DEPTH);
    let targets = [TONES; 2].map(|format| {
        Some(ColorTargetState {
            format,
            blend: None,
            write_mask: ColorWrites::ALL,
        })
    });
    let taking = device.create_pipeline_layout(&PipelineLayoutDescriptor {
        label: Some("portray"),
        bind_group_layouts: &[None, None, Some(layout)],
        immediate_size: 0,
    });
    let corner = vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 7 => Unorm8x4, 8 => Float32x2, 9 => Uint8x4];
    let each = vertex_attr_array![2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32x4];
    let take = device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("portray"),
        layout: Some(&taking),
        vertex: VertexState {
            module: shader,
            entry_point: Some("vs_portray"),
            compilation_options: Default::default(),
            buffers: &[
                Some(VertexBufferLayout {
                    array_stride: size_of::<ModelVertex>() as u64,
                    step_mode: VertexStepMode::Vertex,
                    attributes: &corner,
                }),
                Some(VertexBufferLayout {
                    array_stride: size_of::<Shot>() as u64,
                    step_mode: VertexStepMode::Instance,
                    attributes: &each,
                }),
            ],
        },
        primitive: PrimitiveState::default(),
        depth_stencil: Some(DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(true),
            depth_compare: Some(CompareFunction::Less),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: MultisampleState::default(),
        fragment: Some(FragmentState {
            module: shader,
            entry_point: Some("fs_portray"),
            compilation_options: Default::default(),
            targets: &targets,
        }),
        multiview_mask: None,
        cache: None,
    });
    let small = device.create_shader_module(ShaderModuleDescriptor {
        label: Some("shrink"),
        source: ShaderSource::Wgsl(include_str!("shrink.wgsl").into()),
    });
    let map = |binding| BindGroupLayoutEntry {
        binding,
        visibility: ShaderStages::FRAGMENT,
        ty: BindingType::Texture {
            sample_type: TextureSampleType::Float { filterable: false },
            view_dimension: TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    };
    let pair = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
        label: Some("shrink"),
        entries: &[map(0), map(1)],
    });
    let shrinking = device.create_pipeline_layout(&PipelineLayoutDescriptor {
        label: Some("shrink"),
        bind_group_layouts: &[Some(&pair)],
        immediate_size: 0,
    });
    let shrink = |entry: &str, by: u32| {
        device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("shrink"),
            layout: Some(&shrinking),
            vertex: VertexState {
                module: &small,
                entry_point: Some("vs_all"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: PrimitiveState::default(),
            depth_stencil: None,
            multisample: MultisampleState::default(),
            fragment: Some(FragmentState {
                module: &small,
                entry_point: Some(entry),
                compilation_options: PipelineCompilationOptions {
                    constants: &[("BY", f64::from(by))],
                    ..Default::default()
                },
                targets: &targets,
            }),
            multiview_mask: None,
            cache: None,
        })
    };
    let (first, half) = (shrink("fs_first", FINE), shrink("fs_shrink", 2));
    // Where there is no plant, its shape is flat and in the middle.
    let flat = Color {
        r: 0.5,
        g: 0.5,
        b: 0.5,
        a: 0.0,
    };
    let pages = [&afar.tones, &afar.shape].map(|texture| {
        move |layer: u32, level: u32| {
            texture.create_view(&TextureViewDescriptor {
                dimension: Some(TextureViewDimension::D2),
                base_array_layer: layer,
                array_layer_count: Some(1),
                base_mip_level: level,
                mip_level_count: Some(1),
                ..Default::default()
            })
        }
    });
    let all = layers();
    for (i, (plant, bare)) in all.into_iter().enumerate() {
        let shape = PLANTS.shape(plant);
        if shape.levels[0].is_empty() {
            continue;
        }
        let mut encoder = device.create_command_encoder(&Default::default());
        let shots = shots(&Card::of(shape, 0), bare);
        let instances = device.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("shots"),
            contents: bytemuck::cast_slice(&shots),
            usage: BufferUsages::VERTEX,
        });
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("portray"),
                color_attachments: &[
                    attach(&sheets[0], Color::TRANSPARENT),
                    attach(&sheets[1], flat),
                ],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: &depth,
                    depth_ops: Some(Operations {
                        load: LoadOp::Clear(1.0),
                        store: StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_pipeline(&take);
            pass.set_bind_group(2, materials, &[]);
            pass.set_vertex_buffer(0, vertices.slice(..));
            pass.set_vertex_buffer(1, instances.slice(..));
            pass.set_index_buffer(indices.slice(..), IndexFormat::Uint16);
            pass.draw_indexed(shape.levels[0].clone(), shape.base, 0..shots.len() as u32);
        }
        for level in 0..LEVELS {
            let from = match level {
                0 => sheets.clone(),
                _ => [pages[0](i as u32, level - 1), pages[1](i as u32, level - 1)],
            };
            let to = [pages[0](i as u32, level), pages[1](i as u32, level)];
            let group = device.create_bind_group(&BindGroupDescriptor {
                label: Some("shrink"),
                layout: &pair,
                entries: &[0, 1].map(|k: u32| BindGroupEntry {
                    binding: k,
                    resource: BindingResource::TextureView(&from[k as usize]),
                }),
            });
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("shrink"),
                color_attachments: &[attach(&to[0], Color::TRANSPARENT), attach(&to[1], flat)],
                ..Default::default()
            });
            pass.set_pipeline(if level == 0 { &first } else { &half });
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
        queue.submit([encoder.finish()]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tree_has_pictures_with_and_without_leaves() {
        let all = layers();
        for plant in Plant::ALL {
            let own = layer(plant);
            assert_eq!(own.is_some(), portrayed(plant));
            if let Some(own) = own {
                assert_eq!(all[own as usize], (plant, false));
            }
            let sheds = plant.is_tree() && plant.autumn() > 0;
            assert_eq!(all.contains(&(plant, true)), sheds, "{plant:?}");
        }
        let shader = include_str!("afar.wgsl");
        assert!(shader.contains(&format!("const SIDES: u32 = {SIDES}u;")));
        assert!(shader.contains(&format!("const RISES: u32 = {RISES}u;")));
        assert!(shader.contains(&format!("const RISE: f32 = {RISE:.5};")));
        let shrink = include_str!("shrink.wgsl");
        assert!(shrink.contains(&format!("override SIDES: f32 = {SIDES}.;")));
        assert!(shrink.contains(&format!("override RISES: f32 = {RISES}.;")));
    }

    #[test]
    fn a_picture_holds_the_whole_plant() {
        for (plant, bare) in layers() {
            let shape = PLANTS.shape(plant);
            let shots = shots(&Card::of(shape, 0), bare);
            for i in shape.levels[0].clone().step_by(7) {
                let v = usize::from(PLANTS.indices[i as usize]) + shape.base as usize;
                let [x, y, z] = PLANTS.vertices[v].position;
                let p = [x * shape.radius, (y - 0.5) * shape.height, z * shape.radius];
                for (k, shot) in shots.iter().enumerate() {
                    let at = |v: [f32; 4]| dot(p, [v[0], v[1], v[2]]) + v[3];
                    let (col, row) = (k as u32 % SIDES, k as u32 / SIDES);
                    // Within its own part of the sheet.
                    let u = (at(shot.right) + 1.0) * 0.5 * SIDES as f32 - col as f32;
                    let v = (1.0 - at(shot.up)) * 0.5 * RISES as f32 - row as f32;
                    assert!((0.01..0.99).contains(&u), "{plant:?} {k} {u}");
                    assert!((0.01..0.99).contains(&v), "{plant:?} {k} {v}");
                    assert!(at(shot.toward).abs() <= 1.001);
                }
            }
        }
    }
}
