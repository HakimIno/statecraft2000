//! The pitched roofs of houses: what lies on them, their ridges and hips, and the gutters
//! below. Tiles have rolls and metal has seams that stand out, so their edges are never
//! straight lines, while the pictures give each tile its shade.
use super::kit::{HomeKit, Ledge, Mat, WallFrame};
use crate::{
    camera::{Vec3, cross, dot, normalize, sub},
    models::{self, Coat, Part},
};

/// Metres that a roof is thick at its edges.
const THICK: f32 = 0.14;

/// What lies on a slope.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Cover {
    /// Tiles whose rolls run up the slope.
    Rolls,
    /// Sheets of metal with folded seams between them.
    Seams,
    Plain,
}

impl Cover {
    fn of(m: Mat) -> Self {
        if m.layer == Mat::TILES.layer {
            Self::Rolls
        } else if m.layer == Mat::SEAM.layer {
            Self::Seams
        } else {
            Self::Plain
        }
    }
}

/// How high a curved roof is, as a part of its rise, at some part of the way from its
/// ridge, 0, to its eave, 1.
pub fn bend(out: f32) -> f32 {
    let up = (1.0 - out).clamp(0.0, 1.0);
    0.55 * up + 0.45 * up.powf(2.2)
}

/// The look of a pitched roof: what covers it, the wall below its gables and its edges.
#[derive(Clone, Copy)]
pub struct Coats {
    pub roof: Mat,
    pub wall: Mat,
    pub trim: Mat,
    /// Old roofs let the rain fall from their tiles.
    pub gutters: bool,
}

/// Where a roof with two slopes lies: the middle, and whether its ridge runs toward the
/// street instead of along it.
#[derive(Clone, Copy)]
struct Place {
    at: [f32; 2],
    turned: bool,
}

impl Place {
    /// A point so far along the ridge, so far out from it, and so high.
    fn point(self, along: f32, out: f32, y: f32) -> Vec3 {
        let [x, z] = self.at;
        if self.turned {
            [x + out, y, z - along]
        } else {
            [x + along, y, z + out]
        }
    }
}

fn add(a: Vec3, b: Vec3, much: f32) -> Vec3 {
    [0, 1, 2].map(|i| a[i] + b[i] * much)
}

fn mix(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

fn long(a: Vec3, b: Vec3) -> f32 {
    let d = sub(b, a);
    dot(d, d).sqrt()
}

impl HomeKit {
    /// One face of a roof with what lies on it. It is given by its two sides from the eave
    /// upward, the left one first as seen from outside, which may meet at the top.
    fn slope(&mut self, left: &[Vec3], right: &[Vec3], m: Mat) {
        let across = normalize(sub(right[0], left[0]));
        let along = |p: Vec3| dot(p, across);
        let steps = left.len() - 1;
        // The way up on each step, and the metres to it from the eave.
        let mut ways = Vec::with_capacity(steps);
        let mut high = vec![0.0];
        for pair in left.windows(2) {
            let d = sub(pair[1], pair[0]);
            let d = add(d, across, -dot(d, across));
            let far = dot(d, d).sqrt().max(1e-4);
            ways.push(d.map(|v| v / far));
            high.push(high[high.len() - 1] + far);
        }
        let faces: Vec<Vec3> = ways.iter().map(|&w| normalize(cross(across, w))).collect();
        let normals: Vec<Vec3> = (0..=steps)
            .map(|i| normalize(add(faces[i.max(1) - 1], faces[i.min(steps - 1)], 1.0)))
            .collect();
        // Courses begin at the eave, so the lowest tile is a whole one.
        let laid = |p: Vec3, up: f32| [along(p) / m.metres, -up / m.metres];
        for i in 0..steps {
            let low =
                [left[i], right[i]].map(|p| self.push_vert(p, normals[i], laid(p, high[i]), m));
            let top = [right[i + 1], left[i + 1]]
                .map(|p| self.push_vert(p, normals[i + 1], laid(p, high[i + 1]), m));
            self.face(&[low[0], low[1], top[0]]);
            if long(left[i + 1], right[i + 1]) > 1e-3 {
                self.face(&[low[0], top[0], top[1]]);
            }
        }

        let (period, first) = match Cover::of(m) {
            Cover::Rolls => (m.metres / 10.0, 0.22),
            Cover::Seams => (m.metres / 4.0, 0.5),
            Cover::Plain => return,
        };
        // The way of a line up the slope, with its height at each step, until it meets a side.
        let climb = |s: f32| {
            let mut path = vec![(add(left[0], across, s - along(left[0])), 0.0, 0)];
            for i in 0..steps {
                let [a, b] = [i, i + 1].map(|i| [along(left[i]), along(right[i])]);
                let end = add(left[i + 1], across, s - along(left[i + 1]));
                if b[0] <= s && s <= b[1] {
                    path.push((end, high[i + 1], i + 1));
                    continue;
                }
                let side = usize::from(s > b[1]);
                let t = ((s - a[side]) / (b[side] - a[side])).clamp(0.0, 1.0);
                let start = add(left[i], across, s - along(left[i]));
                path.push((
                    mix(start, end, t),
                    high[i] + (high[i + 1] - high[i]) * t,
                    i + 1,
                ));
                break;
            }
            path
        };
        let ends = [along(left[0]), along(right[0])];
        let from = ((ends[0] + 0.07) / period - first).ceil() as i32;
        let to = ((ends[1] - 0.07) / period - first).floor() as i32;
        for k in from..=to {
            let s = (k as f32 + first) * period;
            if climb(s).last().is_none_or(|top| top.1 < 0.12) {
                continue;
            }
            if Cover::of(m) == Cover::Seams {
                self.seam(&climb(s), across, &normals);
            } else {
                self.roll(&climb, s, (across, ways[0]), &normals, m);
            }
        }
    }

    /// A roll of tiles up a slope. The picture shades it, so its normals are those of the
    /// slope. Its lowest tile reaches a little over the eave and has a round end.
    fn roll(
        &mut self,
        climb: &impl Fn(f32) -> Vec<(Vec3, f32, usize)>,
        s: f32,
        (across, way): (Vec3, Vec3),
        normals: &[Vec3],
        m: Mat,
    ) {
        const HIGH: f32 = 0.055;
        const OVER: f32 = 0.035;
        let half = m.metres * 0.022;
        let shape = [
            (-1.0, 0.0),
            (-0.62, 0.78),
            (0.0, 1.0),
            (0.62, 0.78),
            (1.0, 0.0),
        ];
        let mut last: Option<Vec<u16>> = None;
        let mut end = Vec::new();
        for (side, up) in shape {
            let mut path = climb(s + side * half);
            path[0].0 = add(path[0].0, way, -OVER);
            path[0].1 = -OVER;
            end.push(add(path[0].0, normals[0], up * HIGH));
            let line: Vec<u16> = path
                .iter()
                .map(|&(p, high, step)| {
                    let p = add(p, normals[step], up * HIGH);
                    let uv = [dot(p, across) / m.metres, -high.max(0.0) / m.metres];
                    self.push_vert(p, normals[step], uv, m)
                })
                .collect();
            if let Some(last) = &last {
                for i in 0..line.len().min(last.len()) - 1 {
                    self.face(&[last[i], line[i], line[i + 1]]);
                    self.face(&[last[i], line[i + 1], last[i + 1]]);
                }
            }
            last = Some(line);
        }
        let ends = Mat::SMOOTH.roof().open(190);
        let out = way.map(|v| -v);
        let end: Vec<u16> = end
            .into_iter()
            .map(|p| self.push_vert(p, out, [p[0] + p[2], p[1]], ends))
            .collect();
        for i in 1..end.len() - 1 {
            self.face(&[end[0], end[i + 1], end[i]]);
        }
    }

    /// A folded seam between two sheets.
    fn seam(&mut self, path: &[(Vec3, f32, usize)], across: Vec3, normals: &[Vec3]) {
        const HALF: f32 = 0.013;
        const HIGH: f32 = 0.040;
        let m = Mat::SMOOTH.roof();
        for pair in path.windows(2) {
            let [a, b] = [0, 1].map(|i| {
                let (p, _, step) = pair[i];
                let top = add(p, normals[step], HIGH);
                [p, top].map(|p| [-HALF, HALF].map(|side| add(p, across, side)))
            });
            self.quad([b[0][0], a[0][0], a[1][0], b[1][0]], m);
            self.quad([a[0][1], b[0][1], b[1][1], a[1][1]], m);
            self.quad([a[1][0], a[1][1], b[1][1], b[1][0]], m);
        }
    }

    /// Round tiles that lie over each other along a line, from its lower end.
    fn caps(&mut self, path: &[Vec3], r: f32, piece: f32) {
        const SIDES: usize = 6;
        let ring = |c: Vec3, way: Vec3, r: f32| -> Vec<(Vec3, Vec3)> {
            let side = normalize(cross(way, [0.0, 1.0, 0.0]));
            let up = cross(side, way);
            (0..=SIDES)
                .map(|j| {
                    let turn = (j as f32 / SIDES as f32 - 0.5) * 3.4;
                    let n = [0, 1, 2].map(|i| side[i] * turn.sin() + up[i] * turn.cos());
                    (add(c, n, r), n)
                })
                .collect()
        };
        let last = path.len() - 2;
        for (i, pair) in path.windows(2).enumerate() {
            let far = long(pair[0], pair[1]);
            let count = (far / piece).round().max(1.0) as u32;
            let way = normalize(sub(pair[1], pair[0]));
            for k in 0..count {
                let [t0, t1] = [k, k + 1].map(|k| k as f32 / count as f32);
                // Fire and weather have made each of them another shade.
                let own = (k.wrapping_mul(2_654_435_761) >> 27) as u8;
                let m = Mat::SMOOTH.roof().open(224 + own);
                let mut lay = |t: f32, r: f32| -> Vec<u16> {
                    ring(mix(pair[0], pair[1], t), way, r)
                        .into_iter()
                        .map(|(p, n)| self.push_vert(p, n, [p[0] + p[2], p[1]], m))
                        .collect()
                };
                let (a, b) = (lay(t0, r), lay(t1, r * 0.86));
                for j in 0..SIDES {
                    self.face(&[a[j], a[j + 1], b[j + 1]]);
                    self.face(&[a[j], b[j + 1], b[j]]);
                }
            }
            for (at, first) in [(pair[0], true), (pair[1], false)] {
                if (first && i > 0) || (!first && i < last) {
                    continue;
                }
                let out = if first { way.map(|v| -v) } else { way };
                let size = if first { r } else { r * 0.86 };
                let end: Vec<u16> = ring(at, way, size)
                    .into_iter()
                    .map(|(p, _)| {
                        self.push_vert(p, out, [p[0] + p[2], p[1]], Mat::SMOOTH.roof().open(190))
                    })
                    .collect();
                for j in 1..SIDES {
                    if first {
                        self.face(&[end[0], end[j + 1], end[j]]);
                    } else {
                        self.face(&[end[0], end[j], end[j + 1]]);
                    }
                }
            }
        }
    }

    /// A beam of so much to both sides along a line, between two heights over it.
    fn beam(&mut self, path: &[Vec3], half: f32, [low, high]: [f32; 2], m: Mat) {
        let last = path.len() - 2;
        for (i, pair) in path.windows(2).enumerate() {
            let way = normalize(sub(pair[1], pair[0]));
            let side = normalize(cross(way, [0.0, 1.0, 0.0]));
            let at = |p: Vec3, aside: f32, y: f32| {
                let p = add(p, side, aside * half);
                [p[0], p[1] + y, p[2]]
            };
            let [a, b] = [pair[0], pair[1]];
            self.quad(
                [
                    at(a, 1.0, low),
                    at(b, 1.0, low),
                    at(b, 1.0, high),
                    at(a, 1.0, high),
                ],
                m,
            );
            self.quad(
                [
                    at(b, -1.0, low),
                    at(a, -1.0, low),
                    at(a, -1.0, high),
                    at(b, -1.0, high),
                ],
                m,
            );
            self.quad(
                [
                    at(a, 1.0, high),
                    at(b, 1.0, high),
                    at(b, -1.0, high),
                    at(a, -1.0, high),
                ],
                m,
            );
            if i == 0 {
                self.quad(
                    [
                        at(a, -1.0, low),
                        at(a, 1.0, low),
                        at(a, 1.0, high),
                        at(a, -1.0, high),
                    ],
                    m,
                );
            }
            if i == last {
                self.quad(
                    [
                        at(b, 1.0, low),
                        at(b, -1.0, low),
                        at(b, -1.0, high),
                        at(b, 1.0, high),
                    ],
                    m,
                );
            }
        }
    }

    /// A folded strip over the line where two faces meet. `faces` are their normals, the
    /// one at the left of the way first.
    fn fold(&mut self, [a, b]: [Vec3; 2], faces: [Vec3; 2], wide: f32, m: Mat) {
        const LIFT: f32 = 0.022;
        let way = normalize(sub(b, a));
        let up = normalize(add(faces[0], faces[1], 1.0));
        let [top_a, top_b] = [a, b].map(|p| add(p, up, LIFT * 1.3));
        for (face, sign) in [(faces[0], -1.0), (faces[1], 1.0)] {
            let away = normalize(cross(way, face)).map(|v| v * sign * wide);
            let [low_a, low_b] = [a, b].map(|p| add(add(p, away, 1.0), face, LIFT));
            if sign > 0.0 {
                self.quad([top_a, low_a, low_b, top_b], m);
            } else {
                self.quad([low_a, top_a, top_b, low_b], m);
            }
        }
    }

    /// The top of two faces, or the hip between them, from its lower end.
    fn crest(&mut self, line: [Vec3; 2], faces: [Vec3; 2], m: Mat, hip: bool) {
        match Cover::of(m) {
            Cover::Rolls if hip => {
                let line = line.map(|[x, y, z]| [x, y + 0.015, z]);
                self.caps(&line, 0.095, 0.36);
            }
            Cover::Rolls => {
                let bed = Mat::SMOOTH.roof().open(215);
                self.beam(&line, 0.115, [-0.06, 0.075], bed);
                self.caps(&line.map(|[x, y, z]| [x, y + 0.07, z]), 0.095, 0.34);
            }
            Cover::Seams => self.fold(line, faces, 0.14, Mat::SMOOTH.roof()),
            Cover::Plain => self.fold(line, faces, 0.15, m),
        }
    }

    /// A gutter along an eave, whose ends are given from left to right as seen from outside.
    fn gutter(&mut self, [a, b]: [Vec3; 2], m: Mat) {
        const SHAPE: [[f32; 2]; 5] = [
            [0.0, 0.0],
            [0.018, -0.070],
            [0.060, -0.095],
            [0.102, -0.070],
            [0.118, 0.0],
        ];
        let across = normalize(sub(b, a));
        let out = cross(across, [0.0, 1.0, 0.0]);
        let at = |p: Vec3, [away, y]: [f32; 2]| {
            let p = add(p, out, away);
            [p[0], p[1] + y, p[2]]
        };
        for pair in SHAPE.windows(2) {
            self.quad(
                [
                    at(a, pair[0]),
                    at(b, pair[0]),
                    at(b, pair[1]),
                    at(a, pair[1]),
                ],
                m,
            );
        }
        let dark = Mat::SMOOTH.rgb(0x2B2C2C).open(120);
        let [back, front] = [[0.0, -0.035], [0.112, -0.035]];
        self.quad([at(a, front), at(b, front), at(b, back), at(a, back)], dark);
        for pair in SHAPE[1..].windows(2) {
            self.tri([at(a, SHAPE[0]), at(a, pair[0]), at(a, pair[1])], m);
            self.tri([at(b, SHAPE[0]), at(b, pair[1]), at(b, pair[0])], m);
        }
    }

    /// Two slopes that meet at a ridge. `line` holds the underside of one of them from the
    /// ridge to the eave: how far out from the ridge, and how high. The walls below are
    /// `size` along the ridge and across it, and end at `eaves`.
    fn pitched(
        &mut self,
        place: Place,
        [size, wide]: [f32; 2],
        eaves: f32,
        verge: f32,
        line: &[[f32; 2]],
        coats: Coats,
    ) {
        let Coats {
            roof,
            wall,
            trim,
            gutters,
        } = coats;
        let end = size * 0.5 + verge;
        let at = |along: f32, [out, y]: [f32; 2], up: f32| place.point(along, out, y + up);
        let ridge = line[0];
        let edge = line[line.len() - 1];
        for side in [1.0_f32, -1.0] {
            // From the eave upward, as seen from outside.
            let way = |along: f32| -> Vec<Vec3> {
                let up = line.iter().rev();
                up.map(|&[out, y]| at(along * side, [out * side, y], THICK))
                    .collect()
            };
            let (left, right) = (way(-end), way(end));
            self.slope(&left, &right, roof);
            if Cover::of(roof) == Cover::Rolls {
                // The last tiles lie over the board at the gable.
                for along in [-end + 0.045, end - 0.045] {
                    let path: Vec<Vec3> = way(along)
                        .iter()
                        .map(|&p| add(p, [0.0, 1.0, 0.0], 0.01))
                        .collect();
                    self.caps(&path, 0.075, 0.42);
                }
            }
            for pair in line.windows(2) {
                let [[a, ya], [b, yb]] = [pair[0], pair[1]].map(|[out, y]| [out * side, y]);
                let soffit = [
                    at(-end * side, [b, yb], 0.0),
                    at(-end * side, [a, ya], 0.0),
                    at(end * side, [a, ya], 0.0),
                    at(end * side, [b, yb], 0.0),
                ];
                self.quad([soffit[3], soffit[0], soffit[1], soffit[2]], trim.open(150));
                for x in [-end, end] {
                    let mut board = [
                        at(x, [b, yb], 0.0),
                        at(x, [a, ya], 0.0),
                        at(x, [a, ya], THICK),
                        at(x, [b, yb], THICK),
                    ];
                    if x * side < 0.0 {
                        board.reverse();
                    }
                    self.quad(board, trim);
                }
            }
            let foot = [edge[0] * side, edge[1]];
            let [a, b] = [-end * side, end * side];
            self.quad(
                [
                    at(a, foot, 0.0),
                    at(b, foot, 0.0),
                    at(b, foot, THICK),
                    at(a, foot, THICK),
                ],
                trim,
            );
            if gutters {
                self.gutter([at(a, foot, THICK - 0.02), at(b, foot, THICK - 0.02)], trim);
            }
        }

        // The walls go up to the roof: the gables, and what a bent roof leaves open above
        // the eaves.
        let wall = if ridge[1] <= 12.5 && wall.class <= models::ACCENT {
            wall.under(Ledge::Eave, ridge[1])
        } else {
            wall
        };
        let half = wide * 0.5;
        let mut top: Vec<[f32; 2]> = line
            .iter()
            .copied()
            .filter(|p| p[0] < half - 0.01)
            .collect();
        let near = line
            .windows(2)
            .find(|p| p[1][0] >= half - 0.01)
            .map_or(eaves, |p| {
                let [[a, ya], [b, yb]] = [p[0], p[1]];
                ya + (yb - ya) * ((half - a) / (b - a)).clamp(0.0, 1.0)
            });
        top.push([half, near]);
        for side in [1.0_f32, -1.0] {
            for x in [-size * 0.5, size * 0.5] {
                for pair in top.windows(2) {
                    let [[a, ya], [b, yb]] = [pair[0], pair[1]].map(|[out, y]| [out * side, y]);
                    let low = |out: f32| place.point(x, out, eaves);
                    let [ta, tb] = [place.point(x, a, ya), place.point(x, b, yb)];
                    // From left to right as seen from outside.
                    let left = (x > 0.0) == (side > 0.0);
                    match (left, yb > eaves + 0.01) {
                        (true, true) => self.quad([low(b), low(a), ta, tb], wall),
                        (true, false) => self.tri([low(b), low(a), ta], wall),
                        (false, true) => self.quad([low(a), low(b), tb, ta], wall),
                        (false, false) => self.tri([low(a), low(b), ta], wall),
                    }
                }
            }
            if near > eaves + 0.01 {
                let [a, b] = [-size * 0.5 * side, size * 0.5 * side];
                let own = half * side;
                self.quad(
                    [
                        place.point(a, own, eaves),
                        place.point(b, own, eaves),
                        place.point(b, own, near),
                        place.point(a, own, near),
                    ],
                    wall,
                );
            }
        }
    }

    /// The normals of the two slopes at the ridge, the one at the left of the way first.
    fn at_ridge(place: Place, line: &[[f32; 2]]) -> [Vec3; 2] {
        let [[_, high], [out, low]] = [line[0], line[1]];
        [-1.0_f32, 1.0].map(|side| {
            let n = place.point(0.0, side * (high - low), out);
            let o = place.point(0.0, 0.0, 0.0);
            normalize(sub(n, o))
        })
    }

    /// A gable roof whose walls are `w` by `d` and end at `eaves`. Its ridge runs along the
    /// street or toward it.
    #[allow(clippy::too_many_arguments)]
    pub fn gable_roof(
        &mut self,
        cx: f32,
        cz: f32,
        w: f32,
        d: f32,
        eaves: f32,
        rise: f32,
        roof: Mat,
        gable: Mat,
        trim: Mat,
        ridge_along_x: bool,
        over_eave: f32,
        over_verge: f32,
    ) {
        let place = Place {
            at: [cx, cz],
            turned: !ridge_along_x,
        };
        let (size, wide) = if ridge_along_x { (w, d) } else { (d, w) };
        let half = wide * 0.5;
        let peak = eaves + rise;
        let line = [
            [0.0, peak],
            [half + over_eave, eaves - rise * over_eave / half.max(0.5)],
        ];
        let coats = Coats {
            roof,
            wall: gable,
            trim,
            gutters: true,
        };
        self.pitched(place, [size, wide], eaves, over_verge, &line, coats);
        let end = size * 0.5 + over_verge + 0.02;
        let top = [-end, end].map(|along| place.point(along, 0.0, peak + THICK));
        self.crest(top, Self::at_ridge(place, &line), roof, false);
        self.far_block(
            cx,
            cz,
            w * 0.96,
            d * 0.96,
            eaves,
            peak,
            Part::Roof,
            Coat::Roof,
        );
    }

    /// A roof as old houses of East Asia have it: steep at the ridge and nearly flat at the
    /// eaves, with a high ridge of several courses that ends in ornaments.
    #[allow(clippy::too_many_arguments)]
    pub fn curved_roof(
        &mut self,
        cx: f32,
        cz: f32,
        w: f32,
        d: f32,
        eaves: f32,
        rise: f32,
        roof: Mat,
        trim: Mat,
        gable: Mat,
        over: f32,
    ) {
        const STEPS: usize = 6;
        let place = Place {
            at: [cx, cz],
            turned: false,
        };
        let far = d * 0.5 + over;
        let line: Vec<[f32; 2]> = (0..=STEPS)
            .map(|i| i as f32 / STEPS as f32)
            .map(|t| [t * far, eaves + rise * bend(t)])
            .collect();
        let coats = Coats {
            roof,
            wall: gable,
            trim,
            gutters: false,
        };
        self.pitched(place, [w, d], eaves, over, &line, coats);

        // The ridge turns up at its ends.
        let peak = eaves + rise;
        let end = w * 0.5 + over + 0.03;
        let top = |along: f32, up: f32| place.point(along, 0.0, peak + THICK + up);
        let path = [
            top(-end, 0.17),
            top(-end + 0.45, 0.06),
            top(-end + 1.0, 0.0),
            top(end - 1.0, 0.0),
            top(end - 0.45, 0.06),
            top(end, 0.17),
        ];
        let [light, dark] = [230, 185].map(|open| Mat::SMOOTH.roof().open(open));
        self.beam(&path, 0.15, [-0.08, 0.07], light);
        self.beam(&path, 0.115, [0.07, 0.10], dark);
        self.beam(&path, 0.14, [0.10, 0.17], light);
        self.beam(&path, 0.105, [0.17, 0.20], dark);
        self.caps(&path.map(|[x, y, z]| [x, y + 0.195, z]), 0.105, 0.34);
        for sign in [-1.0_f32, 1.0] {
            self.ornament(top(sign * (end - 0.02), 0.10), sign);
        }
        self.far_block(
            cx,
            cz,
            w * 0.96,
            d * 0.96,
            eaves,
            peak,
            Part::Roof,
            Coat::Roof,
        );
    }

    /// A shield of clay that closes a ridge along the street.
    fn ornament(&mut self, foot: Vec3, sign: f32) {
        const SHAPE: [[f32; 2]; 9] = [
            [-0.19, -0.16],
            [0.19, -0.16],
            [0.25, 0.02],
            [0.20, 0.22],
            [0.12, 0.34],
            [0.0, 0.50],
            [-0.12, 0.34],
            [-0.20, 0.22],
            [-0.25, 0.02],
        ];
        const HALF: f32 = 0.055;
        let m = Mat::SMOOTH.roof().open(225);
        let at = |[aside, y]: [f32; 2], out: f32| {
            [foot[0] + sign * out, foot[1] + y, foot[2] - sign * aside]
        };
        for i in 1..SHAPE.len() - 1 {
            self.tri(
                [
                    at(SHAPE[0], HALF),
                    at(SHAPE[i], HALF),
                    at(SHAPE[i + 1], HALF),
                ],
                m,
            );
            self.tri(
                [
                    at(SHAPE[0], -HALF),
                    at(SHAPE[i + 1], -HALF),
                    at(SHAPE[i], -HALF),
                ],
                m,
            );
        }
        for i in 0..SHAPE.len() {
            let [a, b] = [SHAPE[i], SHAPE[(i + 1) % SHAPE.len()]];
            self.quad([at(a, -HALF), at(b, -HALF), at(b, HALF), at(a, HALF)], m);
        }
    }

    /// A roof with a slope on each side.
    #[allow(clippy::too_many_arguments)]
    pub fn hip_roof(
        &mut self,
        cx: f32,
        cz: f32,
        w: f32,
        d: f32,
        eaves: f32,
        rise: f32,
        roof: Mat,
        trim: Mat,
        over: f32,
    ) {
        let [hw, hd] = [w * 0.5 + over, d * 0.5 + over];
        let foot = eaves + THICK;
        let peak = eaves + rise;
        let ridge = [(hw - hd).max(0.0), (hd - hw).max(0.0)].map(|half| half.max(0.02));
        // Around the house from the front left corner, and the end of the ridge above each.
        let corner = |[x, z]: [f32; 2], y: f32| [cx + x * hw, y, cz + z * hd];
        let top = |[x, z]: [f32; 2]| [cx + x * ridge[0], peak, cz + z * ridge[1]];
        let ways = [[-1.0_f32, 1.0_f32], [1.0, 1.0], [1.0, -1.0], [-1.0, -1.0]];
        let mut faces = [[0.0; 3]; 4];
        for i in 0..4 {
            let (l, r) = (ways[i], ways[(i + 1) % 4]);
            let (a, b) = (corner(l, eaves), corner(r, eaves));
            let (at, bt) = (corner(l, foot), corner(r, foot));
            self.quad([a, b, bt, at], trim);
            self.gutter([at, bt].map(|[x, y, z]| [x, y - 0.02, z]), trim);
            self.slope(&[at, top(l)], &[bt, top(r)], roof);
            faces[i] = normalize(cross(sub(bt, at), sub(top(l), at)));
        }
        let under = ways.map(|way| corner(way, eaves));
        self.quad([under[3], under[2], under[1], under[0]], trim.open(150));
        for i in 0..4 {
            let line = [corner(ways[i], foot), top(ways[i])];
            // Up the hip, the face before this corner is at the left.
            self.crest(line, [faces[(i + 3) % 4], faces[i]], roof, true);
        }
        if ridge[0] > 0.1 || ridge[1] > 0.1 {
            let (a, b, left, right) = if ridge[0] > ridge[1] {
                (ways[0], ways[1], faces[2], faces[0])
            } else {
                (ways[1], ways[2], faces[3], faces[1])
            };
            let line = [top(a), top(b)].map(|[x, y, z]| {
                if ridge[0] > ridge[1] {
                    [x, y, cz]
                } else {
                    [cx, y, z]
                }
            });
            self.crest(line, [left, right], roof, false);
        }
        self.far_block(
            cx,
            cz,
            w * 0.96,
            d * 0.96,
            eaves,
            peak,
            Part::Roof,
            Coat::Roof,
        );
    }

    /// A small roof before a wall, such as over a door: from its underside at the front to
    /// its top at the wall, and what covers it and its edges.
    pub fn lean_to(
        &mut self,
        f: &WallFrame,
        [u0, u1]: [f32; 2],
        deep: f32,
        [low, high]: [f32; 2],
        [roof, trim]: [Mat; 2],
    ) {
        /// How thick its frame is.
        const FRAME: f32 = 0.08;
        self.bar(f, u0, u1, low, low + FRAME, 0.0, deep, trim);
        let foot = low + FRAME + 0.01;
        // Rolls stand out from the slope.
        let top = (high - 0.03).max(foot + 0.02);
        let [a, b] = [u0, u1].map(|u| [f.at(u, foot, deep), f.at(u, top, 0.0)]);
        self.slope(&a, &b, roof);
        let [under_a, under_b] = [u0, u1].map(|u| f.at(u, foot, 0.0));
        self.tri([under_a, a[0], a[1]], trim);
        self.tri([b[0], under_b, b[1]], trim);
    }

    /// A roof with one slope, which falls to the street or away from it.
    #[allow(clippy::too_many_arguments)]
    pub fn shed_roof(
        &mut self,
        cx: f32,
        cz: f32,
        w: f32,
        d: f32,
        y_front: f32,
        y_back: f32,
        roof: Mat,
        wall: Mat,
        trim: Mat,
        over: f32,
    ) {
        // Along the wall as seen from the lower side, and out from the middle toward it.
        let sign = if y_back > y_front { 1.0_f32 } else { -1.0 };
        let (low, high) = (y_front.min(y_back), y_front.max(y_back));
        let (hw, hd) = (w * 0.5 + over, d * 0.5 + over);
        let at = |along: f32, out: f32, y: f32| [cx + sign * along, y, cz + sign * out];
        let [a, b, c, e] = [
            (-hw, hd, low),
            (hw, hd, low),
            (hw, -hd, high),
            (-hw, -hd, high),
        ]
        .map(|(along, out, y)| [at(along, out, y), at(along, out, y + THICK)]);
        self.slope(&[a[1], e[1]], &[b[1], c[1]], roof);
        self.quad([b[0], a[0], e[0], c[0]], trim.open(150));
        for [l, r] in [[a, b], [b, c], [c, e], [e, a]] {
            self.quad([l[0], r[0], r[1], l[1]], trim);
        }
        if d > 1.0 {
            self.gutter([a[1], b[1]].map(|[x, y, z]| [x, y - 0.02, z]), trim);
        }
        if Cover::of(roof) == Cover::Rolls {
            let up = |p: Vec3, along: f32| add(p, [sign, 0.0, 0.0], along);
            for [foot, top] in [
                [a[1], e[1]].map(|p| up(p, 0.045)),
                [b[1], c[1]].map(|p| up(p, -0.045)),
            ] {
                self.caps(&[foot, top], 0.075, 0.42);
            }
            self.caps(&[e[1], c[1]], 0.085, 0.36);
        }
        // The walls below it, from where they end at the lower side.
        if high - low > 0.05 {
            let (ww, wd) = (w * 0.5, d * 0.5);
            self.quad(
                [
                    at(ww, -wd, low),
                    at(-ww, -wd, low),
                    at(-ww, -wd, high),
                    at(ww, -wd, high),
                ],
                wall,
            );
            self.tri([at(ww, wd, low), at(ww, -wd, low), at(ww, -wd, high)], wall);
            self.tri(
                [at(-ww, -wd, low), at(-ww, wd, low), at(-ww, -wd, high)],
                wall,
            );
        }
        self.far_block(
            cx,
            cz,
            w * 0.96,
            d * 0.96,
            low,
            high + THICK,
            Part::Roof,
            Coat::Roof,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{homes::ground::Look, models::Country};

    /// Every roof with every cover, from which one looks at all its faces.
    fn roofs() -> Vec<(String, HomeKit)> {
        let look = Look {
            country: Country::Korea,
            level: 2,
            variant: 0,
        };
        let covers = [
            Mat::TILES,
            Mat::SEAM,
            Mat::SLATE,
            Mat::SHINGLE,
            Mat::CORRUGATED,
        ];
        let (wall, trim) = (Mat::PLASTER.wall(), Mat::METAL.rgb(0x303030));
        let mut out = Vec::new();
        for m in covers.map(Mat::roof) {
            for (i, [w, d]) in [[9.0, 7.0], [7.0, 9.0], [8.0, 8.0]].into_iter().enumerate() {
                for kind in 0..6 {
                    let mut k = HomeKit::new(7, look);
                    match kind {
                        0 | 1 => k.gable_roof(
                            0.0,
                            0.0,
                            w,
                            d,
                            3.0,
                            2.0,
                            m,
                            wall,
                            trim,
                            kind == 0,
                            0.5,
                            0.4,
                        ),
                        2 => k.hip_roof(0.0, 0.0, w, d, 3.0, 2.0, m, trim, 0.5),
                        3 => k.curved_roof(0.0, 0.0, w, d, 3.0, 2.4, m, trim, wall, 0.7),
                        4 => k.shed_roof(0.0, 0.0, w, d, 3.0, 4.2, m, wall, trim, 0.4),
                        _ => k.shed_roof(0.0, 0.0, w, d, 4.2, 3.0, m, wall, trim, 0.4),
                    }
                    out.push((format!("kind {kind}, size {i}, layer {}", m.layer), k));
                }
            }
        }
        out
    }

    #[test]
    fn every_face_of_a_roof_looks_outward() {
        for (name, k) in roofs() {
            let (mesh, _) = k.finish();
            for t in mesh.indices.as_chunks::<3>().0 {
                let [a, b, c] = t.map(|i| &mesh.vertices[usize::from(i)]);
                let n = cross(sub(b.position, a.position), sub(c.position, a.position));
                if dot(n, n) < 1e-9 {
                    continue;
                }
                assert!(n.iter().all(|v| v.is_finite()), "{name}");
                let own = [0, 1, 2].map(|i| f32::from(a.normal[i]) / 127.0);
                assert!(
                    dot(normalize(n), own) > 0.0,
                    "{name}: {:?} {own:?}",
                    a.position
                );
                // What lies on a slope is seen from above.
                let covers = [
                    Mat::TILES,
                    Mat::SLATE,
                    Mat::SHINGLE,
                    Mat::SEAM,
                    Mat::CORRUGATED,
                ];
                if covers.iter().any(|m| m.layer == a.finish[0]) {
                    assert!(own[1] > 0.2, "{name}: {own:?}");
                }
            }
        }
    }

    #[test]
    fn a_bent_roof_is_steep_at_its_ridge_and_flat_at_its_eave() {
        assert_eq!((bend(0.0), bend(1.0)), (1.0, 0.0));
        let steps: Vec<f32> = (0..10)
            .map(|i| i as f32 * 0.1)
            .map(|t| bend(t) - bend(t + 0.1))
            .collect();
        assert!(steps.windows(2).all(|s| s[0] > s[1]), "{steps:?}");
        assert!(steps[0] > 2.0 * steps[9]);
    }
}
