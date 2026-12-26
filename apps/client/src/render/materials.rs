//! Two filtered dual-resolution arrays (512 px and 1024 px) shared by every
//! building, road and plant model, the layers of the land and the clips on video
//! walls.
use super::{Quality, afar, ground, screens::Screens};
use crate::material_maps::{
    HI_COUNT, HI_FLAGS, HI_LEVELS, HI_SIDE, LO_COUNT, LO_LEVELS, LO_SIDE, MATERIALS, side_of,
};
use std::io::Cursor;
use wgpu::{
    util::{DeviceExt, TextureDataOrder},
    *,
};

include!(concat!(env!("OUT_DIR"), "/textures.rs"));

const fn mip_bytes(side: u32, levels: u32, count: usize) -> u64 {
    let mut texels = 0u64;
    let mut i = 0;
    while i < levels {
        let s = (side >> i) as u64;
        texels += s * s;
        i += 1;
    }
    texels * 4 * count as u64
}

const LAND_LEVELS: u32 = ground::SIDE.ilog2() + 1;

/// The boards of shops, a sheet for each country in the order of `Country`, and then
/// the posters. `tools/signs` paints them.
const SIGNS: [&[u8]; 8] = [
    include_bytes!("../../../../assets/runtime/signs/china.png"),
    include_bytes!("../../../../assets/runtime/signs/japan.png"),
    include_bytes!("../../../../assets/runtime/signs/korea.png"),
    include_bytes!("../../../../assets/runtime/signs/singapore.png"),
    include_bytes!("../../../../assets/runtime/signs/china_posters.png"),
    include_bytes!("../../../../assets/runtime/signs/japan_posters.png"),
    include_bytes!("../../../../assets/runtime/signs/korea_posters.png"),
    include_bytes!("../../../../assets/runtime/signs/singapore_posters.png"),
];
/// How wide a sheet is, and twice as high as it is.
const SIGNS_WIDE: u32 = 2048;
/// Smaller ones would mix one board with the next.
const SIGN_LEVELS: u32 = 5;

/// Total GPU memory of the 512 px and 1024 px colour + surface mip arrays, of the
/// land and of the signs.
pub const BYTES: u64 = 2
    * (mip_bytes(LO_SIDE, LO_LEVELS, LO_COUNT)
        + mip_bytes(HI_SIDE, HI_LEVELS, HI_COUNT)
        + mip_bytes(ground::SIDE, LAND_LEVELS, ground::COUNT))
    + mip_bytes(SIGNS_WIDE, SIGN_LEVELS, SIGNS.len()) / 2;

fn decode_png(bytes: &[u8], [wide, high]: [u32; 2]) -> Vec<[u8; 4]> {
    let mut reader = png::Decoder::new(Cursor::new(bytes))
        .read_info()
        .expect("embedded material PNG header");
    let mut buf = vec![0u8; reader.output_buffer_size().expect("PNG buffer size")];
    let info = reader.next_frame(&mut buf).expect("embedded material PNG");
    debug_assert_eq!(
        (info.width, info.height, info.color_type, info.bit_depth),
        (wide, high, png::ColorType::Rgba, png::BitDepth::Eight)
    );
    buf.as_chunks::<4>().0.to_vec()
}

// Filter colour approximately in linear light (gamma 2), other channels linearly.
fn half(data: &[[u8; 4]], side: usize, color: bool) -> Vec<[u8; 4]> {
    let mut out = Vec::with_capacity(side * side / 4);
    for rows in data.chunks_exact(2 * side) {
        for x in (0..side).step_by(2) {
            let [a, b, c, d] = [x, x + 1, x + side, x + side + 1].map(|i| rows[i]);
            out.push(std::array::from_fn(|j| {
                let [a, b, c, d] = [a[j], b[j], c[j], d[j]].map(u32::from);
                if color && j < 3 {
                    (((a * a + b * b + c * c + d * d) as f32 * 0.25).sqrt() + 0.5) as u8
                } else {
                    ((a + b + c + d + 2) / 4) as u8
                }
            }));
        }
    }
    out
}

fn build_chain(mut data: Vec<[u8; 4]>, mut side: usize, levels: u32, color: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(side * side * 4 * 4 / 3 + 64);
    for level in 0..levels {
        out.extend_from_slice(data.as_flattened());
        if level + 1 < levels {
            data = half(&data, side, color);
            side /= 2;
        }
    }
    out
}

/// Decode all embedded material PNGs and generate complete mip chains in parallel.
fn decode_all() -> ([Vec<u8>; 2], [Vec<u8>; 2]) {
    let hands = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(MATERIALS.len());
    let share = MATERIALS.len().div_ceil(hands);
    type DecodedLayer = (bool, Vec<u8>, Vec<u8>);
    let parts: Vec<Vec<DecodedLayer>> = std::thread::scope(|scope| {
        let jobs: Vec<_> = (0..MATERIALS.len())
            .collect::<Vec<_>>()
            .chunks(share)
            .map(|slice| {
                let indices = slice.to_vec();
                scope.spawn(move || {
                    indices
                        .into_iter()
                        .map(|i| {
                            let hi = HI_FLAGS[i];
                            let side = side_of(i);
                            let levels = if hi { HI_LEVELS } else { LO_LEVELS };
                            let (c_png, s_png) = TEXTURES[i];
                            let c = build_chain(
                                decode_png(c_png, [side; 2]),
                                side as usize,
                                levels,
                                true,
                            );
                            let s = build_chain(
                                decode_png(s_png, [side; 2]),
                                side as usize,
                                levels,
                                false,
                            );
                            (hi, c, s)
                        })
                        .collect()
                })
            })
            .collect();
        jobs.into_iter()
            .map(|j| j.join().expect("decode"))
            .collect()
    });
    let mut lo_color = Vec::with_capacity(mip_bytes(LO_SIDE, LO_LEVELS, LO_COUNT) as usize);
    let mut lo_surface = Vec::with_capacity(mip_bytes(LO_SIDE, LO_LEVELS, LO_COUNT) as usize);
    let mut hi_color = Vec::with_capacity(mip_bytes(HI_SIDE, HI_LEVELS, HI_COUNT) as usize);
    let mut hi_surface = Vec::with_capacity(mip_bytes(HI_SIDE, HI_LEVELS, HI_COUNT) as usize);
    for (hi, c, s) in parts.into_iter().flatten() {
        if hi {
            hi_color.extend_from_slice(&c);
            hi_surface.extend_from_slice(&s);
        } else {
            lo_color.extend_from_slice(&c);
            lo_surface.extend_from_slice(&s);
        }
    }
    ([lo_color, lo_surface], [hi_color, hi_surface])
}

/// The colours of all layers of the land, then their surfaces, with their mips.
fn decode_land() -> [Vec<u8>; 2] {
    let layers: Vec<[Vec<u8>; 2]> = std::thread::scope(|scope| {
        let chain = |bytes, color| {
            let pixels = decode_png(bytes, [ground::SIDE; 2]);
            build_chain(pixels, ground::SIDE as usize, LAND_LEVELS, color)
        };
        let jobs = ground::LAYERS.map(|[color, surface]| {
            scope.spawn(move || [chain(color, true), chain(surface, false)])
        });
        jobs.map(|j| j.join().expect("decode")).into()
    });
    [0, 1].map(|k| layers.iter().flat_map(|l| &l[k]).copied().collect())
}

fn decode_signs() -> Vec<u8> {
    let sheets = SIGNS.map(|bytes| {
        let pixels = decode_png(bytes, [SIGNS_WIDE, SIGNS_WIDE / 2]);
        build_chain(pixels, SIGNS_WIDE as usize, SIGN_LEVELS, true)
    });
    sheets.concat()
}

/// Pictures of plants for the distance, which [`afar`] takes with the rest of these.
pub struct Afar {
    /// The tones of all layers, then their shapes.
    pub pictures: Texture,
    pub cards: Buffer,
}

pub struct Materials {
    pub layout: BindGroupLayout,
    pub group: BindGroup,
    pub afar: Afar,
}

pub fn upload(
    device: &Device,
    queue: &Queue,
    screens: &Screens,
    waves: &TextureView,
    quality: Quality,
) -> Materials {
    let (([lo_color, lo_surface], [hi_color, hi_surface]), [land_color, land_surface], signs) =
        std::thread::scope(|scope| {
            let land = scope.spawn(decode_land);
            let signs = scope.spawn(decode_signs);
            let all = decode_all();
            (
                all,
                land.join().expect("decode"),
                signs.join().expect("decode"),
            )
        });
    let sheets = |label, format, [width, height]: [u32; 2], levels, count, bytes: &[u8]| {
        device
            .create_texture_with_data(
                queue,
                &TextureDescriptor {
                    label: Some(label),
                    size: Extent3d {
                        width,
                        height,
                        depth_or_array_layers: count as u32,
                    },
                    mip_level_count: levels,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format,
                    usage: TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                },
                TextureDataOrder::LayerMajor,
                bytes,
            )
            .create_view(&Default::default())
    };
    let array = |label, format, side, levels, count, bytes: &[u8]| {
        sheets(label, format, [side; 2], levels, count, bytes)
    };
    let signs = sheets(
        "signs of shops",
        TextureFormat::Rgba8UnormSrgb,
        [SIGNS_WIDE, SIGNS_WIDE / 2],
        SIGN_LEVELS,
        SIGNS.len(),
        &signs,
    );
    let colors = array(
        "building albedo and AO (512)",
        TextureFormat::Rgba8UnormSrgb,
        LO_SIDE,
        LO_LEVELS,
        LO_COUNT,
        &lo_color,
    );
    let surfaces = array(
        "building normals, roughness and tint mask (512)",
        TextureFormat::Rgba8Unorm,
        LO_SIDE,
        LO_LEVELS,
        LO_COUNT,
        &lo_surface,
    );
    let colors_hi = array(
        "building albedo and AO (1024)",
        TextureFormat::Rgba8UnormSrgb,
        HI_SIDE,
        HI_LEVELS,
        HI_COUNT,
        &hi_color,
    );
    let surfaces_hi = array(
        "building normals, roughness and tint mask (1024)",
        TextureFormat::Rgba8Unorm,
        HI_SIDE,
        HI_LEVELS,
        HI_COUNT,
        &hi_surface,
    );
    let [land_colors, land_surfaces] = [
        ("land", TextureFormat::Rgba8UnormSrgb, &land_color),
        (
            "relief of the land",
            TextureFormat::Rgba8Unorm,
            &land_surface,
        ),
    ]
    .map(|(label, format, bytes)| {
        array(
            label,
            format,
            ground::SIDE,
            LAND_LEVELS,
            ground::COUNT,
            bytes,
        )
    });
    let sampler = device.create_sampler(&SamplerDescriptor {
        address_mode_u: AddressMode::Repeat,
        address_mode_v: AddressMode::Repeat,
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        mipmap_filter: MipmapFilterMode::Linear,
        // Streets and roofs are seen at a slant, where plain mipmaps blur courses.
        anisotropy_clamp: 8,
        ..Default::default()
    });
    let [wide, tall] = screens.views();
    let afar = afar::hold(device, quality);
    let distant = afar.pictures.create_view(&Default::default());
    let binding = |binding, ty| BindGroupLayoutEntry {
        binding,
        // Rock stands out as far as its picture says.
        visibility: ShaderStages::VERTEX_FRAGMENT,
        ty,
        count: None,
    };
    let map = BindingType::Texture {
        sample_type: TextureSampleType::Float { filterable: true },
        view_dimension: TextureViewDimension::D2Array,
        multisampled: false,
    };
    let layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
        label: Some("building materials"),
        entries: &[
            binding(0, map),
            binding(1, map),
            binding(2, BindingType::Sampler(SamplerBindingType::Filtering)),
            binding(3, map),
            binding(4, map),
            binding(5, map),
            binding(6, map),
            binding(7, map),
            binding(8, map),
            binding(9, map),
            binding(10, map),
            binding(11, map),
            binding(
                12,
                BindingType::Buffer {
                    ty: BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
            ),
        ],
    });
    let group = device.create_bind_group(&BindGroupDescriptor {
        label: Some("building materials"),
        layout: &layout,
        entries: &[
            BindGroupEntry {
                binding: 0,
                resource: BindingResource::TextureView(&colors),
            },
            BindGroupEntry {
                binding: 1,
                resource: BindingResource::TextureView(&surfaces),
            },
            BindGroupEntry {
                binding: 2,
                resource: BindingResource::Sampler(&sampler),
            },
            BindGroupEntry {
                binding: 3,
                resource: BindingResource::TextureView(&wide),
            },
            BindGroupEntry {
                binding: 4,
                resource: BindingResource::TextureView(&tall),
            },
            BindGroupEntry {
                binding: 5,
                resource: BindingResource::TextureView(&colors_hi),
            },
            BindGroupEntry {
                binding: 6,
                resource: BindingResource::TextureView(&surfaces_hi),
            },
            BindGroupEntry {
                binding: 7,
                resource: BindingResource::TextureView(&land_colors),
            },
            BindGroupEntry {
                binding: 8,
                resource: BindingResource::TextureView(&land_surfaces),
            },
            BindGroupEntry {
                binding: 9,
                resource: BindingResource::TextureView(&signs),
            },
            BindGroupEntry {
                binding: 10,
                resource: BindingResource::TextureView(&distant),
            },
            BindGroupEntry {
                binding: 11,
                resource: BindingResource::TextureView(waves),
            },
            BindGroupEntry {
                binding: 12,
                resource: afar.cards.as_entire_binding(),
            },
        ],
    });
    Materials {
        layout,
        group,
        afar,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::material_maps::{HI_BIT, SLOTS};

    #[test]
    fn complete_mip_chain_for_each_material_and_shader_slots_match() {
        let ([lo_c, lo_s], [hi_c, hi_s]) = decode_all();
        assert_eq!(lo_c.len() as u64, mip_bytes(LO_SIDE, LO_LEVELS, LO_COUNT));
        assert_eq!(lo_s.len() as u64, mip_bytes(LO_SIDE, LO_LEVELS, LO_COUNT));
        assert_eq!(hi_c.len() as u64, mip_bytes(HI_SIDE, HI_LEVELS, HI_COUNT));
        assert_eq!(hi_s.len() as u64, mip_bytes(HI_SIDE, HI_LEVELS, HI_COUNT));
        // Verify WGSL MATERIAL_SLOT matches `material_maps::SLOTS` exactly.
        let wgsl = include_str!("../boxes.wgsl");
        let start = wgsl
            .find("const MATERIAL_SLOT")
            .expect("MATERIAL_SLOT in boxes.wgsl");
        let body = &wgsl[start..];
        let body = &body[body.find('(').unwrap() + 1..body.find(");").unwrap()];
        let parsed: Vec<u8> = body
            .split(',')
            .filter_map(|s| s.trim().strip_suffix('u')?.parse().ok())
            .collect();
        assert_eq!(parsed, SLOTS);
        // The shader knows two of them by number.
        let number = |name: &str| {
            let rest = wgsl.split(&format!("const {name}: u32 = ")).nth(1).unwrap();
            rest.split("u;").next().unwrap().parse::<usize>().unwrap()
        };
        assert_eq!(MATERIALS[number("TWIGS")], "twigs");
        assert_eq!(number("LAST_MATERIAL"), MATERIALS.len() - 1);
        // Every plant atlas sits in the 512 px array.
        for name in [
            "sprigs", "boughs", "strands", "blooms", "beds", "twigs", "wild",
        ] {
            let idx = MATERIALS.iter().position(|&m| m == name).unwrap();
            assert_eq!(SLOTS[idx] & HI_BIT, 0, "{name} must stay in LO array");
        }
    }
}
