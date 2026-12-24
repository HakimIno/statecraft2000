//! The vehicles in view, placed afresh for every frame. All designs share one
//! vertex and one index buffer, and each one in view is one draw call.
use super::lamps::Lamp;
use crate::{
    camera::Camera,
    construction::Tower,
    harbour::{self, Lorries, Rounds, Work},
    queues::{self, Car, Queues, Stream},
    ships::{Line, Sailing},
    traffic::{Driven, Slot},
    vehicles::{FLEET, Fleet, Part, Vehicle, VehicleVertex},
};
use bytemuck::{Pod, Zeroable};
use std::{ops::Range, sync::Arc};
use wgpu::util::DeviceExt;

/// Metres per pixel beyond which the plain model is enough.
const FAR_SCALE: f32 = 0.075;
/// Metres around a vehicle that its shadow may reach into view from.
const MARGIN: f32 = 14.0;
/// Metres per pixel beyond which nobody sees a single container.
const LOST_SCALE: f32 = 2.0;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub(super) struct GpuVehicle {
    position: [f32; 3],
    size: f32,
    forward: [f32; 3],
    /// Two colours of 24 bits, which a float holds exactly. Below zero the
    /// colours are missing.
    paint: f32,
    up: [f32; 3],
    band: f32,
}

pub(super) struct Traffic {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    instances: wgpu::Buffer,
    capacity: usize,
    slots: Vec<Slot>,
    /// Who waits at lights.
    queues: Queues<Car>,
    parked: Vec<Driven>,
    callers: Vec<Arc<Rounds>>,
    /// What goes on in the yard of every harbour, in view or not. It goes on through
    /// pictures without any harbour, which show none of it.
    works: Vec<Work>,
    away: bool,
    /// The cranes of building sites.
    towers: Vec<Tower>,
    painted: bool,
    /// What the last frame drew: a mesh and its instances.
    draws: Draws,
    /// The headlights and tail lights of those that drove in it.
    lamps: Vec<Lamp>,
}

impl Traffic {
    pub(super) const VERTEX: [wgpu::VertexAttribute; 4] =
        wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 7 => Unorm8x4, 9 => Uint8x4];
    pub(super) const INSTANCE: [wgpu::VertexAttribute; 3] =
        wgpu::vertex_attr_array![2 => Float32x4, 3 => Float32x4, 4 => Float32x4];

    pub(super) fn new(device: &wgpu::Device) -> Self {
        let buffer = |label, contents, usage| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents,
                usage,
            })
        };
        let capacity = 256;
        Self {
            vertices: buffer(
                "vehicle vertices",
                bytemuck::cast_slice(&FLEET.vertices),
                wgpu::BufferUsages::VERTEX,
            ),
            indices: buffer(
                "vehicle indices",
                bytemuck::cast_slice(&FLEET.indices),
                wgpu::BufferUsages::INDEX,
            ),
            instances: Self::buffer(device, capacity),
            capacity,
            slots: Vec::new(),
            queues: Queues::default(),
            parked: Vec::new(),
            callers: Vec::new(),
            works: Vec::new(),
            away: true,
            towers: Vec::new(),
            painted: true,
            draws: Vec::new(),
            lamps: Vec::new(),
        }
    }

    fn buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("vehicles"),
            size: (capacity * size_of::<GpuVehicle>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    pub(super) fn upload(
        &mut self,
        (slots, streams): (&[Slot], &[Stream]),
        parked: &[Driven],
        callers: &[Arc<Rounds>],
        yards: Yards,
        towers: &[Tower],
        painted: bool,
    ) {
        self.slots.clear();
        self.slots.extend_from_slice(slots);
        self.queues.hear(streams);
        self.parked.clear();
        self.parked.extend_from_slice(parked);
        self.callers.clear();
        self.callers.extend_from_slice(callers);
        self.hear(yards);
        self.towers.clear();
        self.towers.extend_from_slice(towers);
        self.painted = painted;
    }

    /// Tell the harbours how much there is to do. A picture without any does not stop
    /// their work.
    fn hear(&mut self, (yards, ships, clock): Yards) {
        self.away = yards.is_empty();
        if self.away {
            return;
        }
        let mut before = std::mem::take(&mut self.works);
        let all = yards.iter().map(|(lorries, demand)| {
            let known = before.iter().position(|own| own.is_of(lorries));
            match known.map(|k| before.swap_remove(k)) {
                Some(mut own) => {
                    own.go_on(clock);
                    own.hear(lorries, *demand, ships);
                    own
                }
                None => Work::new(lorries, *demand, ships, clock),
            }
        });
        self.works = all.collect();
    }

    /// Place everyone for one frame. The second clock is that of the water.
    pub(super) fn drive(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        camera: &Camera,
        clocks: [f32; 2],
    ) {
        for own in &mut self.works {
            own.go_on(clocks[0]);
        }
        let works = if self.away { &[] } else { &self.works[..] };
        let (placed, draws, lamps) = place(
            &FLEET,
            (
                &self.slots,
                &self.parked,
                &self.callers,
                works,
                &self.towers,
            ),
            &mut self.queues,
            camera,
            clocks,
            self.painted,
        );
        (self.draws, self.lamps) = (draws, lamps);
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

    pub(super) fn lamps(&self) -> &[Lamp] {
        &self.lamps
    }

    pub(super) fn vehicles(&self) -> u32 {
        self.draws.last().map_or(0, |(_, range)| range.end)
    }

    pub(super) fn draw_calls(&self) -> u32 {
        self.draws.len() as u32
    }

    pub(super) fn bytes(&self) -> u64 {
        self.vertices.size() + self.indices.size() + self.instances.size()
    }

    pub(super) const STRIDES: [u64; 2] = [
        size_of::<VehicleVertex>() as u64,
        size_of::<GpuVehicle>() as u64,
    ];
}

/// What to draw of each mesh.
type Draws = Vec<(Part, Range<u32>)>;

/// Who drives in a stream, who is parked, who calls at a harbour, what goes on in the
/// yards, and the cranes of building sites.
type Everyone<'a> = (
    &'a [Slot],
    &'a [Driven],
    &'a [Arc<Rounds>],
    &'a [Work],
    &'a [Tower],
);

/// The lorries of all harbours and how many of each are wanted, the ships, and the clock
/// of the town.
type Yards<'a> = (&'a [(Arc<Lorries>, usize)], &'a [Line], f32);

/// Everyone in view, grouped by mesh, and the lamps of those that drive.
fn place(
    fleet: &Fleet,
    (slots, parked, callers, works, towers): Everyone,
    queues: &mut Queues<Car>,
    camera: &Camera,
    [clock, waves]: [f32; 2],
    painted: bool,
) -> (Vec<GpuVehicle>, Draws, Vec<Lamp>) {
    let frustum = camera.frustum();
    let mut lamps = Vec::new();
    let nose = |v| fleet.design(v).reach[2];
    let mut called = Vec::new();
    let seen = |(min, max)| frustum.intersects(min, max);
    let come = callers.iter().filter(|rounds| seen(rounds.bounds()));
    let come = come.flat_map(|rounds| rounds.at(clock, nose));
    let yards = works.iter().filter(|own| seen(own.bounds()[0]));
    for (driven, lit) in come.chain(yards.flat_map(Work::at)) {
        if lit {
            let half = nose(driven.vehicle) * driven.size;
            lamps.extend(Lamp::vehicle(driven.position, driven.forward, half));
        }
        called.push(driven);
    }
    // What a crane lifts throws its shadow far, so all of it is there or nothing.
    let mut lifted = Vec::new();
    for own in works {
        if seen(own.bounds()[1]) {
            lifted.extend(own.lifted(waves));
        }
        let seen = |ship: &Sailing| {
            let [x, z] = ship.at;
            let away = crate::camera::sub([x, 0.0, z], camera.eye());
            let far = crate::camera::dot(away, away).sqrt() * camera.pixel_angle();
            let (min, max) = ([x - 30.0, 0.0, z - 30.0], [x + 30.0, 20.0, z + 30.0]);
            far < LOST_SCALE && frustum.intersects(min, max)
        };
        own.afloat(waves, seen, &mut lifted);
    }
    for tower in towers {
        let away = crate::camera::sub(tower.at, camera.eye());
        let far = crate::camera::dot(away, away).sqrt() * camera.pixel_angle();
        if far < LOST_SCALE && seen(tower.bounds()) {
            tower.at(clock, &mut lifted);
        }
    }
    let mut hauled = Vec::new();
    let mut driving: Vec<Driven> = Vec::new();
    for slot in slots {
        // The cell and everything that a vehicle in it can reach.
        let hop = &slot.passage.hop;
        let [x, z] = hop.line[1];
        let y = crate::terrain::height(x, z);
        let reach = 14.0 + MARGIN;
        let (min, max) = (
            [x - reach, y - 8.0, z - reach],
            [x + reach, y + 14.0, z + reach],
        );
        if !frustum.intersects(min, max) {
            continue;
        }
        if let Some(port) = slot.yard() {
            let of = |own: &&Work| own.lorries().gate() == port.gate;
            let own = works.iter().find(of);
            let comes = own.and_then(|own| own.passing(&port, hop.length));
            let here = comes.and_then(|(who, into, colour)| {
                let driven = slot.drives(who, into, nose)?;
                Some((driven, colour))
            });
            if let Some((driven, colour)) = here {
                hauled.push(harbour::on(&driven, colour));
                driving.push(driven);
            }
            continue;
        }
        let Some(flow) = queues.flow(hop.flow).filter(|f| f.has_lights()) else {
            driving.extend(slot.at(clock, nose));
            continue;
        };
        let (row, now) = ((flow.key, slot.row), f64::from(clock));
        let all = queues.row(row, now, |own, span| queues::lane(own, row.1, span, nose));
        let [from, to] = [hop.start, hop.start + hop.length].map(f64::from);
        let here = queues::between(all, [from, to], |car| car.at(now));
        driving.extend(here.filter_map(|(car, at)| slot.drives(car.who, (at - from) as f32, nose)));
    }
    for driven in &driving {
        let half = nose(driven.vehicle) * driven.size;
        lamps.extend(Lamp::vehicle(driven.position, driven.forward, half));
    }
    let mut seen: Vec<(Vehicle, bool, GpuVehicle)> = driving
        .into_iter()
        .chain(hauled)
        .chain(lifted)
        .chain(parked.iter().copied().chain(called).filter(|d| {
            let [x, y, z] = d.position;
            let (min, max) = (
                [x - MARGIN, y - 1.0, z - MARGIN],
                [x + MARGIN, y + 4.0, z + MARGIN],
            );
            frustum.intersects(min, max)
        }))
        .map(|d| {
            let away = crate::camera::sub(d.position, camera.eye());
            let scale = crate::camera::dot(away, away).sqrt() * camera.pixel_angle();
            let colour = |c: u32| if painted { c as f32 } else { -1.0 };
            let gpu = GpuVehicle {
                position: d.position,
                size: d.size,
                forward: d.forward,
                paint: colour(d.livery.paint),
                up: d.up,
                band: colour(d.livery.band),
            };
            (d.vehicle, scale > FAR_SCALE, gpu)
        })
        .collect();
    seen.sort_by_key(|&(vehicle, far, _)| (vehicle, far));
    let mut draws: Draws = Vec::new();
    for group in seen.chunk_by(|a, b| (a.0, a.1) == (b.0, b.1)) {
        let design = fleet.design(group[0].0);
        let part = if group[0].1 {
            &design.far
        } else {
            &design.near
        };
        let start = draws.last().map_or(0, |(_, range)| range.end);
        draws.push((part.clone(), start..start + group.len() as u32));
    }
    let placed = seen.into_iter().map(|(_, _, gpu)| gpu).collect();
    (placed, draws, lamps)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{models::Country, roads::Passage, terrain};

    #[test]
    fn everyone_in_view_is_drawn_once_and_plainly_from_afar() {
        let slots: Vec<Slot> = Passage::street(60)
            .into_iter()
            .map(|passage| Slot {
                passage,
                country: Country::Japan,
                busy: 256,
                row: 0,
            })
            .collect();
        let look = |half_height: f32| {
            let focus = terrain::point(1480.0, 1400.0);
            let camera = Camera::new(focus, half_height, 1600, 900);
            let all: Everyone = (&slots, &[], &[], &[], &[]);
            place(&FLEET, all, &mut Queues::default(), &camera, [5.0; 2], true)
        };
        let near_parts = |draws: &[(Part, Range<u32>)]| {
            let near = |p: &Part| Vehicle::ALL.iter().any(|&v| FLEET.design(v).near == *p);
            draws.iter().filter(|(p, _)| near(p)).count()
        };
        let (wide, draws, _) = look(300.0);
        assert!((20..=28).contains(&wide.len()), "{}", wide.len());
        assert_eq!(near_parts(&draws), 0);
        let mut next = 0;
        for (_, range) in &draws {
            assert!(range.start == next && range.end > range.start);
            next = range.end;
        }
        assert_eq!(next as usize, wide.len());
        let (close, draws, lamps) = look(14.0);
        assert!(!close.is_empty() && close.len() < wide.len());
        assert!(near_parts(&draws) > 0);
        assert_eq!(lamps.len(), 2 * close.len(), "before and behind each");
        let camera = Camera::new(terrain::point(1480.0, 1400.0), 300.0, 1600, 900);
        let all: Everyone = (&slots, &[], &[], &[], &[]);
        let (bare, _, _) = place(
            &FLEET,
            all,
            &mut Queues::default(),
            &camera,
            [5.0; 2],
            false,
        );
        assert_eq!(bare.len(), wide.len(), "missing colours hide nothing");
        assert!(bare.iter().all(|v| v.paint < 0.0 && v.band < 0.0));
    }
}
