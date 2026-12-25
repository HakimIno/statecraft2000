//! The cells whose ground is a wall of rock, each of which gets a finer skin near
//! the eye. `crag.wgsl` shapes it.
use crate::{camera::Camera, terrain};
use game_core::grid::{CELL_METRES, CELLS_PER_SIDE, CHUNK_SIDE, CHUNKS_PER_SIDE};
use std::ops::Range;
use wgpu::util::DeviceExt;

/// Squares along a side of a cell.
const FINE: u16 = 12;
/// Rise over run from which rock comes through. Matches `CRAG_FROM` in the shader.
const STEEP: f32 = 0.55;
/// Metres per pixel beyond which the skin lies below the ground everywhere. The
/// shader has it fade before.
const FAR: f32 = 1.5;
/// Metres that a skin may stand out from its cell or throw a shadow into view.
const MARGIN: f32 = 60.0;

pub(super) struct Crags {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
    cells: wgpu::Buffer,
    /// The place in `cells` of what each chunk has.
    chunks: Vec<Range<u32>>,
    shown: Vec<Range<u32>>,
}

impl Crags {
    pub(super) const VERTEX: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![0 => Float32x2];
    pub(super) const INSTANCE: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![1 => Uint32x2];
    pub(super) const STRIDES: [u64; 2] = [size_of::<[f32; 2]>() as u64, 8];

    pub(super) fn new(device: &wgpu::Device) -> Self {
        let side = FINE + 1;
        let vertices: Vec<[f32; 2]> = (0..side * side)
            .map(|i| [i % side, i / side].map(|v| f32::from(v) / f32::from(FINE)))
            .collect();
        let indices: Vec<u16> = (0..FINE * FINE)
            .flat_map(|i| {
                let a = i / FINE * side + i % FINE;
                let c = a + side;
                [a, c, a + 1, a + 1, c, c + 1]
            })
            .collect();
        let buffer = |label, contents, usage| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents,
                usage,
            })
        };
        let (cells, chunks) = Self::list(device);
        Self {
            vertices: buffer(
                "crag vertices",
                bytemuck::cast_slice(&vertices),
                wgpu::BufferUsages::VERTEX,
            ),
            indices: buffer(
                "crag indices",
                bytemuck::cast_slice(&indices),
                wgpu::BufferUsages::INDEX,
            ),
            count: indices.len() as u32,
            cells,
            chunks,
            shown: Vec::new(),
        }
    }

    fn list(device: &wgpu::Device) -> (wgpu::Buffer, Vec<Range<u32>>) {
        let (mut cells, chunks) = terrain::soundings(steep_cells);
        // A buffer cannot be empty.
        if cells.is_empty() {
            cells.push([0; 2]);
        }
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("crags"),
            contents: bytemuck::cast_slice(&cells),
            usage: wgpu::BufferUsages::VERTEX,
        });
        (buffer, chunks)
    }

    /// Another map is in play.
    pub(super) fn survey(&mut self, device: &wgpu::Device) {
        (self.cells, self.chunks) = Self::list(device);
    }

    /// Find the cells in view for one frame.
    pub(super) fn look(&mut self, camera: &Camera) {
        self.shown.clear();
        let (frustum, eye) = (camera.frustum(), camera.eye());
        let side = (CHUNK_SIDE * CELL_METRES) as f32;
        for (chunk, cells) in self.chunks.iter().enumerate() {
            if cells.is_empty() {
                continue;
            }
            let per_side = CHUNKS_PER_SIDE as usize;
            let [x, z] = [chunk % per_side, chunk / per_side].map(|v| v as f32 * side);
            let (low, high) = terrain::chunk_range(chunk);
            let min = [x - MARGIN, low - 10.0, z - MARGIN];
            let max = [x + side + MARGIN, high + 10.0, z + side + MARGIN];
            let gap = [0, 1, 2].map(|a| eye[a].clamp(min[a], max[a]) - eye[a]);
            let far = gap.iter().map(|g| g * g).sum::<f32>().sqrt();
            if far * camera.pixel_angle() > FAR || !frustum.intersects(min, max) {
                continue;
            }
            match self.shown.last_mut() {
                Some(last) if last.end == cells.start => last.end = cells.end,
                _ => self.shown.push(cells.clone()),
            }
        }
    }

    pub(super) fn draw(&self, pass: &mut wgpu::RenderPass<'_>, pipeline: &wgpu::RenderPipeline) {
        if self.shown.is_empty() {
            return;
        }
        pass.set_pipeline(pipeline);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_vertex_buffer(1, self.cells.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        for cells in &self.shown {
            pass.draw_indexed(0..self.count, 0, cells.clone());
        }
    }

    pub(super) fn draw_calls(&self) -> u32 {
        self.shown.len() as u32
    }

    pub(super) fn bytes(&self) -> u64 {
        self.vertices.size() + self.indices.size() + self.cells.size()
    }
}

/// How the ground rises east and south, evened out as `contour_height` does it.
fn rise(grid: &[[f32; 2]], [x, z]: [f32; 2]) -> [f32; 2] {
    const SIDE: usize = CELLS_PER_SIDE as usize + 1;
    let part = |v: f32| {
        let base = (v + 0.5).floor();
        let f = v - base;
        let (a, b) = (0.5 - f, 0.5 + f);
        (
            base as i32,
            [0.5 * a * a, 0.75 - f * f, 0.5 * b * b],
            [-a, -2.0 * f, b],
        )
    };
    let ((i, wx, dx), (j, wz, dz)) = (part(x), part(z));
    let mut out = [0.0; 2];
    for (b, row) in (j - 1..=j + 1).enumerate() {
        for (a, column) in (i - 1..=i + 1).enumerate() {
            let at = |v: i32| v.clamp(0, SIDE as i32 - 1) as usize;
            let h = grid[at(row) * SIDE + at(column)][0];
            out[0] += h * dx[a] * wz[b] / CELL_METRES as f32;
            out[1] += h * wx[a] * dz[b] / CELL_METRES as f32;
        }
    }
    out
}

/// The cells where any of the ground is so steep, chunk by chunk.
fn steep_cells(grid: &[[f32; 2]]) -> (Vec<[u32; 2]>, Vec<Range<u32>>) {
    const SIDE: usize = CELLS_PER_SIDE as usize + 1;
    /// Places along a side of a cell where it is measured.
    const PLACES: u32 = 4;
    let steep = |x: u32, z: u32| {
        // Nothing is steep in the middle of level ground.
        let around = |v: u32| (v.saturating_sub(1) as usize)..=(v as usize + 2).min(SIDE - 1);
        let (mut low, mut high) = (f32::INFINITY, f32::NEG_INFINITY);
        for k in around(z) {
            for &[ground, _] in &grid[k * SIDE + around(x).start()..=k * SIDE + around(x).end()] {
                (low, high) = (low.min(ground), high.max(ground));
            }
        }
        if high < 0.0 || high - low < STEEP * CELL_METRES as f32 {
            return false;
        }
        (0..=PLACES).any(|j| {
            (0..=PLACES).any(|i| {
                let at = |v: u32, k: u32| v as f32 + k as f32 / PLACES as f32;
                let [dx, dz] = rise(grid, [at(x, i), at(z, j)]);
                dx.hypot(dz) > STEEP
            })
        })
    };
    let mut cells = Vec::new();
    let chunks = (0..CHUNKS_PER_SIDE * CHUNKS_PER_SIDE).map(|chunk| {
        let first = cells.len() as u32;
        let (cx, cz) = (chunk % CHUNKS_PER_SIDE, chunk / CHUNKS_PER_SIDE);
        for z in cz * CHUNK_SIDE..(cz + 1) * CHUNK_SIDE {
            for x in cx * CHUNK_SIDE..(cx + 1) * CHUNK_SIDE {
                if steep(x, z) {
                    cells.push([x, z]);
                }
            }
        }
        first..cells.len() as u32
    });
    let chunks = chunks.collect();
    (cells, chunks)
}

#[cfg(test)]
mod tests {
    use super::*;
    use simulation::{FOUR_SEAS, Ground};

    #[test]
    fn rock_comes_through_only_where_nobody_builds() {
        let (cells, chunks) = terrain::soundings(steep_cells);
        assert_eq!(chunks.last().unwrap().end as usize, cells.len());
        assert!((3_000..80_000).contains(&cells.len()), "{}", cells.len());
        let open = cells.iter().filter(|&&[x, z]| {
            let cell = game_core::grid::Cell::new(x, z).unwrap();
            FOUR_SEAS.ground(cell) == Ground::Open
        });
        // At the foot and on the edge of a wall a corner of a cell may touch it.
        let open = open.count();
        assert!(open * 25 < cells.len(), "{open} of {}", cells.len());
    }

    #[test]
    fn the_shader_agrees_on_what_is_steep() {
        let shader = include_str!("crag.wgsl");
        assert!(shader.contains(&format!("const CRAG_FROM: f32 = {STEEP};")));
        let fades = format!("smoothstep(0.8, {FAR:?}, scale_at(p))");
        assert!(shader.contains(&fades), "{fades}");
    }
}
