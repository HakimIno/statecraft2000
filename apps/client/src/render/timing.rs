//! How long the graphics card spends on each pass, for the client profile.
use std::cell::RefCell;

const MOST: usize = 32;

/// Empty where the card cannot tell. Stamps then cost nothing.
pub struct Timing {
    set: Option<(wgpu::QuerySet, wgpu::Buffer, wgpu::Buffer)>,
    period: f32,
    names: RefCell<Vec<&'static str>>,
}

impl Timing {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let on = device.features().contains(wgpu::Features::TIMESTAMP_QUERY);
        let size = (MOST * 2 * size_of::<u64>()) as u64;
        let buffer = |usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("pass times"),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        Self {
            set: on.then(|| {
                (
                    device.create_query_set(&wgpu::QuerySetDescriptor {
                        label: Some("pass times"),
                        ty: wgpu::QueryType::Timestamp,
                        count: 2 * MOST as u32,
                    }),
                    buffer(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
                    buffer(wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST),
                )
            }),
            period: queue.get_timestamp_period(),
            names: RefCell::default(),
        }
    }

    /// The writes that time one pass. Passes of one name add up.
    pub fn stamp(&self, name: &'static str) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        let (query_set, i) = self.next(name)?;
        Some(wgpu::RenderPassTimestampWrites {
            query_set,
            beginning_of_pass_write_index: Some(i),
            end_of_pass_write_index: Some(i + 1),
        })
    }

    /// The same for a pass that draws nothing.
    pub fn stamp_work(&self, name: &'static str) -> Option<wgpu::ComputePassTimestampWrites<'_>> {
        let (query_set, i) = self.next(name)?;
        Some(wgpu::ComputePassTimestampWrites {
            query_set,
            beginning_of_pass_write_index: Some(i),
            end_of_pass_write_index: Some(i + 1),
        })
    }

    fn next(&self, name: &'static str) -> Option<(&wgpu::QuerySet, u32)> {
        let (set, ..) = self.set.as_ref()?;
        let mut names = self.names.borrow_mut();
        let i = 2 * names.len() as u32;
        (names.len() < MOST).then(|| {
            names.push(name);
            (set, i)
        })
    }

    pub fn begin(&self) {
        self.names.borrow_mut().clear();
    }

    pub fn finish(&self, encoder: &mut wgpu::CommandEncoder) {
        let count = 2 * self.names.borrow().len() as u32;
        if let Some((set, resolved, read)) = &self.set
            && count > 0
        {
            encoder.resolve_query_set(set, 0..count, resolved, 0);
            encoder.copy_buffer_to_buffer(resolved, 0, read, 0, u64::from(count) * 8);
        }
    }

    /// Milliseconds by pass of the last frame. Waits for the card.
    pub fn read(&self, device: &wgpu::Device) -> Vec<(&'static str, f64)> {
        let names = self.names.borrow();
        let Some((.., read)) = self.set.as_ref().filter(|_| !names.is_empty()) else {
            return Vec::new();
        };
        read.map_async(wgpu::MapMode::Read, .., |_| {});
        if device.poll(wgpu::PollType::wait_indefinitely()).is_err() {
            return Vec::new();
        }
        let mut out: Vec<(&'static str, f64)> = Vec::new();
        if let Ok(mapped) = read.get_mapped_range(..) {
            let ticks: Vec<u64> = bytemuck::pod_collect_to_vec(&mapped);
            for (name, t) in names.iter().zip(ticks.chunks(2)) {
                let ms = t[1].saturating_sub(t[0]) as f64 * f64::from(self.period) / 1e6;
                match out.iter_mut().find(|(n, _)| n == name) {
                    Some((_, total)) => *total += ms,
                    None => out.push((name, ms)),
                }
            }
        }
        read.unmap();
        out
    }
}
