//! What runs on the video walls of the city: short clips in a loop. Our own come
//! from [Blender scripts](../../../../tools/screens), which also turn a video
//! file into one. `build.rs` embeds every clip that lies in
//! `assets/runtime/screens`.
//!
//! All frames go to the graphics card once, packed. It unpacks a frame when a
//! clip moves on, since sending pictures during play held up whole frames.
use wgpu::{
    util::{BufferInitDescriptor, DeviceExt},
    *,
};

// `REELS`: the name and the bytes of each clip, by name.
include!(concat!(env!("OUT_DIR"), "/reels.rs"));

const LONG: u32 = 256;
const SHORT: u32 = 144;
/// 144 can be halved this often.
const LEVELS: u32 = 5;
const HEADER: usize = 12;
/// Between the jobs in their buffer: the least that every card allows.
const STRIDE: u64 = 256;
/// The shader works on squares of so many pixels.
const GROUP: u32 = 8;

/// A clip as `tools/screens/build.py` writes it: frames in blocks of 4 by 4
/// pixels, each of eight bytes (BC1).
#[derive(Clone, Copy)]
struct Reel {
    width: u32,
    height: u32,
    frames: u32,
    /// Frames per second.
    rate: u32,
    blocks: &'static [u8],
}

impl Reel {
    fn read(bytes: &'static [u8]) -> Result<Self, String> {
        let (head, blocks) = bytes.split_at_checked(HEADER).ok_or("no header")?;
        let number = |i: usize| u32::from(u16::from_le_bytes([head[i], head[i + 1]]));
        let [width, height, frames, rate] = [4, 6, 8, 10].map(number);
        if &head[..4] != b"REEL" {
            return Err("not a reel".into());
        }
        if ![(LONG, SHORT), (SHORT, LONG)].contains(&(width, height)) {
            return Err(format!("{width} by {height} pixels"));
        }
        if frames == 0 || rate == 0 {
            return Err("nothing to show".into());
        }
        if blocks.len() != (width * height / 2 * frames) as usize {
            return Err("frames are missing".into());
        }
        Ok(Self {
            width,
            height,
            frames,
            rate,
            blocks,
        })
    }

    fn is_tall(&self) -> bool {
        self.height > self.width
    }

    /// The frame that shows at a time. `apart` moves clips against each other by
    /// a part of a frame, so that they do not all change at once.
    fn frame(&self, seconds: f32, apart: f32) -> u32 {
        (seconds.max(0.0) * self.rate as f32 + apart) as u32 % self.frames
    }
}

fn size(tall: bool) -> [u32; 2] {
    if tall { [SHORT, LONG] } else { [LONG, SHORT] }
}

/// The clips as textures that follow the clock, a layer for each.
pub struct Screens {
    reels: Vec<Reel>,
    /// The frame of each clip on its texture.
    shown: Vec<Option<u32>>,
    /// Wide clips, then tall ones.
    textures: [Texture; 2],
    packed: Buffer,
    frames: Buffer,
    /// By shape and level.
    targets: [Vec<BindGroup>; 2],
    pipeline: ComputePipeline,
}

impl Screens {
    pub fn new(device: &Device) -> Self {
        // A broken clip is left out instead of stopping the client, and so are
        // clips that the card has no room for.
        let mut room = device.limits().max_storage_buffer_binding_size as usize;
        let reels = REELS.iter().filter_map(|(name, bytes)| {
            Reel::read(bytes)
                .and_then(|reel| {
                    room = room.checked_sub(reel.blocks.len()).ok_or("no room")?;
                    Ok(reel)
                })
                .inspect_err(|e| eprintln!("clip {name} left out: {e}"))
                .ok()
        });
        Self::with(device, reels.collect())
    }

    fn with(device: &Device, reels: Vec<Reel>) -> Self {
        let textures = [false, true].map(|tall| {
            let [width, height] = size(tall);
            // Without clips the walls stay dark.
            let layers = reels.iter().filter(|r| r.is_tall() == tall).count().max(1);
            device.create_texture(&TextureDescriptor {
                label: Some("video walls"),
                size: Extent3d {
                    width,
                    height,
                    depth_or_array_layers: layers as u32,
                },
                mip_level_count: LEVELS,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: TextureFormat::Rgba8Unorm,
                usage: TextureUsages::TEXTURE_BINDING
                    | TextureUsages::STORAGE_BINDING
                    | TextureUsages::COPY_SRC,
                view_formats: &[TextureFormat::Rgba8UnormSrgb],
            })
        });
        let (mut blocks, mut jobs, mut layers) = (Vec::new(), Vec::new(), [0; 2]);
        for (clip, reel) in reels.iter().enumerate() {
            let layer = &mut layers[usize::from(reel.is_tall())];
            for level in 0..LEVELS {
                let first = blocks.len() as u32 / 8;
                for n in [first, reel.width, level, *layer, clip as u32] {
                    jobs.extend(n.to_le_bytes());
                }
                jobs.resize(jobs.len().next_multiple_of(STRIDE as usize), 0);
            }
            *layer += 1;
            blocks.extend_from_slice(reel.blocks);
        }
        // A binding needs at least one element.
        blocks.resize(blocks.len().max(8), 0);
        jobs.resize(jobs.len().max(STRIDE as usize), 0);
        let buffer = |label, contents: &[u8], usage| {
            device.create_buffer_init(&BufferInitDescriptor {
                label: Some(label),
                contents,
                usage,
            })
        };
        let packed = buffer("packed clips", &blocks, BufferUsages::STORAGE);
        let jobs = buffer("clips to unpack", &jobs, BufferUsages::UNIFORM);
        let frames = buffer(
            "frames of clips",
            &vec![0; 4 * reels.len().max(1)],
            BufferUsages::STORAGE | BufferUsages::COPY_DST,
        );
        let entry = |binding, ty| BindGroupLayoutEntry {
            binding,
            visibility: ShaderStages::COMPUTE,
            ty,
            count: None,
        };
        let buffer = |ty, has_dynamic_offset| BindingType::Buffer {
            ty,
            has_dynamic_offset,
            min_binding_size: None,
        };
        let read = BufferBindingType::Storage { read_only: true };
        let layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("video walls"),
            entries: &[
                entry(0, buffer(read, false)),
                entry(1, buffer(read, false)),
                entry(2, buffer(BufferBindingType::Uniform, true)),
                entry(
                    3,
                    BindingType::StorageTexture {
                        access: StorageTextureAccess::WriteOnly,
                        format: TextureFormat::Rgba8Unorm,
                        view_dimension: TextureViewDimension::D2Array,
                    },
                ),
            ],
        });
        let target = |texture: &Texture, level| {
            let view = texture.create_view(&TextureViewDescriptor {
                dimension: Some(TextureViewDimension::D2Array),
                usage: Some(TextureUsages::STORAGE_BINDING),
                base_mip_level: level,
                mip_level_count: Some(1),
                ..Default::default()
            });
            let job = BufferBinding {
                buffer: &jobs,
                offset: 0,
                size: BufferSize::new(32),
            };
            let resources = [
                packed.as_entire_binding(),
                frames.as_entire_binding(),
                BindingResource::Buffer(job),
                BindingResource::TextureView(&view),
            ];
            let entries: Vec<_> = (0..)
                .zip(resources)
                .map(|(binding, resource)| BindGroupEntry { binding, resource })
                .collect();
            device.create_bind_group(&BindGroupDescriptor {
                label: Some("video walls"),
                layout: &layout,
                entries: &entries,
            })
        };
        let targets = [0, 1].map(|i| (0..LEVELS).map(|l| target(&textures[i], l)).collect());
        let module = device.create_shader_module(include_wgsl!("screens.wgsl"));
        let pipeline = device.create_compute_pipeline(&ComputePipelineDescriptor {
            label: Some("video walls"),
            layout: Some(&device.create_pipeline_layout(&PipelineLayoutDescriptor {
                label: Some("video walls"),
                bind_group_layouts: &[Some(&layout)],
                ..Default::default()
            })),
            module: &module,
            entry_point: Some("unpack"),
            compilation_options: Default::default(),
            cache: None,
        });
        Self {
            shown: vec![None; reels.len()],
            reels,
            textures,
            packed,
            frames,
            targets,
            pipeline,
        }
    }

    /// Show what runs at a time of the presentation clock.
    pub fn play(&mut self, queue: &Queue, encoder: &mut CommandEncoder, seconds: f32) {
        let count = self.reels.len() as f32;
        let now = (0..).zip(&self.reels);
        let now: Vec<u32> = now
            .map(|(i, reel)| reel.frame(seconds, i as f32 / count))
            .collect();
        let old = std::mem::replace(&mut self.shown, now.iter().copied().map(Some).collect());
        if old == self.shown {
            return;
        }
        queue.write_buffer(&self.frames, 0, bytemuck::cast_slice(&now));
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
            label: Some("video walls"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&self.pipeline);
        for (clip, reel) in self.reels.iter().enumerate() {
            if old[clip] == self.shown[clip] {
                continue;
            }
            let tall = reel.is_tall();
            for (level, target) in (0..).zip(&self.targets[usize::from(tall)]) {
                let job = (clip as u32 * LEVELS + level) * STRIDE as u32;
                pass.set_bind_group(0, target, &[job]);
                let [x, y] = size(tall).map(|n| (n >> level).div_ceil(GROUP));
                pass.dispatch_workgroups(x, y, 1);
            }
        }
    }

    /// Wide clips, then tall ones.
    pub fn views(&self) -> [TextureView; 2] {
        [0, 1].map(|i| {
            self.textures[i].create_view(&TextureViewDescriptor {
                dimension: Some(TextureViewDimension::D2Array),
                format: Some(TextureFormat::Rgba8UnormSrgb),
                usage: Some(TextureUsages::TEXTURE_BINDING),
                ..Default::default()
            })
        })
    }

    pub fn bytes(&self) -> u64 {
        let texels: u32 = (0..LEVELS).map(|l| (LONG >> l) * (SHORT >> l)).sum();
        let layers = |t: &Texture| u64::from(t.depth_or_array_layers());
        let layers: u64 = self.textures.iter().map(layers).sum();
        layers * u64::from(texels) * 4 + self.packed.size()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A clip of two frames: red and blue.
    fn sample() -> &'static [u8] {
        let mut bytes = b"REEL".to_vec();
        for n in [LONG, SHORT, 2, 12] {
            bytes.extend((n as u16).to_le_bytes());
        }
        for colour in [0xf800_u16, 0x001f] {
            for _ in 0..LONG * SHORT / 16 {
                bytes.extend(colour.to_le_bytes());
                bytes.extend([0; 6]);
            }
        }
        bytes.leak()
    }

    #[test]
    fn our_own_clips_are_whole_and_come_in_both_shapes() {
        let reels: Vec<_> = REELS
            .iter()
            .map(|(name, bytes)| Reel::read(bytes).unwrap_or_else(|e| panic!("{name}: {e}")))
            .collect();
        assert!(reels.iter().any(Reel::is_tall) && !reels.iter().all(Reel::is_tall));
        for (reel, (name, _)) in reels.iter().zip(REELS) {
            let frames: Vec<_> = reel
                .blocks
                .chunks((LONG * SHORT / 2) as usize)
                .map(|f| f.as_chunks::<8>().0)
                .collect();
            let half = frames[frames.len() / 2];
            assert_ne!(frames[0], half, "{name} stands still");
            // The first colour of a block is its brightest or close to it.
            let bright = |b: &&[u8; 8]| {
                let c = u16::from_le_bytes([b[0], b[1]]);
                c >> 11 > 12 || c >> 5 & 63 > 24 || c & 31 > 12
            };
            let share = half.iter().filter(bright).count() * 100 / half.len();
            assert!(share > 5, "{name} is dark: {share}%");
        }
    }

    #[test]
    fn frames_follow_the_clock_and_start_again() {
        let reel = Reel::read(sample()).unwrap();
        let at = |seconds| reel.frame(seconds, 0.0);
        assert_eq!([0.0, 0.05, 0.09, 0.17].map(at), [0, 0, 1, 0]);
        assert_eq!(reel.frame(-1.0, 0.0), 0);
        // Others change at other moments, but all begin at their start.
        assert_eq!(reel.frame(0.0, 0.99), 0);
        assert_ne!(reel.frame(0.05, 0.9), reel.frame(0.05, 0.0));
    }

    #[test]
    fn a_broken_clip_is_refused() {
        let good = sample();
        assert!(Reel::read(&good[..8]).is_err());
        assert!(Reel::read(&good[..good.len() - 1]).is_err());
        for (at, value) in [(0, b'X'), (4, 3), (8, 0), (10, 0)] {
            let mut bytes = good.to_vec();
            bytes[at] = value;
            assert!(Reel::read(bytes.leak()).is_err(), "byte {at}");
        }
    }

    /// The pixels of a wide clip at one level, read back from the card.
    fn seen(
        device: &Device,
        queue: &Queue,
        screens: &mut Screens,
        seconds: f32,
        (clip, level): (u32, u32),
    ) -> Vec<[u8; 4]> {
        let [width, height] = size(false).map(|n| n >> level);
        let buffer = device.create_buffer(&BufferDescriptor {
            label: None,
            size: u64::from(width * height * 4),
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        screens.play(queue, &mut encoder, seconds);
        let source = TexelCopyTextureInfo {
            texture: &screens.textures[0],
            mip_level: level,
            origin: Origin3d {
                z: clip,
                ..Origin3d::ZERO
            },
            aspect: TextureAspect::All,
        };
        let layout = TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width * 4),
            rows_per_image: None,
        };
        let target = TexelCopyBufferInfo {
            buffer: &buffer,
            layout,
        };
        let extent = Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        encoder.copy_texture_to_buffer(source, target, extent);
        queue.submit([encoder.finish()]);
        buffer.map_async(MapMode::Read, .., |r| r.unwrap());
        device.poll(PollType::wait_indefinitely()).unwrap();
        let bytes = buffer.get_mapped_range(..).unwrap().to_vec();
        bytes.as_chunks::<4>().0.to_vec()
    }

    #[test]
    fn the_card_unpacks_the_frame_of_each_clip() {
        let Ok((_, device, queue)) = crate::render::headless_device() else {
            eprintln!("skipped: no graphics card");
            return;
        };
        // In the other clip the second block of the second row runs from white
        // to black.
        let mut bytes = sample().to_vec();
        let block = HEADER + 8 * (LONG as usize / 4 + 1);
        bytes[block..block + 8].copy_from_slice(&[255, 255, 0, 0, 0b11_10_01_00, 0, 0, 0]);
        let reels = [sample(), bytes.leak()].map(|b| Reel::read(b).unwrap());
        let mut screens = Screens::with(&device, reels.to_vec());
        let mut at = |seconds, what| seen(&device, &queue, &mut screens, seconds, what);
        let (red, blue) = ([255, 0, 0, 255], [0, 0, 255, 255]);
        assert!(at(0.0, (0, 0)).iter().all(|p| *p == red));
        let other = at(0.0, (1, 0));
        let row = &other[4 * LONG as usize + 3..][..6];
        assert_eq!((row[0], row[5]), (red, red));
        assert_eq!([1, 2, 3, 4].map(|i| row[i][1]), [255, 0, 170, 85]);
        // Half the size blends four pixels.
        let small = at(0.0, (1, 1));
        assert_eq!(small[2 * LONG as usize / 2 + 2][1], 191);
        // Then both clips move on, at every size.
        for what in [(0, 0), (1, 0), (0, 2)] {
            assert!(at(0.09, what).iter().all(|p| *p == blue), "{what:?}");
        }
    }

    #[test]
    fn both_shapes_can_be_halved_and_fill_their_blocks() {
        assert_eq!((LONG | SHORT) % (1 << (LEVELS - 1)), 0);
        let shader = include_str!("screens.wgsl");
        let blocks = LONG * SHORT / 16;
        assert!(shader.contains(&format!("const BLOCKS: u32 = {blocks}u;")));
        assert!(shader.contains(&format!("@workgroup_size({GROUP}, {GROUP})")));
    }
}
