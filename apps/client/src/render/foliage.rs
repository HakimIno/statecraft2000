//! Reusable crowns and arching palm fronds in unit tree coordinates.
use super::Vertex;

#[derive(Default)]
struct Plant {
    vertices: Vec<Vertex>,
    indices: Vec<u16>,
}

impl Plant {
    fn ring(&mut self, center: [f32; 3], radius: f32, normal_y: f32, first: bool) {
        let [x, y, z] = center;
        let start = self.vertices.len() as u16;
        for j in 0..7 {
            let theta = j as f32 * std::f32::consts::TAU / 7.;
            let (s, c) = theta.sin_cos();
            self.vertices.push(Vertex {
                position: [x + radius * c, y, z + radius * s],
                normal: [c, normal_y, s],
            });
            if !first {
                let a = start - 7 + j;
                let b = start - 7 + (j + 1) % 7;
                self.indices.extend([a, a + 7, b, b, a + 7, b + 7]);
            }
        }
    }
}

pub(super) fn tree(detailed: bool) -> (Vec<Vertex>, Vec<u16>) {
    let mut p = Plant::default();
    p.ring([0., -0.08, 0.], 0.055, 0., true);
    p.ring([0., 0.65, 0.], 0.024, 0., false);
    let count = if detailed { 13 } else { 3 };
    for k in 0..count {
        let t = k as f32 / count as f32;
        let (s, c) = (k as f32 * 2.4).sin_cos();
        let dist = 0.69 * t.sqrt();
        let r = if detailed {
            0.52 - 0.21 * t
        } else {
            0.77 - 0.46 * t
        };
        let y = 0.79 - 0.31 * t + 0.065 * s;
        let mut ring = |h, w, tilt, start| {
            p.ring([c * dist, y + h * r, s * dist], w * r, tilt, start);
        };
        // Near crowns are round below, where people look up at them.
        ring(if detailed { -0.38 } else { -0.48 }, 0., -1., true);
        if detailed {
            ring(-0.31, 0.62, -0.9, false);
        }
        ring(-0.10, 0.95, -0.25, false);
        ring(0.18, 0.79, 0.78, false);
        if detailed {
            ring(0.34, 0.45, 1.6, false);
        }
        ring(0.43, 0., 2., false);
    }
    (p.vertices, p.indices)
}

pub(super) fn palm() -> (Vec<Vertex>, Vec<u16>) {
    let mut p = Plant::default();
    for j in 0..=6 {
        let t = j as f32 / 6.;
        p.ring([0.12 * t * t, t * 0.79, 0.], 0.061 - 0.031 * t, 0., j == 0);
    }
    for k in 0..19 {
        let (s, c) = (k as f32 * 2.4).sin_cos();
        let rank = k as f32 / 19.;
        let start = p.vertices.len() as u16;
        for j in 0..=12 {
            let t = j as f32 / 12.;
            let dist = t * (0.57 + 0.54 * rank);
            let height = 0.79 + t * (0.77 - 0.36 * rank) - t * t * 0.64;
            let width = (std::f32::consts::PI * t).sin() * if j % 2 == 0 { 0.18 } else { 0.105 };
            for side in [-1., 0., 1.] {
                let u = width * side;
                p.vertices.push(Vertex {
                    position: [
                        0.12 + dist * c - u * s,
                        height - 0.31 * u.abs(),
                        dist * s + u * c,
                    ],
                    normal: [c * t - s * side, 1.1 - rank * 0.8, s * t + c * side],
                });
            }
            if j > 0 {
                for edge in 0..2 {
                    let a = start + 3 * (j - 1) + edge;
                    p.indices.extend([a, a + 1, a + 3, a + 3, a + 1, a + 4]);
                }
            }
        }
    }
    (p.vertices, p.indices)
}
