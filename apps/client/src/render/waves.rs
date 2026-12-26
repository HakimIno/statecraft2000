//! The waves of the wind on open water, and the patterns of foam and of light on a
//! shallow bottom. The graphics card adds up thousands of waves for each frame, on
//! squares that repeat. `waves.wgsl` does the sums and `water.wgsl` reads them.
//! [ADR 0082](../../../../docs/adr/0082-a-sea-of-many-waves.md) tells why.
use super::{frame::LIGHT, timing::Timing};
use crate::traffic::{scramble, smooth};
use std::f32::consts::TAU;
use wgpu::{util::DeviceExt, *};

/// Texels along a side. A power of four, as `waves.wgsl` takes four steps.
const SIDE: u32 = 256;
const LEVELS: u32 = SIDE.ilog2() + 1;
/// Metres that the square of each layer covers. Matches both shaders.
const SPANS: [f32; 3] = [410.0, 61.0, 9.0];
/// The longest and the shortest wave of each layer, in metres.
const LENGTHS: [[f32; 2]; 3] = [[140.0, 8.0], [8.0, 1.2], [1.2, 0.17]];
/// How far each layer is turned, so that their squares never line up. Matches
/// `water.wgsl`.
const TURNS: [f32; 3] = [0.0, 0.63, -0.47];
/// After those of the waves comes the one with the patterns.
const LAYERS: u32 = SPANS.len() as u32 + 1;
/// Where the wind blows to. Matches `SEA_WIND` in `water.wgsl`.
const WIND: [f32; 2] = [0.83, 0.56];
/// Radians per metre of the waves that this wind has raised highest: 62 m long.
const PEAK: f32 = 0.101;

type Complex = [f32; 2];

/// Even numbers from 0 to 1, always the same ones.
struct Dice(u64);

impl Dice {
    fn even(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        (scramble(self.0) >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Two numbers that scatter around zero by one.
    fn normal(&mut self) -> [f32; 2] {
        let far = (-2.0 * self.even().max(1e-7).ln()).sqrt();
        let (s, c) = (TAU * self.even()).sin_cos();
        [far * c, far * s]
    }
}

fn turned([x, z]: [f32; 2], by: f32) -> [f32; 2] {
    let (s, c) = by.sin_cos();
    [x * c - z * s, x * s + z * c]
}

/// The square of the height that waves have around one place of the spectrum (JONSWAP,
/// Hasselmann 1973). `k` is in radians per metre, and `wind` a direction.
fn spectrum(k: [f32; 2], wind: [f32; 2]) -> f32 {
    let long = k[0].hypot(k[1]);
    let off = (long / PEAK).sqrt() - 1.0;
    let width = if off > 0.0 { 0.09 } else { 0.07 };
    let peak = 2.2_f32.powf((-off * off / (2.0 * width * width)).exp());
    let all = 0.0048 * long.powi(-3) * (-1.25 * (PEAK / long).powi(2)).exp() * peak;
    // Long waves run with the wind, and short ones every way but against it.
    let ahead = ((k[0] * wind[0] + k[1] * wind[1]) / long).clamp(-1.0, 1.0);
    let narrow = 1.6 + 6.5 * (PEAK / long).min(1.0).sqrt();
    let spread = (0.5 + 0.5 * ahead).powf(narrow);
    // The mean of the spread over a circle, from the sum of a few directions.
    let mean = (0..32)
        .map(|i| (0.5 + 0.5 * (TAU * i as f32 / 32.0).cos()).powf(narrow))
        .sum::<f32>()
        / 32.0;
    all * spread / (mean * TAU * long)
}

/// Each wave at the start, and the one that runs the other way, mirrored.
fn begin() -> Vec<[f32; 4]> {
    let side = SIDE as usize;
    let mut out = Vec::with_capacity(side * side * SPANS.len());
    let number = |n: usize| n as f32 - if n >= side / 2 { side as f32 } else { 0.0 };
    for (layer, span) in SPANS.into_iter().enumerate() {
        let mut dice = Dice(layer as u64 + 80);
        let step = TAU / span;
        let wind = turned(WIND, TURNS[layer]);
        let [longest, shortest] = LENGTHS[layer].map(|l| TAU / l);
        let waves: Vec<Complex> = (0..side * side)
            .map(|i| {
                let scatter = dice.normal();
                let k = [number(i % side) * step, number(i / side) * step];
                let long = k[0].hypot(k[1]);
                if !(longest..shortest).contains(&long) {
                    return [0.0; 2];
                }
                let high = (spectrum(k, wind) * step * step * 0.25).sqrt();
                scatter.map(|v| v * high)
            })
            .collect();
        out.extend((0..side * side).map(|i| {
            let (x, z) = ((side - i % side) % side, (side - i / side) % side);
            let [a, b] = waves[i];
            let [c, d] = waves[z * side + x];
            [a, b, c, -d]
        }));
    }
    out
}

/// How far a place is from the nearest and the next of some points that are scattered
/// over a square with `cells` of them along a side, and that repeats.
fn nearest(at: [f32; 2], cells: i32, own: u64) -> [f32; 2] {
    let place = at.map(|v| v * cells as f32);
    let cell = place.map(|v| v.floor() as i32);
    let mut out = [f32::MAX; 2];
    for z in cell[1] - 1..=cell[1] + 1 {
        for x in cell[0] - 1..=cell[0] + 1 {
            let [a, b] = [x, z].map(|v| v.rem_euclid(cells) as u64);
            let seed = scramble(own << 40 ^ a << 20 ^ b);
            let stray = [seed & 0xffff, seed >> 16 & 0xffff].map(|v| v as f32 / 65535.0);
            let far = (x as f32 + stray[0] - place[0]).hypot(z as f32 + stray[1] - place[1]);
            if far < out[0] {
                out = [far, out[0]];
            } else if far < out[1] {
                out[1] = far;
            }
        }
    }
    out
}

/// A few waves that fit a square, summed at a place: their height, and how they lean.
fn ripples(at: [f32; 2], own: u64, lengths: std::ops::Range<i32>) -> [f32; 3] {
    let mut dice = Dice(own);
    let mut out = [0.0; 3];
    for _ in 0..14 {
        let turn = TAU * dice.even();
        let many = lengths.start as f32 + (lengths.end - lengths.start) as f32 * dice.even();
        let [a, b] = [turn.cos(), turn.sin()].map(|v| (v * many).round());
        let (s, c) = (TAU * (a * at[0] + b * at[1] + dice.even())).sin_cos();
        let high = 1.0 / a.hypot(b).max(1.0);
        out = [
            out[0] + s * high,
            out[1] + a * c * high,
            out[2] + b * c * high,
        ];
    }
    out
}

/// Give every texel its rank, from 0 to 1: as much foam as is asked for then closes
/// exactly that share of the pattern.
fn ranked(values: &[f32]) -> Vec<f32> {
    let mut order: Vec<usize> = (0..values.len()).collect();
    order.sort_by(|a, b| values[*a].total_cmp(&values[*b]));
    let mut out = vec![0.0; values.len()];
    for (rank, i) in order.into_iter().enumerate() {
        out[i] = rank as f32 / (values.len() - 1) as f32;
    }
    out
}

/// Nets of foam, coarse and fine, then the light that waves gather on the bottom.
fn patterns() -> Vec<[f32; 4]> {
    let side = SIDE as usize;
    let place = |i: usize| [i % side, i / side].map(|v| (v as f32 + 0.5) / side as f32);
    let net = |own: u64, cells: i32| {
        let texel = |i: usize| {
            let at = place(i);
            // Bent, or the holes would have straight sides.
            let [_, a, b] = ripples(at, own + 7, 2..6);
            let at = [at[0] + 0.0075 * a, at[1] + 0.0075 * b].map(|v| v.rem_euclid(1.0));
            let rims = [(cells, 1.0), (cells * 2 + 1, 0.55), (cells * 5, 0.30)];
            let sum = rims.into_iter().map(|(cells, share)| {
                let [near, next] = nearest(at, cells, own + cells as u64);
                share * (1.0 - smooth((next - near) * 1.5))
            });
            // Thick here and thin there.
            sum.sum::<f32>() + 0.28 * ripples(at, own + 31, 1..4)[0]
        };
        ranked(&(0..side * side).map(texel).collect::<Vec<_>>())
    };
    let (coarse, fine) = (net(3, 7), net(11, 12));
    // Rays that waves bend, by where they land.
    let fan = 3;
    let mut light = vec![0.0_f32; side * side];
    for i in 0..(side * fan) * (side * fan) {
        let at = [i % (side * fan), i / (side * fan)].map(|v| v as f32 / (side * fan) as f32);
        let [_, a, b] = ripples(at, 5, 3..9);
        let end = [at[0] + 0.0125 * a, at[1] + 0.0125 * b].map(|v| v.rem_euclid(1.0) * side as f32);
        let low = end.map(|v| v.floor());
        for (x, z) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let share = |k: usize, up: usize| {
                let f = end[k] - low[k];
                if up == 1 { f } else { 1.0 - f }
            };
            let texel = (low[1] as usize + z) % side * side + (low[0] as usize + x) % side;
            light[texel] += share(0, x) * share(1, z) / (fan * fan) as f32;
        }
    }
    (0..side * side)
        .map(|i| [coarse[i], fine[i], light[i].min(9.0), 0.0])
        .collect()
}

/// A positive or negative number as the card keeps it in two bytes.
fn half(v: f32) -> u16 {
    let bits = v.to_bits();
    let sign = (bits >> 16 & 0x8000) as u16;
    let power = (bits >> 23 & 0xff) as i32 - 112;
    if power <= 0 {
        return sign;
    }
    sign | (power as u16) << 10 | (bits >> 13 & 0x3ff) as u16
}

fn held(binding: u32, buffer: &Buffer) -> BindGroupEntry<'_> {
    BindGroupEntry {
        binding,
        resource: buffer.as_entire_binding(),
    }
}

fn seen(binding: u32, view: &TextureView) -> BindGroupEntry<'_> {
    BindGroupEntry {
        binding,
        resource: BindingResource::TextureView(view),
    }
}

pub struct Waves {
    /// What every pipeline that draws water reads.
    pub view: TextureView,
    now: Buffer,
    rows: (ComputePipeline, BindGroup),
    columns: (ComputePipeline, BindGroup),
    halve: ComputePipeline,
    /// From each picture to the next smaller one.
    halves: Vec<BindGroup>,
    /// Whether the smaller pictures of the patterns are there.
    ready: bool,
}

impl Waves {
    pub fn new(device: &Device, queue: &Queue) -> Self {
        let texture = device.create_texture(&TextureDescriptor {
            label: Some("waves"),
            size: Extent3d {
                width: SIDE,
                height: SIDE,
                depth_or_array_layers: LAYERS,
            },
            mip_level_count: LEVELS,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: LIGHT,
            usage: TextureUsages::TEXTURE_BINDING
                | TextureUsages::STORAGE_BINDING
                | TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let texels: Vec<[u16; 4]> = patterns().into_iter().map(|t| t.map(half)).collect();
        queue.write_texture(
            TexelCopyTextureInfo {
                origin: Origin3d {
                    z: LAYERS - 1,
                    ..Default::default()
                },
                ..texture.as_image_copy()
            },
            bytemuck::cast_slice(&texels),
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(SIDE * 8),
                rows_per_image: None,
            },
            Extent3d {
                width: SIDE,
                height: SIDE,
                depth_or_array_layers: 1,
            },
        );
        let begun = device.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("waves at the start"),
            contents: bytemuck::cast_slice(&begin()),
            usage: BufferUsages::STORAGE,
        });
        let summed = device.create_buffer(&BufferDescriptor {
            label: Some("waves half summed"),
            size: begun.size(),
            usage: BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        let now = device.create_buffer(&BufferDescriptor {
            label: Some("seconds of waves"),
            size: 16,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let module = device.create_shader_module(include_wgsl!("waves.wgsl"));
        let work = |entry_point| {
            device.create_compute_pipeline(&ComputePipelineDescriptor {
                label: Some(entry_point),
                layout: None,
                module: &module,
                entry_point: Some(entry_point),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let picture = |level| {
            texture.create_view(&TextureViewDescriptor {
                dimension: Some(TextureViewDimension::D2Array),
                base_mip_level: level,
                mip_level_count: Some(1),
                ..Default::default()
            })
        };
        let group = |pipeline: &ComputePipeline, entries: &[BindGroupEntry<'_>]| {
            device.create_bind_group(&BindGroupDescriptor {
                label: Some("waves"),
                layout: &pipeline.get_bind_group_layout(0),
                entries,
            })
        };
        let [rows, columns, halve] = ["cs_rows", "cs_columns", "cs_halve"].map(work);
        let from_rows = group(&rows, &[held(0, &now), held(1, &begun), held(2, &summed)]);
        let from_columns = {
            let whole = picture(0);
            group(&columns, &[held(2, &summed), seen(3, &whole)])
        };
        let halves = (1..LEVELS)
            .map(|level| {
                let [from, to] = [level - 1, level].map(picture);
                group(&halve, &[seen(3, &to), seen(4, &from)])
            })
            .collect();
        Self {
            view: texture.create_view(&Default::default()),
            now,
            rows: (rows, from_rows),
            columns: (columns, from_columns),
            halve,
            halves,
            ready: false,
        }
    }

    /// Raise the waves of a moment, in seconds.
    pub fn roll(
        &mut self,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        seconds: f32,
        timing: &Timing,
    ) {
        queue.write_buffer(&self.now, 0, bytemuck::bytes_of(&[seconds, 0.0, 0.0, 0.0]));
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
            label: Some("waves"),
            timestamp_writes: timing.stamp_work("waves"),
        });
        for (pipeline, group) in [&self.rows, &self.columns] {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(SIDE, SPANS.len() as u32, 1);
        }
        // The patterns never change.
        let layers = LAYERS - u32::from(self.ready);
        self.ready = true;
        pass.set_pipeline(&self.halve);
        for (level, group) in (1..).zip(&self.halves) {
            let groups = (SIDE >> level).div_ceil(8);
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(groups, groups, layers);
        }
    }

    pub fn bytes(&self) -> u64 {
        let texels = u64::from(SIDE) * u64::from(SIDE);
        // The smaller pictures add a third, and there are two buffers.
        texels * 8 * u64::from(LAYERS) * 4 / 3 + 2 * texels * 16 * SPANS.len() as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shaders_know_the_same_squares_and_wind() {
        let [sums, water] = [include_str!("waves.wgsl"), include_str!("water.wgsl")];
        let list = |all: [f32; 3]| all.map(|v| format!("{v:?}")).join(", ");
        let spans = SPANS.map(|v| format!("{v:.0}.")).join(", ");
        assert!(sums.contains(&format!("const SIDE: u32 = {SIDE}u;")));
        assert!(sums.contains(&format!("const SPANS = array<f32, 3>({spans});")));
        assert!(water.contains(&format!("const SPANS = array<f32, 3>({spans});")));
        assert!(water.contains(&format!("const TURNS = array<f32, 3>({});", list(TURNS))));
        assert!(water.contains(&format!("const PATTERNS: u32 = {}u;", LAYERS - 1)));
        let [x, z] = WIND;
        assert!(water.contains(&format!("const SEA_WIND: vec2<f32> = vec2({x}, {z});")));
    }

    #[test]
    fn a_sea_is_as_rough_as_a_fresh_breeze_makes_it() {
        let begun = begin();
        let side = SIDE as usize;
        let mut steep = [0.0_f32; 3];
        for (i, wave) in begun.iter().enumerate() {
            let (layer, i) = (i / (side * side), i % (side * side));
            let number = |n: usize| n as f32 - if n >= side / 2 { side as f32 } else { 0.0 };
            let k = TAU / SPANS[layer] * number(i % side).hypot(number(i / side));
            steep[layer] += k * k * wave.iter().map(|v| v * v).sum::<f32>();
        }
        // Cox and Munk measured 0.03 to 0.05 from the glitter of the sun.
        let all: f32 = steep.iter().sum();
        assert!((0.02..0.05).contains(&all), "{steep:?}");
        assert!(steep.iter().all(|s| *s > 0.004), "{steep:?}");
    }

    #[test]
    fn foam_closes_the_share_that_is_asked_for_and_light_is_only_moved() {
        let all = patterns();
        for k in [0, 1] {
            let share = all.iter().filter(|t| t[k] > 0.7).count() as f32 / all.len() as f32;
            assert!((share - 0.3).abs() < 0.01, "{share}");
        }
        let mean = all.iter().map(|t| t[2]).sum::<f32>() / all.len() as f32;
        assert!((0.9..1.01).contains(&mean), "{mean}");
        // It gathers in threads.
        assert!(all.iter().any(|t| t[2] > 3.0));
    }

    #[test]
    fn numbers_fit_two_bytes() {
        for (v, bits) in [
            (0.0, 0),
            (1.0, 0x3c00),
            (-2.0, 0xc000),
            (0.5, 0x3800),
            (9.0, 0x4880),
        ] {
            assert_eq!(half(v), bits, "{v}");
        }
    }
}
