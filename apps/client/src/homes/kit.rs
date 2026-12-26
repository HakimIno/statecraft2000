//! Sculpted modular architectural primitives for procedural residential homes.
//!
//! Coordinates are in client metres: `+X` east (right), `+Y` up, `+Z` south
//! (toward the street). Every wall volume sits on a chamfered foundation plinth,
//! windows and doors are carved into real recessed 3D reveals with protruding
//! sills, headers, mullions and Phase 1 3D parallax glass, and roofs carry
//! overhanging soffits, fascia boards, 3D ridge caps and gutters.
#![allow(clippy::too_many_arguments)]
use super::ground::{Entry, Grounds, Look};
use crate::{
    camera::{Vec3, cross, normalize, sub},
    flora::Grown,
    material_maps::MATERIALS,
    models::{self, Block, Coat, Country, Item, Mark, ModelMesh, ModelVertex, Part},
    plants::Plant,
};

/// Material finish for a modular architectural surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat {
    pub layer: u8,
    pub metres: f32,
    pub class: u8,
    pub shade: [u8; 3],
    pub open: u8,
    pub skin: u8,
    /// How high the ledge above it is, in steps of 5 cm.
    pub ledge: u8,
}

/// What a surface of a house stands under. The shader lets rain and dirt run down
/// from there. Matches `HOUSE` and the following in `boxes.wgsl`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Ledge {
    None = 1,
    Eave,
    /// Openness says how much water runs here, 0 for most.
    Sill,
    Cap,
}

impl Mat {
    pub const fn of(layer: u8, metres: f32) -> Self {
        Self {
            layer,
            metres,
            class: models::PLAIN,
            shade: [255; 3],
            open: 255,
            skin: 0,
            ledge: 0,
        }
    }

    /// The same below a ledge at some height above the ground.
    pub fn under(self, ledge: Ledge, high: f32) -> Self {
        Self {
            skin: ledge as u8,
            ledge: (high * 20.0).round().clamp(0.0, 255.0) as u8,
            ..self
        }
    }

    pub const SMOOTH: Self = Self::of(0, 2.0);
    pub const PLASTER: Self = Self::of(1, 3.0);
    pub const WOOD: Self = Self::of(5, 2.4);
    pub const TILES: Self = Self::of(6, 2.4);
    pub const SLATE: Self = Self::of(7, 2.0);
    pub const SEAM: Self = Self::of(8, 2.0);
    pub const CORRUGATED: Self = Self::of(9, 1.8);
    pub const SHINGLE: Self = Self::of(41, 2.2);
    /// Boards of a deck that sun and rain have worn.
    pub const PLANKS: Self = Self::of(54, 1.7);
    /// Horizontal architectural timber/composite slats.
    pub const SLAT: Self = Self::of(44, 2.0);
    /// Brushed anodized architectural metal trim and frames.
    pub const METAL: Self = Self::of(45, 2.4);
    /// Louvered HVAC / AC condenser grille.
    pub const GRILLE: Self = Self::of(46, 0.6);
    /// Poured broom-finished exterior concrete floor, plinth and driveway slab.
    pub const SLAB: Self = Self::of(49, 3.2);

    pub const fn rgb(self, hex: u32) -> Self {
        Self {
            shade: [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8],
            ..self
        }
    }

    pub const fn wall(self) -> Self {
        Self {
            class: models::WALL,
            shade: [255; 3],
            ..self
        }
    }

    pub const fn roof(self) -> Self {
        Self {
            class: models::ROOF,
            shade: [255; 3],
            ..self
        }
    }

    pub const fn accent(self) -> Self {
        Self {
            class: models::ACCENT,
            shade: [255; 3],
            ..self
        }
    }

    /// Warm architectural porch or gate lantern (illuminates after dark).
    pub const fn lamp(hex: u32) -> Self {
        Self {
            layer: 0,
            metres: 1.0,
            class: models::LAMP,
            shade: [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8],
            open: 255,
            skin: 1, // AFTER_DARK
            ledge: 0,
        }
    }

    pub const fn open(self, open: u8) -> Self {
        Self { open, ..self }
    }
}

/// Which cardinal side of a rectangular volume a facade faces.
/// Front is `+Z` (street), Right is `+X`, Back is `-Z`, Left is `-X`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Side {
    Front,
    Right,
    Back,
    Left,
}

/// Local 2D coordinate frame on a vertical facade:
/// `u` runs left-to-right when viewing the wall from outside, `v` runs upward (`+Y`),
/// `n` points outward from the wall face.
#[derive(Clone, Copy, Debug)]
pub struct WallFrame {
    pub origin: Vec3,
    pub u_dir: Vec3,
    pub n_dir: Vec3,
    pub half_w: f32,
}

impl WallFrame {
    pub fn of(cx: f32, cz: f32, w: f32, d: f32, side: Side) -> Self {
        match side {
            Side::Front => Self {
                origin: [cx, 0.0, cz + d * 0.5],
                u_dir: [1.0, 0.0, 0.0],
                n_dir: [0.0, 0.0, 1.0],
                half_w: w * 0.5,
            },
            Side::Right => Self {
                origin: [cx + w * 0.5, 0.0, cz],
                u_dir: [0.0, 0.0, -1.0],
                n_dir: [1.0, 0.0, 0.0],
                half_w: d * 0.5,
            },
            Side::Back => Self {
                origin: [cx, 0.0, cz - d * 0.5],
                u_dir: [-1.0, 0.0, 0.0],
                n_dir: [0.0, 0.0, -1.0],
                half_w: w * 0.5,
            },
            Side::Left => Self {
                origin: [cx - w * 0.5, 0.0, cz],
                u_dir: [0.0, 0.0, 1.0],
                n_dir: [-1.0, 0.0, 0.0],
                half_w: d * 0.5,
            },
        }
    }

    pub fn at(&self, u: f32, v: f32, n: f32) -> Vec3 {
        [
            self.origin[0] + self.u_dir[0] * u + self.n_dir[0] * n,
            self.origin[1] + v,
            self.origin[2] + self.u_dir[2] * u + self.n_dir[2] * n,
        ]
    }
}

/// A carved 3D opening on a facade wall.
#[derive(Clone, Copy, Debug)]
pub struct Opening {
    pub kind: OpeningKind,
    /// Center along wall (`u`), bottom height (`v0`), width, height.
    pub u: f32,
    pub v0: f32,
    pub w: f32,
    pub h: f32,
    pub frame: Mat,
    pub trim: Option<Mat>,
    pub cols: u8,
    pub rows: u8,
    pub inset: f32,
    pub shutter: Option<Mat>,
    pub visor: Option<Mat>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OpeningKind {
    Window,
    SlidingGlass,
    Door {
        panel: Mat,
        glazed_top: bool,
    },
    Garage {
        door: Mat,
    },
    /// A room as deep as the opening, for a car. The door is rolled up under its ceiling.
    Bay {
        door: Mat,
    },
}

impl Opening {
    pub fn window(u: f32, v0: f32, w: f32, h: f32, frame: Mat) -> Self {
        Self {
            kind: OpeningKind::Window,
            u,
            v0,
            w,
            h,
            frame,
            trim: Some(Mat::SMOOTH.rgb(0x9C968B)),
            cols: if w >= 2.2 {
                3
            } else if w >= 1.25 {
                2
            } else {
                1
            },
            rows: if h >= 1.75 { 2 } else { 1 },
            inset: 0.24,
            shutter: None,
            visor: None,
        }
    }

    pub fn sliding(u: f32, v0: f32, w: f32, h: f32, frame: Mat) -> Self {
        Self {
            kind: OpeningKind::SlidingGlass,
            u,
            v0,
            w,
            h,
            frame,
            trim: None,
            cols: if w >= 2.8 { 3 } else { 2 },
            rows: 1,
            inset: 0.28,
            shutter: None,
            visor: None,
        }
    }

    pub fn door(u: f32, v0: f32, w: f32, h: f32, panel: Mat, frame: Mat) -> Self {
        Self {
            kind: OpeningKind::Door {
                panel,
                glazed_top: true,
            },
            u,
            v0,
            w,
            h,
            frame,
            trim: Some(frame),
            cols: 1,
            rows: 1,
            inset: 0.30,
            shutter: None,
            visor: None,
        }
    }

    pub fn garage(u: f32, v0: f32, w: f32, h: f32, door: Mat, frame: Mat) -> Self {
        Self {
            kind: OpeningKind::Garage { door },
            u,
            v0,
            w,
            h,
            frame,
            trim: Some(frame),
            cols: 1,
            rows: 4,
            inset: 0.34,
            shutter: None,
            visor: None,
        }
    }

    /// An open garage, so many metres deep.
    pub fn bay(u: f32, v0: f32, [w, h]: [f32; 2], deep: f32, door: Mat, frame: Mat) -> Self {
        Self {
            kind: OpeningKind::Bay { door },
            inset: deep,
            ..Self::garage(u, v0, w, h, door, frame)
        }
    }

    pub const fn with_shutter(mut self, shutter: Mat) -> Self {
        self.shutter = Some(shutter);
        self
    }

    pub const fn with_visor(mut self, visor: Mat) -> Self {
        self.visor = Some(visor);
        self
    }

    pub const fn with_trim(mut self, trim: Option<Mat>) -> Self {
        self.trim = trim;
        self
    }
}

/// Where a point lies on its material: along `across`, and up the face. It is
/// measured from the middle of the lot, so courses of brick run on from one part
/// of a wall to the next around windows and up into a gable. Pictures run downward.
fn laid(p: Vec3, across: Vec3, normal: Vec3, metres: f32) -> [f32; 2] {
    let down = cross(across, normal);
    [across, down].map(|a| (p[0] * a[0] + p[1] * a[1] + p[2] * a[2]) / metres.max(0.1))
}

/// Metres that what stands on the ground reaches below it, so that no slope shows
/// a gap.
pub const DEEP: f32 = 1.2;
/// The [piece](Mark::piece) of what stands on a floor of the house instead of the ground.
pub const INSIDE: u8 = 1;
/// The height and the depth of a step.
pub const RISER: f32 = 0.17;
pub const TREAD: f32 = 0.30;

/// Builds a complete modular residential [`ModelMesh`] plus its [`Mark`]s.
pub struct HomeKit {
    vertices: Vec<ModelVertex>,
    indices: Vec<u16>,
    marks: Vec<Mark>,
    far: Vec<Block>,
    room_seq: u8,
    look: Look,
    pub grounds: Grounds,
    /// How high the roof hangs over the walls that are made now, by [`Side`]. Zero
    /// where none does, as at a gable.
    eaves: [f32; 4],
    /// What stands out from the walls so far, for tests.
    #[cfg(test)]
    pub blocks: Vec<Built>,
}

/// What stands out from the walls of a house, or is let into them.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Out {
    /// Windows and doors, a hand deep.
    Glass,
    Room,
    /// The roof of a room or of a garage.
    Roof,
    Canopy,
    Balcony,
    Oriel,
    /// Where the roof of the house hangs over. Smaller roofs may run into it.
    Eave,
}

/// The room that one of them takes. No two may meet.
#[cfg(test)]
#[derive(Clone, Copy, Debug)]
pub struct Built {
    pub what: Out,
    pub min: Vec3,
    pub max: Vec3,
}

impl HomeKit {
    /// Notes what stands on a wall: along it, upward and outward.
    pub fn claim(
        &mut self,
        what: Out,
        f: &WallFrame,
        [u0, u1]: [f32; 2],
        [v0, v1]: [f32; 2],
        [n0, n1]: [f32; 2],
    ) {
        #[cfg(test)]
        {
            let (a, b) = (f.at(u0, v0, n0), f.at(u1, v1, n1));
            let min = [0, 1, 2].map(|i| a[i].min(b[i]));
            let max = [0, 1, 2].map(|i| a[i].max(b[i]));
            self.blocks.push(Built { what, min, max });
        }
        #[cfg(not(test))]
        let _ = (what, f, u0, u1, v0, v1, n0, n1);
    }

    /// The same of a gable roof whose ridge runs outward, in slices.
    pub fn claim_gable(&mut self, f: &WallFrame, u: f32, w: f32, [y, rise]: [f32; 2], n: [f32; 2]) {
        const SLICES: usize = 8;
        for i in 0..SLICES {
            let [a, b] = [i, i + 1].map(|k| k as f32 / SLICES as f32 * 2.0 - 1.0);
            let high = y + rise * (1.0 - a.abs().min(b.abs())) + 0.16;
            let along = [u + a * w * 0.5, u + b * w * 0.5];
            self.claim(Out::Roof, f, along, [y, high], n);
        }
    }

    pub fn new(seed: u32, look: Look) -> Self {
        Self {
            look,
            grounds: Grounds::default(),
            eaves: [0.0; 4],
            #[cfg(test)]
            blocks: Vec::new(),
            vertices: Vec::with_capacity(4096),
            indices: Vec::with_capacity(6144),
            marks: Vec::new(),
            far: Vec::new(),
            room_seq: (seed & 0x0F) as u8,
        }
    }

    fn next_room(&mut self) -> u8 {
        self.room_seq = self.room_seq.wrapping_add(1);
        self.room_seq & 0x0F
    }

    pub(super) fn push_vert(&mut self, position: Vec3, normal: Vec3, uv: [f32; 2], m: Mat) -> u16 {
        let idx = self.vertices.len();
        debug_assert!(
            idx < u16::MAX as usize,
            "modular home exceeded u16 vertices"
        );
        let [nx, ny, nz] = normal.map(|v| (v.clamp(-1.0, 1.0) * 127.0).round() as i8);
        let [r, g, b] = m.shade;
        self.vertices.push(ModelVertex {
            position,
            normal: [nx, ny, nz, 0],
            color: [r, g, b, m.open],
            uv,
            finish: [
                m.layer.min(MATERIALS.len() as u8 - 1),
                m.class,
                if m.class <= models::ACCENT {
                    m.skin.max(Ledge::None as u8)
                } else {
                    m.skin
                },
                m.ledge,
            ],
        });
        idx as u16
    }

    /// The walls that follow belong to a volume under a roof that hangs over them at
    /// these heights: front, right, back and left, zero for none.
    pub fn under_roof(&mut self, eaves: [f32; 4]) {
        self.eaves = eaves;
    }

    /// A quad on a vertical facade, softening the vertex normal over a 5.5 cm
    /// bevel at outer building corners so walls catch light like real masonry
    /// instead of razor-sharp 90° edges.
    fn wall_quad(&mut self, f: &WallFrame, u0: f32, u1: f32, v0: f32, v1: f32, m: Mat) {
        if u1 <= u0 + 1e-3 || v1 <= v0 + 1e-3 {
            return;
        }
        const BEVEL: f32 = 0.055;
        let left_edge = (u0 + f.half_w).abs() < 1e-3;
        let right_edge = (f.half_w - u1).abs() < 1e-3;
        let mut a = u0;
        let mut b = u1;
        let emit_strip = |kit: &mut Self, ua: f32, ub: f32, na: Vec3, nb: Vec3| {
            let pts = [
                f.at(ua, v0, 0.0),
                f.at(ub, v0, 0.0),
                f.at(ub, v1, 0.0),
                f.at(ua, v1, 0.0),
            ];
            let uv = pts.map(|p| laid(p, f.u_dir, f.n_dir, m.metres));
            let i0 = kit.push_vert(pts[0], na, uv[0], m);
            let i1 = kit.push_vert(pts[1], nb, uv[1], m);
            let i2 = kit.push_vert(pts[2], nb, uv[2], m);
            let i3 = kit.push_vert(pts[3], na, uv[3], m);
            kit.indices.extend_from_slice(&[i0, i1, i2, i0, i2, i3]);
        };
        if left_edge && b - a > BEVEL * 2.2 {
            let nl = normalize([
                f.n_dir[0] * 0.82 - f.u_dir[0] * 0.57,
                0.0,
                f.n_dir[2] * 0.82 - f.u_dir[2] * 0.57,
            ]);
            emit_strip(self, a, a + BEVEL, nl, f.n_dir);
            a += BEVEL;
        }
        let has_right = right_edge && b - a > BEVEL * 2.2;
        if has_right {
            b -= BEVEL;
        }
        if b > a + 1e-4 {
            emit_strip(self, a, b, f.n_dir, f.n_dir);
        }
        if has_right {
            let nr = normalize([
                f.n_dir[0] * 0.82 + f.u_dir[0] * 0.57,
                0.0,
                f.n_dir[2] * 0.82 + f.u_dir[2] * 0.57,
            ]);
            emit_strip(self, b, u1, f.n_dir, nr);
        }
    }

    /// A triangle between corners that are there already.
    pub(super) fn face(&mut self, corners: &[u16; 3]) {
        self.indices.extend_from_slice(corners);
    }

    /// Counter-clockwise quad (`a -> b -> c -> d` as seen from outside).
    pub fn quad(&mut self, pts: [Vec3; 4], m: Mat) {
        self.shaded(pts, m, [m.open; 4]);
    }

    /// A quad with an openness of its own at each corner.
    fn shaded(&mut self, pts: [Vec3; 4], m: Mat, open: [u8; 4]) {
        let [a, b, _, d] = pts;
        let across = sub(b, a);
        let up = sub(d, a);
        let n = cross(across, up);
        let area2 = n[0] * n[0] + n[1] * n[1] + n[2] * n[2];
        if area2 < 1e-10 {
            return;
        }
        let normal = normalize(n);
        let uv = pts.map(|p| laid(p, normalize(across), normal, m.metres));
        let i0 = self.push_vert(pts[0], normal, uv[0], m.open(open[0]));
        let i1 = self.push_vert(pts[1], normal, uv[1], m.open(open[1]));
        let i2 = self.push_vert(pts[2], normal, uv[2], m.open(open[2]));
        let i3 = self.push_vert(pts[3], normal, uv[3], m.open(open[3]));
        self.indices.extend_from_slice(&[i0, i1, i2, i0, i2, i3]);
    }

    /// Counter-clockwise triangle (`a -> b -> c` as seen from outside).
    pub fn tri(&mut self, pts: [Vec3; 3], m: Mat) {
        let [a, b, c] = pts;
        let ab = sub(b, a);
        let ac = sub(c, a);
        let n = cross(ab, ac);
        if n[0] * n[0] + n[1] * n[1] + n[2] * n[2] < 1e-10 {
            return;
        }
        let normal = normalize(n);
        let [i0, i1, i2] = pts.map(|p| {
            let uv = laid(p, normalize(ab), normal, m.metres);
            self.push_vert(p, normal, uv, m)
        });
        self.indices.extend_from_slice(&[i0, i1, i2]);
    }

    /// Glass pane backed by our Phase 1 3D parallax interior shader.
    pub fn glass_pane(&mut self, pts: [Vec3; 4], room: u8, pane: u8, w_m: f32, h_m: f32) {
        let [a, b, _, d] = pts;
        let normal = normalize(cross(sub(b, a), sub(d, a)));
        let code = ((room & 0x0F) << 4) | (pane & 0x0F);
        let g = (w_m / 16.0 * 255.0).clamp(1.0, 255.0).round() as u8;
        let bl = (h_m / 16.0 * 255.0).clamp(1.0, 255.0).round() as u8;
        let m = Mat {
            layer: 0,
            metres: 1.0,
            class: models::GLASS,
            shade: [code, g, bl],
            open: 245,
            skin: 0,
            ledge: 0,
        };
        let uv = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        let i0 = self.push_vert(pts[0], normal, uv[0], m);
        let i1 = self.push_vert(pts[1], normal, uv[1], m);
        let i2 = self.push_vert(pts[2], normal, uv[2], m);
        let i3 = self.push_vert(pts[3], normal, uv[3], m);
        self.indices.extend_from_slice(&[i0, i1, i2, i0, i2, i3]);
    }

    /// Axis-aligned solid box from `y0` to `y1`, centered at `(cx, cz)`.
    pub fn box_part(
        &mut self,
        cx: f32,
        cz: f32,
        w: f32,
        d: f32,
        y0: f32,
        y1: f32,
        side: Mat,
        top: Option<Mat>,
    ) {
        if w <= 1e-4 || d <= 1e-4 || y1 <= y0 + 1e-4 {
            return;
        }
        let (x0, x1) = (cx - w * 0.5, cx + w * 0.5);
        let (z0, z1) = (cz - d * 0.5, cz + d * 0.5);
        // Front (+Z), Right (+X), Back (-Z), Left (-X)
        self.quad(
            [[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]],
            side,
        );
        self.quad(
            [[x1, y0, z1], [x1, y0, z0], [x1, y1, z0], [x1, y1, z1]],
            side,
        );
        self.quad(
            [[x1, y0, z0], [x0, y0, z0], [x0, y1, z0], [x1, y1, z0]],
            side,
        );
        self.quad(
            [[x0, y0, z0], [x0, y0, z1], [x0, y1, z1], [x0, y1, z0]],
            side,
        );
        if let Some(t) = top {
            self.quad([[x0, y1, z1], [x1, y1, z1], [x1, y1, z0], [x0, y1, z0]], t);
        }
        if y0 > 0.04 {
            let under = side.open(150);
            self.quad(
                [[x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1]],
                under,
            );
        }
    }

    /// A bar in local wall-frame coordinates `(u0..u1, v0..v1, n0..n1)`.
    pub fn bar(
        &mut self,
        f: &WallFrame,
        u0: f32,
        u1: f32,
        v0: f32,
        v1: f32,
        n0: f32,
        n1: f32,
        m: Mat,
    ) {
        if u1 <= u0 + 1e-4 || v1 <= v0 + 1e-4 || n1 <= n0 + 1e-4 {
            return;
        }
        let p = |u, v, n| f.at(u, v, n);
        // Front face (+n)
        self.quad(
            [p(u0, v0, n1), p(u1, v0, n1), p(u1, v1, n1), p(u0, v1, n1)],
            m,
        );
        // Back face (-n) if protruding clear of wall
        if n0 > 0.005 {
            self.quad(
                [p(u1, v0, n0), p(u0, v0, n0), p(u0, v1, n0), p(u1, v1, n0)],
                m.open(190),
            );
        }
        // Right (+u), Left (-u), Top (+v), Bottom (-v)
        self.quad(
            [p(u1, v0, n1), p(u1, v0, n0), p(u1, v1, n0), p(u1, v1, n1)],
            m,
        );
        self.quad(
            [p(u0, v0, n0), p(u0, v0, n1), p(u0, v1, n1), p(u0, v1, n0)],
            m,
        );
        self.quad(
            [p(u0, v1, n1), p(u1, v1, n1), p(u1, v1, n0), p(u0, v1, n0)],
            m,
        );
        self.quad(
            [p(u0, v0, n0), p(u1, v0, n0), p(u1, v0, n1), p(u0, v0, n1)],
            m.open(155),
        );
    }

    /// Chamfered architectural foundation plinth with a sloped stone water-table
    /// ledge so every house sits solidly grounded on the lot.
    pub fn plinth(&mut self, cx: f32, cz: f32, w: f32, d: f32, h: f32, body: Mat, cap: Mat) {
        if h <= 0.05 {
            return;
        }
        let bevel = 0.08_f32.min(h * 0.25);
        let out = 0.09;
        self.grounds.plinth = h;
        self.grounds
            .stand_on([cx - w * 0.5, cz - d * 0.5, cx + w * 0.5, cz + d * 0.5]);
        // Lower vertical masonry skirt
        self.box_part(
            cx,
            cz,
            w + out * 2.0,
            d + out * 2.0,
            -DEEP,
            h - bevel,
            body.open(220),
            None,
        );
        // 45-degree chamfered water-table cap tapering cleanly into wall footprint
        let (x0, x1) = (cx - w * 0.5, cx + w * 0.5);
        let (z0, z1) = (cz - d * 0.5, cz + d * 0.5);
        let (ox0, ox1) = (x0 - out, x1 + out);
        let (oz0, oz1) = (z0 - out, z1 + out);
        let y0 = h - bevel;
        let y1 = h;
        self.quad(
            [[ox0, y0, oz1], [ox1, y0, oz1], [x1, y1, z1], [x0, y1, z1]],
            cap,
        );
        self.quad(
            [[ox1, y0, oz1], [ox1, y0, oz0], [x1, y1, z0], [x1, y1, z1]],
            cap,
        );
        self.quad(
            [[ox1, y0, oz0], [ox0, y0, oz0], [x0, y1, z0], [x1, y1, z0]],
            cap,
        );
        self.quad(
            [[ox0, y0, oz0], [ox0, y0, oz1], [x0, y1, z1], [x0, y1, z0]],
            cap,
        );
    }

    /// Horizontal stone/timber belt course (molded stringcourse between storeys).
    pub fn belt(&mut self, cx: f32, cz: f32, w: f32, d: f32, y: f32, h: f32, out: f32, m: Mat) {
        self.box_part(
            cx,
            cz,
            w + out * 2.0,
            d + out * 2.0,
            y - h * 0.5,
            y + h * 0.5,
            m,
            Some(m),
        );
    }

    /// Register a distant plain-block proxy for far LOD.
    pub fn far_block(
        &mut self,
        cx: f32,
        cz: f32,
        w: f32,
        d: f32,
        y0: f32,
        y1: f32,
        part: Part,
        coat: Coat,
    ) {
        self.far.push(Block {
            center: [cx, (y0 + y1) * 0.5, cz],
            half: [w * 0.5, (y1 - y0) * 0.5, d * 0.5],
            part,
            coat,
        });
    }

    /// Build one vertical wall face (`v0..v1`) with carved 3D recessed openings,
    /// sills, headers, mullions, glass panes, doors, shutters and rain visors.
    /// Zero coplanar overlap: wall quads are split cleanly around every opening.
    pub fn facade(&mut self, f: &WallFrame, v0: f32, v1: f32, wall: Mat, openings: &[Opening]) {
        if v1 <= v0 + 0.05 {
            return;
        }
        // Filter & sort openings left-to-right, clamping safely inside the wall.
        let mut ops: Vec<Opening> = openings
            .iter()
            .copied()
            .filter(|o| {
                o.w > 0.25
                    && o.h > 0.25
                    && o.u - o.w * 0.5 >= -f.half_w + 0.14
                    && o.u + o.w * 0.5 <= f.half_w - 0.14
                    && o.v0 >= v0 - 0.01
                    && o.v0 + o.h <= v1 - 0.06
            })
            .collect();
        ops.sort_by(|a, b| a.u.total_cmp(&b.u));
        // Drop any overlapping pair cleanly.
        let mut clean: Vec<Opening> = Vec::with_capacity(ops.len());
        for o in ops {
            if let Some(prev) = clean.last()
                && o.u - o.w * 0.5 < prev.u + prev.w * 0.5 + 0.08
            {
                continue;
            }
            clean.push(o);
        }
        for o in &clean {
            let along = [o.u - o.w * 0.5, o.u + o.w * 0.5];
            self.claim(Out::Glass, f, along, [o.v0, o.v0 + o.h], [0.0, 0.10]);
        }

        let side = match f.n_dir {
            [_, _, z] if z > 0.5 => Side::Front,
            [x, ..] if x > 0.5 => Side::Right,
            [_, _, z] if z < -0.5 => Side::Back,
            _ => Side::Left,
        };
        let eave = self.eaves[side as usize];
        let sheltered = wall.class <= models::ACCENT && eave >= v1 - 0.1;
        let bare = wall;
        let wall = if sheltered {
            wall.under(Ledge::Eave, eave)
        } else {
            wall
        };
        let mut cursor = -f.half_w;
        for o in &clean {
            let u0 = o.u - o.w * 0.5;
            let u1 = o.u + o.w * 0.5;
            let ov0 = o.v0.max(v0);
            let ov1 = (o.v0 + o.h).min(v1);
            // Solid pier to the left of this opening.
            if u0 > cursor + 1e-3 {
                self.wall_quad(f, cursor, u0, v0, v1, wall);
            }
            // Wall below opening. Water runs off at both ends of the sill.
            if ov0 > v0 + 1e-3 {
                let end = ((u1 - u0) * 0.2).min(0.09);
                let runs = [
                    (u0, 255),
                    (u0 + end, 20),
                    ((u0 + u1) * 0.5, 170),
                    (u1 - end, 20),
                    (u1, 255),
                ];
                let below = bare.under(Ledge::Sill, ov0);
                for pair in runs.windows(2) {
                    let [(a, wet_a), (b, wet_b)] = [pair[0], pair[1]];
                    let corners = [
                        f.at(a, v0, 0.0),
                        f.at(b, v0, 0.0),
                        f.at(b, ov0, 0.0),
                        f.at(a, ov0, 0.0),
                    ];
                    self.shaded(corners, below, [wet_a, wet_b, wet_b, wet_a]);
                }
            }
            // Wall above opening.
            if v1 > ov1 + 1e-3 {
                self.wall_quad(f, u0, u1, ov1, v1, wall);
            }
            self.carve_opening(f, o, u0, u1, ov0, ov1, wall);
            cursor = u1;
        }
        // Remaining solid pier to the right edge of the wall.
        if f.half_w > cursor + 1e-3 {
            self.wall_quad(f, cursor, f.half_w, v0, v1, wall);
        }
    }

    /// The room of a garage: walls that darken toward the back, a floor, the door rolled
    /// up under the ceiling, a lamp and a shelf.
    fn bay(&mut self, f: &WallFrame, [u0, u1]: [f32; 2], [v0, v1]: [f32; 2], d: f32, door: Mat) {
        let wall = Mat::PLASTER.rgb(0xB5B1A7);
        let floor = Mat::SLAB.rgb(0x85827B);
        const LIT: u8 = 190;
        const DIM: u8 = 62;
        let p = |u: f32, v: f32, n: f32| f.at(u, v, n);
        let sides = [
            [p(u0, v0, -d), p(u0, v0, 0.0), p(u0, v1, 0.0), p(u0, v1, -d)],
            [p(u1, v0, 0.0), p(u1, v0, -d), p(u1, v1, -d), p(u1, v1, 0.0)],
        ];
        self.shaded(sides[0], wall, [DIM, LIT, LIT, DIM]);
        self.shaded(sides[1], wall, [LIT, DIM, DIM, LIT]);
        let above = [p(u0, v1, -d), p(u1, v1, -d), p(u1, v1, 0.0), p(u0, v1, 0.0)];
        self.shaded(above, wall, [DIM - 20, DIM - 20, LIT - 60, LIT - 60]);
        let low = v0 + 0.01;
        let below = [
            p(u0, low, 0.0),
            p(u1, low, 0.0),
            p(u1, low, -d),
            p(u0, low, -d),
        ];
        self.shaded(below, floor, [LIT, LIT, DIM, DIM]);
        let back = [p(u0, v0, -d), p(u1, v0, -d), p(u1, v1, -d), p(u0, v1, -d)];
        self.shaded(back, wall, [DIM; 4]);
        self.bar(f, u0, u1, v1 - 0.26, v1, -0.34, -0.10, door);
        let middle = (u0 + u1) * 0.5;
        let lamp = Mat::lamp(0xFFE2B0);
        self.bar(
            f,
            middle - 0.35,
            middle + 0.35,
            v1 - 0.07,
            v1 - 0.02,
            -2.1,
            -2.0,
            lamp,
        );
        let shelf = Mat::WOOD.rgb(0x7A6248).open(90);
        self.bar(
            f,
            u0 + 0.25,
            u1 - 0.25,
            v0 + 1.45,
            v0 + 1.49,
            -d,
            0.38 - d,
            shelf,
        );
        for (k, (wide, high, hex)) in [
            (0.42, 0.26, 0x8A6A48),
            (0.30, 0.34, 0x4E6272),
            (0.46, 0.20, 0x9A9486),
        ]
        .into_iter()
        .enumerate()
        {
            let from = u0 + 0.40 + k as f32 * 0.62;
            let thing = Mat::SMOOTH.rgb(hex).open(90);
            self.bar(
                f,
                from,
                from + wide,
                v0 + 1.49,
                v0 + 1.49 + high,
                0.04 - d,
                0.34 - d,
                thing,
            );
        }
    }

    fn carve_opening(
        &mut self,
        f: &WallFrame,
        o: &Opening,
        u0: f32,
        u1: f32,
        v0: f32,
        v1: f32,
        wall: Mat,
    ) {
        let d = o.inset.max(0.14);
        if let OpeningKind::Bay { door } = o.kind {
            if let Some(trim) = o.trim {
                self.bar(f, u0 - 0.06, u1 + 0.06, v1, v1 + 0.08, -0.02, 0.05, trim);
            }
            return self.bay(f, [u0, u1], [v0, v1], d, door);
        }
        let rev = wall.open(165);
        // Recessed jambs (left, right), soffit (top), sill bed (bottom)
        self.quad(
            [
                f.at(u0, v0, -d),
                f.at(u0, v0, 0.0),
                f.at(u0, v1, 0.0),
                f.at(u0, v1, -d),
            ],
            rev,
        );
        self.quad(
            [
                f.at(u1, v0, 0.0),
                f.at(u1, v0, -d),
                f.at(u1, v1, -d),
                f.at(u1, v1, 0.0),
            ],
            rev,
        );
        self.quad(
            [
                f.at(u0, v1, -d),
                f.at(u1, v1, -d),
                f.at(u1, v1, 0.0),
                f.at(u0, v1, 0.0),
            ],
            wall.open(130),
        );
        self.quad(
            [
                f.at(u0, v0, 0.0),
                f.at(u1, v0, 0.0),
                f.at(u1, v0, -d),
                f.at(u0, v0, -d),
            ],
            rev,
        );

        // Outer frame surround inside reveal
        let ft = 0.065;
        let fn0 = -d + 0.02;
        let fn1 = -d + 0.10;
        self.bar(f, u0, u0 + ft, v0, v1, fn0, fn1, o.frame);
        self.bar(f, u1 - ft, u1, v0, v1, fn0, fn1, o.frame);
        self.bar(f, u0 + ft, u1 - ft, v1 - ft, v1, fn0, fn1, o.frame);
        if matches!(o.kind, OpeningKind::Window | OpeningKind::SlidingGlass) {
            self.bar(f, u0 + ft, u1 - ft, v0, v0 + ft, fn0, fn1, o.frame);
        }

        // Protruding molded stone/timber sill and header lintel
        if let Some(trim) = o.trim {
            if matches!(o.kind, OpeningKind::Window) {
                self.bar(
                    f,
                    u0 - 0.05,
                    u1 + 0.05,
                    v0 - 0.05,
                    v0 + 0.01,
                    -d + 0.04,
                    0.06,
                    trim,
                );
            } else {
                // Door / garage lintel trim
                self.bar(f, u0 - 0.06, u1 + 0.06, v1, v1 + 0.08, -0.02, 0.05, trim);
            }
        }

        // Optional pitched/cantilevered rain visor above window or door
        if let Some(visor) = o.visor {
            self.bar(
                f,
                u0 - 0.12,
                u1 + 0.12,
                v1 + 0.08,
                v1 + 0.16,
                0.0,
                0.42,
                visor,
            );
        }

        // Optional side louvered shutters
        if let Some(shutter) = o.shutter {
            let sw = (o.w * 0.42).clamp(0.28, 0.56);
            if u0 - sw - 0.04 >= -f.half_w + 0.05 && u1 + sw + 0.04 <= f.half_w - 0.05 {
                self.bar(
                    f,
                    u0 - sw - 0.03,
                    u0 - 0.02,
                    v0 + 0.02,
                    v1 - 0.02,
                    0.0,
                    0.06,
                    shutter,
                );
                self.bar(
                    f,
                    u1 + 0.02,
                    u1 + sw + 0.03,
                    v0 + 0.02,
                    v1 - 0.02,
                    0.0,
                    0.06,
                    shutter,
                );
            }
        }

        let iu0 = u0 + ft;
        let iu1 = u1 - ft;
        let iv0 = v0
            + if matches!(o.kind, OpeningKind::Window | OpeningKind::SlidingGlass) {
                ft
            } else {
                0.0
            };
        let iv1 = v1 - ft;
        let glass_n = -d + 0.04;

        match o.kind {
            OpeningKind::Window | OpeningKind::SlidingGlass => {
                let room = self.next_room();
                let cols = o.cols.max(1);
                let rows = o.rows.max(1);
                let cw = (iu1 - iu0) / f32::from(cols);
                let ch = (iv1 - iv0) / f32::from(rows);
                for r in 0..rows {
                    for c in 0..cols {
                        let a = iu0 + f32::from(c) * cw;
                        let b = a + cw;
                        let y0 = iv0 + f32::from(r) * ch;
                        let y1 = y0 + ch;
                        self.glass_pane(
                            [
                                f.at(a, y0, glass_n),
                                f.at(b, y0, glass_n),
                                f.at(b, y1, glass_n),
                                f.at(a, y1, glass_n),
                            ],
                            room,
                            c + r * 4,
                            cw,
                            ch,
                        );
                    }
                }
                // Interior mullions
                for c in 1..cols {
                    let mu = iu0 + f32::from(c) * cw;
                    self.bar(
                        f,
                        mu - 0.025,
                        mu + 0.025,
                        iv0,
                        iv1,
                        glass_n,
                        glass_n + 0.05,
                        o.frame,
                    );
                }
                for r in 1..rows {
                    let mv = iv0 + f32::from(r) * ch;
                    self.bar(
                        f,
                        iu0,
                        iu1,
                        mv - 0.022,
                        mv + 0.022,
                        glass_n,
                        glass_n + 0.045,
                        o.frame,
                    );
                }
            }
            OpeningKind::Door { panel, glazed_top } => {
                // Solid recessed door leaf with horizontal panels & chrome handle
                let split = if glazed_top && iv1 - iv0 > 1.7 {
                    iv1 - 0.52
                } else {
                    iv1
                };
                self.quad(
                    [
                        f.at(iu0, iv0, glass_n),
                        f.at(iu1, iv0, glass_n),
                        f.at(iu1, split, glass_n),
                        f.at(iu0, split, glass_n),
                    ],
                    panel,
                );
                // Recessed panel molding strips on door leaf
                let mid = (iv0 + split) * 0.5;
                self.bar(
                    f,
                    iu0 + 0.10,
                    iu1 - 0.10,
                    mid - 0.04,
                    mid + 0.04,
                    glass_n,
                    glass_n + 0.03,
                    o.frame,
                );
                self.bar(
                    f,
                    iu1 - 0.14,
                    iu1 - 0.08,
                    iv0 + 0.88,
                    iv0 + 1.06,
                    glass_n,
                    glass_n + 0.06,
                    Mat::METAL.rgb(0x9EA4A8),
                );
                if split < iv1 - 0.1 {
                    let room = self.next_room();
                    self.bar(
                        f,
                        iu0,
                        iu1,
                        split - 0.025,
                        split + 0.025,
                        glass_n,
                        glass_n + 0.05,
                        o.frame,
                    );
                    self.glass_pane(
                        [
                            f.at(iu0, split + 0.02, glass_n),
                            f.at(iu1, split + 0.02, glass_n),
                            f.at(iu1, iv1, glass_n),
                            f.at(iu0, iv1, glass_n),
                        ],
                        room,
                        0,
                        iu1 - iu0,
                        iv1 - split,
                    );
                }
            }
            OpeningKind::Bay { .. } => {}
            OpeningKind::Garage { door } => {
                // Recessed sectional garage door with horizontal panel grooves
                self.quad(
                    [
                        f.at(iu0, iv0, glass_n),
                        f.at(iu1, iv0, glass_n),
                        f.at(iu1, iv1, glass_n),
                        f.at(iu0, iv1, glass_n),
                    ],
                    door,
                );
                let slats = o.rows.max(4);
                let sh = (iv1 - iv0) / f32::from(slats);
                for k in 1..slats {
                    let y = iv0 + f32::from(k) * sh;
                    self.bar(
                        f,
                        iu0,
                        iu1,
                        y - 0.015,
                        y + 0.015,
                        glass_n,
                        glass_n + 0.025,
                        o.frame,
                    );
                }
            }
        }
    }

    /// Contemporary cantilevered architectural flat roof with warm soffit, coping
    /// parapet, and optional rooftop timber pergola.
    #[allow(clippy::too_many_arguments)]
    pub fn flat_roof(
        &mut self,
        cx: f32,
        cz: f32,
        w: f32,
        d: f32,
        top: f32,
        over: f32,
        parapet: Mat,
        deck: Mat,
        coping: Mat,
        pergola: Option<Mat>,
    ) {
        let ow = w + over * 2.0;
        let od = d + over * 2.0;
        let slab_h = 0.24;
        self.box_part(
            cx,
            cz,
            ow,
            od,
            top - 0.04,
            top + slab_h,
            parapet,
            Some(deck),
        );
        // Raised perimeter parapet wall + dark coping cap (with rain-cap streaks).
        let ph = 0.42;
        let pt = 0.22;
        let y0 = top + slab_h;
        let y1 = y0 + ph;
        let parapet_side = if y1 <= 12.5 && parapet.class <= models::ACCENT {
            parapet.under(Ledge::Cap, y1)
        } else {
            parapet
        };
        self.box_part(
            cx,
            cz + od * 0.5 - pt * 0.5,
            ow,
            pt,
            y0,
            y1,
            parapet_side,
            Some(coping),
        );
        self.box_part(
            cx,
            cz - od * 0.5 + pt * 0.5,
            ow,
            pt,
            y0,
            y1,
            parapet_side,
            Some(coping),
        );
        self.box_part(
            cx - ow * 0.5 + pt * 0.5,
            cz,
            pt,
            od - pt * 2.0,
            y0,
            y1,
            parapet_side,
            Some(coping),
        );
        self.box_part(
            cx + ow * 0.5 - pt * 0.5,
            cz,
            pt,
            od - pt * 2.0,
            y0,
            y1,
            parapet_side,
            Some(coping),
        );
        if let Some(wood) = pergola {
            let pw = (w * 0.62).clamp(2.6, 6.2);
            let pd = (d * 0.52).clamp(2.2, 4.4);
            let py = y0;
            let ph_top = py + 2.25;
            for sx in [-1.0_f32, 1.0] {
                for sz in [-1.0_f32, 1.0] {
                    self.box_part(
                        cx + sx * (pw * 0.46),
                        cz + sz * (pd * 0.44),
                        0.14,
                        0.14,
                        py,
                        ph_top,
                        wood,
                        Some(wood),
                    );
                }
                self.box_part(
                    cx + sx * (pw * 0.46),
                    cz,
                    0.14,
                    pd,
                    ph_top - 0.12,
                    ph_top + 0.04,
                    wood,
                    Some(wood),
                );
            }
            let slats = ((pd / 0.55).round() as i32).clamp(4, 9);
            for k in 0..slats {
                let sz = cz - pd * 0.45 + pd * 0.90 * (k as f32 / (slats - 1).max(1) as f32);
                self.box_part(
                    cx,
                    sz,
                    pw + 0.24,
                    0.08,
                    ph_top,
                    ph_top + 0.12,
                    wood,
                    Some(wood),
                );
            }
        }
        self.far_block(cx, cz, w * 0.96, d * 0.96, top, y1, Part::Roof, Coat::Roof);
    }

    /// Brick/stone chimney rising cleanly through a roof slope.
    pub fn chimney(&mut self, cx: f32, cz: f32, y0: f32, y1: f32, mat: Mat, cap: Mat) {
        self.box_part(cx, cz, 0.72, 0.62, y0, y1, mat, Some(cap));
        self.box_part(cx, cz, 0.86, 0.76, y1 - 0.12, y1 + 0.04, cap, Some(cap));
        self.box_part(
            cx,
            cz,
            0.28,
            0.28,
            y1 + 0.04,
            y1 + 0.34,
            Mat::SMOOTH.rgb(0x9C553E),
            Some(cap),
        );
    }

    /// Roof dormer window projecting from the front slope of a gable roof.
    pub fn dormer(
        &mut self,
        cx: f32,
        cz: f32,
        y0: f32,
        w: f32,
        h: f32,
        d: f32,
        wall: Mat,
        roof: Mat,
        frame: Mat,
    ) {
        self.box_part(cx, cz, w, d, y0, y0 + h, wall, None);
        let front = WallFrame::of(cx, cz, w, d, Side::Front);
        let win = Opening::window(
            0.0,
            y0 + 0.18,
            (w - 0.46).max(0.75),
            (h - 0.36).max(0.75),
            frame,
        )
        .with_trim(Some(frame));
        self.facade(&front, y0, y0 + h, wall, &[win]);
        self.gable_roof(
            cx,
            cz,
            w,
            d,
            y0 + h,
            0.62,
            roof,
            wall,
            frame,
            false,
            0.18,
            0.22,
        );
    }

    /// Covered front entry portico with chamfered columns, steps, canopy & glowing lantern.
    #[allow(clippy::too_many_arguments)]
    pub fn entry_porch(
        &mut self,
        f: &WallFrame,
        u: f32,
        y_floor: f32,
        h_canopy: f32,
        w: f32,
        depth: f32,
        step_mat: Mat,
        col_mat: Mat,
        roof_mat: Mat,
    ) {
        // A landing before the door, and steps down from it.
        self.bar(
            f,
            u - w * 0.5,
            u + w * 0.5,
            -DEEP,
            y_floor,
            0.0,
            depth,
            step_mat,
        );
        self.flight(f, u, y_floor, w * 0.72, depth, step_mat);
        // A small roof that falls away from the wall, on two posts. A door has to open below.
        let door = if w > 2.3 { 2.48 } else { 2.28 };
        let low = (h_canopy - 0.14).max(y_floor + door).min(h_canopy);
        for su in [-1.0_f32, 1.0] {
            let cu = u + su * (w * 0.5 - 0.14);
            let posts = [depth - 0.22, depth - 0.04];
            self.bar(
                f,
                cu - 0.09,
                cu + 0.09,
                y_floor,
                low,
                posts[0],
                posts[1],
                col_mat,
            );
        }
        let half = w * 0.5 + 0.12;
        let along = [u - half, u + half];
        self.lean_to(
            f,
            along,
            depth + 0.18,
            [low, h_canopy + 0.16],
            [roof_mat, col_mat],
        );
        let high = [low, h_canopy + 0.16];
        self.claim(Out::Canopy, f, along, high, [0.0, depth + 0.18]);
        self.claim(Out::Canopy, f, along, [0.0, low], [depth - 0.22, depth]);
        // Warm dusk porch wall sconce beside the door
        self.porch_lamp(f, u + w * 0.32, y_floor + 1.95, col_mat);
    }

    /// Warm glowing porch sconce fixture.
    pub fn porch_lamp(&mut self, f: &WallFrame, u: f32, v: f32, housing: Mat) {
        self.bar(
            f,
            u - 0.09,
            u + 0.09,
            v - 0.14,
            v + 0.14,
            0.0,
            0.10,
            housing,
        );
        self.bar(
            f,
            u - 0.06,
            u + 0.06,
            v - 0.10,
            v + 0.10,
            0.10,
            0.15,
            Mat::lamp(0xFFD28E),
        );
    }

    /// Cantilevered balcony with slab and railing.
    #[allow(clippy::too_many_arguments)]
    pub fn balcony(
        &mut self,
        f: &WallFrame,
        u: f32,
        v: f32,
        w: f32,
        depth: f32,
        slab: Mat,
        rail: Mat,
        glass: bool,
    ) {
        let along = [u - w * 0.5, u + w * 0.5];
        self.bar(f, along[0], along[1], v - 0.16, v, 0.0, depth, slab);
        self.claim(Out::Balcony, f, along, [v - 0.16, v], [0.0, depth]);
        self.railing(f, [u, v], [w, depth], rail, glass);
    }

    /// A railing around three sides of a floor before a wall, of glass or of bars.
    pub fn railing(
        &mut self,
        f: &WallFrame,
        [u, v]: [f32; 2],
        [w, depth]: [f32; 2],
        rail: Mat,
        glass: bool,
    ) {
        const HIGH: f32 = 1.02;
        const THICK: f32 = 0.05;
        /// Metres from one bar to the next.
        const GAP: f32 = 0.16;
        let pane = Mat::SMOOTH.rgb(0x8FA3A6);
        let (u0, u1) = (u - w * 0.5, u + w * 0.5);
        let top = v + HIGH;
        self.bar(f, u0, u1, top - THICK, top, depth - THICK, depth, rail);
        for (a, b) in [(u0, u0 + THICK), (u1 - THICK, u1)] {
            self.bar(f, a, b, top - THICK, top, 0.0, depth - THICK, rail);
            self.claim(Out::Balcony, f, [a, b], [v, top], [0.0, depth]);
        }
        self.claim(Out::Balcony, f, [u0, u1], [v, top], [depth - THICK, depth]);

        let steps = |long: f32, step: f32| (long / step).ceil().max(1.0) as u32;
        let (across, out) = (w - THICK, depth - THICK);
        let posts = steps(across, 1.4);
        for k in 0..=posts {
            let at = u0 + across * k as f32 / posts as f32;
            self.bar(f, at, at + THICK, v, top - THICK, out, depth, rail);
        }
        let posts = steps(out, 1.4);
        for (side, k) in [u0, u1 - THICK]
            .into_iter()
            .flat_map(|s| (0..posts).map(move |k| (s, k)))
        {
            let at = out * k as f32 / posts as f32;
            self.bar(f, side, side + THICK, v, top - THICK, at, at + THICK, rail);
        }
        let (low, high) = (v + 0.07, top - THICK - 0.03);
        if glass {
            self.bar(
                f,
                u0 + THICK,
                u1 - THICK,
                low,
                high,
                out + 0.015,
                out + 0.03,
                pane,
            );
            for side in [u0 + 0.015, u1 - 0.03] {
                self.bar(f, side, side + 0.015, low, high, THICK, out, pane);
            }
            return;
        }
        let bars = steps(across, GAP);
        for k in 1..bars {
            let at = u0 + THICK * 0.5 + across * k as f32 / bars as f32;
            self.bar(
                f,
                at - 0.012,
                at + 0.012,
                v,
                top - THICK,
                out + 0.012,
                out + 0.036,
                rail,
            );
        }
        let bars = steps(out, GAP);
        for (side, k) in [u0, u1 - THICK]
            .into_iter()
            .flat_map(|s| (1..bars).map(move |k| (s, k)))
        {
            let at = out * k as f32 / bars as f32;
            self.bar(
                f,
                side + 0.012,
                side + 0.036,
                v,
                top - THICK,
                at,
                at + 0.024,
                rail,
            );
        }
    }

    /// Boards of a deck, across the wall or along it.
    fn boards(&mut self, [x0, z0]: [f32; 2], [x1, z1]: [f32; 2], y: f32, m: Mat) {
        // The picture has its boards upward.
        self.quad([[x0, y, z0], [x0, y, z1], [x1, y, z1], [x1, y, z0]], m);
    }

    /// The colours of a wooden deck in the sun and the rain: its boards and its frame.
    pub fn deck_wood(&self) -> [Mat; 2] {
        let [boards, frame] = match self.look.country {
            Country::China => [0x8E7862, 0x5C4838],
            Country::Japan => [0x978877, 0x64564A],
            Country::Korea => [0x8B7C6C, 0x564A40],
            Country::Singapore => [0x94806A, 0x5E4C3C],
        };
        [Mat::PLANKS.rgb(boards), Mat::SMOOTH.rgb(frame)]
    }

    /// A deck behind a house, as high as its floor: boards in a frame, which stand on a
    /// dark base, with a step down to the garden before the door at `door`.
    pub fn deck(&mut self, f: &WallFrame, [u0, u1]: [f32; 2], d: f32, h: f32, door: f32) {
        /// The outer board, and how high its frame is.
        const EDGE: f32 = 0.13;
        const FRAME: f32 = 0.16;
        const STEP: f32 = 0.36;
        let [boards, frame] = self.deck_wood();
        let dark = Mat::SMOOTH.rgb(0x2E2A26);
        self.bar(
            f,
            u0 + 0.10,
            u1 - 0.10,
            -DEEP,
            h - FRAME,
            0.0,
            d - 0.10,
            dark,
        );
        self.bar(f, u0, u1, h - FRAME, h - 0.004, 0.0, d, frame);
        let (a, b) = (f.at(u0 + EDGE, 0.0, 0.0), f.at(u1 - EDGE, 0.0, d - EDGE));
        let low = [a[0].min(b[0]), a[2].min(b[2])];
        let high = [a[0].max(b[0]), a[2].max(b[2])];
        self.boards(low, high, h, boards);
        let mut reach = d;
        if h > 0.24 {
            let half = 0.80;
            let at = door.clamp(u0 + half + 0.1, u1 - half - 0.1);
            let own = [at - half, at + half];
            self.bar(
                f,
                own[0],
                own[1],
                -DEEP,
                h * 0.5 - 0.004,
                d,
                d + STEP,
                frame,
            );
            let (a, b) = (
                f.at(own[0] + 0.04, 0.0, d),
                f.at(own[1] - 0.04, 0.0, d + STEP - 0.04),
            );
            let low = [a[0].min(b[0]), a[2].min(b[2])];
            let high = [a[0].max(b[0]), a[2].max(b[2])];
            self.boards(low, high, h * 0.5, boards);
            reach += STEP;
        }
        let (a, b) = (f.at(u0, 0.0, 0.0), f.at(u1, 0.0, reach));
        self.grounds.decks.push([
            a[0].min(b[0]),
            a[2].min(b[2]),
            a[0].max(b[0]),
            a[2].max(b[2]),
        ]);
    }

    /// Beams over a deck that carry thin rafters, on two posts.
    pub fn pergola(&mut self, f: &WallFrame, [u0, u1]: [f32; 2], d: f32, [y, high]: [f32; 2]) {
        let [_, wood] = self.deck_wood();
        for at in [u0 + 0.06, u1 - 0.18] {
            self.bar(f, at, at + 0.12, y, high, d - 0.24, d - 0.12, wood);
        }
        self.bar(f, u0, u1, high - 0.02, high + 0.12, 0.0, 0.06, wood);
        self.bar(
            f,
            u0 - 0.10,
            u1 + 0.10,
            high,
            high + 0.14,
            d - 0.22,
            d - 0.14,
            wood,
        );
        let count = ((u1 - u0) / 0.42).round().max(3.0);
        for k in 0..=count as u32 {
            let at = u0 + (u1 - u0 - 0.06) * k as f32 / count;
            self.bar(
                f,
                at,
                at + 0.06,
                high + 0.14,
                high + 0.25,
                0.0,
                d + 0.12,
                wood,
            );
        }
        self.claim(
            Out::Canopy,
            f,
            [u0, u1],
            [high - 0.02, high + 0.25],
            [0.0, d],
        );
    }

    /// Two chairs that look at the garden, and a low table between them.
    pub fn lounge(&mut self, f: &WallFrame, u: f32, y: f32) {
        let [_, wood] = self.deck_wood();
        let cloth = Mat::SMOOTH.rgb(0xA8A296);
        for at in [u - 0.68, u + 0.68] {
            let (a, b) = (at - 0.33, at + 0.33);
            self.bar(f, a, b, y + 0.10, y + 0.26, 0.24, 0.90, wood);
            self.bar(f, a, b, y + 0.26, y + 0.78, 0.18, 0.28, wood);
            for side in [a, b - 0.07] {
                self.bar(f, side, side + 0.07, y, y + 0.54, 0.24, 0.90, wood);
            }
            self.bar(f, a + 0.08, b - 0.08, y + 0.26, y + 0.40, 0.30, 0.88, cloth);
            self.bar(f, a + 0.08, b - 0.08, y + 0.40, y + 0.74, 0.28, 0.40, cloth);
        }
        self.bar(f, u - 0.24, u + 0.24, y + 0.30, y + 0.35, 0.36, 0.84, wood);
        self.bar(f, u - 0.05, u + 0.05, y, y + 0.30, 0.55, 0.65, wood);
    }

    /// A plant in a pot that stands on a deck, so far above the level of the house.
    pub fn pot_mark(&mut self, f: &WallFrame, [u, n]: [f32; 2], y: f32, second: bool) {
        use Plant::*;
        let [first, other] = match self.look.country {
            Country::China => [KumquatPot, GeraniumPot],
            Country::Japan => [BonsaiPot, HydrangeaPot],
            Country::Korea => [BoxwoodPot, GeraniumPot],
            Country::Singapore => [ArecaPot, SnakePot],
        };
        let [x, _, z] = f.at(u, 0.0, n);
        self.plant_mark(if second { other } else { first }, x, z, 0.0, 0.0);
        if let Some(last) = self.marks.last_mut() {
            last.at[1] = y;
            last.piece = INSIDE;
        }
    }

    pub fn look(&self) -> Look {
        self.look
    }

    /// A roof over a car before a house in a row: on the wall behind, and on two posts at
    /// the street.
    pub fn car_porch(&mut self, x: f32, [z0, z1]: [f32; 2], w: f32, h: f32, post: Mat, roof: Mat) {
        for side in [-1.0_f32, 1.0] {
            let px = x + side * (w * 0.5 - 0.10);
            self.box_part(px, z1 - 0.30, 0.12, 0.12, -DEEP, h, post, None);
            self.box_part(px, (z0 + z1) * 0.5, 0.10, z1 - z0, h - 0.14, h, post, None);
        }
        let middle = (z0 + z1) * 0.5;
        self.box_part(x, middle, w + 0.10, z1 - z0, h, h + 0.10, post, Some(roof));
    }

    /// The leaf of a gate: a frame with bars, and a sheet below that keeps dogs in.
    pub fn gate(&mut self, long: f32, h: f32, m: Mat) {
        const LOW: f32 = 0.08;
        let half = long * 0.5;
        for x in [-half + 0.03, half - 0.03] {
            self.box_part(x, 0.0, 0.06, 0.05, LOW, h, m, Some(m));
        }
        let sheet = LOW + (h - LOW) * 0.42;
        self.box_part(0.0, 0.0, long, 0.05, LOW, LOW + 0.07, m, Some(m));
        self.box_part(0.0, 0.0, long, 0.05, h - 0.06, h, m, Some(m));
        self.box_part(0.0, 0.0, long, 0.05, sheet, sheet + 0.05, m, Some(m));
        self.box_part(0.0, 0.0, long - 0.1, 0.02, LOW + 0.05, sheet, m, None);
        let bars = (long / 0.13).round().max(2.0);
        for k in 1..bars as u32 {
            let x = -half + long * k as f32 / bars;
            self.box_part(x, 0.0, 0.022, 0.022, sheet, h - 0.05, m, None);
        }
    }

    /// Steps from a door down to the level of the house. The client adds more where
    /// the ground lies lower.
    pub fn stoop(&mut self, f: &WallFrame, u: f32, y_floor: f32, w: f32, mat: Mat) {
        let landing = 0.85;
        self.bar(
            f,
            u - w * 0.5,
            u + w * 0.5,
            -DEEP,
            y_floor,
            0.0,
            landing,
            mat,
        );
        self.flight(f, u, y_floor, w, landing, mat);
    }

    /// Steps down from a floor, `out` metres before the wall.
    fn flight(&mut self, f: &WallFrame, u: f32, y_floor: f32, w: f32, out: f32, mat: Mat) {
        let steps = (y_floor / RISER).ceil().max(1.0) as u32 - 1;
        for s in 0..steps {
            let top = y_floor * (1.0 - (s + 1) as f32 / (steps + 1) as f32);
            let from = out + s as f32 * TREAD;
            self.bar(
                f,
                u - w * 0.5,
                u + w * 0.5,
                -DEEP,
                top,
                from,
                from + TREAD,
                mat,
            );
        }
        let [x, _, z] = f.at(u, 0.0, out + steps as f32 * TREAD);
        self.grounds.entries.push(Entry {
            at: [x, z],
            width: w,
            sill: 0.0,
            cars: false,
        });
    }

    /// Masonry gate pier with coping cap, warm night lantern and mailbox.
    pub fn pier(&mut self, h: f32, body: Mat, cap: Mat, lamp: bool, mailbox: bool) {
        let (cx, cz, w) = (0.0, 0.0, 0.36);
        let body = body.under(Ledge::Cap, h);
        self.box_part(cx, cz, w, w, -DEEP, h, body, None);
        self.box_part(cx, cz, w + 0.08, w + 0.08, h, h + 0.08, cap, Some(cap));
        if lamp {
            self.box_part(
                cx,
                cz,
                w * 0.52,
                w * 0.52,
                h + 0.08,
                h + 0.28,
                Mat::lamp(0xFFD596),
                Some(cap),
            );
            self.box_part(
                cx,
                cz,
                w * 0.64,
                w * 0.64,
                h + 0.28,
                h + 0.34,
                cap,
                Some(cap),
            );
        }
        if mailbox {
            self.box_part(
                cx,
                cz + w * 0.5 + 0.04,
                w * 0.52,
                0.08,
                h * 0.60,
                h * 0.78,
                Mat::METAL.rgb(0x888E94),
                Some(cap),
            );
        }
    }

    /// Deep architectural lap pool or serene garden koi pond.
    pub fn basin(&mut self, w: f32, d: f32, rim: Mat, pool: bool) {
        let (cx, cz) = (0.0, 0.0);
        self.box_part(cx, cz, w + 0.44, d + 0.44, -DEEP, 0.18, rim, Some(rim));
        let water = if pool {
            Mat::SMOOTH.rgb(0x245C68)
        } else {
            Mat::SMOOTH.rgb(0x264842)
        };
        self.box_part(cx, cz, w, d, 0.0, 0.20, water, Some(water));
    }

    /// A table with a bench on both sides, and a sheet of cloth over it where the sun is
    /// strong.
    pub fn table(&mut self, wood: Mat, leg: Mat, cloth: Option<Mat>) {
        let long = 1.6;
        for row in [-0.27, 0.0, 0.27] {
            self.box_part(0.0, row, long, 0.24, 0.70, 0.74, wood, Some(wood));
        }
        for x in [-0.62, 0.62] {
            self.box_part(x, 0.0, 0.07, 0.62, 0.0, 0.70, leg, None);
        }
        for z in [-0.78, 0.78] {
            self.box_part(0.0, z, long, 0.30, 0.40, 0.445, wood, Some(wood));
            for x in [-0.62, 0.62] {
                self.box_part(x, z, 0.06, 0.24, 0.0, 0.40, leg, None);
            }
        }
        if let Some(cloth) = cloth {
            self.box_part(0.0, 0.0, 0.05, 0.05, 0.0, 2.45, leg, None);
            let (low, high, r) = (2.05, 2.48, 1.35);
            let rim = [[-r, -r], [r, -r], [r, r], [-r, r]];
            for i in 0..4 {
                let ([a, b], [c, d]) = (rim[i], rim[(i + 1) % 4]);
                let top = [0.0, high, 0.0];
                self.tri([[c, low, d], [a, low, b], top], cloth);
                self.tri([[a, low, b], [c, low, d], top], cloth.rgb(0x8A8378));
            }
        }
    }

    /// Two posts with rods between them, and the washing of the day.
    pub fn airer(&mut self, post: Mat, seed: u32) {
        const SHEETS: [u32; 6] = [0xB4B1A8, 0x6E8396, 0xA98178, 0xB8AF98, 0x82937D, 0xA9AEB2];
        for x in [-1.25, 1.25] {
            self.box_part(x, 0.0, 0.05, 0.05, 0.0, 1.72, post, Some(post));
            self.box_part(x, 0.0, 0.05, 0.72, 1.66, 1.71, post, Some(post));
        }
        for (row, z) in [-0.31, 0.31].into_iter().enumerate() {
            self.box_part(0.0, z, 2.5, 0.025, 1.68, 1.705, post, Some(post));
            let mut x = -1.10_f32;
            let mut own = seed as usize + 2 * row;
            while x < 0.95 {
                let wide = [0.42, 0.78, 0.34, 0.60][own % 4];
                let long = [0.62, 1.05, 0.48, 0.80][(own / 2 + row) % 4];
                let cloth = Mat::SMOOTH.rgb(SHEETS[own % 6]);
                let right = (x + wide).min(1.12);
                let middle = (x + right) * 0.5;
                let sheet = right - x;
                self.box_part(middle, z, sheet, 0.02, 1.70 - long, 1.70, cloth, None);
                x = right + 0.10;
                own += 1;
            }
        }
    }

    /// A frame of boards with soil for vegetables.
    pub fn patch(&mut self, board: Mat) {
        let soil = Mat::SMOOTH.rgb(0x4A3A2B);
        self.box_part(0.0, 0.0, 2.4, 1.2, -DEEP, 0.24, board, Some(board));
        self.box_part(0.0, 0.0, 2.28, 1.08, 0.0, 0.25, soil, Some(soil));
    }

    /// AC outdoor condenser unit against a side/back wall with louvered metal grille.
    pub fn ac_unit(&mut self, f: &WallFrame, u: f32, v: f32) {
        self.bar(
            f,
            u - 0.38,
            u + 0.38,
            v,
            v + 0.54,
            0.06,
            0.36,
            Mat::METAL.rgb(0xB8B6AF),
        );
        self.bar(
            f,
            u - 0.29,
            u + 0.09,
            v + 0.07,
            v + 0.47,
            0.36,
            0.38,
            Mat::GRILLE.rgb(0x6A6E72),
        );
    }

    /// Vertical rainwater downpipe along a wall edge.
    pub fn downpipe(&mut self, f: &WallFrame, u: f32, v_top: f32, mat: Mat) {
        self.bar(f, u - 0.04, u + 0.04, 0.06, v_top, 0.02, 0.10, mat);
    }

    /// A car on the ground of the yard.
    pub fn car_mark(&mut self, [x, z]: [f32; 2], compact: bool) {
        self.marks.push(Mark {
            item: Item::Car { compact },
            at: [x, 0.0, z],
            turn: 0.0,
            piece: 0,
        });
    }

    /// A car on the floor of a garage, so many metres above the level of the house.
    pub fn car_inside(&mut self, [x, z]: [f32; 2], floor: f32, compact: bool) {
        self.marks.push(Mark {
            item: Item::Car { compact },
            at: [x, floor, z],
            turn: 0.0,
            piece: INSIDE,
        });
    }

    pub fn tree_mark(&mut self, x: f32, z: f32, height: f32, radius: f32) {
        self.marks.push(Mark {
            item: Item::Tree { height, radius },
            at: [x, 0.0, z],
            turn: 0.0,
            piece: 0,
        });
    }

    /// A clipped or a wild piece of a bed whose long side lies across `turn`.
    pub fn bed_mark(&mut self, plant: Plant, [x, z]: [f32; 2], size: [f32; 2], turn: f32) {
        self.plant_mark(plant, x, z, size[0], size[1]);
        if let Some(last) = self.marks.last_mut() {
            last.turn = turn;
        }
    }

    pub fn plant_mark(&mut self, plant: Plant, x: f32, z: f32, height: f32, radius: f32) {
        self.marks.push(Mark {
            item: Item::Plant(Grown {
                plant,
                height,
                radius,
                petal: None,
                leaf: None,
            }),
            at: [x, 0.0, z],
            turn: 0.0,
            piece: 0,
        });
    }

    /// Finalize into a centered [`ModelMesh`] with matching re-centered [`Mark`]s
    /// and distant [`Block`] proxies.
    ///
    /// Note: unlike static GLBs, modular homes stay anchored around `(0, 0)` of
    /// their exact lot footprint `[lot_w, lot_d]` so fence-to-fence alignments and
    /// driveways never drift off-center!
    pub fn finish(mut self) -> (ModelMesh, Vec<Mark>) {
        let mut mesh = ModelMesh::stood(self.vertices, self.indices);
        // `ModelMesh::stood` centers Y vertically around `rise`, leaving X/Z anchored at 0.
        for block in &mut self.far {
            block.center[1] = block.center[1].max(0.0);
        }
        mesh.far = self.far;
        (mesh, self.marks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        homes::{HomeBlueprint, compose, ground, style::Style},
        models::Country,
    };

    #[test]
    fn walls_tell_the_shader_where_water_runs() {
        let wgsl = include_str!("../boxes.wgsl");
        for (name, ledge) in [
            ("HOUSE", Ledge::None),
            ("EAVE", Ledge::Eave),
            ("SILL", Ledge::Sill),
            ("CAP", Ledge::Cap),
        ] {
            let line = format!("const {name}: u32 = {}u;", ledge as u8);
            assert!(wgsl.contains(&line), "{line}");
        }
        assert!(wgsl.contains(&format!("const BURIED: f32 = {DEEP:?};")));

        for i in 0..4 * 5 * 2 * 4_usize {
            let b = HomeBlueprint {
                country: Country::ALL[i % 4],
                level: 1 + (i / 4 % 5) as u8,
                row: i / 20 % 2 == 1,
                size: [16, 24],
                style: Style {
                    roof: (i / 40) as u8,
                    walls: (i % 4) as u8,
                    plan: (i / 4 % 4) as u8,
                    yard: (i / 40) as u8,
                    car: (i % 4) as u8,
                },
            };
            let shape = compose(b);
            let mesh = &shape.mesh;
            let held = |l: Ledge| {
                let of = mesh.vertices.iter();
                of.filter(move |v| v.finish[1] <= models::ACCENT && v.finish[2] == l as u8)
            };
            // Weather counts from the ground, so all houses reach as deep.
            let low = mesh.vertices.iter().map(|v| v.position[1]);
            let low = low.fold(f32::MAX, f32::min) + mesh.half[1];
            assert!(low.abs() < 1e-3, "{b:?} {low}");
            assert!((mesh.rise - mesh.half[1] + DEEP).abs() < 1e-3, "{b:?}");
            for ledge in [Ledge::Eave, Ledge::Sill] {
                assert!(held(ledge).count() > 0, "{b:?} {ledge:?}");
                for v in held(ledge) {
                    let above = f32::from(v.finish[3]) * 0.05 - (v.position[1] + mesh.rise);
                    assert!(above > -0.15, "{b:?} {ledge:?} {above} m below");
                }
            }
        }
    }

    #[test]
    fn pictures_stand_upright_on_walls_and_roofs() {
        // Images run downward, so higher ground reads an earlier row.
        for normal in [[0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 0.6, 0.8]] {
            let across = normalize(cross([0.0, 1.0, 0.0], normal));
            let up = cross(normal, across);
            assert!(up[1] > 0.0);
            let [u0, v0] = laid([0.0; 3], across, normal, 2.0);
            let [u1, v1] = laid(up, across, normal, 2.0);
            assert!((u1 - u0).abs() < 1e-6 && (v1 - v0 + 0.5).abs() < 1e-6);
        }
        let look = Look {
            country: Country::China,
            level: 2,
            variant: 1,
        };
        let kind = ground::Kind::Wall {
            long: 24,
            high: 145,
        };
        let wall = ground::compose(ground::Piece { look, kind }).mesh;
        assert!((wall.rise - wall.half[1] + DEEP).abs() < 1e-3);
        assert!(
            wall.vertices
                .iter()
                .any(|v| v.finish[2] == Ledge::Cap as u8)
        );
    }
}
