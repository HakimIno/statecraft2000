//! Two filtered arrays shared by every building model, and the clips on the
//! video walls.
use super::screens::Screens;
use crate::material_maps::{LEVELS, MATERIALS, SIDE};
use wgpu::{
    util::{DeviceExt, TextureDataOrder},
    *,
};

const COLOR: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/color.bin"));
const DETAIL: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/surface.bin"));
pub const BYTES: u64 = (COLOR.len() + DETAIL.len()) as u64;

pub fn upload(device: &Device, queue: &Queue, screens: &Screens) -> (BindGroupLayout, BindGroup) {
    let array = |label, format, bytes: &[u8]| {
        device
            .create_texture_with_data(
                queue,
                &TextureDescriptor {
                    label: Some(label),
                    size: Extent3d {
                        width: SIDE,
                        height: SIDE,
                        depth_or_array_layers: MATERIALS.len() as u32,
                    },
                    mip_level_count: LEVELS,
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
    let colors = array(
        "building albedo and AO",
        TextureFormat::Rgba8UnormSrgb,
        COLOR,
    );
    let surfaces = array(
        "building normals, roughness and tint mask",
        TextureFormat::Rgba8Unorm,
        DETAIL,
    );
    let sampler = device.create_sampler(&SamplerDescriptor {
        address_mode_u: AddressMode::Repeat,
        address_mode_v: AddressMode::Repeat,
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        mipmap_filter: MipmapFilterMode::Linear,
        // Streets are seen at a slant, where plain mipmaps blur the courses.
        anisotropy_clamp: 8,
        ..Default::default()
    });
    let [wide, tall] = screens.views();
    let binding = |binding, ty| BindGroupLayoutEntry {
        binding,
        visibility: ShaderStages::FRAGMENT,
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
        ],
    });
    (layout, group)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn complete_mip_chain_for_each_material() {
        let texels: u32 = (0..LEVELS).map(|i| (SIDE >> i).pow(2)).sum();
        for data in [COLOR, DETAIL] {
            assert_eq!(data.len(), texels as usize * 4 * MATERIALS.len());
        }
    }
}
