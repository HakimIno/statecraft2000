//! Floor plans: closed outlines in metres, with X to the right and Z toward the
//! street. Seen from outside, each side runs from left to right.

pub type Point = [f32; 2];
pub type Outline = Vec<Point>;

pub fn rect(w: f32, d: f32) -> Outline {
    let (x, z) = (w * 0.5, d * 0.5);
    vec![[-x, z], [x, z], [x, -z], [-x, -z]]
}

/// A rectangle whose corners are cut or rounded: front left, front right, back
/// right, back left. One step cuts a corner straight.
pub fn soft(w: f32, d: f32, radius: [f32; 4], steps: usize) -> Outline {
    let most = w.min(d) * 0.5 - 0.05;
    let mut out = Vec::new();
    for (i, [x, z]) in rect(w, d).into_iter().enumerate() {
        let r = radius[i].min(most);
        if r < 0.05 {
            out.push([x, z]);
            continue;
        }
        let middle = [x - r * x.signum(), z - r * z.signum()];
        // Clockwise from the left side, seen from above with the street below.
        let from = std::f32::consts::FRAC_PI_2 * (2.0 - i as f32);
        for k in 0..=steps {
            let a = from - std::f32::consts::FRAC_PI_2 * k as f32 / steps as f32;
            out.push([middle[0] + r * a.cos(), middle[1] + r * a.sin()]);
        }
    }
    out
}

pub fn round(w: f32, d: f32, radius: f32) -> Outline {
    soft(w, d, [radius; 4], 5)
}

/// A lens or an oval: `edge` of one is a circle, more is closer to a rectangle.
pub fn oval(w: f32, d: f32, edge: f32, steps: usize) -> Outline {
    (0..steps)
        .map(|k| {
            let a = std::f32::consts::TAU * (0.5 - k as f32 / steps as f32);
            let bend = |v: f32| v.signum() * v.abs().powf(1.0 / edge);
            [w * 0.5 * bend(a.cos()), d * 0.5 * bend(a.sin())]
        })
        .collect()
}

/// An L that keeps its front and one side and leaves a corner behind open.
pub fn ell(w: f32, d: f32, wing: f32, deep: f32, right: bool) -> Outline {
    let (x, z) = (w * 0.5, d * 0.5);
    if right {
        let (a, b) = (x - wing, z - deep);
        vec![[-x, z], [x, z], [x, -z], [a, -z], [a, b], [-x, b]]
    } else {
        let (a, b) = (-x + wing, z - deep);
        vec![[-x, z], [x, z], [x, b], [a, b], [a, -z], [-x, -z]]
    }
}

/// A U around a court that opens to the back.
pub fn horseshoe(w: f32, d: f32, wing: f32, deep: f32) -> Outline {
    let (x, z) = (w * 0.5, d * 0.5);
    let (a, b) = (x - wing, z - deep);
    vec![
        [-x, z],
        [x, z],
        [x, -z],
        [a, -z],
        [a, b],
        [-a, b],
        [-a, -z],
        [-x, -z],
    ]
}

/// A slab of flats. Around each stair, two living rooms step back between
/// upright frames, on both long sides.
pub fn flats(w: f32, d: f32, stairs: usize, back: f32) -> Outline {
    let (x, z) = (w * 0.5, d * 0.5);
    let unit = w / stairs as f32;
    // Shares of a unit where the wall steps back and out again.
    let bays = [[0.07, 0.40], [0.60, 0.93]];
    let mut front = vec![[-x, z]];
    for k in 0..stairs {
        for [a, b] in bays {
            let [a, b] = [a, b].map(|s| -x + unit * (k as f32 + s));
            front.extend([[a, z], [a, z - back], [b, z - back], [b, z]]);
        }
    }
    front.push([x, z]);
    let rear: Outline = front.iter().map(|[x, z]| [-x, -z]).collect();
    front.into_iter().chain(rear).collect()
}

/// A cross with four short wings, as towers of flats have.
pub fn cross(w: f32, d: f32, notch: f32) -> Outline {
    let (x, z) = (w * 0.5, d * 0.5);
    let (a, b) = (x - notch, z - notch);
    vec![
        [-a, z],
        [a, z],
        [a, b],
        [x, b],
        [x, -b],
        [a, -b],
        [a, -z],
        [-a, -z],
        [-a, -b],
        [-x, -b],
        [-x, b],
        [-a, b],
    ]
}

pub fn moved(o: &[Point], x: f32, z: f32) -> Outline {
    o.iter().map(|p| [p[0] + x, p[1] + z]).collect()
}

pub fn turned(o: &[Point], by: f32) -> Outline {
    let (s, c) = by.sin_cos();
    o.iter()
        .map(|[x, z]| [x * c + z * s, z * c - x * s])
        .collect()
}

pub fn scaled(o: &[Point], x: f32, z: f32) -> Outline {
    o.iter().map(|p| [p[0] * x, p[1] * z]).collect()
}

/// The middle of the box around an outline.
pub fn centre(o: &[Point]) -> Point {
    let (mut low, mut high) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
    for p in o {
        for a in 0..2 {
            low[a] = low[a].min(p[a]);
            high[a] = high[a].max(p[a]);
        }
    }
    [0, 1].map(|a| (low[a] + high[a]) * 0.5)
}

/// Smaller or larger around its own middle.
pub fn scaled_about(o: &[Point], by: f32) -> Outline {
    let [x, z] = centre(o);
    o.iter()
        .map(|p| [x + (p[0] - x) * by, z + (p[1] - z) * by])
        .collect()
}

/// The way out of the building from the side that starts at a corner.
pub fn outward(o: &[Point], i: usize) -> Point {
    let (a, b) = (o[i], o[(i + 1) % o.len()]);
    let (x, z) = (b[0] - a[0], b[1] - a[1]);
    let long = x.hypot(z).max(1e-6);
    [-z / long, x / long]
}

/// The outline moved outward by some metres, or inward if negative. Each corner
/// keeps its place in the list. Where a side becomes too short to be there, its
/// two corners meet.
pub fn grown(o: &[Point], by: f32) -> Outline {
    let n = o.len();
    let mut stays = vec![true; n];
    loop {
        let near = |from: usize, step: usize| {
            (0..n)
                .map(|k| (from + k * step) % n)
                .find(|&i| stays[i])
                .unwrap_or(from)
        };
        let corner = |i: usize| {
            // The sides before and after it that are still there.
            let (p, q) = (near((i + n - 1) % n, n - 1), near(i, 1));
            let (a, b) = (outward(o, p), outward(o, q));
            // Along the bisector, but never far past a sharp corner.
            let fit = 1.0 + a[0] * b[0] + a[1] * b[1];
            if (p + 1) % n == q {
                let sum = [a[0] + b[0], a[1] + b[1]];
                return Some([0, 1].map(|k| o[i][k] + sum[k] / fit.max(0.4) * by));
            }
            // Where the two lines cross.
            let far = |i: usize, n: Point| n[0] * o[i][0] + n[1] * o[i][1] + by;
            let (s, t) = (far(p, a), far(q, b));
            let turn = a[0] * b[1] - a[1] * b[0];
            (turn.abs() > 1e-4)
                .then(|| [(s * b[1] - t * a[1]) / turn, (t * a[0] - s * b[0]) / turn])
        };
        let Some(out) = (0..n).map(corner).collect::<Option<Outline>>() else {
            break;
        };
        // How far a side runs backward.
        let back = |i: usize| {
            let (a, b, c, d) = (o[i], o[(i + 1) % n], out[i], out[(i + 1) % n]);
            -((b[0] - a[0]) * (d[0] - c[0]) + (b[1] - a[1]) * (d[1] - c[1]))
                / length(a, b).max(1e-6)
        };
        let worst = (0..n)
            .filter(|&i| stays[i])
            .max_by(|&i, &j| back(i).total_cmp(&back(j)));
        match worst {
            Some(i) if back(i) > 1e-4 => stays[i] = false,
            _ => return out,
        }
        if stays.iter().filter(|s| **s).count() < 3 {
            break;
        }
    }
    // Nothing is left of it but its middle.
    scaled_about(o, 0.02)
}

/// Without corners that lie on the one before.
pub fn distinct(o: &[Point]) -> Outline {
    let n = o.len();
    let apart = |i: usize| length(o[(i + n - 1) % n], o[i]) > 1e-3;
    (0..n).filter(|&i| apart(i)).map(|i| o[i]).collect()
}

pub fn length(a: Point, b: Point) -> f32 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

/// Twice the area to the left of a path through three points.
fn side(a: Point, b: Point, c: Point) -> f32 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

pub fn area(o: &[Point]) -> f32 {
    let mut sum = 0.0;
    for (i, a) in o.iter().enumerate() {
        let b = o[(i + 1) % o.len()];
        sum += a[0] * b[1] - b[0] * a[1];
    }
    sum.abs() * 0.5
}

/// Whether a point lies inside.
pub fn holds(o: &[Point], p: Point) -> bool {
    let mut inside = false;
    for (i, a) in o.iter().enumerate() {
        let b = o[(i + 1) % o.len()];
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            inside = !inside;
        }
    }
    inside
}

/// The triangles of a flat roof, by corner, as seen from above. It cuts one ear
/// after another, which is enough for a plan of a few dozen corners.
pub fn triangles(o: &[Point]) -> Vec<[usize; 3]> {
    let mut left: Vec<usize> = (0..o.len()).collect();
    let mut out = Vec::with_capacity(o.len());
    while left.len() > 3 {
        let n = left.len();
        let ear = (0..n).find(|&i| {
            let [a, b, c] = [left[(i + n - 1) % n], left[i], left[(i + 1) % n]];
            // Outlines run clockwise in X and Z.
            side(o[a], o[b], o[c]) < -1e-6
                && left.iter().all(|&p| {
                    let inside = |u: usize, v: usize| side(o[u], o[v], o[p]) <= 0.0;
                    p == a || p == b || p == c || !(inside(a, b) && inside(b, c) && inside(c, a))
                })
        });
        // Corners in one line leave no ear but also no area.
        let i = ear.unwrap_or(0);
        out.push([left[(i + n - 1) % n], left[i], left[(i + 1) % n]]);
        left.remove(i);
    }
    if let [a, b, c] = left[..] {
        out.push([a, b, c]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Vec<Outline> {
        vec![
            rect(30.0, 20.0),
            round(30.0, 20.0, 4.0),
            soft(30.0, 20.0, [0.0, 6.0, 0.0, 2.0], 1),
            oval(30.0, 20.0, 1.0, 24),
            oval(30.0, 20.0, 2.2, 24),
            ell(30.0, 24.0, 12.0, 11.0, true),
            ell(30.0, 24.0, 12.0, 11.0, false),
            horseshoe(30.0, 24.0, 8.0, 10.0),
            flats(30.0, 14.0, 2, 1.3),
            cross(24.0, 22.0, 5.0),
        ]
    }

    #[test]
    fn plans_run_one_way_and_their_triangles_cover_them() {
        for o in all() {
            // Every side faces away from the inside.
            for i in 0..o.len() {
                let (a, b, n) = (o[i], o[(i + 1) % o.len()], outward(&o, i));
                let just_out = [
                    (a[0] + b[0]) * 0.5 + n[0] * 0.01,
                    (a[1] + b[1]) * 0.5 + n[1] * 0.01,
                ];
                assert!(!holds(&o, just_out), "{o:?} side {i}");
            }
            let sum: f32 = triangles(&o).iter().map(|t| area(&t.map(|i| o[i]))).sum();
            assert!((sum - area(&o)).abs() < 0.01 * sum, "{o:?}");
            assert!(area(&grown(&o, 0.5)) > area(&o) && area(&grown(&o, -0.5)) < area(&o));
        }
    }

    #[test]
    fn a_smaller_outline_never_crosses_itself() {
        for o in [
            round(12.0, 9.0, 0.3),
            soft(14.0, 10.0, [5.0, 0.3, 5.0, 0.3], 5),
            rect(12.0, 9.0),
        ] {
            for by in [-0.35, -0.9, -2.2, -4.0] {
                let small = grown(&o, by);
                assert_eq!(small.len(), o.len());
                let small = distinct(&small);
                let sum: f32 = triangles(&small)
                    .iter()
                    .map(|t| area(&t.map(|i| small[i])))
                    .sum();
                assert!((sum - area(&small)).abs() < 0.01 * sum, "{by} {small:?}");
                for p in &small {
                    assert!(holds(&grown(&o, 0.01), *p));
                }
            }
            // One that is far too small leaves its middle.
            assert!(area(&grown(&o, -8.0)) < 0.2);
        }
    }
}
