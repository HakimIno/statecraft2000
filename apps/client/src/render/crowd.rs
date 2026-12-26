//! The people in view, placed afresh for every frame. All designs share one
//! vertex and one index buffer, and each one in view is one draw call.
use crate::{
    camera::{Camera, dot, sub},
    crowd::{Faces, Someone, Staying},
    people::{Corner, PEOPLE, People, Person, Thing},
    queues::{self, Pedestrian, Queues, Stream},
    scene::Walker,
    sky::Moment,
    vehicles::Part,
};
use bytemuck::{Pod, Zeroable};
use std::ops::Range;
use wgpu::util::DeviceExt;

/// Metres per pixel beyond which a plainer model is enough, then the plainest, and
/// beyond which nobody can be made out.
const PLAIN_SCALES: [f32; 2] = [0.012, 0.030];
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
    /// Rows in the table of poses, with the way to the next one behind the point: what
    /// they do, what they go over to, and how much of that there is.
    moments: [f32; 2],
    share: f32,
    girth: f32,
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
    now: Moment,
    faces: Faces,
    painted: bool,
    /// What the last frame drew: a mesh and its instances. Things come after people.
    draws: Vec<(Part, Range<u32>)>,
    people: u32,
}

impl Crowd {
    pub(super) const VERTEX: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 7 => Unorm8x4, 8 => Uint8x4, 9 => Unorm8x4];
    pub(super) const INSTANCE: [wgpu::VertexAttribute; 4] =
        wgpu::vertex_attr_array![2 => Float32x4, 3 => Float32x4, 4 => Float32x2, 5 => Float32x4];
    pub(super) const STRIDES: [u64; 2] =
        [size_of::<Corner>() as u64, size_of::<GpuPerson>() as u64];

    /// Every pose of every recording, for `poses` in `boxes.wgsl`.
    pub(super) fn poses(device: &wgpu::Device) -> wgpu::Buffer {
        // Without any model there is still a pose to bind.
        let none = [[[0.0; 4]; 3]];
        let all = &PEOPLE.poses;
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("poses"),
            contents: bytemuck::cast_slice(if all.is_empty() { &none } else { all }),
            usage: wgpu::BufferUsages::STORAGE,
        })
    }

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
            now: Moment::studio(),
            faces: Faces::default(),
            painted: true,
            draws: Vec::new(),
            people: 0,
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

    pub(super) fn set_moment(&mut self, now: Moment) {
        self.now = now;
    }

    pub(super) fn cut(&mut self) {
        self.faces.forget();
    }

    /// Place everyone for one frame. The clock of the town stops with the game, and that
    /// of the weather does not.
    pub(super) fn walk(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        camera: &Camera,
        [clock, weather]: [f32; 2],
    ) {
        self.faces.begin(self.now, weather);
        let (placed, draws, people) = place(
            &PEOPLE,
            (&self.walkers, &mut self.queues),
            &self.staying,
            &mut self.faces,
            camera,
            clock,
            self.painted,
        );
        (self.draws, self.people) = (draws, people);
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
        self.people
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

/// A mesh, and those among all people whom it draws.
type Drawn = (Part, Range<u32>);

/// Everyone in view and what they hold, grouped by mesh, and how many people that are.
fn place(
    people: &People,
    (walkers, queues): (&[Walker], &mut Queues<Pedestrian>),
    staying: &[Staying],
    faces: &mut Faces,
    camera: &Camera,
    clock: f32,
    painted: bool,
) -> (Vec<GpuPerson>, Vec<Drawn>, u32) {
    let frustum = camera.frustum();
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
        let (design, m, c) = (people.design(s.person), s.motion, s.colours);
        let gpu = GpuPerson {
            position: s.position,
            size: s.size,
            forward: s.forward,
            moments: [m.now, m.next].map(|(what, rounds)| design.moment(what, rounds)),
            share: m.share,
            girth: s.girth,
            colours: [c.skin, c.hair, c.top, c.bottom]
                .map(|c| if painted { c as f32 } else { -1.0 }),
        };
        let plain = PLAIN_SCALES.iter().filter(|&&from| scale > from).count();
        (scale <= SPECK).then_some((s.person, plain, s.holds(), gpu))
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
            for (passer, into, gone) in walker.at(clock) {
                if let Some(guise) = walker.meet(faces, passer) {
                    let who = (passer.own, guise);
                    on_foot.extend(walker.walks(who, into, (gone, 1.0), clock, flow, people));
                }
            }
            continue;
        };
        let now = f64::from(clock);
        let all = queues.row((flow.key, SIDEWALK), now, queues::sidewalk);
        let [from, to] = [hop.start, hop.start + hop.length].map(f64::from);
        for (one, at) in queues::between(all, [from, to], |p| p.at(now)) {
            let Some(guise) = walker.meet(faces, one.who) else {
                continue;
            };
            let (into, who) = ((at - from) as f32, (one.who.own, guise));
            let gone = (at, one.pace(now));
            on_foot.extend(walker.walks(who, into, gone, clock, Some(flow), people));
        }
    }
    let staying = staying.iter().filter(|s| near(s.position, 26.0));
    let staying = staying.filter_map(|s| Some(s.at(s.meet(faces)?, clock, people)));
    let mut seen: Vec<(Person, usize, Option<Thing>, GpuPerson)> = on_foot
        .into_iter()
        .chain(staying)
        .filter(|s| near(s.position, MARGIN))
        .filter_map(gpu)
        .collect();
    seen.sort_by_key(|&(person, plain, ..)| (person, plain));
    let mut draws: Vec<(Part, Range<u32>)> = Vec::new();
    for group in seen.chunk_by(|a, b| (a.0, a.1) == (b.0, b.1)) {
        let (person, plain, ..) = group[0];
        let part = &people.design(person).parts[plain];
        let start = draws.last().map_or(0, |(_, range)| range.end);
        draws.push((part.clone(), start..start + group.len() as u32));
    }
    let count = seen.len() as u32;
    let mut placed: Vec<GpuPerson> = seen.iter().map(|&(.., gpu)| gpu).collect();
    // A thing goes wherever the hand of its owner goes, so it is placed as they are.
    for thing in Thing::ALL {
        let start = placed.len() as u32;
        let own = seen
            .iter()
            .filter(|(_, plain, holds, _)| *plain < PLAIN_SCALES.len() && *holds == Some(thing));
        placed.extend(own.map(|&(.., gpu)| gpu));
        if placed.len() as u32 > start {
            draws.push((people.thing(thing).clone(), start..placed.len() as u32));
        }
    }
    (placed, draws, count)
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
                country: crate::models::Country::Korea,
                narrows: Default::default(),
            })
            .collect();
        let look = |half_height: f32, painted: bool| {
            let focus = terrain::point(1462.0, 1404.0);
            let camera = Camera::new(focus, half_height, 2560, 1440);
            place(
                &PEOPLE,
                (&walkers, &mut Queues::default()),
                &[],
                &mut Faces::default(),
                &camera,
                5.0,
                painted,
            )
        };
        let near_parts = |draws: &[(Part, Range<u32>)]| {
            let near = |p: &Part| Person::ALL.iter().any(|&v| PEOPLE.design(v).parts[0] == *p);
            draws.iter().filter(|(p, _)| near(p)).count()
        };
        let (wide, draws, _) = look(60.0, true);
        assert!((4..=40).contains(&wide.len()), "{}", wide.len());
        assert_eq!(near_parts(&draws), 0);
        let mut next = 0;
        for (_, range) in &draws {
            assert!(range.start == next && range.end > range.start);
            next = range.end;
        }
        assert_eq!(next as usize, wide.len());
        let (close, draws, _) = look(6.0, true);
        assert!(!close.is_empty());
        // From close by the view also reaches far down the street.
        assert!((1..draws.len()).contains(&near_parts(&draws)));
        assert!(look(900.0, true).0.is_empty(), "specks are left out");
        let (bare, ..) = look(60.0, false);
        assert_eq!(bare.len(), wide.len(), "missing colours hide nobody");
        assert!(bare.iter().all(|p| p.colours == [-1.0; 4]));
    }
}
