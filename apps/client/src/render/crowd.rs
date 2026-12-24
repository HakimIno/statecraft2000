//! The people in view, placed afresh for every frame. All designs share one
//! vertex and one index buffer, and each one in view is one draw call.
use crate::{
    camera::{Camera, dot, sub},
    crowd::{Someone, Staying},
    people::{PEOPLE, People, Person},
    queues::{self, Pedestrian, Queues, Stream},
    scene::Walker,
    vehicles::{Part, VehicleVertex},
};
use bytemuck::{Pod, Zeroable};
use std::ops::Range;
use wgpu::util::DeviceExt;

/// Metres per pixel beyond which the plain model is enough, and beyond which
/// nobody can be made out.
const FAR_SCALE: f32 = 0.026;
const SPECK: f32 = 0.22;
/// Metres around someone that their shadow may reach into view from.
const MARGIN: f32 = 3.5;

/// Matches `PersonIn` in `boxes.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub(super) struct GpuPerson {
    position: [f32; 3],
    size: f32,
    forward: [f32; 2],
    twist: f32,
    elbow: f32,
    /// Hip and knee of the left leg, then of the right.
    legs: [f32; 4],
    /// Shoulder and elbow of the left arm, then of the right.
    arms: [f32; 4],
    /// Both feet, then how far both arms are lifted to the side.
    ends: [f32; 4],
    /// Heights of hip, knee, ankle and shoulder.
    joints: [f32; 4],
    /// Colours of 24 bits, which a float holds exactly: skin, hair, top and
    /// bottom. Below zero they are missing.
    colours: [f32; 4],
}

pub(super) struct Crowd {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    instances: wgpu::Buffer,
    capacity: usize,
    walkers: Vec<Walker>,
    queues: Queues<Pedestrian>,
    staying: Vec<Staying>,
    painted: bool,
    /// What the last frame drew: a mesh and its instances.
    draws: Vec<(Part, Range<u32>)>,
}

impl Crowd {
    pub(super) const VERTEX: [wgpu::VertexAttribute; 4] = super::Traffic::VERTEX;
    pub(super) const INSTANCE: [wgpu::VertexAttribute; 7] = wgpu::vertex_attr_array![2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 8 => Float32x4, 10 => Float32x4];
    pub(super) const STRIDES: [u64; 2] = [
        size_of::<VehicleVertex>() as u64,
        size_of::<GpuPerson>() as u64,
    ];

    pub(super) fn new(device: &wgpu::Device) -> Self {
        let buffer = |label, contents: &[u8], usage| {
            // Without any model there is still a buffer to bind.
            let contents = if contents.is_empty() {
                &[0; 4]
            } else {
                contents
            };
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents,
                usage,
            })
        };
        let capacity = 256;
        Self {
            vertices: buffer(
                "people vertices",
                bytemuck::cast_slice(&PEOPLE.vertices),
                wgpu::BufferUsages::VERTEX,
            ),
            indices: buffer(
                "people indices",
                bytemuck::cast_slice(&PEOPLE.indices),
                wgpu::BufferUsages::INDEX,
            ),
            instances: Self::buffer(device, capacity),
            capacity,
            walkers: Vec::new(),
            queues: Queues::default(),
            staying: Vec::new(),
            painted: true,
            draws: Vec::new(),
        }
    }

    fn buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("people"),
            size: (capacity * size_of::<GpuPerson>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    pub(super) fn upload(
        &mut self,
        walkers: &[Walker],
        streams: &[Stream],
        staying: impl Iterator<Item = Staying>,
        painted: bool,
    ) {
        self.walkers.clear();
        self.walkers.extend_from_slice(walkers);
        self.queues.hear(streams);
        self.staying.clear();
        self.staying.extend(staying);
        self.painted = painted;
    }

    /// Place everyone for one frame.
    pub(super) fn walk(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        camera: &Camera,
        clock: f32,
    ) {
        let (placed, draws) = place(
            &PEOPLE,
            (&self.walkers, &mut self.queues),
            &self.staying,
            camera,
            clock,
            self.painted,
        );
        self.draws = draws;
        if placed.len() > self.capacity {
            self.capacity = placed.len().next_power_of_two();
            self.instances = Self::buffer(device, self.capacity);
        }
        queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(&placed));
    }

    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass<'_>, pipeline: &wgpu::RenderPipeline) {
        if self.draws.is_empty() {
            return;
        }
        pass.set_pipeline(pipeline);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_vertex_buffer(1, self.instances.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        for (part, range) in &self.draws {
            pass.draw_indexed(part.indices.clone(), part.base, range.clone());
        }
    }

    pub(super) fn people(&self) -> u32 {
        self.draws.last().map_or(0, |(_, range)| range.end)
    }

    pub(super) fn draw_calls(&self) -> u32 {
        self.draws.len() as u32
    }

    pub(super) fn bytes(&self) -> u64 {
        self.vertices.size() + self.indices.size() + self.instances.size()
    }
}

/// The row of those who walk, beside those of all lanes.
const SIDEWALK: u8 = u8::MAX;

/// Everyone in view, grouped by mesh.
fn place(
    people: &People,
    (walkers, queues): (&[Walker], &mut Queues<Pedestrian>),
    staying: &[Staying],
    camera: &Camera,
    clock: f32,
    painted: bool,
) -> (Vec<GpuPerson>, Vec<(Part, Range<u32>)>) {
    let frustum = camera.frustum();
    let joints = |p: Person| people.design(p).joints;
    let near = |[x, y, z]: [f32; 3], reach: f32| {
        let (min, max) = (
            [x - reach, y - reach, z - reach],
            [x + reach, y + reach, z + reach],
        );
        frustum.intersects(min, max)
    };
    let gpu = |s: Someone| {
        let away = sub(s.position, camera.eye());
        let scale = dot(away, away).sqrt() * camera.pixel_angle();
        let (j, t, c) = (joints(s.person), s.stance, s.colours);
        let [x, y, z] = s.position;
        let gpu = GpuPerson {
            position: [x, y - t.sink * s.size, z],
            size: s.size,
            forward: s.forward,
            twist: t.twist,
            elbow: j.elbow,
            legs: [t.hips[0], t.knees[0], t.hips[1], t.knees[1]],
            arms: [t.shoulders[0], t.elbows[0], t.shoulders[1], t.elbows[1]],
            ends: [t.feet[0], t.feet[1], t.raised[0], t.raised[1]],
            joints: [j.hip, j.knee, j.ankle, j.shoulder],
            colours: [c.skin, c.hair, c.top, c.bottom]
                .map(|c| if painted { c as f32 } else { -1.0 }),
        };
        (scale <= SPECK).then_some((s.person, scale > FAR_SCALE, gpu))
    };
    let walking = walkers.iter().filter(|w| {
        // The road through one cell with both of its sidewalks.
        let [x, z] = w.hop.line[1];
        let ground = w.hop.height(0.5);
        let y = ground.unwrap_or_else(|| crate::terrain::height(x, z));
        near([x, y, z], 26.0)
    });
    let mut on_foot: Vec<Someone> = Vec::new();
    for walker in walking {
        let hop = &walker.hop;
        let flow = queues.flow(hop.flow).cloned();
        let flow = flow.as_deref();
        let Some(flow) = flow.filter(|f| f.crossings.iter().any(|c| c.light.is_some())) else {
            on_foot.extend(walker.at(clock, flow, joints));
            continue;
        };
        let now = f64::from(clock);
        let all = queues.row((flow.key, SIDEWALK), now, queues::sidewalk);
        let [from, to] = [hop.start, hop.start + hop.length].map(f64::from);
        for (one, at) in queues::between(all, [from, to], |p| p.at(now)) {
            let into = (at - from) as f32;
            let gone = (at, one.pace(now));
            on_foot.extend(walker.walks(one.own, into, gone, clock, Some(flow), joints));
        }
    }
    let staying = staying.iter().map(|s| s.at(clock, joints));
    let mut seen: Vec<(Person, bool, GpuPerson)> = on_foot
        .into_iter()
        .chain(staying)
        .filter(|s| near(s.position, MARGIN))
        .filter_map(gpu)
        .collect();
    seen.sort_by_key(|&(person, far, _)| (person, far));
    let mut draws: Vec<(Part, Range<u32>)> = Vec::new();
    for group in seen.chunk_by(|a, b| (a.0, a.1) == (b.0, b.1)) {
        let design = people.design(group[0].0);
        let part = if group[0].1 {
            &design.far
        } else {
            &design.near
        };
        let start = draws.last().map_or(0, |(_, range)| range.end);
        draws.push((part.clone(), start..start + group.len() as u32));
    }
    (seen.into_iter().map(|(_, _, gpu)| gpu).collect(), draws)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{roads::Passage, terrain};

    #[test]
    fn everyone_in_view_is_drawn_once_and_plainly_from_afar() {
        let walkers: Vec<Walker> = Passage::street(60)
            .into_iter()
            .map(|p| Walker {
                hop: p.hop,
                spacing: 12,
            })
            .collect();
        let look = |half_height: f32, painted: bool| {
            let focus = terrain::point(1462.0, 1404.0);
            let camera = Camera::new(focus, half_height, 1600, 900);
            place(
                &PEOPLE,
                (&walkers, &mut Queues::default()),
                &[],
                &camera,
                5.0,
                painted,
            )
        };
        let near_parts = |draws: &[(Part, Range<u32>)]| {
            let near = |p: &Part| Person::ALL.iter().any(|&v| PEOPLE.design(v).near == *p);
            draws.iter().filter(|(p, _)| near(p)).count()
        };
        let (wide, draws) = look(60.0, true);
        assert!((4..=40).contains(&wide.len()), "{}", wide.len());
        assert_eq!(near_parts(&draws), 0);
        let mut next = 0;
        for (_, range) in &draws {
            assert!(range.start == next && range.end > range.start);
            next = range.end;
        }
        assert_eq!(next as usize, wide.len());
        let (close, draws) = look(8.0, true);
        assert!(!close.is_empty());
        // From close by the view also reaches far down the street.
        assert!((1..draws.len()).contains(&near_parts(&draws)));
        assert!(look(900.0, true).0.is_empty(), "specks are left out");
        let (bare, _) = look(60.0, false);
        assert_eq!(bare.len(), wide.len(), "missing colours hide nobody");
        assert!(bare.iter().all(|p| p.colours == [-1.0; 4]));
    }
}
