//! The sun's view of the city: a few square depth maps, one layer each, from the
//! ground close to the eye to the far end of the town. Shearing the overhead
//! projection by the sun's slope keeps the texel grid parallel to the parcels,
//! and whatever shades a point always lies in the same square as the point.
use crate::camera::{Camera, Vec3};
use bytemuck::{Pod, Zeroable};

/// Matches `globals.wgsl`.
pub const CASCADES: usize = 3;
/// Beyond this zoom shadows are finer than a pixel and are not drawn.
pub const MAX_HALF_HEIGHT: f32 = 900.0;
/// Nothing in shadow lies lower or higher than this around the focus, in metres.
const SLAB: (f32, f32) = (-60.0, 130.0);

/// One square of the sun's view, as the shaders read it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Cascade {
    /// The ground point at height zero that the middle maps to.
    pub middle: [f32; 2],
    /// Half a side in metres. Zero stands for no shadows.
    pub radius: f32,
    /// Metres per texel.
    pub texel: f32,
}

/// Where a point lies on the ground plane when height moves it along the way
/// from the sun, which stands `toward` there.
fn slid(p: Vec3, toward: Vec3) -> [f32; 2] {
    [0, 2].map(|a| p[a] - p[1] * toward[a] / toward[1])
}

/// The corners of the view between two distances ahead of the eye, cut off
/// above and below the city. Every corner of what remains lies on an edge.
fn corners(camera: &Camera, near: f32, far: f32) -> Vec<Vec3> {
    let v = camera.shader_view();
    let point = |x: f32, y: f32, d: f32| {
        [0, 1, 2]
            .map(|a| v.eye[a] + d * (v.forward[a] + v.right[a] * (x - v.centre_ndc) + v.up[a] * y))
    };
    const SIDES: [(f32, f32); 4] = [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)];
    let (low, high) = (camera.focus()[1] + SLAB.0, camera.focus()[1] + SLAB.1);
    let mut out = Vec::new();
    let mut edge = |a: Vec3, b: Vec3| {
        let rise = b[1] - a[1];
        let (mut from, mut to) = (0.0_f32, 1.0_f32);
        if rise.abs() < 1e-6 {
            if a[1] < low || a[1] > high {
                return;
            }
        } else {
            let (s, t) = ((low - a[1]) / rise, (high - a[1]) / rise);
            from = from.max(s.min(t));
            to = to.min(s.max(t));
        }
        if from <= to {
            for t in [from, to] {
                out.push([0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t));
            }
        }
    };
    for (i, &(x, y)) in SIDES.iter().enumerate() {
        let (u, w) = SIDES[(i + 1) % 4];
        edge(point(x, y, near), point(x, y, far));
        edge(point(x, y, near), point(u, w, near));
        edge(point(x, y, far), point(u, w, far));
    }
    out
}

/// Squares for what the camera sees, the finest first, with the sun `toward`
/// this way.
pub fn fit(camera: &Camera, size: u32, toward: Vec3) -> [Cascade; CASCADES] {
    let mut out = [Cascade::default(); CASCADES];
    if camera.half_height() >= MAX_HALF_HEIGHT {
        return out;
    }
    let distance = camera.distance();
    let all = corners(camera, 0.5, (6.0 * distance).clamp(500.0, 9000.0));
    let v = camera.shader_view();
    let ahead = |p: &Vec3| {
        [0, 1, 2]
            .map(|a| (p[a] - v.eye[a]) * v.forward[a])
            .iter()
            .sum::<f32>()
    };
    let near = all.iter().map(ahead).fold(f32::INFINITY, f32::min);
    let far = all.iter().map(ahead).fold(0.0, f32::max);
    if near >= far {
        return out;
    }
    // Even steps in scale from just before the focus on. All that is closer
    // belongs to the first square.
    let start = (0.45 * distance).clamp(near, far);
    for (i, c) in out.iter_mut().enumerate() {
        let step = |i: usize| match i {
            0 => near,
            _ => start * (far / start).powf(i as f32 / CASCADES as f32),
        };
        let points = corners(camera, step(i), step(i + 1));
        let mut low = [f32::INFINITY; 2];
        let mut high = [f32::NEG_INFINITY; 2];
        for p in points.into_iter().map(|p| slid(p, toward)) {
            for a in 0..2 {
                low[a] = low[a].min(p[a]);
                high[a] = high[a].max(p[a]);
            }
        }
        let half = (high[0] - low[0]).max(high[1] - low[1]) * 0.5;
        if !half.is_finite() {
            continue;
        }
        // Sizes come in steps, and the middle moves by whole texels, so a still
        // edge stays still while the view glides.
        let radius = 2.0_f32.powf(((half * 1.03).max(4.0).log2() * 6.0).ceil() / 6.0);
        let texel = 2.0 * radius / size as f32;
        *c = Cascade {
            middle: [0, 1].map(|a| ((low[a] + high[a]) * 0.5 / texel).round() * texel),
            radius,
            texel,
        };
    }
    out
}

/// The maps and what the passes that fill them need.
pub struct Shadows {
    pub size: u32,
    /// All layers, for reading.
    pub view: wgpu::TextureView,
    pub sampler: wgpu::Sampler,
    pub layers: [wgpu::TextureView; CASCADES],
    /// What a caster pipeline reads: the square being filled.
    pub caster_layout: wgpu::BindGroupLayout,
    squares: [(wgpu::Buffer, wgpu::BindGroup); CASCADES],
}

impl Shadows {
    pub fn new(device: &wgpu::Device, size: u32) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("sun depth"),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: CASCADES as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sun visibility"),
            compare: Some(wgpu::CompareFunction::LessEqual),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let caster_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sun square"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let squares = std::array::from_fn(|_| {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("sun square"),
                size: size_of::<Cascade>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("sun square"),
                layout: &caster_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 3,
                    resource: buffer.as_entire_binding(),
                }],
            });
            (buffer, group)
        });
        let layer = |i: usize| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_array_layer: i as u32,
                array_layer_count: Some(1),
                ..Default::default()
            })
        };
        Self {
            size,
            view: texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            }),
            sampler,
            layers: std::array::from_fn(layer),
            caster_layout,
            squares,
        }
    }

    pub fn write(&self, queue: &wgpu::Queue, cascades: &[Cascade; CASCADES]) {
        for ((buffer, _), c) in self.squares.iter().zip(cascades) {
            queue.write_buffer(buffer, 0, bytemuck::bytes_of(c));
        }
    }

    pub fn square(&self, i: usize) -> &wgpu::BindGroup {
        &self.squares[i].1
    }

    pub fn bytes(&self) -> u64 {
        u64::from(self.size) * u64::from(self.size) * 4 * CASCADES as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::SUN;

    /// Late in the morning, and low in the west.
    const SUNS: [Vec3; 2] = [SUN, [-0.94, 0.20, 0.28]];

    fn town(half_height: f32) -> Camera {
        Camera::new(
            crate::terrain::point(1300.0, 1500.0),
            half_height,
            1600,
            900,
        )
    }

    #[test]
    fn squares_cover_the_ground_in_view_and_grow_with_distance() {
        let views = [10.0, 28.0, 110.0, 400.0, 800.0];
        for (half_height, sun) in views.into_iter().flat_map(|v| SUNS.map(|sun| (v, sun))) {
            let camera = town(half_height);
            let fitted = fit(&camera, 2048, sun);
            assert!(fitted.iter().all(|c| c.radius > 0.0), "{half_height}");
            assert!(fitted.is_sorted_by(|a, b| a.radius <= b.radius));
            for (px, py) in [(0., 899.), (1599., 899.), (800., 450.), (800., 700.)] {
                let p = camera.ground_point(px, py).unwrap();
                let at = slid(p, sun);
                let inside = |c: &Cascade| (0..2).all(|a| (at[a] - c.middle[a]).abs() <= c.radius);
                assert!(fitted.iter().any(inside), "{half_height} at {px},{py}");
            }
        }
        assert_eq!(
            fit(&town(1000.0), 2048, SUN),
            [Cascade::default(); CASCADES]
        );
    }

    #[test]
    fn a_small_pan_moves_squares_by_whole_texels() {
        let mut camera = town(60.0);
        let before = fit(&camera, 2048, SUN);
        camera.look_at(crate::terrain::point(1301.3, 1500.9));
        camera.settle();
        for (a, b) in before.iter().zip(fit(&camera, 2048, SUN)) {
            if a.radius == b.radius {
                for k in 0..2 {
                    let steps = (a.middle[k] - b.middle[k]) / a.texel;
                    assert!((steps - steps.round()).abs() < 0.02, "{steps}");
                }
            }
        }
    }
}
