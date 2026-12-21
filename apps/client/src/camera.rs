//! Fixed-angle orthographic camera. Y up, X east, Z south, metres.
//! Camera values are presentation state and never reach the simulation.

pub type Vec3 = [f32; 3];

pub fn add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn scale(a: Vec3, s: f32) -> Vec3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
pub fn dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
pub fn normalize(a: Vec3) -> Vec3 {
    scale(a, 1.0 / dot(a, a).sqrt())
}

/// Yaw measured from south toward east: the camera sits southeast of its focus.
pub const YAW_DEGREES: f32 = 45.0;
/// The classic isometric elevation, atan(1 / sqrt 2).
pub const ELEVATION_DEGREES: f32 = 35.264;
/// Distance from the focus back to the near plane and on to the far plane.
/// Exceeds the map diagonal so the whole map fits in the depth range.
const EYE_DISTANCE: f32 = 24_000.0;
const DEPTH_RANGE: f32 = 2.0 * EYE_DISTANCE;
const MIN_HALF_HEIGHT: f32 = 8.0;
const MAX_HALF_HEIGHT: f32 = 9_000.0;
const OVERVIEW_HALF_HEIGHT: f32 = 7_000.0;
const WORLD_METRES: f32 = game_core::grid::WORLD_METRES as f32;

#[derive(Clone, Copy, Debug)]
pub struct Ray {
    pub origin: Vec3,
    pub dir: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// Ground point at the centre of the viewport.
    pub focus: Vec3,
    /// World metres from the viewport centre to its top edge.
    pub half_height: f32,
    width: u32,
    height: u32,
    /// Pixels on the left covered by UI. The focus sits at the centre of the rest.
    inset: f32,
    home: (Vec3, f32),
}

struct Basis {
    right: Vec3,
    up: Vec3,
    forward: Vec3,
}

fn basis() -> Basis {
    let (yaw, el) = (YAW_DEGREES.to_radians(), ELEVATION_DEGREES.to_radians());
    let back = [el.cos() * yaw.sin(), el.sin(), el.cos() * yaw.cos()];
    let forward = scale(back, -1.0);
    let right = normalize(cross(forward, [0.0, 1.0, 0.0]));
    let up = cross(right, forward);
    Basis { right, up, forward }
}

impl Camera {
    pub fn new(focus: Vec3, half_height: f32, width: u32, height: u32) -> Self {
        let half_height = half_height.clamp(MIN_HALF_HEIGHT, MAX_HALF_HEIGHT);
        Self {
            focus,
            half_height,
            width: width.max(1),
            height: height.max(1),
            inset: 0.0,
            home: (focus, half_height),
        }
    }

    pub fn viewport(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// The vertical extent stays fixed, so a resize never changes the zoom.
    pub fn resize(&mut self, width: u32, height: u32) {
        self.width = width.max(1);
        self.height = height.max(1);
    }

    /// Keep the focus centred in the part of the window not covered by UI.
    pub fn set_left_inset(&mut self, pixels: f32) {
        self.inset = pixels.clamp(0.0, self.width as f32 - 1.0);
    }

    pub fn left_inset(&self) -> f32 {
        self.inset
    }

    /// Horizontal clip-space position of the focus.
    fn centre_ndc(&self) -> f32 {
        self.inset / self.width as f32
    }

    pub fn reset(&mut self) {
        (self.focus, self.half_height) = self.home;
    }

    fn half_width(&self) -> f32 {
        self.half_height * self.width as f32 / self.height as f32
    }

    fn eye(&self) -> Vec3 {
        add(self.focus, scale(basis().forward, -EYE_DISTANCE))
    }

    /// Column-major world-to-clip matrix with a 0..1 depth range.
    pub fn view_proj(&self) -> [[f32; 4]; 4] {
        let b = basis();
        let eye = self.eye();
        let rows = [
            (b.right, self.half_width()),
            (b.up, self.half_height),
            (b.forward, DEPTH_RANGE),
        ];
        let mut m = [[0.0; 4]; 4];
        for (i, (axis, extent)) in rows.into_iter().enumerate() {
            for j in 0..3 {
                m[j][i] = axis[j] / extent;
            }
            m[3][i] = -dot(eye, axis) / extent;
        }
        m[3][0] += self.centre_ndc();
        m[3][3] = 1.0;
        m
    }

    /// Point on the plane through the focus that faces the camera.
    fn screen_point(&self, px: f32, py: f32) -> Vec3 {
        let b = basis();
        let nx = 2.0 * px / self.width as f32 - 1.0 - self.centre_ndc();
        let ny = 1.0 - 2.0 * py / self.height as f32;
        add(
            self.focus,
            add(
                scale(b.right, nx * self.half_width()),
                scale(b.up, ny * self.half_height),
            ),
        )
    }

    /// Orthographic ray through a pointer position in physical pixels.
    pub fn ray(&self, px: f32, py: f32) -> Ray {
        let forward = basis().forward;
        Ray {
            origin: add(self.screen_point(px, py), scale(forward, -EYE_DISTANCE)),
            dir: forward,
        }
    }

    /// Ground-plane intersection, computed near the focus to keep precision.
    pub fn ground_point(&self, px: f32, py: f32) -> Vec3 {
        let q = self.screen_point(px, py);
        let f = basis().forward;
        let t = (0.0 - q[1]) / f[1];
        [q[0] + f[0] * t, 0.0, q[2] + f[2] * t]
    }

    pub fn metres_per_pixel(&self) -> f32 {
        2.0 * self.half_height / self.height as f32
    }

    /// Ground rectangle `[x0, z0, x1, z1]` covering the viewport, padded by `margin`.
    pub fn ground_bounds(&self, margin: f32) -> [f32; 4] {
        let (w, h) = (self.width as f32, self.height as f32);
        let corners =
            [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)].map(|(x, y)| self.ground_point(x, y));
        let (mut x0, mut z0, mut x1, mut z1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for p in corners {
            x0 = x0.min(p[0]);
            z0 = z0.min(p[2]);
            x1 = x1.max(p[0]);
            z1 = z1.max(p[2]);
        }
        [x0 - margin, z0 - margin, x1 + margin, z1 + margin]
    }

    /// Frame the whole map.
    pub fn overview(&mut self) {
        self.focus = [WORLD_METRES / 2.0, 0.0, WORLD_METRES / 2.0];
        self.half_height = OVERVIEW_HALF_HEIGHT;
    }

    /// Drag the ground point under `from` to `to`.
    pub fn pan(&mut self, from: (f32, f32), to: (f32, f32)) {
        let delta = sub(
            self.ground_point(from.0, from.1),
            self.ground_point(to.0, to.1),
        );
        self.set_focus(add(self.focus, delta));
    }

    /// Scale the view while keeping the ground point under the cursor fixed.
    pub fn zoom_at(&mut self, px: f32, py: f32, factor: f32) {
        let before = self.ground_point(px, py);
        self.half_height = (self.half_height * factor).clamp(MIN_HALF_HEIGHT, MAX_HALF_HEIGHT);
        let after = self.ground_point(px, py);
        self.set_focus(add(self.focus, sub(before, after)));
    }

    fn set_focus(&mut self, focus: Vec3) {
        self.focus = [
            focus[0].clamp(0.0, WORLD_METRES),
            0.0,
            focus[2].clamp(0.0, WORLD_METRES),
        ];
    }

    /// Project a world point to pixels.
    #[cfg(test)]
    pub fn project(&self, p: Vec3) -> (f32, f32) {
        let m = self.view_proj();
        let clip = |i: usize| m[0][i] * p[0] + m[1][i] * p[1] + m[2][i] * p[2] + m[3][i];
        (
            (clip(0) + 1.0) * 0.5 * self.width as f32,
            (1.0 - clip(1)) * 0.5 * self.height as f32,
        )
    }

    #[cfg(test)]
    pub fn depth(&self, p: Vec3) -> f32 {
        let m = self.view_proj();
        m[0][2] * p[0] + m[1][2] * p[1] + m[2][2] * p[2] + m[3][2]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Vec3, b: Vec3, tol: f32) -> bool {
        (0..3).all(|i| (a[i] - b[i]).abs() <= tol)
    }

    fn camera() -> Camera {
        Camera::new([1608.0, 0.0, 1608.0], 60.0, 1600, 900)
    }

    #[test]
    fn centre_ray_hits_focus_and_north_west_is_up() {
        let c = camera();
        assert!(close(c.ground_point(800.0, 450.0), c.focus, 1e-3));
        let (x, y) = c.project([1608.0, 0.0, 1608.0 - 10.0]);
        let (x2, y2) = c.project([1608.0 - 10.0, 0.0, 1608.0]);
        assert!(y < 450.0 && x > 800.0, "north drawn up and to the right");
        assert!(y2 < 450.0 && x2 < 800.0, "west drawn up and to the left");
        let (_, roof) = c.project([1608.0, 15.0, 1608.0]);
        assert!(roof < 450.0, "height is drawn upward");
        assert!(c.depth([1608.0, 0.0, 1608.0]) > c.depth([1608.0, 15.0, 1608.0]));
        let d = c.depth(c.focus);
        assert!(d > 0.0 && d < 1.0);
    }

    #[test]
    fn projection_and_ray_agree() {
        let c = camera();
        let p = [1620.5, 0.0, 1590.25];
        let (px, py) = c.project(p);
        assert!(close(c.ground_point(px, py), p, 1e-3));
    }

    #[test]
    fn cursor_zoom_keeps_the_ground_point_fixed_and_clamps() {
        let mut c = camera();
        let before = c.ground_point(1200.0, 200.0);
        c.zoom_at(1200.0, 200.0, 0.5);
        assert!(close(c.ground_point(1200.0, 200.0), before, 1e-2));
        assert_eq!(c.half_height, 30.0);
        for _ in 0..40 {
            c.zoom_at(10.0, 10.0, 0.5);
        }
        assert_eq!(c.half_height, MIN_HALF_HEIGHT);
        c.reset();
        assert_eq!(c, camera());
    }

    #[test]
    fn pan_drags_ground_with_the_pointer() {
        let mut c = camera();
        let grabbed = c.ground_point(100.0, 100.0);
        c.pan((100.0, 100.0), (400.0, 250.0));
        assert!(close(c.ground_point(400.0, 250.0), grabbed, 1e-2));
    }

    #[test]
    fn left_inset_centres_the_focus_in_the_uncovered_area() {
        let mut c = camera();
        c.set_left_inset(400.0);
        let (px, py) = c.project(c.focus);
        assert!((px - 1000.0).abs() < 1e-2 && (py - 450.0).abs() < 1e-2);
        assert!(close(c.ground_point(1000.0, 450.0), c.focus, 1e-3));
        let p = [1620.5, 0.0, 1590.25];
        let (px, py) = c.project(p);
        assert!(
            close(c.ground_point(px, py), p, 1e-3),
            "projection and picking agree"
        );
        let before = c.ground_point(1300.0, 200.0);
        c.zoom_at(1300.0, 200.0, 0.5);
        assert!(close(c.ground_point(1300.0, 200.0), before, 1e-2));
    }

    #[test]
    fn resize_keeps_focus_and_vertical_scale() {
        let mut c = camera();
        let top = c.ground_point(800.0, 0.0);
        c.resize(800, 900);
        assert!(close(c.ground_point(400.0, 450.0), c.focus, 1e-3));
        assert!(close(c.ground_point(400.0, 0.0), top, 1e-3));
        c.resize(0, 0);
        assert_eq!(c.viewport(), (1, 1));
    }

    #[test]
    fn overview_keeps_the_whole_map_in_view_and_depth_range() {
        let mut c = camera();
        c.overview();
        let [x0, z0, x1, z1] = c.ground_bounds(0.0);
        assert!(x0 < 0.0 && z0 < 0.0 && x1 > WORLD_METRES && z1 > WORLD_METRES);
        for corner in [
            [0.0, 0.0, 0.0],
            [WORLD_METRES, 15.0, WORLD_METRES],
            [0.0, 0.0, WORLD_METRES],
        ] {
            let d = c.depth(corner);
            assert!(d > 0.0 && d < 1.0, "{corner:?} depth {d}");
            let (px, py) = c.project(corner);
            assert!((0.0..1600.0).contains(&px) && (0.0..900.0).contains(&py));
        }
    }
}
