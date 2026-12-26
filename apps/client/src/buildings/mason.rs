//! Puts a building together from walls, belts, roofs, fins, balconies, screens
//! and plants. Positions are in metres from the middle of the site, with the
//! street toward positive Z.
use super::{
    outline::{self, Outline, Point},
    skin::Skin,
};
use crate::{
    camera::{Vec3, cross, normalize, sub},
    flora::Grown,
    models::{self, Block, Coat, Item, Mark, ModelMesh, ModelVertex, Part, Pose},
    plants::Plant,
    traffic::scramble,
};

/// Classes of surface that only buildings made here have.
/// The facade shader draws bays and storeys on it.
pub const FACADE: u8 = 6;
/// Shines in its own colour.
pub const LAMP: u8 = 7;
/// Marks a facade in the accent colour, beside its skin.
pub const SECOND: u8 = 16;
/// The top and the underside of a belt lie this far inside it, in metres. So
/// they never share a plane with a roof or another belt at the same height.
const LIP: f32 = 0.015;
/// Marks a screen that is a whole wall, in the place of a skin.
pub const WHOLE: u8 = 1;
/// Marks a printed board under lamps, and a screen that shows one print after another.
/// Both name their [`Piece`] where others tell how large their texture is.
const PRINT: u8 = 2;
const REEL: u8 = 3;
/// No edge of a building is as sharp as a knife. Light turns round an upright one
/// over this many metres, and the upper edge of a belt or a block is cut as deep.
const WORN: [f32; 2] = [0.06, 0.035];
/// Corners up to which a building can afford edges on its belts.
const EDGED: usize = 9_000;

/// A material: its texture, how many metres one repeat covers, and its colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cover {
    layer: u8,
    metres: f32,
    class: u8,
    /// Multiplies what the owner paints, or is the colour of a plain surface.
    shade: [u8; 3],
    /// How open it is to the sky.
    open: u8,
    skin: u8,
}

impl Cover {
    const fn of(layer: u8, metres: f32) -> Self {
        Self {
            layer,
            metres,
            class: models::PLAIN,
            shade: [255; 3],
            open: 255,
            skin: 0,
        }
    }
    pub const SMOOTH: Self = Self::of(0, 2.0);
    pub const BRICK: Self = Self::of(2, 2.0);
    pub const STONE: Self = Self::of(3, 3.2);
    pub const WOOD: Self = Self::of(5, 2.0);
    pub const GRAVEL: Self = Self::of(10, 2.4);
    pub const PAVING: Self = Self::of(11, 2.4);
    pub const LEAVES: Self = Self::of(12, 1.6);
    pub const SOLAR: Self = Self::of(13, 1.0);
    pub const CERAMIC: Self = Self::of(15, 1.6);
    pub const CAST: Self = Self::of(16, 3.0);
    pub const GRASS: Self = Self::of(17, 5.0);
    pub const PAINTED: Self = Self::of(20, 3.0);
    pub const PANEL: Self = Self::of(21, 3.0);
    pub const TILES: Self = Self::of(6, 2.4);
    pub const FELT: Self = Self::of(22, 4.0);
    pub const GRANITE: Self = Self::of(27, 3.2);
    pub const TRAVERTINE: Self = Self::of(28, 3.2);
    pub const GLAZED: Self = Self::of(29, 1.6);
    pub const RIBBED: Self = Self::of(30, 2.4);
    pub const ASHLAR: Self = Self::of(43, 3.2);
    pub const SLAT: Self = Self::of(44, 2.0);
    pub const METAL: Self = Self::of(45, 2.4);
    pub const GRILLE: Self = Self::of(46, 0.6);
    pub const SLAB: Self = Self::of(49, 3.2);

    pub const fn colour(self, rgb: u32) -> Self {
        let shade = [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8];
        Self { shade, ..self }
    }
    /// In the colour of the walls.
    pub const fn wall(self) -> Self {
        Self {
            class: models::WALL,
            ..self
        }
    }
    /// In the building's second colour.
    pub const fn accent(self) -> Self {
        Self {
            class: models::ACCENT,
            ..self
        }
    }
    /// A wall with the bays and storeys of a skin.
    pub const fn skin(self, skin: Skin) -> Self {
        let second = if self.class == models::ACCENT {
            SECOND
        } else {
            0
        };
        Self {
            class: FACADE,
            skin: skin.code() | second,
            ..self
        }
    }
    pub const fn lamp(self, rgb: u32) -> Self {
        Self {
            class: LAMP,
            ..self.colour(rgb)
        }
    }
    /// Shaded by what stands around it, from 0 to 255.
    pub const fn open(self, open: u8) -> Self {
        Self { open, ..self }
    }
}

impl Cover {
    /// Metres for each unit of a texture's place. Facades count in metres.
    fn unit(self) -> f32 {
        if self.class == FACADE {
            1.0
        } else {
            self.metres
        }
    }
}

/// A part of the sheet that `tools/signs/posters.py` paints for each country. The
/// number tells which one of its kind it is, and counts on from the last to the first.
#[derive(Clone, Copy, Debug)]
pub enum Piece {
    /// An upright picture, two by three.
    Poster(u32),
    /// A wide one, 16 by 9.
    Wide(u32),
    /// The square mark of a brand.
    Mark(u32),
    /// A line of words that runs on along a wall.
    Ribbon,
}

impl Piece {
    /// Width over height.
    pub const fn shape(self) -> f32 {
        match self {
            Self::Poster(_) => 2.0 / 3.0,
            Self::Wide(_) => 16.0 / 9.0,
            Self::Mark(_) => 1.0,
            Self::Ribbon => 2048.0 / 96.0,
        }
    }

    /// Its kind in two bits and its number in six. `piece_at` in `boxes.wgsl` reads it.
    const fn code(self) -> u8 {
        let [kind, number, count] = match self {
            Self::Poster(k) => [0, k, 8],
            Self::Wide(k) => [1, k, 4],
            Self::Mark(k) => [2, k, 32],
            Self::Ribbon => [3, 0, 1],
        };
        ((kind << 6) | (number % count)) as u8
    }
}

/// A flat side of an outline. Places on it count in metres: from its left end along
/// it, up from the ground, and out of the wall.
#[derive(Clone, Copy, Debug)]
pub struct Side {
    from: Point,
    along: Point,
    pub out: Point,
    pub long: f32,
}

impl Side {
    /// The one that starts at a corner.
    pub fn of(o: &[Point], i: usize) -> Self {
        let (from, to) = (o[i], o[(i + 1) % o.len()]);
        let long = outline::length(from, to).max(1e-6);
        Self {
            from,
            along: [0, 1].map(|a| (to[a] - from[a]) / long),
            out: outline::outward(o, i),
            long,
        }
    }

    pub fn all(o: &[Point]) -> impl Iterator<Item = Self> + '_ {
        (0..o.len()).map(|i| Self::of(o, i))
    }

    pub fn at(&self, u: f32, y: f32, out: f32) -> Vec3 {
        let [x, z] = [0, 1].map(|a| self.from[a] + self.along[a] * u + self.out[a] * out);
        [x, y, z]
    }

    /// The corners of an upright plate, from its lower left one on.
    fn plate(&self, [u0, u1]: Point, [y0, y1]: Point, out: f32) -> [Vec3; 4] {
        [(u0, y0), (u1, y0), (u1, y1), (u0, y1)].map(|(u, y)| self.at(u, y, out))
    }

    fn normal(&self) -> Vec3 {
        [self.out[0], 0.0, self.out[1]]
    }
}

/// A closed line around a building at any height.
pub type Ring = Vec<Vec3>;

pub fn level(o: &[Point], y: f32) -> Ring {
    o.iter().map(|&[x, z]| [x, y, z]).collect()
}

#[derive(Default)]
pub struct Mason {
    vertices: Vec<ModelVertex>,
    indices: Vec<u32>,
    marks: Vec<Mark>,
    /// Plain blocks that stand for the building from far away.
    far: Vec<Block>,
    /// Leaves every edge as sharp as a knife, which takes fewer corners.
    sharp: bool,
}

/// A stretch of an outline without a sharp corner.
struct Run {
    /// Its corners, by their place in the outline.
    corners: Vec<usize>,
    /// How far along it each corner lies.
    along: Vec<f32>,
}

impl Run {
    fn length(&self) -> f32 {
        *self.along.last().expect("a run has corners")
    }
}

/// Whether the outline turns so little at a corner that light runs across it.
fn soft(o: &[Point], i: usize) -> bool {
    let (a, b) = (
        outline::outward(o, (i + o.len() - 1) % o.len()),
        outline::outward(o, i),
    );
    a[0] * b[0] + a[1] * b[1] > 0.86
}

fn runs(o: &[Point]) -> Vec<Run> {
    let n = o.len();
    let hard: Vec<usize> = (0..n).filter(|&i| !soft(o, i)).collect();
    let starts = if hard.is_empty() { vec![0] } else { hard };
    let ends = starts.iter().skip(1).copied().chain([starts[0] + n]);
    let run = |(&from, to): (&usize, usize)| {
        let corners: Vec<usize> = (from..=to).map(|i| i % n).collect();
        let mut at = 0.0;
        let mut along = vec![0.0];
        for pair in corners.windows(2) {
            at += outline::length(o[pair[0]], o[pair[1]]);
            along.push(at);
        }
        Run { corners, along }
    };
    starts.iter().zip(ends).map(run).collect()
}

/// How far the tallest side goes up between two rings.
fn rise(low: &[Vec3], high: &[Vec3]) -> f32 {
    let rise = high.iter().zip(low).map(|(h, l)| h[1] - l[1]);
    rise.fold(0.0_f32, f32::max).max(0.01)
}

/// The cover of a print or of a screen that shows prints. What tells others the size of
/// their texture tells them which one it is.
fn shown(how: u8, piece: Piece) -> Cover {
    Cover {
        class: models::SCREEN,
        skin: how,
        // Exact in the 40ths of a metre that a corner holds.
        metres: f32::from(piece.code()) / 40.0,
        ..Cover::SMOOTH
    }
}

/// Fit whole parts of about the wanted size into a length.
fn fitted(length: f32, part: f32) -> f32 {
    (length / part).round().max(1.0)
}

impl Mason {
    pub fn sharp() -> Self {
        Self {
            sharp: true,
            ..Self::default()
        }
    }

    fn vertex(&mut self, position: Vec3, normal: Vec3, uv: [f32; 2], c: Cover) -> u32 {
        let [x, y, z] = normal.map(|v| (v.clamp(-1.0, 1.0) * 127.0).round() as i8);
        let [r, g, b] = c.shade;
        self.vertices.push(ModelVertex {
            position,
            normal: [x, y, z, 0],
            color: [r, g, b, c.open],
            uv,
            finish: [c.layer, c.class, c.skin, (c.metres * 40.0).round() as u8],
        });
        self.vertices.len() as u32 - 1
    }

    /// Four corners, counterclockwise from the lower left as seen from outside.
    /// The texture lies on it at its true size.
    pub fn quad(&mut self, corners: [Vec3; 4], c: Cover) {
        let [a, b, _, d] = corners;
        let (across, up) = (sub(b, a), sub(d, a));
        let normal = normalize(cross(across, up));
        let long = |v: Vec3| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        let (w, h) = (long(across) / c.unit(), long(up) / c.unit());
        let uv = [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]];
        self.pane(corners, normal, uv, c);
    }

    fn pane(&mut self, corners: [Vec3; 4], normal: Vec3, uv: [[f32; 2]; 4], c: Cover) {
        let mut at = [0; 4];
        for i in 0..4 {
            at[i] = self.vertex(corners[i], normal, uv[i], c);
        }
        let [a, b, c, d] = at;
        self.indices.extend([a, b, c, a, c, d]);
    }

    /// Walls between two rings that belong to the same outline. Bays and storeys
    /// of a skin fit whole into every stretch between two corners.
    pub fn loft(&mut self, o: &[Point], low: &[Vec3], high: &[Vec3], c: Cover) {
        let skin = (c.class == FACADE).then(|| Skin::coded(c.skin).layout());
        let rise = rise(low, high);
        // Storeys follow the tallest side. A sloping top cuts through them.
        let tall = match &skin {
            Some(s) => fitted(rise, s.storey) * s.storey / rise,
            None => 1.0 / c.unit(),
        };
        // Shops count their bays on around the building. By that number the shader
        // finds the board of each, which on a round wall no direction could tell.
        let starts: Vec<(usize, f32)> = match &skin {
            Some(s) if Skin::coded(c.skin) == Skin::Shops => runs(o)
                .iter()
                .scan(0.0, |at, run| {
                    let start = *at;
                    *at += fitted(run.length(), s.bay) * s.bay;
                    Some((run.corners[0], start))
                })
                .collect(),
            _ => Vec::new(),
        };
        self.strip(o, low, high, c, |run, along, [up, slope]| {
            let wide = match &skin {
                Some(s) => fitted(run.length(), s.bay) * s.bay / run.length().max(0.01),
                None => 1.0 / c.unit(),
            };
            let start = starts.iter().find(|s| s.0 == run.corners[0]);
            // Bare walls and roofs keep their texture at its size on a slope.
            [
                start.map_or(0.0, |s| s.1) + along * wide,
                tall * if skin.is_some() { up } else { slope },
            ]
        });
    }

    /// Walls between two rings, with the place of the texture from the stretch,
    /// the metres along it, and the metres above its foot, upright and as they
    /// lie on the wall.
    fn strip(
        &mut self,
        o: &[Point],
        low: &[Vec3],
        high: &[Vec3],
        c: Cover,
        uv: impl Fn(&Run, f32, [f32; 2]) -> [f32; 2],
    ) {
        let n = o.len();
        let side = |a: usize, b: usize| normalize(cross(sub(low[b], low[a]), sub(high[a], low[a])));
        for run in runs(o) {
            let mut last: Option<(u32, u32)> = None;
            let count = run.corners.len();
            let mut put = |m: &mut Self, [foot, head]: [Vec3; 2], normal: Vec3, along: f32| {
                let up = head[1] - foot[1];
                let slope = crate::camera::dot(sub(head, foot), sub(head, foot)).sqrt();
                let [from, to] = [[0.0; 2], [up, slope]].map(|up| uv(&run, along, up));
                let now = (
                    m.vertex(foot, normal, from, c),
                    m.vertex(head, normal, to, c),
                );
                if let Some((a, d)) = last {
                    m.indices.extend([a, now.0, now.1, a, now.1, d]);
                }
                last = Some(now);
            };
            // The first and the last side of the run, with the one beyond its end.
            let ends = [
                (run.corners[0], run.corners[1], false),
                (run.corners[count - 1], run.corners[count - 2], true),
            ];
            let ends = ends.map(|(at, next, is_last)| {
                let own = if is_last {
                    side(next, at)
                } else {
                    side(at, next)
                };
                let other = if is_last {
                    side(at, (at + 1) % n)
                } else {
                    side((at + n - 1) % n, at)
                };
                let (a, b) = if is_last { (own, other) } else { (other, own) };
                let long = outline::length(o[at], o[next]);
                let rounds = !self.sharp
                    && c.class != models::SCREEN
                    && a[0] * b[2] - a[2] * b[0] < -0.2
                    && long > 6.0 * WORN[0]
                    && high[at][1] - low[at][1] > 0.3;
                // Where the wall is flat again, and how light falls on the corner.
                let inner = rounds.then(|| {
                    let t = WORN[0] / long;
                    let to = |r: &[Vec3]| [0, 1, 2].map(|i| r[at][i] + (r[next][i] - r[at][i]) * t);
                    [to(low), to(high)]
                });
                let corner = if rounds {
                    normalize(crate::camera::add(own, other))
                } else {
                    own
                };
                (own, corner, inner)
            });
            for (k, &i) in run.corners.iter().enumerate() {
                let here = [low[i], high[i]];
                match k {
                    0 => {
                        let (own, corner, inner) = ends[0];
                        put(self, here, corner, 0.0);
                        if let Some(inner) = inner {
                            put(self, inner, own, WORN[0]);
                        }
                    }
                    _ if k + 1 == count => {
                        let (own, corner, inner) = ends[1];
                        if let Some(inner) = inner {
                            put(self, inner, own, run.along[k] - WORN[0]);
                        }
                        put(self, here, corner, run.along[k]);
                    }
                    _ => {
                        let [a, b, d] = [k - 1, k, k + 1].map(|k| run.corners[k]);
                        let normal = normalize(crate::camera::add(side(a, b), side(b, d)));
                        put(self, here, normal, run.along[k]);
                    }
                }
            }
        }
    }

    /// A low wall whose upper edge is worn: it leans in to the last ring, which lies
    /// `lip` below its height. Light turns over it from the wall to what lies on top.
    fn edged(&mut self, o: &[Point], [y0, y1]: [f32; 2], lip: f32, c: Cover) {
        let o = &outline::distinct(o);
        let top = outline::grown(o, -WORN[1]);
        for run in runs(o) {
            let count = run.corners.len();
            let out = |k: usize| outline::outward(o, run.corners[k]);
            let first = self.vertices.len() as u32;
            for (k, &i) in run.corners.iter().enumerate() {
                let [x, z] = match k {
                    0 => out(0),
                    _ if k + 1 == count => out(k - 1),
                    _ => [0, 1].map(|a| out(k - 1)[a] + out(k)[a]),
                };
                let u = run.along[k] / c.unit();
                let rings = [
                    (o[i], y0, 0.0),
                    (o[i], y1 - WORN[1], 0.0),
                    (top[i], y1 - lip, 1.0),
                ];
                for ([px, pz], y, up) in rings {
                    let normal = normalize([x, up, z]);
                    self.vertex([px, y, pz], normal, [u, (y - y0) / c.unit()], c);
                }
            }
            for k in 0..count as u32 - 1 {
                for ring in 0..2 {
                    let a = first + 3 * k + ring;
                    self.indices.extend([a, a + 3, a + 4, a, a + 4, a + 1]);
                }
            }
        }
    }

    /// Whether a part this high gets a worn edge.
    fn wears(&self, high: f32, c: Cover) -> bool {
        !self.sharp && high > 3.0 * WORN[1] && c.class != FACADE && self.corners() < EDGED
    }

    /// A wall that is one large screen: lamps on the frames of its glass, all
    /// around the building. `from` and `to` are where this part of it lies on
    /// the whole picture, in metres above its foot, and `high` is how high that
    /// is. The picture goes around a whole number of times.
    pub fn media(&mut self, o: &[Point], low: &[Vec3], high: &[Vec3], [from, whole]: [f32; 2]) {
        let around: f32 = runs(o).iter().map(Run::length).sum();
        let wide = (whole * 0.62).clamp(14.0, 60.0);
        let wide = around / fitted(around, wide);
        let show = Cover {
            class: models::SCREEN,
            shade: [0, wide.round() as u8, whole.min(255.0).round() as u8],
            skin: WHOLE,
            ..Cover::SMOOTH
        };
        let starts: Vec<(usize, f32)> = runs(o)
            .iter()
            .scan(0.0, |at, run| {
                let start = *at;
                *at += run.length();
                Some((run.corners[0], start))
            })
            .collect();
        // The shader knows the picture's size in whole metres.
        let fit = wide.round() / wide;
        self.strip(o, low, high, show, |run, along, [up, _]| {
            let start = starts.iter().find(|s| s.0 == run.corners[0]);
            let start = start.map_or(0.0, |s| s.1);
            [(start + along) * fit, from + up]
        });
    }

    /// A body turned about an upright line: `profile` holds radius and height,
    /// from its foot upward. With `media` it shows a picture all around.
    pub fn lathe(&mut self, [x, z]: Point, profile: &[Point], sides: usize, c: Cover) {
        let count = profile.len();
        let first = self.vertices.len() as u32;
        let mut long = vec![0.0];
        for pair in profile.windows(2) {
            long.push(long.last().unwrap_or(&0.0) + outline::length(pair[0], pair[1]));
        }
        let widest = profile.iter().map(|p| p[0]).fold(0.0, f32::max);
        for (k, &[r, y]) in profile.iter().enumerate() {
            // The way out of the curve at this height.
            let (a, b) = (
                profile[k.saturating_sub(1)],
                profile[(k + 1).min(count - 1)],
            );
            let (across, up) = (b[0] - a[0], b[1] - a[1]);
            let len = across.hypot(up).max(1e-6);
            for i in 0..=sides {
                let turn = std::f32::consts::TAU * i as f32 / sides as f32;
                let (s, co) = turn.sin_cos();
                let normal = [s * up / len, -across / len, co * up / len];
                let uv = if c.class == models::SCREEN {
                    [
                        i as f32 / sides as f32 * f32::from(c.shade[1]) * 2.0,
                        long[k],
                    ]
                } else {
                    [turn * widest / c.unit(), long[k] / c.unit()]
                };
                self.vertex([x + r * s, y, z + r * co], normal, uv, c);
            }
        }
        let row = sides as u32 + 1;
        for k in 0..count as u32 - 1 {
            for i in 0..sides as u32 {
                let a = first + k * row + i;
                let (b, d) = (a + 1, a + row);
                self.indices.extend([a, b, d + 1, a, d + 1, d]);
            }
        }
    }

    /// The cover of a globe that shows a picture. Its meridian is `long` metres.
    pub fn globe(radius: f32) -> Cover {
        let long = std::f32::consts::PI * radius;
        Cover {
            class: models::SCREEN,
            shade: [0, long.round() as u8, long.round() as u8],
            skin: WHOLE,
            ..Cover::SMOOTH
        }
    }

    /// Solar panels on a sloping frame, `half` metres to each side.
    pub fn solar(&mut self, [x, y, z]: Vec3, [half, deep]: Point, turn: f32) {
        let place = |u: f32, v: f32, h: f32| {
            let (s, c) = turn.sin_cos();
            [x + u * c + v * s, y + h, z + v * c - u * s]
        };
        // They lean toward the sun, one metre behind and little in front.
        let (front, back) = (0.35, 0.35 + deep * 0.75);
        let top = [
            place(-half, deep, front),
            place(half, deep, front),
            place(half, -deep, back),
            place(-half, -deep, back),
        ];
        self.quad(top, Cover::SOLAR);
        self.quad(
            [
                top[3],
                top[2],
                place(half, -deep, 0.0),
                place(-half, -deep, 0.0),
            ],
            Cover::METAL.colour(0x5F6568).open(150),
        );
        for u in [-half, half] {
            self.quad(
                [
                    place(u, deep, 0.0),
                    place(u, -deep, 0.0),
                    place(u, -deep, back),
                    place(u, deep, front),
                ],
                Cover::METAL.colour(0x6C7275).open(170),
            );
        }
    }

    /// One flat wall between two corners of an outline.
    pub fn side(&mut self, ends: [Point; 2], corners: [Vec3; 4], c: Cover) {
        let (wide, tall) = (
            outline::length(ends[0], ends[1]),
            corners[3][1] - corners[0][1],
        );
        let [u, v] = if c.class == FACADE {
            let s = Skin::coded(c.skin).layout();
            [
                fitted(wide, s.bay) * s.bay,
                fitted(tall, s.storey) * s.storey,
            ]
        } else {
            [wide / c.metres, tall / c.metres]
        };
        let [x, z] = outline::outward(&ends, 0);
        self.pane(
            corners,
            [x, 0.0, z],
            [[0.0, 0.0], [u, 0.0], [u, v], [0.0, v]],
            c,
        );
    }

    pub fn wall(&mut self, o: &[Point], y0: f32, y1: f32, c: Cover) {
        let o = &outline::distinct(o);
        self.loft(o, &level(o, y0), &level(o, y1), c);
        let shops = c.class == FACADE && usize::from(c.skin & 15) == Skin::Shops as usize;
        if shops && y0 < 0.5 {
            self.browsers(o);
        }
    }

    /// Those who look into the windows of shops, on the side of the street.
    fn browsers(&mut self, o: &[Point]) {
        let bay = Skin::Shops.layout().bay;
        for i in 0..o.len() {
            let (a, b) = (o[i], o[(i + 1) % o.len()]);
            let (long, out) = (outline::length(a, b), outline::outward(o, i));
            if long < 3.4 || out[1] < 0.9 {
                continue;
            }
            let bays = fitted(long, bay) as u32;
            for k in 0..bays {
                let own = scramble(u64::from(k) << 32 ^ (long * 100.0) as u64);
                // Alone or as two, before about every third window.
                let with: &[f32] = match own % 10 {
                    0..2 => &[0.0],
                    2 => &[-0.36, 0.38],
                    _ => continue,
                };
                let middle = (k as f32 + 0.5) / bays as f32 * long;
                let middle = middle + (own >> 8 & 255) as f32 / 255.0 - 0.5;
                for by in with {
                    let t = (middle + by) / long;
                    let [x, z] = [0, 1].map(|c| a[c] + (b[c] - a[c]) * t + out[c] * 0.95);
                    self.marks.push(Mark {
                        item: Item::Person(Pose::Browse),
                        at: [x, 0.0, z],
                        turn: f32::atan2(-out[0], -out[1]) - by * 0.6,
                        piece: 0,
                    });
                }
            }
        }
    }

    /// A flat ring between two outlines of the same corners.
    fn ledge(&mut self, inner: &[Point], outer: &[Point], y: f32, up: bool, c: Cover) {
        let normal = [0.0, if up { 1.0 } else { -1.0 }, 0.0];
        let n = inner.len();
        let first = self.vertices.len() as u32;
        for i in 0..n {
            for [x, z] in [inner[i], outer[i]] {
                self.vertex([x, y, z], normal, [x / c.unit(), z / c.unit()], c);
            }
        }
        for i in 0..n as u32 {
            let (a, b) = (first + 2 * i, first + 2 * ((i + 1) % n as u32));
            self.indices.extend([a + 1, b + 1, b, a + 1, b, a]);
        }
    }

    /// A band that stands out of the wall by some metres.
    pub fn belt(&mut self, o: &[Point], out: f32, y0: f32, y1: f32, c: Cover) {
        let outer = outline::grown(o, out);
        self.slab(o, &outer, [y0, y1], c);
    }

    /// A floor from a wall out to an edge that may follow a line of its own.
    pub fn slab(&mut self, o: &[Point], edge: &[Point], [y0, y1]: [f32; 2], c: Cover) {
        if self.wears(y1 - y0, c) {
            self.edged(edge, [y0, y1], LIP, c);
            self.ledge(o, &outline::grown(edge, -WORN[1]), y1 - LIP, true, c);
        } else {
            self.wall(edge, y0, y1, c);
            self.ledge(o, edge, y1 - LIP, true, c);
        }
        self.ledge(o, edge, y0 + LIP, false, c.open(c.open / 2));
    }

    /// A flat roof or terrace, or the underside of a floor.
    pub fn sheet(&mut self, o: &[Point], y: f32, up: bool, c: Cover) {
        let o = &outline::distinct(o);
        self.lid(o, &level(o, y), up, c);
    }

    /// A roof over a ring, which may slope.
    pub fn lid(&mut self, o: &[Point], ring: &[Vec3], up: bool, c: Cover) {
        let first = self.vertices.len() as u32;
        let normal = {
            // Three corners far apart tell how it slopes.
            let n = ring.len();
            let [a, b, d] = [ring[0], ring[n / 3], ring[2 * n / 3]];
            let n = normalize(cross(sub(b, a), sub(d, a)));
            let flip = if (n[1] > 0.0) == up { 1.0 } else { -1.0 };
            n.map(|v| v * flip)
        };
        for &[x, y, z] in ring {
            self.vertex([x, y, z], normal, [x / c.unit(), z / c.unit()], c);
        }
        for t in outline::triangles(o) {
            self.indices.extend(t.map(|i| first + i as u32));
        }
    }

    /// A roof with a low parapet wall under a cap of metal.
    /// Returns the height of its coping.
    pub fn roof(&mut self, o: &[Point], y: f32, rail: f32, floor: Cover, edge: Cover) -> f32 {
        let inner = outline::grown(o, -0.35);
        let cap_h = 0.09_f32.min(rail * 0.25);
        let wall_top = y + rail - cap_h;
        self.sheet(&inner, y + 0.05, true, floor);
        self.wall(o, y, wall_top, edge);
        let back: Outline = inner.iter().rev().copied().collect();
        self.wall(&back, y, wall_top, edge.open(155));
        // Folded metal in the tone of the wall that it covers, a little darker.
        let cap = Cover {
            class: edge.class,
            shade: edge.shade.map(|v| (f32::from(v) * 0.86) as u8),
            ..Cover::METAL
        };
        self.wall(o, wall_top, y + rail, cap);
        self.wall(&back, wall_top, y + rail, cap.open(175));
        self.ledge(&inner, o, y + rail, true, cap);
        y + rail
    }

    /// A box, turned about its middle. Nobody sees its underside unless asked.
    pub fn block(&mut self, middle: Vec3, half: Vec3, turn: f32, below: bool, c: Cover) {
        let [x, y, z] = middle;
        let o = outline::turned(&outline::rect(2.0 * half[0], 2.0 * half[2]), turn);
        let o = outline::moved(&o, x, z);
        if self.wears(2.0 * half[1], c) && half[0].min(half[2]) > 3.0 * WORN[1] {
            self.edged(&o, [y - half[1], y + half[1]], 0.0, c);
            self.sheet(&outline::grown(&o, -WORN[1]), y + half[1], true, c);
        } else {
            self.wall(&o, y - half[1], y + half[1], c);
            self.sheet(&o, y + half[1], true, c);
        }
        if below {
            self.sheet(&o, y - half[1], false, c.open(c.open / 2));
        }
    }

    /// A round plate that stands upright and faces `out`.
    pub fn disc(&mut self, middle: Vec3, out: Point, radius: f32, c: Cover) {
        const SIDES: u32 = 10;
        let first = self.vertices.len() as u32;
        for k in 0..SIDES {
            let (s, co) = (std::f32::consts::TAU * k as f32 / SIDES as f32).sin_cos();
            let (u, v) = (co * radius, s * radius);
            let at = [
                middle[0] + out[1] * u,
                middle[1] + v,
                middle[2] - out[0] * u,
            ];
            self.vertex(at, [out[0], 0.0, out[1]], [u / c.unit(), v / c.unit()], c);
        }
        for k in 1..SIDES - 1 {
            self.indices.extend([first, first + k, first + k + 1]);
        }
    }

    /// A post with eight sides.
    pub fn column(&mut self, [x, z]: Point, y0: f32, y1: f32, wide: f32, c: Cover) {
        let o = outline::moved(&outline::oval(wide, wide, 1.0, 8), x, z);
        self.wall(&o, y0, y1, c);
    }

    /// A straight beam between two places.
    pub fn beam(&mut self, a: Vec3, b: Vec3, wide: f32, out: Vec3, c: Cover) {
        let along = normalize(sub(b, a));
        let side = normalize(cross(along, out)).map(|v| v * wide * 0.5);
        let deep = out.map(|v| v * wide);
        let at = |p: Vec3, s: f32, d: f32| [0, 1, 2].map(|i| p[i] + side[i] * s + deep[i] * d);
        self.quad(
            [
                at(a, 1.0, 1.0),
                at(a, -1.0, 1.0),
                at(b, -1.0, 1.0),
                at(b, 1.0, 1.0),
            ],
            c,
        );
        for s in [-1.0, 1.0] {
            self.quad(
                [at(a, s, 1.0), at(a, s, 0.0), at(b, s, 0.0), at(b, s, 1.0)],
                c,
            );
        }
    }

    /// The place `s` metres along an outline from its first corner, and the way
    /// out of the wall there.
    pub fn spot(o: &[Point], s: f32) -> (Point, Point) {
        let mut left = s;
        for i in 0..o.len() {
            let (a, b) = (o[i], o[(i + 1) % o.len()]);
            let long = outline::length(a, b);
            if (left <= long && long > 1e-3) || i + 1 == o.len() {
                let t = (left / long.max(1e-6)).min(1.0);
                let at = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                return (at, outline::outward(o, i));
            }
            left -= long;
        }
        unreachable!("an outline has sides")
    }

    /// Upright blades along the walls, one at every bay of about `each` metres.
    pub fn fins(&mut self, o: &[Point], [y0, y1]: [f32; 2], each: f32, deep: f32, c: Cover) {
        let half = 0.09;
        let runs = runs(o);
        for (r, run) in runs.iter().enumerate() {
            let bays = fitted(run.length(), each) as usize;
            // Two runs meet at a corner. One alone ends where it began.
            let count = if runs.len() > 1 { bays + 1 } else { bays };
            let y1 = y1 - LIP * 2.0 * (r % 2 + 1) as f32;
            for k in 0..count {
                let s = run.length() * k as f32 / bays as f32;
                let i = run
                    .along
                    .partition_point(|&a| a <= s)
                    .clamp(1, run.along.len() - 1);
                let (a, b) = (o[run.corners[i - 1]], o[run.corners[i]]);
                let long = outline::length(a, b).max(1e-6);
                let along = [(b[0] - a[0]) / long, (b[1] - a[1]) / long];
                let out = [-along[1], along[0]];
                let t = s - run.along[i - 1];
                let at = |u: f32, d: f32, y: f32| {
                    let u = t + u;
                    let x = a[0] + along[0] * u + out[0] * d;
                    [x, y, a[1] + along[1] * u + out[1] * d]
                };
                let shape = [(-half, 0.0), (-half, deep), (half, deep), (half, 0.0)];
                for pair in shape.windows(2) {
                    let [(u, d), (v, e)] = [pair[0], pair[1]];
                    self.quad([at(u, d, y0), at(v, e, y0), at(v, e, y1), at(u, d, y1)], c);
                }
                self.quad(
                    [
                        at(-half, deep, y1),
                        at(half, deep, y1),
                        at(half, 0.0, y1),
                        at(-half, 0.0, y1),
                    ],
                    c,
                );
            }
        }
    }

    /// A balcony before the wall from `a` to `b`: concrete slab, thick clad parapet
    /// (or low curb with framed metal rail) and anodized coping cap.
    pub fn balcony(
        &mut self,
        [a, b]: [Point; 2],
        y: f32,
        deep: f32,
        [slab, rail]: [Cover; 2],
        framed: bool,
        detailed: bool,
    ) {
        let out = outline::outward(&[a, b], 0);
        // A little short of its ends, where walls may stand.
        let side = [-out[1] * 0.04, out[0] * 0.04];
        let a = [a[0] - side[0], a[1] - side[1]];
        let b = [b[0] + side[0], b[1] + side[1]];
        let far = |p: Point, d: f32| [p[0] + out[0] * d, p[1] + out[1] * d];
        let (c, d) = (far(a, deep), far(b, deep));
        let o = [c, d, b, a];
        self.sheet(&o, y, true, slab.open(220));
        self.sheet(&o, y - 0.18, false, slab.open(135));
        let outer = [a, c, d, b];
        let cap = Cover::METAL.colour(0x32363B);
        let thick = 0.10;
        let in_side = [-out[1] * thick, out[0] * thick];
        let ia = [a[0] - in_side[0], a[1] - in_side[1]];
        let ib = [b[0] + in_side[0], b[1] + in_side[1]];
        let (ic, id) = (far(ia, deep - thick), far(ib, deep - thick));
        let inner = [ib, id, ic, ia];
        let wall_top = if framed { y + 0.36 } else { y + 0.96 };
        let cap_y = if framed { y + 1.04 } else { wall_top + 0.06 };
        let cap_low = if framed { y + 0.98 } else { wall_top };
        if detailed {
            // Full 3D balcony: separate slab fascia, 3-sided outer + inner parapet and coping.
            for pair in outer.windows(2) {
                let [p, q] = [pair[0], pair[1]];
                self.quad(
                    [
                        [p[0], y - 0.18, p[1]],
                        [q[0], y - 0.18, q[1]],
                        [q[0], y, q[1]],
                        [p[0], y, p[1]],
                    ],
                    slab,
                );
                self.quad(
                    [
                        [p[0], y, p[1]],
                        [q[0], y, q[1]],
                        [q[0], wall_top, q[1]],
                        [p[0], wall_top, p[1]],
                    ],
                    rail,
                );
            }
            for pair in inner.windows(2) {
                let [p, q] = [pair[0], pair[1]];
                self.quad(
                    [
                        [p[0], y + 0.005, p[1]],
                        [q[0], y + 0.005, q[1]],
                        [q[0], wall_top, q[1]],
                        [p[0], wall_top, p[1]],
                    ],
                    rail.open(160),
                );
            }
            if framed {
                for p in [c, d] {
                    let post = [p[0] - out[0] * 0.04, p[1] - out[1] * 0.04];
                    self.face(
                        [post[0], wall_top, post[1]],
                        out,
                        [0.06, cap_low - wall_top],
                        cap,
                    );
                }
            }
            let inner_fwd = [ia, ic, id, ib];
            for (pair_o, pair_i) in outer.windows(2).zip(inner_fwd.windows(2)) {
                let [po, qo] = [pair_o[0], pair_o[1]];
                let [pi, qi] = [pair_i[0], pair_i[1]];
                self.quad(
                    [
                        [po[0], cap_low, po[1]],
                        [qo[0], cap_low, qo[1]],
                        [qo[0], cap_y, qo[1]],
                        [po[0], cap_y, po[1]],
                    ],
                    cap,
                );
                self.quad(
                    [
                        [po[0], cap_y, po[1]],
                        [qo[0], cap_y, qo[1]],
                        [qi[0], cap_y, qi[1]],
                        [pi[0], cap_y, pi[1]],
                    ],
                    cap,
                );
            }
        } else {
            // Compact 32-vertex balcony for tall megablocks: full exterior + dark metal front coping.
            self.quad(
                [
                    [c[0], y - 0.18, c[1]],
                    [d[0], y - 0.18, d[1]],
                    [d[0], y, d[1]],
                    [c[0], y, c[1]],
                ],
                slab,
            );
            for (idx, pair) in outer.windows(2).enumerate() {
                let [p, q] = [pair[0], pair[1]];
                let low = if idx == 1 { y } else { y - 0.18 };
                self.quad(
                    [
                        [p[0], low, p[1]],
                        [q[0], low, q[1]],
                        [q[0], wall_top, q[1]],
                        [p[0], wall_top, p[1]],
                    ],
                    rail,
                );
            }
            self.quad(
                [
                    [c[0], cap_low, c[1]],
                    [d[0], cap_low, d[1]],
                    [d[0], cap_y, d[1]],
                    [c[0], cap_y, c[1]],
                ],
                cap,
            );
            self.quad(
                [
                    [c[0], cap_y, c[1]],
                    [d[0], cap_y, d[1]],
                    [id[0], cap_y, id[1]],
                    [ic[0], cap_y, ic[1]],
                ],
                cap,
            );
        }
    }

    /// A planter box with greenery nestled inside a balcony rail.
    pub fn balcony_planter(&mut self, a: Point, b: Point, y: f32, deep: f32, t: f32, tone: u32) {
        let out = outline::outward(&[a, b], 0);
        let turn = out[0].atan2(out[1]);
        let long = outline::length(a, b);
        let half_w = (long * 0.22).clamp(0.42, 0.72);
        let at = [
            a[0] + (b[0] - a[0]) * t + out[0] * (deep - 0.30).max(0.32),
            y + 0.01,
            a[1] + (b[1] - a[1]) * t + out[1] * (deep - 0.30).max(0.32),
        ];
        let pot = Cover::CAST.colour(0x6E6B66).open(190);
        self.block(
            [at[0], at[1] + 0.20, at[2]],
            [half_w, 0.20, 0.17],
            turn,
            false,
            pot,
        );
        let plant = [Plant::Bush, Plant::Azalea, Plant::Hydrangea, Plant::Hedge][tone as usize % 4];
        self.marks.push(Mark {
            item: Item::Plant(Grown {
                plant,
                height: 0.78 + (tone % 3) as f32 * 0.14,
                radius: half_w * 0.92,
                petal: None,
                leaf: None,
            }),
            at: [at[0], at[1] + 0.36, at[2]],
            turn,
            piece: 0,
        });
    }

    /// How many corners there are so far.
    pub fn corners(&self) -> usize {
        self.vertices.len()
    }

    /// A box before the wall from `a` to `b`, a floor high: a balcony that somebody
    /// has closed with windows. `lid` covers the last of them.
    pub fn oriel(&mut self, [a, b]: [Point; 2], y: f32, deep: f32, lid: bool, covers: [Cover; 2]) {
        let [slab, glass] = covers;
        let out = outline::outward(&[a, b], 0);
        let side = [-out[1] * 0.06, out[0] * 0.06];
        let a = [a[0] - side[0], a[1] - side[1]];
        let b = [b[0] + side[0], b[1] + side[1]];
        let far = |p: Point| [p[0] + out[0] * deep, p[1] + out[1] * deep];
        let (c, d) = (far(a), far(b));
        self.sheet(&[c, d, b, a], y - 0.18, false, slab.open(140));
        if lid {
            self.sheet(&[c, d, b, a], y + 2.81, true, slab);
        }
        for (cover, low, high) in [(slab, -0.18, 0.10), (glass, 0.10, 2.81)] {
            for pair in [a, c, d, b].windows(2) {
                let [p, q] = [pair[0], pair[1]];
                let corners = [(p, low), (q, low), (q, high), (p, high)];
                let corners = corners.map(|(p, h)| [p[0], y + h, p[1]]);
                self.side([p, q], corners, cover);
            }
        }
    }

    /// Something that hangs over a rail: `at` is the middle of its lower edge.
    pub fn cloth(&mut self, at: Vec3, out: Point, [wide, high]: Point, c: Cover) {
        self.face(at, out, [wide, high], c);
    }

    /// An upright plate that faces `out`, from the middle of its lower edge.
    fn face(&mut self, [x, y, z]: Vec3, out: Point, [wide, high]: Point, c: Cover) {
        let right = [out[1] * wide * 0.5, -out[0] * wide * 0.5];
        let at = |s: f32, h: f32| [x + right[0] * s, y + h, z + right[1] * s];
        self.quad(
            [at(-1.0, 0.0), at(1.0, 0.0), at(1.0, high), at(-1.0, high)],
            c,
        );
    }

    /// The outer part of an air conditioner on a wall. `at` is where the middle of
    /// its lower edge meets the wall.
    pub fn cooler(&mut self, at: Vec3, out: Point, c: Cover) {
        const SIZE: Vec3 = [0.82, 0.60, 0.34];
        let [w, h, d] = SIZE;
        let right = [out[1], -out[0]];
        let place = |s: f32, e: f32| {
            let [x, z] = [0, 1].map(|k| right[k] * s + out[k] * e);
            [at[0] + x, at[1], at[2] + z]
        };
        self.face(place(0.0, d), out, [w, h], c);
        for s in [-1.0, 1.0] {
            self.face(place(s * w * 0.5, d * 0.5), right.map(|v| v * s), [d, h], c);
        }
        let top = |s: f32, e: f32| {
            let p = place(s * w * 0.5, e);
            [p[0], p[1] + h, p[2]]
        };
        self.quad(
            [top(-1.0, d), top(1.0, d), top(1.0, 0.0), top(-1.0, 0.0)],
            c,
        );
        let mut grille = place(-0.13, d + 0.012);
        grille[1] += 0.08;
        self.face(grille, out, [0.46, 0.44], Cover::GRILLE.colour(0x74787C));
    }

    /// A board with writing on both of its sides that stands out of a wall. `foot`
    /// is the end of its lower edge at the wall, and `word` tells which it is.
    pub fn blade(&mut self, foot: Vec3, out: Point, [wide, high]: Point, word: u32) {
        const HALF: f32 = 0.09;
        let signs = Cover::SMOOTH.skin(Skin::Signs);
        let edge = Cover::METAL.colour(0x2F3438);
        let right = [out[1], -out[0]];
        let place = |s: f32, e: f32, h: f32| {
            let [x, z] = [0, 1].map(|k| right[k] * s + out[k] * e);
            [foot[0] + x, foot[1] + h, foot[2] + z]
        };
        let u = (word % 64) as f32;
        for s in [-1.0, 1.0] {
            // Letters run from left to right on either side of it.
            let (from, to) = if s > 0.0 { (wide, 0.0) } else { (0.0, wide) };
            let corners = [
                place(s * HALF, from, 0.0),
                place(s * HALF, to, 0.0),
                place(s * HALF, to, high),
                place(s * HALF, from, high),
            ];
            let normal = [right[0] * s, 0.0, right[1] * s];
            let uv = [[u, 0.0], [u + 1.0, 0.0], [u + 1.0, 3.0], [u, 3.0]];
            self.pane(corners, normal, uv, signs);
        }
        for (e, way) in [(wide, 1.0), (0.0, -1.0)] {
            self.face(
                place(0.0, e, 0.0),
                out.map(|v| v * way),
                [2.0 * HALF, high],
                edge,
            );
        }
        for (h, way) in [(high, 1.0), (0.0, -1.0)] {
            let at = |s: f32, e: f32| place(s * HALF * way, e, h);
            self.quad(
                [at(-1.0, wide), at(1.0, wide), at(1.0, 0.0), at(-1.0, 0.0)],
                edge,
            );
        }
        // Two arms hold it.
        for h in [0.22, 0.82] {
            let (from, to) = (place(0.0, -0.45, high * h), place(0.0, 0.0, high * h));
            self.beam(from, to, 0.06, [0.0, 1.0, 0.0], edge);
        }
    }

    /// A box on a side, `out` metres from its back to its front, without a back.
    pub fn case(&mut self, side: Side, u: Point, y: Point, out: Point, c: Cover) {
        self.quad(side.plate(u, y, out[1]), c);
        let [[u0, u1], [y0, y1], [e0, e1]] = [u, y, out];
        let at = |u: f32, y: f32, e: f32| side.at(u, y, e);
        let rims = [
            [
                at(u0, y0, e0),
                at(u0, y0, e1),
                at(u0, y1, e1),
                at(u0, y1, e0),
            ],
            [
                at(u1, y0, e1),
                at(u1, y0, e0),
                at(u1, y1, e0),
                at(u1, y1, e1),
            ],
            [
                at(u0, y1, e1),
                at(u1, y1, e1),
                at(u1, y1, e0),
                at(u0, y1, e0),
            ],
            [
                at(u0, y0, e0),
                at(u1, y0, e0),
                at(u1, y0, e1),
                at(u0, y0, e1),
            ],
        ];
        for (k, rim) in rims.into_iter().enumerate() {
            // Nobody looks up at much light below it.
            self.quad(rim, if k == 3 { c.open(c.open / 2) } else { c });
        }
    }

    /// A printed board under lamps that lies on a plate `out` metres before a side.
    pub fn print(&mut self, side: Side, u: Point, y: Point, out: f32, piece: Piece) {
        let runs = match piece {
            Piece::Ribbon => (u[1] - u[0]) / ((y[1] - y[0]) * piece.shape()),
            _ => 1.0,
        };
        let uv = [[0.0, 1.0], [runs, 1.0], [runs, 0.0], [0.0, 0.0]];
        self.pane(
            side.plate(u, y, out),
            side.normal(),
            uv,
            shown(PRINT, piece),
        );
    }

    /// An upright board with words, three times as high as it is wide.
    pub fn words(&mut self, side: Side, u: Point, y: Point, out: f32, word: u32) {
        let k = (word % 64) as f32;
        let uv = [[k, 0.0], [k + 1.0, 0.0], [k + 1.0, 3.0], [k, 3.0]];
        let signs = Cover::SMOOTH.skin(Skin::Signs);
        self.pane(side.plate(u, y, out), side.normal(), uv, signs);
    }

    /// Canvas over a shop window from `a` to `b`, in one colour or in two by turns.
    /// It hangs from `y` and falls by `drop` metres on its way out.
    pub fn awning(&mut self, [a, b]: [Point; 2], y: f32, [deep, drop]: Point, tones: [u32; 2]) {
        let out = outline::outward(&[a, b], 0);
        let long = outline::length(a, b);
        let parts = if tones[0] == tones[1] {
            1
        } else {
            (long / 0.55).round().max(2.0) as u32
        };
        let at = |t: f32, e: f32, y: f32| {
            let [x, z] = [0, 1].map(|k| a[k] + (b[k] - a[k]) * t + out[k] * e);
            [x, y, z]
        };
        let front = y - drop;
        for k in 0..parts {
            let [s, t] = [k, k + 1].map(|k| k as f32 / parts as f32);
            let c = Cover::SMOOTH.colour(tones[k as usize % 2]);
            self.quad(
                [
                    at(s, deep, front),
                    at(t, deep, front),
                    at(t, 0.0, y),
                    at(s, 0.0, y),
                ],
                c,
            );
            let low = front - 0.20;
            self.quad(
                [
                    at(s, deep, low),
                    at(t, deep, low),
                    at(t, deep, front),
                    at(s, deep, front),
                ],
                c,
            );
        }
        let under = Cover::SMOOTH.colour(tones[1]).open(130);
        self.quad(
            [
                at(0.0, 0.0, y - 0.03),
                at(1.0, 0.0, y - 0.03),
                at(1.0, deep, front - 0.03),
                at(0.0, deep, front - 0.03),
            ],
            under,
        );
    }

    /// A video wall that follows the outline from `from` to `to` metres along
    /// it, on a dark frame some metres before the wall.
    pub fn screen(&mut self, o: &[Point], reach: Point, y: Point, out: f32) {
        let (long, high) = (reach[1] - reach[0], y[1] - y[0]);
        let tall = long < high;
        // Show the middle of the clip where the wall has another shape.
        let shape = long / high * if tall { 16.0 / 9.0 } else { 9.0 / 16.0 };
        let show = Cover {
            class: models::SCREEN,
            shade: [if tall { 128 } else { 0 }, 0, 0],
            ..Cover::SMOOTH
        };
        let part = [shape.min(1.0), (1.0 / shape).min(1.0)];
        self.lit(o, reach, y, out, show, part);
    }

    /// A print in the same frame, also around a corner. One that `shines` is a screen
    /// that goes through all prints of its kind, from this one on.
    pub fn show(
        &mut self,
        o: &[Point],
        reach: Point,
        y: Point,
        out: f32,
        piece: Piece,
        shines: bool,
    ) {
        let how = if shines { REEL } else { PRINT };
        self.lit(o, reach, y, out, shown(how, piece), [1.0; 2]);
    }

    /// A picture that shines, on a dark frame. `part` is how much of it shows, about
    /// its middle.
    fn lit(
        &mut self,
        o: &[Point],
        [from, to]: Point,
        [y0, y1]: Point,
        out: f32,
        show: Cover,
        [wide, high]: Point,
    ) {
        let outer = outline::grown(o, out);
        // Lengths differ a little on the outer line, so go by the inner one.
        let place = |s: f32, out: f32| {
            let (mut left, n) = (s, o.len());
            for i in 0..n {
                let j = (i + 1) % n;
                let long = outline::length(o[i], o[j]);
                if left <= long || i + 1 == n {
                    let t = (left / long.max(1e-6)).min(1.0);
                    let mix = |a: Point, b: Point| [0, 1].map(|k| a[k] + (b[k] - a[k]) * t);
                    let (p, q) = (mix(o[i], o[j]), mix(outer[i], outer[j]));
                    return [0, 1].map(|k| p[k] + (q[k] - p[k]) * out);
                }
                left -= long;
            }
            o[0]
        };
        let mut stops = vec![from];
        let mut at = 0.0;
        for i in 0..o.len() {
            if at > from + 0.05 && at < to - 0.05 {
                stops.push(at);
            }
            at += outline::length(o[i], o[(i + 1) % o.len()]);
        }
        stops.push(to);
        let long = to - from;
        let dark = Cover::SMOOTH.colour(0x15171A);
        for pair in stops.windows(2) {
            let share = |s: f32| (s - from) / long;
            let upright = |s: [f32; 2], out: f32, y: [f32; 2]| {
                let [a, b] = s.map(|s| place(s, out));
                [
                    [a[0], y[0], a[1]],
                    [b[0], y[0], b[1]],
                    [b[0], y[1], b[1]],
                    [a[0], y[1], a[1]],
                ]
            };
            let [a, b, c, d] = upright([pair[0], pair[1]], 1.0, [y0, y1]);
            let normal = normalize(cross(sub(b, a), sub(d, a)));
            let [l, r] = [pair[0], pair[1]].map(|s| 0.5 + (share(s) - 0.5) * wide);
            let [top, foot] = [0.5 - high * 0.5, 0.5 + high * 0.5];
            self.pane(
                [a, b, c, d],
                normal,
                [[l, foot], [r, foot], [r, top], [l, top]],
                show,
            );
            // The frame, a little behind it and larger.
            let behind = upright([pair[0], pair[1]], 0.75, [y0 - 0.35, y1 + 0.35]);
            self.quad(behind, dark);
            for (y, e) in [(y0 - 0.35, 0.0), (y1 + 0.35, 1.0)] {
                let [a, b] = [pair[0], pair[1]].map(|s| place(s, 0.0));
                let [c, d] = [pair[1], pair[0]].map(|s| place(s, 0.75));
                let q = [d, c, b, a].map(|p| [p[0], y, p[1]]);
                self.quad(if e > 0.0 { q } else { [q[3], q[2], q[1], q[0]] }, dark);
            }
        }
    }

    /// A pool in a floor, behind a rim of pale stone and lined with small tiles.
    pub fn pool(&mut self, o: &[Point], y: f32) {
        let rim = Cover::GRANITE.colour(0xCFCABF);
        let edge = outline::grown(o, 0.38);
        self.edged(&edge, [y - 0.02, y + 0.13], 0.0, rim);
        self.ledge(o, &outline::grown(&edge, -WORN[1]), y + 0.13, true, rim);
        let back: Outline = o.iter().rev().copied().collect();
        let water = Cover::GLAZED.colour(0x4FA3AE);
        self.wall(&back, y + 0.02, y + 0.13, water.open(200));
        self.sheet(o, y + 0.06, true, water);
    }

    /// A clipped hedge or a bed of shrubs on a level.
    pub fn hedge(&mut self, middle: Vec3, half: Vec3, turn: f32, tone: u32) {
        /// How much longer the models of beds are than they are deep.
        const LONG: f32 = 2.35;
        let [x, y, z] = middle;
        let [long, high, deep] = half;
        let plant = [Plant::Hedgerow, Plant::Border][tone as usize / 3 % 2];
        // It stands for the plants from afar, and from near they hide it. Between
        // loose shrubs only a mound has room.
        let c = Cover::LEAVES.colour([0x33472A, 0x2F4427, 0x3A4E2E][tone as usize % 3]);
        let tall = high * if plant == Plant::Border { 0.34 } else { 0.70 };
        let body = [long * 0.80, tall, deep * 0.66];
        self.block([x, y + tall, z], body, turn, false, c);
        let rows = (deep * LONG / long).round().max(1.0);
        let count = (long * rows / (deep * LONG)).round().clamp(1.0, 6.0);
        let share = |k: f32, of: f32| (2.0 * k + 1.0) / of - 1.0;
        let spots: Vec<Point> = (0..(rows * count) as u32)
            .map(|k| k as f32)
            .map(|k| {
                [
                    long * share(k % count, count),
                    deep * share((k / count).floor(), rows),
                ]
            })
            .collect();
        let spots = outline::moved(&outline::turned(&spots, turn), x, z);
        for (k, [x, z]) in spots.into_iter().enumerate() {
            self.marks.push(Mark {
                item: Item::Plant(Grown {
                    plant,
                    height: high * if plant == Plant::Border { 2.6 } else { 2.2 },
                    radius: long / count * 1.05,
                    petal: None,
                    leaf: None,
                }),
                at: [x, y - 0.03, z],
                // Neighbours never show the same side.
                turn: turn + std::f32::consts::PI * (k % 2) as f32,
                piece: 0,
            });
        }
    }

    pub fn tree(&mut self, [x, y, z]: Vec3, height: f32, radius: f32) {
        self.marks.push(Mark {
            item: Item::Tree { height, radius },
            at: [x, y, z],
            turn: 0.0,
            piece: 0,
        });
    }

    /// Plants along the edge of a terrace, with a tree here and there. They
    /// keep clear of what stands on it.
    pub fn garden(&mut self, o: &[Point], y: f32, seed: u32, above: &[Outline]) {
        let above: Vec<Outline> = above.iter().map(|a| outline::grown(a, 1.9)).collect();
        let edge = outline::grown(o, -1.33);
        // Beds end before the rail, also around a corner.
        let room = outline::grown(o, -0.45);
        let whole: f32 = (0..edge.len())
            .map(|i| outline::length(edge[i], edge[(i + 1) % edge.len()]))
            .sum();
        let count = (whole / 4.6) as u32;
        let mut beds: Vec<Outline> = Vec::new();
        for k in 0..count {
            let mixed = (k + 1).wrapping_mul(0x9e37_79b9) ^ seed.wrapping_mul(0x85eb_ca6b);
            let mixed = (mixed ^ mixed >> 15).wrapping_mul(0x2c1b_3c6d) >> 8;
            if mixed.is_multiple_of(5) {
                continue;
            }
            let ([x, z], out) = Self::spot(&edge, (k as f32 + 0.5) * whole / count as f32);
            if above.iter().any(|a| outline::holds(a, [x, z])) {
                continue;
            }
            let turn = out[0].atan2(out[1]);
            // No two beds side by side are as high or as deep as each other.
            let tall = 0.35 + (mixed >> 4 & 7) as f32 * 0.07 + (k % 4) as f32 * 0.013;
            let deep = 0.68 + (k % 5) as f32 * 0.023;
            let long = 1.7 + (mixed >> 8 & 3) as f32 * 0.15 + (k % 3) as f32 * 0.027;
            let bed = |long: f32| {
                let bed = outline::rect(2.0 * long, 2.0 * deep);
                outline::moved(&outline::turned(&bed, turn), x, z)
            };
            let fits = |bed: &Outline| {
                let inside = |o: &Outline, p: Point| outline::holds(o, p);
                // Two long beds may cross without a corner in each other.
                let spine = |o: &Outline| {
                    let half = |i: usize, j: usize| [0, 1].map(|k| (o[i][k] + o[j][k]) * 0.5);
                    let (a, b) = (half(0, 3), half(1, 2));
                    let at = move |t: f32| [0, 1].map(|k| a[k] + (b[k] - a[k]) * t);
                    let ends = [o[0], o[1], o[2], o[3]].into_iter();
                    ends.chain([0.0, 0.25, 0.5, 0.75, 1.0].map(at))
                };
                bed.iter().all(|&p| inside(&room, p))
                    && beds.iter().all(|other| {
                        !spine(bed).any(|p| inside(other, p))
                            && !spine(other).any(|p| inside(bed, p))
                    })
            };
            let Some(long) = [long, 1.3, 0.9].into_iter().find(|&l| fits(&bed(l + 0.05))) else {
                continue;
            };
            beds.push(bed(long));
            self.hedge([x, y, z], [long, tall, deep], turn, mixed);
            if mixed % 5 < 3 {
                let height = 3.2 + (mixed >> 12 & 7) as f32 * 0.3;
                self.tree([x, y + 0.3, z], height, height * 0.36);
            }
        }
    }

    /// A main volume, as it looks from far away.
    pub fn volume(&mut self, o: &[Point], y0: f32, y1: f32) {
        self.distant(o, y0, y1, Part::Wall);
    }

    /// The same for a part whose walls are one large screen.
    pub fn shining(&mut self, o: &[Point], y0: f32, y1: f32) {
        self.distant(o, y0, y1, Part::Screen);
    }

    fn distant(&mut self, o: &[Point], y0: f32, y1: f32, part: Part) {
        let (mut low, mut high) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
        for p in o {
            for a in 0..2 {
                low[a] = low[a].min(p[a]);
                high[a] = high[a].max(p[a]);
            }
        }
        let middle = [0, 1].map(|a| (low[a] + high[a]) * 0.5);
        let half = [0, 1].map(|a| (high[a] - low[a]) * 0.5);
        self.far.push(Block {
            center: [middle[0], (y0 + y1) * 0.5, middle[1]],
            half: [half[0], (y1 - y0) * 0.5, half[1]],
            part,
            coat: Coat::Wall,
        });
    }

    pub fn finish(self) -> (ModelMesh, Vec<Mark>) {
        let index = |i: u32| u16::try_from(i).expect("a building has few corners");
        let indices = self.indices.into_iter().map(index).collect();
        let mesh = ModelMesh {
            far: self.far,
            ..ModelMesh::stood(self.vertices, indices)
        };
        (mesh, self.marks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worn_edges_keep_the_outline() {
        let square = outline::rect(6.0, 4.0);
        let meshes = [Mason::default(), Mason::sharp()].map(|mut m| {
            m.wall(&square, 0.0, 3.0, Cover::SMOOTH);
            m.slab(
                &square,
                &outline::grown(&square, 0.4),
                [3.0, 3.3],
                Cover::SMOOTH,
            );
            m
        });
        let [worn, sharp] = &meshes;
        assert!(worn.corners() > sharp.corners());
        let reach = |m: &Mason, a: usize| {
            let along = m.vertices.iter().map(|v| v.position[a].abs());
            along.fold(0.0_f32, f32::max)
        };
        for a in 0..3 {
            assert!((reach(worn, a) - reach(sharp, a)).abs() < LIP + 1e-4);
        }
    }

    #[test]
    fn a_bed_of_any_size_is_filled_with_plants_that_fit_it() {
        for (half, tone) in [
            ([1.7, 0.5, 0.68], 0),
            ([0.9, 0.3, 0.3], 4),
            ([4.0, 0.6, 1.4], 5),
        ] {
            let mut m = Mason::default();
            m.hedge([0.0; 3], half, 0.0, tone);
            assert!(!m.marks.is_empty());
            for mark in &m.marks {
                assert!(mark.at[0].abs() < half[0] && mark.at[2].abs() < half[2]);
            }
        }
    }

    #[test]
    fn people_look_into_the_windows_of_shops_from_the_street() {
        let plan = outline::rect(80.0, 18.0);
        let marks = |y0: f32, skin| {
            let mut m = Mason::default();
            m.wall(&plan, y0, y0 + 4.0, Cover::PANEL.wall().skin(skin));
            m.marks
        };
        let all = marks(0.0, Skin::Shops);
        assert!((3..30).contains(&all.len()), "{}", all.len());
        for mark in &all {
            assert!(matches!(mark.item, Item::Person(Pose::Browse)));
            // A step away from the glass, and looking at it.
            assert!((0.8..1.2).contains(&(mark.at[2] - 9.0)), "{:?}", mark.at);
            assert!(mark.at[0].abs() < 40.0 && mark.turn.cos() < -0.8);
        }
        for (i, a) in all.iter().enumerate() {
            let apart = |b: &Mark| (a.at[0] - b.at[0]).abs();
            assert!(all[i + 1..].iter().all(|b| apart(b) > 0.6));
        }
        assert!(marks(4.0, Skin::Shops).is_empty(), "nobody floats");
        assert!(marks(0.0, Skin::Curtain).is_empty());
    }

    use crate::material_maps::MATERIALS;

    #[test]
    fn covers_name_the_textures_they_mean() {
        for (cover, name) in [
            (Cover::SMOOTH, "smooth"),
            (Cover::BRICK, "brick"),
            (Cover::STONE, "stone"),
            (Cover::WOOD, "wood"),
            (Cover::GRAVEL, "gravel"),
            (Cover::PAVING, "paving"),
            (Cover::LEAVES, "leaves"),
            (Cover::SOLAR, "solar"),
            (Cover::CERAMIC, "ceramic"),
            (Cover::CAST, "cast"),
            (Cover::GRASS, "grass"),
            (Cover::PAINTED, "painted"),
            (Cover::PANEL, "panel"),
            (Cover::TILES, "tiles"),
            (Cover::FELT, "felt"),
            (Cover::GRANITE, "granite"),
            (Cover::TRAVERTINE, "travertine"),
            (Cover::GLAZED, "glazed"),
            (Cover::RIBBED, "ribbed"),
            (Cover::ASHLAR, "ashlar"),
            (Cover::SLAT, "slat"),
            (Cover::METAL, "metal"),
            (Cover::GRILLE, "grille"),
            (Cover::SLAB, "slab"),
        ] {
            assert_eq!(MATERIALS[usize::from(cover.layer)], name);
            // The shader reads the size of a repeat from one byte.
            assert!(cover.metres * 40.0 < 256.0, "{name}");
        }
    }

    #[test]
    fn walls_face_outward_and_hold_whole_bays() {
        let mut m = Mason::default();
        let plan = outline::round(30.0, 20.0, 4.0);
        m.wall(&plan, 0.0, 40.0, Cover::PANEL.wall().skin(Skin::Curtain));
        for t in m.indices.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|i| m.vertices[i as usize]);
            let n = cross(sub(b.position, a.position), sub(c.position, a.position));
            let middle = [0, 2].map(|k| (a.position[k] + b.position[k] + c.position[k]) / 3.0);
            assert!(
                n[0] * middle[0] + n[2] * middle[1] > 0.0,
                "a wall faces inward"
            );
        }
        let layout = Skin::Curtain.layout();
        let last = m.vertices.last().unwrap().uv;
        assert!(
            (last[0] / layout.bay)
                .fract()
                .min(1.0 - (last[0] / layout.bay).fract())
                < 0.01
        );
        assert_eq!((last[1] / layout.storey).round(), 10.0);
        let (mesh, _) = m.finish();
        assert_eq!(mesh.half[1], 20.0);
        assert!((mesh.half[0] - 15.0).abs() < 0.01);
    }
}
