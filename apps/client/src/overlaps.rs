//! Finds faces of a mesh that lie in the same place. The graphics card shows now
//! one and now the other of them, so the building blinks as the camera moves.
//! What the client makes itself has none, which a test checks. Those in files
//! are moved apart when they are loaded.
use crate::{
    camera::{Vec3, cross, dot, normalize, sub},
    models::ModelVertex,
};
use std::collections::BTreeMap;

/// Faces closer than this fight for the same pixels, in metres.
const GAP: f32 = 0.006;
/// How far a face is moved out of the one that it shares a place with.
const LIFT: f32 = 0.015;
/// Smaller patches than this are not seen, in square metres.
const LEAST: f32 = 0.02;

struct Face {
    corners: [Vec3; 3],
    normal: Vec3,
    /// How far its plane lies from the middle.
    away: f32,
    /// The two axes along which it is widest.
    axes: [usize; 2],
    low: [f32; 2],
    high: [f32; 2],
    triangle: usize,
}

#[derive(Clone, Debug)]
#[cfg_attr(not(test), expect(dead_code, reason = "tests tell where they are"))]
pub struct Overlap {
    pub area: f32,
    pub at: Vec3,
    pub normal: Vec3,
    /// Which two triangles of the mesh they are.
    pub triangles: [usize; 2],
}

fn area(p: &[[f32; 2]]) -> f32 {
    let n = p.len();
    let twice = (0..n).map(|i| {
        let (a, b) = (p[i], p[(i + 1) % n]);
        a[0] * b[1] - a[1] * b[0]
    });
    twice.sum::<f32>() * 0.5
}

/// What two triangles share.
fn shared(a: &[[f32; 2]; 3], b: &[[f32; 2]; 3]) -> Vec<[f32; 2]> {
    let mut b = *b;
    if area(&b) < 0.0 {
        b.swap(1, 2);
    }
    let mut left = a.to_vec();
    for i in 0..3 {
        let (p, q) = (b[i], b[(i + 1) % 3]);
        let side = |r: [f32; 2]| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
        let old = std::mem::take(&mut left);
        for (k, &r) in old.iter().enumerate() {
            let s = old[(k + 1) % old.len()];
            let (u, v) = (side(r), side(s));
            if u >= 0.0 {
                left.push(r);
            }
            if (u >= 0.0) != (v >= 0.0) {
                let t = u / (u - v);
                left.push([0, 1].map(|c| r[c] + (s[c] - r[c]) * t));
            }
        }
        if left.len() < 3 {
            return Vec::new();
        }
    }
    left
}

pub fn find(vertices: &[ModelVertex], indices: &[u16]) -> Vec<Overlap> {
    // Faces by the way they look, whichever side that is.
    let mut planes: BTreeMap<[i32; 3], Vec<Face>> = BTreeMap::new();
    for (triangle, t) in indices.as_chunks::<3>().0.iter().enumerate() {
        let corners = [0, 1, 2].map(|i| vertices[usize::from(t[i])].position);
        let way = cross(sub(corners[1], corners[0]), sub(corners[2], corners[0]));
        if dot(way, way).sqrt() * 0.5 < LEAST {
            continue;
        }
        let mut normal = normalize(way);
        let widest = (0..3)
            .max_by(|&a, &b| normal[a].abs().total_cmp(&normal[b].abs()))
            .unwrap_or(0);
        if normal[widest] < 0.0 {
            normal = normal.map(|v| -v);
        }
        let axes = [(widest + 1) % 3, (widest + 2) % 3];
        let ends = |pick: fn(f32, f32) -> f32, from: f32| {
            axes.map(|a| corners.iter().map(|c| c[a]).fold(from, pick))
        };
        let face = Face {
            corners,
            normal,
            away: dot(normal, corners[0]),
            axes,
            low: ends(f32::min, f32::INFINITY),
            high: ends(f32::max, f32::NEG_INFINITY),
            triangle,
        };
        let key = normal.map(|v| (v * 50.0).round() as i32);
        planes.entry(key).or_default().push(face);
    }
    let mut out = Vec::new();
    for faces in planes.values_mut() {
        faces.sort_by(|a, b| a.away.total_cmp(&b.away));
        for (i, a) in faces.iter().enumerate() {
            for b in faces[i + 1..].iter().take_while(|b| b.away - a.away < 0.2) {
                let apart = (0..2)
                    .any(|k| a.low[k] > b.high[k] - 0.01 || b.low[k] > a.high[k] - 0.01)
                    || a.axes != b.axes;
                // Planes that slope alike still part a long way from the middle.
                let gap = |f: &Face, o: &Face| {
                    let off = |c: &Vec3| (dot(f.normal, *c) - f.away).abs();
                    o.corners.iter().map(off).fold(0.0, f32::max)
                };
                if apart || gap(a, b).min(gap(b, a)) > GAP {
                    continue;
                }
                let flat = |f: &Face| f.corners.map(|c| f.axes.map(|k| c[k]));
                let common = shared(&flat(a), &flat(b));
                let size = if common.len() > 2 {
                    area(&common).abs()
                } else {
                    0.0
                };
                if size > LEAST {
                    let n = common.len() as f32;
                    let mut at = [0.0; 3];
                    for p in &common {
                        at[a.axes[0]] += p[0] / n;
                        at[a.axes[1]] += p[1] / n;
                    }
                    let rest = 3 - a.axes[0] - a.axes[1];
                    let known = a.axes.iter().map(|&k| a.normal[k] * at[k]).sum::<f32>();
                    at[rest] = (a.away - known) / a.normal[rest];
                    out.push(Overlap {
                        area: size,
                        at,
                        normal: a.normal,
                        triangles: [a.triangle, b.triangle],
                    });
                }
            }
        }
    }
    out
}

/// The way a face is painted to look.
fn facing(vertices: &[ModelVertex], t: [u16; 3]) -> Vec3 {
    vertices[usize::from(t[0])].normal[..3]
        .iter()
        .map(|&v| f32::from(v) / 127.0)
        .collect::<Vec<_>>()
        .try_into()
        .expect("three axes")
}

/// Whether both faces of an overlap look the same way. Two that look at each
/// other are where one part stands on another, and nobody sees them.
pub fn alike(vertices: &[ModelVertex], indices: &[u16], o: &Overlap) -> bool {
    let all = indices.as_chunks::<3>().0;
    let [a, b] = o.triangles.map(|t| facing(vertices, all[t]));
    dot(a, b) > 0.8
}

/// Move faces that share a place apart: the smaller one a little outward, so
/// that a sign stays on its wall. It changes no texture and no part's order.
pub fn part(vertices: &mut [ModelVertex], indices: &[u16]) {
    // A face may land on the next one, so look again.
    for _ in 0..4 {
        if !step(vertices, indices) {
            break;
        }
    }
}

/// Whether anything moved.
fn step(vertices: &mut [ModelVertex], indices: &[u16]) -> bool {
    let all = indices.as_chunks::<3>().0;
    let found: Vec<[usize; 2]> = find(vertices, indices)
        .iter()
        .filter(|o| alike(vertices, indices, o))
        .map(|o| o.triangles)
        .collect();
    if found.is_empty() {
        return false;
    }
    // Triangles with a common corner that look the same way are one face.
    let mut parent: Vec<usize> = (0..vertices.len()).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    for t in all {
        let a = root(&mut parent, usize::from(t[0]));
        for &corner in &t[1..] {
            let b = root(&mut parent, usize::from(corner));
            parent[b] = a;
        }
    }
    let mut size: BTreeMap<usize, f32> = BTreeMap::new();
    for t in all {
        let [a, b, c] = t.map(|i| vertices[usize::from(i)].position);
        let way = cross(sub(b, a), sub(c, a));
        *size
            .entry(root(&mut parent, usize::from(t[0])))
            .or_default() += dot(way, way).sqrt();
    }
    let mut below: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for pair in found {
        let [a, b] = pair.map(|t| root(&mut parent, usize::from(all[t][0])));
        // The later one lies on top of one as large.
        let on_top = |a: usize, b: usize| size[&a].total_cmp(&size[&b]).then(b.cmp(&a)).is_lt();
        if a != b {
            let (top, under) = if on_top(a, b) { (a, b) } else { (b, a) };
            below.entry(top).or_default().push(under);
        }
    }
    // Largest first, so that what lies below a face has its height already.
    let mut order: Vec<usize> = below.keys().copied().collect();
    order.sort_by(|a, b| size[b].total_cmp(&size[a]).then(a.cmp(b)));
    let mut lifts: BTreeMap<usize, f32> = BTreeMap::new();
    for face in order {
        let highest = below[&face]
            .iter()
            .map(|f| lifts.get(f).copied().unwrap_or(0.0))
            .fold(0.0, f32::max);
        lifts.insert(face, highest + LIFT);
    }
    for (i, v) in vertices.iter_mut().enumerate() {
        if let Some(&by) = lifts.get(&root(&mut parent, i)) {
            for a in 0..3 {
                v.position[a] += f32::from(v.normal[a]) / 127.0 * by;
            }
        }
    }
    !lifts.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faces_in_one_place_are_found_and_others_are_not() {
        let square = |half: f32, y: f32| {
            [[-half, half], [half, half], [half, -half], [-half, -half]].map(|[x, z]| ModelVertex {
                position: [x, y, z],
                normal: [0, 127, 0, 0],
                color: [255; 4],
                uv: [x, z],
                finish: [0; 4],
            })
        };
        let indices = [0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7];
        let two = |gap: f32| [square(2.0, 3.0), square(0.5, 3.0 + gap)].concat();
        let overlapping = |vertices: &[ModelVertex]| {
            let found = find(vertices, &indices);
            found.iter().map(|o| o.area).sum::<f32>()
        };
        assert!((overlapping(&two(0.0)) - 1.0).abs() < 1e-3);
        assert_eq!(overlapping(&two(0.05)), 0.0);
        // The small one goes up, and the large one stays.
        let mut vertices = two(0.0);
        part(&mut vertices, &indices);
        assert_eq!(overlapping(&vertices), 0.0);
        assert_eq!(vertices[0].position[1], 3.0);
        assert!((vertices[4].position[1] - 3.015).abs() < 1e-3);
    }
}
