//! Perspective orbit camera. Y up, X east, Z south, metres.
//! Camera values are presentation state and never reach the simulation.
//!
//! The camera orbits a focus on the ground. Zooming in lowers the view
//! toward the horizon, and the player can rotate and tilt it. Commands move a
//! goal pose. `animate` eases the drawn pose toward the goal, and `settle`
//! jumps there. Dragging moves both, so the ground stays under the pointer.

use crate::terrain;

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
pub fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
pub fn normalize(a: Vec3) -> Vec3 {
    scale(a, 1.0 / dot(a, a).sqrt())
}

/// Opening yaw from south toward east: the camera sits southeast of its focus.
pub const YAW_DEGREES: f32 = 57.0;
/// Vertical field of view.
pub const FOV_DEGREES: f32 = 40.0;
const MIN_HALF_HEIGHT: f32 = 6.0;
const MAX_HALF_HEIGHT: f32 = 16_000.0;
const OVERVIEW_HALF_HEIGHT: f32 = 7_700.0;
/// Elevation of the view at the closest and the widest zoom.
const CLOSE_ELEVATION: f32 = 16.0;
const WIDE_ELEVATION: f32 = 60.0;
/// Elevation limits after the player's tilt.
const MIN_ELEVATION: f32 = 6.0;
const MAX_ELEVATION: f32 = 84.0;
const MAX_TILT: f32 = 40.0;
/// Steepest descent of the ground per metre of horizontal travel,
/// with a margin over the grade limit of each triangle.
const GRADE: f32 = 0.88;
/// The eye never goes lower than this above the ground beneath it.
const CLEARANCE: f32 = 3.0;
/// Easing rate of the drawn pose toward the goal, per second.
const EASE: f32 = 9.0;
/// The same while it flies down to a town, slow enough to watch.
const FLIGHT: f32 = 1.9;
/// Near plane distance. Depth is reversed with an infinite far plane.
const NEAR: f32 = 0.5;
const WORLD_METRES: f32 = game_core::grid::WORLD_METRES as f32;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    pub origin: Vec3,
    pub dir: Vec3,
}

/// Where the camera looks from. All angles in radians.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pose {
    /// Ground point the camera orbits.
    focus: Vec3,
    /// World metres from the focus to the top edge of the view, at the focus.
    half_height: f32,
    /// From south toward east.
    yaw: f32,
    /// Added to the elevation that the zoom chooses.
    tilt: f32,
}

impl Pose {
    fn new(focus: Vec3, half_height: f32) -> Self {
        Self {
            focus,
            half_height: half_height.clamp(MIN_HALF_HEIGHT, MAX_HALF_HEIGHT),
            yaw: YAW_DEGREES.to_radians(),
            tilt: 0.0,
        }
    }

    /// Downward angle of the line of sight. Closer views look further ahead.
    fn elevation(&self) -> f32 {
        let span = (MAX_HALF_HEIGHT / MIN_HALF_HEIGHT).ln();
        let t = ((self.half_height / MIN_HALF_HEIGHT).ln() / span).clamp(0.0, 1.0);
        let zoom = CLOSE_ELEVATION + (WIDE_ELEVATION - CLOSE_ELEVATION) * t;
        (zoom.to_radians() + self.tilt)
            .clamp(MIN_ELEVATION.to_radians(), MAX_ELEVATION.to_radians())
    }

    fn distance(&self) -> f32 {
        self.half_height / tan_half_fov()
    }

    fn basis(&self) -> Basis {
        let (yaw, el) = (self.yaw, self.elevation());
        let back = [el.cos() * yaw.sin(), el.sin(), el.cos() * yaw.cos()];
        let forward = scale(back, -1.0);
        let right = normalize(cross(forward, [0.0, 1.0, 0.0]));
        let up = cross(right, forward);
        let eye = add(self.focus, scale(back, self.distance()));
        Basis {
            eye,
            right,
            up,
            forward,
        }
    }

    /// Ground directions for keyboard movement.
    fn ground_axes(&self) -> (Vec3, Vec3) {
        let (s, c) = self.yaw.sin_cos();
        ([-s, 0.0, -c], [c, 0.0, -s])
    }

    fn clamp_focus(&mut self) {
        self.focus[0] = self.focus[0].clamp(0.0, WORLD_METRES);
        self.focus[2] = self.focus[2].clamp(0.0, WORLD_METRES);
    }

    /// Raise the view until the eye clears the ground beneath it.
    fn clear_ground(&mut self) {
        self.clear_of(&|_, _| f32::NEG_INFINITY);
    }

    /// Raise the view until the eye clears the ground and anything whose
    /// top `roof` reports at a ground position. Tilt first, then back away.
    fn clear_of(&mut self, roof: &dyn Fn(f32, f32) -> f32) {
        let max = MAX_TILT.to_radians();
        for _ in 0..128 {
            let eye = self.basis().eye;
            let floor = terrain::height(eye[0], eye[2]).max(roof(eye[0], eye[2]));
            if eye[1] >= floor + CLEARANCE {
                return;
            }
            let steep = self.elevation() >= MAX_ELEVATION.to_radians() - 1e-4;
            if self.tilt < max && !steep {
                self.tilt = (self.tilt + 1.0_f32.to_radians()).min(max);
            } else if self.half_height < MAX_HALF_HEIGHT {
                self.half_height = (self.half_height * 1.05).min(MAX_HALF_HEIGHT);
            } else {
                return;
            }
        }
    }
}

fn tan_half_fov() -> f32 {
    (FOV_DEGREES * 0.5).to_radians().tan()
}

struct Basis {
    eye: Vec3,
    right: Vec3,
    up: Vec3,
    forward: Vec3,
}

/// Values the shaders need to rebuild view rays and measure distance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShaderView {
    pub eye: Vec3,
    /// Right axis scaled by the horizontal half extent at unit distance.
    pub right: Vec3,
    /// Up axis scaled by the vertical half extent at unit distance.
    pub up: Vec3,
    pub forward: Vec3,
    /// Horizontal clip-space position of the focus.
    pub centre_ndc: f32,
}

/// Inward-facing planes through the eye: left, right, bottom, top and near.
#[derive(Clone, Copy, Debug)]
pub struct Frustum {
    eye: Vec3,
    normals: [Vec3; 5],
}

impl Frustum {
    /// Conservative box test: false only when a plane has the whole box outside.
    pub fn intersects(&self, min: Vec3, max: Vec3) -> bool {
        self.normals.iter().all(|n| {
            let corner = [0, 1, 2].map(|a| if n[a] >= 0.0 { max[a] } else { min[a] });
            dot(*n, sub(corner, self.eye)) >= 0.0
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// What is drawn this frame.
    pose: Pose,
    /// Where the drawn pose is heading.
    goal: Pose,
    /// The view `reset` returns to.
    home: (Vec3, f32),
    width: u32,
    height: u32,
    /// Pixels on the left covered by UI. The focus sits at the centre of the rest.
    inset: f32,
    /// On a slow way that the player may cut short.
    flying: bool,
}

impl Camera {
    pub fn new(focus: Vec3, half_height: f32, width: u32, height: u32) -> Self {
        let pose = Pose::new(focus, half_height);
        Self {
            pose,
            goal: pose,
            home: (focus, pose.half_height),
            width: width.max(1),
            height: height.max(1),
            inset: 0.0,
            flying: false,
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

    /// Ground point at the centre of the uncovered view.
    pub fn focus(&self) -> Vec3 {
        self.pose.focus
    }

    /// World metres from the focus to the top edge of the view, at the focus.
    pub fn half_height(&self) -> f32 {
        self.pose.half_height
    }

    pub fn eye(&self) -> Vec3 {
        self.pose.basis().eye
    }

    /// Distance from the eye to the focus.
    pub fn distance(&self) -> f32 {
        self.pose.distance()
    }

    /// Horizontal clip-space position of the focus.
    fn centre_ndc(&self) -> f32 {
        self.inset / self.width as f32
    }

    fn tan_x(&self) -> f32 {
        tan_half_fov() * self.width as f32 / self.height as f32
    }

    /// Return to the home view, facing the opening direction.
    pub fn reset(&mut self) {
        let (focus, half_height) = self.home;
        self.goal = Pose::new(focus, half_height);
    }

    /// Move to a new home view, the one `reset` returns to. Keeps the
    /// player's rotation and tilt, and eases there.
    pub fn go_home(&mut self, focus: Vec3, half_height: f32) {
        self.flying = false;
        self.home = (focus, half_height.clamp(MIN_HALF_HEIGHT, MAX_HALF_HEIGHT));
        self.goal.focus = focus;
        self.goal.half_height = self.home.1;
        self.goal.clamp_focus();
    }

    /// The same, slowly, until it arrives or the player moves the view.
    pub fn fly_home(&mut self, focus: Vec3, half_height: f32) {
        self.go_home(focus, half_height);
        self.flying = true;
    }

    /// Turn until the eye lies this way from the focus, from the south toward
    /// the east in radians.
    pub fn look_from(&mut self, yaw: f32) {
        self.goal.yaw = yaw;
    }

    /// Ease the focus toward a point, such as a followed site.
    pub fn look_at(&mut self, focus: Vec3) {
        self.goal.focus = focus;
        self.goal.clamp_focus();
    }

    /// Jump to the goal. Captures and tests use this instead of easing.
    pub fn settle(&mut self) {
        self.goal.focus[1] = terrain::height(self.goal.focus[0], self.goal.focus[2]);
        self.goal.clear_ground();
        self.pose = self.goal;
    }

    /// Ease the drawn pose toward the goal over `seconds`. The focus follows
    /// the ground. Returns whether the view still moves.
    pub fn animate(&mut self, seconds: f32) -> bool {
        self.goal.focus[1] = terrain::height(self.goal.focus[0], self.goal.focus[2]);
        self.goal.clear_ground();
        let (p, g) = (&mut self.pose, &self.goal);
        let ease = if self.flying { FLIGHT } else { EASE };
        let k = 1.0 - (-ease * seconds.max(0.0)).exp();
        let turn = (g.yaw - p.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI;
        let moved = dot(sub(g.focus, p.focus), sub(g.focus, p.focus)).sqrt();
        let zoom = (g.half_height / p.half_height).ln();
        if moved < p.half_height * 2e-4
            && zoom.abs() < 2e-4
            && turn.abs() < 2e-4
            && (g.tilt - p.tilt).abs() < 2e-4
        {
            *p = *g;
            self.flying = false;
            return false;
        }
        p.focus = add(p.focus, scale(sub(g.focus, p.focus), k));
        p.half_height *= (zoom * k).exp();
        p.yaw += turn * k;
        p.tilt += (g.tilt - p.tilt) * k;
        p.clear_ground();
        true
    }

    /// Keep the eye out of buildings: `roof` gives the highest top over a
    /// ground position, or negative infinity for open ground.
    pub fn clear_of(&mut self, roof: impl Fn(f32, f32) -> f32) {
        self.goal.clear_of(&roof);
        self.pose.clear_of(&roof);
    }

    /// Keyboard movement over `seconds`: forward and right in view heights
    /// per second, turn and tilt in radians per second.
    pub fn drive(&mut self, forward: f32, right: f32, turn: f32, tilt: f32, seconds: f32) {
        self.flying = false;
        let g = &mut self.goal;
        let (ahead, side) = g.ground_axes();
        let speed = g.half_height * 2.0 * seconds;
        g.focus = add(
            g.focus,
            add(scale(ahead, forward * speed), scale(side, right * speed)),
        );
        g.clamp_focus();
        g.yaw += turn * seconds;
        g.tilt = (g.tilt + tilt * seconds).clamp(-MAX_TILT.to_radians(), MAX_TILT.to_radians());
    }

    /// Rotate and tilt at once, as a mouse drag does.
    pub fn orbit(&mut self, turn: f32, tilt: f32) {
        self.flying = false;
        for p in [&mut self.pose, &mut self.goal] {
            p.yaw += turn;
            p.tilt = (p.tilt + tilt).clamp(-MAX_TILT.to_radians(), MAX_TILT.to_radians());
            // Keep the tilt inside the elevation limits so it can come back.
            let max = MAX_ELEVATION.to_radians();
            let min = MIN_ELEVATION.to_radians();
            let base = p.elevation() - p.tilt;
            p.tilt = p.tilt.clamp(min - base, max - base);
        }
    }

    /// Column-major world-to-clip matrix. Depth runs from one at the near
    /// plane to zero at infinity.
    pub fn view_proj(&self) -> [[f32; 4]; 4] {
        let b = self.pose.basis();
        let (tx, ty, c) = (self.tan_x(), tan_half_fov(), self.centre_ndc());
        let rows = [
            add(scale(b.right, 1.0 / tx), scale(b.forward, c)),
            scale(b.up, 1.0 / ty),
            [0.0; 3],
            b.forward,
        ];
        let mut m = [[0.0; 4]; 4];
        for (i, row) in rows.into_iter().enumerate() {
            for j in 0..3 {
                m[j][i] = row[j];
            }
            m[3][i] = -dot(row, b.eye);
        }
        m[3][2] = NEAR;
        m
    }

    pub fn shader_view(&self) -> ShaderView {
        let b = self.pose.basis();
        ShaderView {
            eye: b.eye,
            right: scale(b.right, self.tan_x()),
            up: scale(b.up, tan_half_fov()),
            forward: b.forward,
            centre_ndc: self.centre_ndc(),
        }
    }

    fn ray_of(&self, pose: &Pose, px: f32, py: f32) -> Ray {
        let b = pose.basis();
        let nx = 2.0 * px / self.width as f32 - 1.0 - self.centre_ndc();
        let ny = 1.0 - 2.0 * py / self.height as f32;
        let dir = add(
            b.forward,
            add(
                scale(b.right, nx * self.tan_x()),
                scale(b.up, ny * tan_half_fov()),
            ),
        );
        Ray {
            origin: b.eye,
            dir: normalize(dir),
        }
    }

    /// Ray from the eye through a pointer position in physical pixels.
    pub fn ray(&self, px: f32, py: f32) -> Ray {
        self.ray_of(&self.pose, px, py)
    }

    /// First crossing of the ground along a ray within `reach` metres. Edge
    /// heights continue off-map so dragging still works at the boundary.
    /// Cell lookup rejects off-map points.
    fn surface(ray: &Ray, reach: f32) -> Option<Vec3> {
        let d = ray.dir;
        let horizontal = (d[0] * d[0] + d[2] * d[2]).sqrt();
        let closing = GRADE * horizontal - d[1];
        if closing <= 0.0 {
            return None;
        }
        let gap = |t: f32| {
            let p = add(ray.origin, scale(d, t));
            p[1] - terrain::height(p[0], p[2])
        };
        let (mut lo, mut t) = (0.0, 0.0);
        let mut g = gap(0.0);
        if g <= 0.0 {
            return Some(ray.origin);
        }
        for _ in 0..4096 {
            // No triangle can close the gap faster than `closing` per metre.
            let next = t + (g / closing).max(0.02);
            if next > reach {
                return None;
            }
            lo = t;
            t = next;
            g = gap(t);
            if g <= 0.0 {
                break;
            }
        }
        if g > 0.0 {
            return None;
        }
        let mut hi = t;
        for _ in 0..40 {
            let mid = 0.5 * (lo + hi);
            if gap(mid) > 0.0 {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        Some(add(ray.origin, scale(d, 0.5 * (lo + hi))))
    }

    /// Ground under a pointer position, or `None` for the sky.
    pub fn ground_point(&self, px: f32, py: f32) -> Option<Vec3> {
        Self::surface(&self.ray(px, py), self.view_distance() * 1.5)
    }

    /// Metres of ground from one pixel to the next beside it, at a window
    /// position.
    pub fn pixel_on_ground(&self, px: f32, py: f32) -> f32 {
        const STEP: f32 = 4.0;
        let two = [px - STEP, px + STEP].map(|x| self.ground_point(x, py));
        match two {
            [Some(a), Some(b)] => (a[0] - b[0]).hypot(a[2] - b[2]) / (2.0 * STEP),
            _ => self.metres_per_pixel(),
        }
    }

    /// Metres per pixel at the focus.
    pub fn metres_per_pixel(&self) -> f32 {
        2.0 * self.pose.half_height / self.height as f32
    }

    /// Metres per pixel for each metre of distance from the eye.
    pub fn pixel_angle(&self) -> f32 {
        2.0 * tan_half_fov() / self.height as f32
    }

    /// Sine of the steepest downward angle in view. Ground that lies `drop`
    /// metres below the eye is never seen closer than `drop / steepest_sine`.
    pub fn steepest_sine(&self) -> f32 {
        let angle = self.pose.elevation() + (FOV_DEGREES * 0.5).to_radians();
        angle.min(std::f32::consts::FRAC_PI_2).sin()
    }

    /// Ground further than this from the eye is fully hazed and not drawn.
    pub fn view_distance(&self) -> f32 {
        (4.0 * self.distance()).max(12_000.0)
    }

    /// Distance over which haze covers about 63% of a colour.
    pub fn haze_distance(&self) -> f32 {
        20.0 * self.distance() + 6_000.0
    }

    pub fn frustum(&self) -> Frustum {
        let b = self.pose.basis();
        let (tx, ty, c) = (self.tan_x(), tan_half_fov(), self.centre_ndc());
        let centre = add(b.forward, scale(b.right, -c * tx));
        let left = add(b.forward, scale(b.right, (-1.0 - c) * tx));
        let right = add(b.forward, scale(b.right, (1.0 - c) * tx));
        let bottom = add(b.forward, scale(b.up, -ty));
        let top = add(b.forward, scale(b.up, ty));
        let inward = |n: Vec3| {
            let n = normalize(n);
            if dot(n, centre) < 0.0 {
                scale(n, -1.0)
            } else {
                n
            }
        };
        Frustum {
            eye: b.eye,
            normals: [
                inward(cross(b.up, left)),
                inward(cross(right, b.up)),
                inward(cross(bottom, b.right)),
                inward(cross(b.right, top)),
                b.forward,
            ],
        }
    }

    fn project_with(&self, pose: &Pose, p: Vec3) -> Option<(f32, f32)> {
        let b = pose.basis();
        let rel = sub(p, b.eye);
        let w = dot(rel, b.forward);
        if w <= NEAR {
            return None;
        }
        let x = dot(rel, b.right) / (self.tan_x() * w) + self.centre_ndc();
        let y = dot(rel, b.up) / (tan_half_fov() * w);
        Some((
            (x + 1.0) * 0.5 * self.width as f32,
            (1.0 - y) * 0.5 * self.height as f32,
        ))
    }

    /// Project a world point to pixels. Points behind the eye give NaN.
    pub fn project(&self, p: Vec3) -> (f32, f32) {
        self.project_with(&self.pose, p)
            .unwrap_or((f32::NAN, f32::NAN))
    }

    /// Frame the whole map from the current direction.
    pub fn overview(&mut self) {
        let mut goal = Pose {
            focus: terrain::point(WORLD_METRES / 2.0, WORLD_METRES / 2.0),
            half_height: OVERVIEW_HALF_HEIGHT,
            yaw: self.goal.yaw,
            tilt: 0.0,
        };
        let corners =
            [0.0, WORLD_METRES].map(|x| [0.0, WORLD_METRES].map(|z| terrain::point(x, z)));
        let (w, h) = (self.width as f32, self.height as f32);
        for _ in 0..80 {
            let inside = corners.iter().flatten().all(|&p| {
                self.project_with(&goal, p).is_some_and(|(x, y)| {
                    x >= self.inset + 0.02 * w && x <= 0.98 * w && y >= 0.02 * h && y <= 0.98 * h
                })
            });
            if inside {
                break;
            }
            goal.half_height *= 1.06;
        }
        self.goal = goal;
    }

    /// Move the drawn and the goal focus together, keeping the height.
    fn shift(&mut self, delta: Vec3) {
        self.flying = false;
        let limit = 3.0 * self.distance();
        let length = (delta[0] * delta[0] + delta[2] * delta[2]).sqrt();
        let delta = if length > limit {
            scale(delta, limit / length)
        } else {
            delta
        };
        for p in [&mut self.pose, &mut self.goal] {
            p.focus[0] += delta[0];
            p.focus[2] += delta[2];
            p.clamp_focus();
        }
    }

    /// Horizontal move of `pose` that makes the ray through a pixel meet `target`.
    fn anchor(&self, pose: &Pose, px: f32, py: f32, target: Vec3) -> Option<Vec3> {
        let ray = self.ray_of(pose, px, py);
        if ray.dir[1] > -1e-3 {
            return None;
        }
        let t = (target[1] - ray.origin[1]) / ray.dir[1];
        if t <= 0.0 {
            return None;
        }
        let at = add(ray.origin, scale(ray.dir, t));
        Some([target[0] - at[0], 0.0, target[2] - at[2]])
    }

    /// Drag the ground point under `from` to `to`.
    pub fn pan(&mut self, from: (f32, f32), to: (f32, f32)) {
        let Some(grabbed) = self.ground_point(from.0, from.1) else {
            return;
        };
        if let Some(delta) = self.anchor(&self.pose, to.0, to.1, grabbed) {
            self.shift(delta);
        }
    }

    /// Scale the view while keeping the ground point under the cursor fixed
    /// once the camera arrives.
    pub fn zoom_at(&mut self, px: f32, py: f32, factor: f32) {
        let anchor = self.ground_point(px, py);
        self.flying = false;
        let g = &mut self.goal;
        g.half_height =
            (g.half_height * factor).clamp(MIN_HALF_HEIGHT, MAX_HALF_HEIGHT.max(g.half_height));
        let Some(target) = anchor else { return };
        // The focus follows the ground, so repeat as its height settles.
        for _ in 0..4 {
            let f = self.goal.focus;
            self.goal.focus[1] = terrain::height(f[0], f[2]);
            let Some(delta) = self.anchor(&self.goal, px, py, target) else {
                return;
            };
            self.goal.focus = add(self.goal.focus, delta);
            self.goal.clamp_focus();
        }
        let f = self.goal.focus;
        self.goal.focus[1] = terrain::height(f[0], f[2]);
    }

    #[cfg(test)]
    pub fn depth(&self, p: Vec3) -> f32 {
        let m = self.view_proj();
        let clip = |i: usize| m[0][i] * p[0] + m[1][i] * p[1] + m[2][i] * p[2] + m[3][i];
        clip(2) / clip(3)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Vec3, b: Vec3, tol: f32) -> bool {
        (0..3).all(|i| (a[i] - b[i]).abs() <= tol)
    }

    fn camera() -> Camera {
        Camera::new(terrain::point(1608.0, 1608.0), 60.0, 1600, 900)
    }

    fn ground(c: &Camera, px: f32, py: f32) -> Vec3 {
        c.ground_point(px, py).expect("ground under the pointer")
    }

    #[test]
    fn centre_ray_hits_focus_and_north_west_is_up() {
        let c = camera();
        assert!(close(ground(&c, 800.0, 450.0), c.focus(), 1e-2));
        let f = c.focus();
        let (x, y) = c.project([1608.0, f[1], 1608.0 - 10.0]);
        let (x2, y2) = c.project([1608.0 - 10.0, f[1], 1608.0]);
        assert!(y < 450.0 && x > 800.0, "north drawn up and to the right");
        assert!(y2 < 450.0 && x2 < 800.0, "west drawn up and to the left");
        let (_, roof) = c.project([1608.0, f[1] + 15.0, 1608.0]);
        assert!(roof < 450.0, "height is drawn upward");
        assert!(
            c.depth(terrain::point(1608.0, 1608.0)) < c.depth([1608.0, f[1] + 15.0, 1608.0]),
            "reversed depth: the nearer roof is larger"
        );
        let d = c.depth(f);
        assert!(d > 0.0 && d < 1.0);
    }

    #[test]
    fn perspective_shrinks_distance_and_hides_what_is_behind() {
        let c = camera();
        let f = c.focus();
        let size = |p: Vec3| {
            let (a, _) = c.project(p);
            let (b, _) = c.project(add(p, scale(c.pose.basis().right, 10.0)));
            b - a
        };
        let toward = scale(c.pose.basis().forward, 200.0);
        let near = sub(f, [toward[0], 0.0, toward[2]]);
        let far = add(f, [toward[0], 0.0, toward[2]]);
        assert!(size(near) > size(f) && size(f) > size(far));
        assert!(c.project(add(c.eye(), scale(toward, -1.0))).0.is_nan());
    }

    #[test]
    fn projection_and_ray_agree() {
        let c = camera();
        let p = terrain::point(1620.5, 1590.25);
        let (px, py) = c.project(p);
        assert!(close(ground(&c, px, py), p, 1e-2));
    }

    #[test]
    fn cursor_zoom_keeps_the_ground_point_fixed_and_clamps() {
        let mut c = camera();
        let before = ground(&c, 1200.0, 200.0);
        c.zoom_at(1200.0, 200.0, 0.5);
        assert_eq!(c.half_height(), 60.0, "zoom eases toward its goal");
        c.settle();
        assert!(close(ground(&c, 1200.0, 200.0), before, 5e-2));
        assert_eq!(c.half_height(), 30.0);
        for _ in 0..40 {
            c.zoom_at(10.0, 10.0, 0.5);
        }
        c.settle();
        assert_eq!(c.half_height(), MIN_HALF_HEIGHT);
        c.reset();
        c.settle();
        assert_eq!(c, camera());
    }

    #[test]
    fn closer_views_look_toward_the_horizon() {
        let close_up = Pose::new(terrain::point(1608.0, 1608.0), 10.0);
        let town = Pose::new(terrain::point(1608.0, 1608.0), 135.0);
        let map = Pose::new(terrain::point(8000.0, 8000.0), 9000.0);
        assert!(close_up.elevation() < town.elevation() && town.elevation() < map.elevation());
        assert!(close_up.elevation().to_degrees() < 20.0);
        assert!(map.elevation().to_degrees() > 50.0);
    }

    #[test]
    fn pan_drags_ground_with_the_pointer() {
        let mut c = camera();
        let grabbed = ground(&c, 100.0, 300.0);
        c.pan((100.0, 300.0), (400.0, 450.0));
        assert!(close(ground(&c, 400.0, 450.0), grabbed, 5e-2));
    }

    #[test]
    fn rotation_turns_the_view_about_the_focus() {
        let mut c = camera();
        let before = c.eye();
        c.orbit(std::f32::consts::FRAC_PI_2, 0.0);
        let after = c.eye();
        let f = c.focus();
        let flat = |p: Vec3| [p[0] - f[0], 0.0, p[2] - f[2]];
        assert!(dot(flat(before), flat(after)).abs() < 1e-2 * dot(flat(before), flat(before)));
        assert!(
            close(ground(&c, 800.0, 450.0), f, 1e-2),
            "focus stays centred"
        );
        c.orbit(0.0, 1.0);
        assert!(c.pose.elevation() <= MAX_ELEVATION.to_radians() + 1e-6);
        c.orbit(0.0, -3.0);
        assert!(c.pose.elevation() >= MIN_ELEVATION.to_radians() - 1e-6);
    }

    #[test]
    fn easing_reaches_the_goal_and_stops() {
        let mut c = camera();
        c.zoom_at(800.0, 450.0, 0.25);
        c.drive(1.0, 0.5, 0.3, 0.1, 0.5);
        let mut frames = 0;
        while c.animate(1.0 / 60.0) {
            frames += 1;
            assert!(frames < 600, "easing must settle");
        }
        let mut settled = c;
        settled.settle();
        assert_eq!(c, settled);
        assert!(c.eye()[1] > terrain::height(c.eye()[0], c.eye()[2]));
    }

    #[test]
    fn left_inset_centres_the_focus_in_the_uncovered_area() {
        let mut c = camera();
        c.set_left_inset(400.0);
        let (px, py) = c.project(c.focus());
        assert!((px - 1000.0).abs() < 1e-2 && (py - 450.0).abs() < 1e-2);
        assert!(close(ground(&c, 1000.0, 450.0), c.focus(), 1e-2));
        let p = terrain::point(1620.5, 1590.25);
        let (px, py) = c.project(p);
        assert!(
            close(ground(&c, px, py), p, 1e-2),
            "projection and picking agree"
        );
        let before = ground(&c, 1300.0, 200.0);
        c.zoom_at(1300.0, 200.0, 0.5);
        c.settle();
        assert!(close(ground(&c, 1300.0, 200.0), before, 5e-2));
    }

    #[test]
    fn resize_keeps_focus_and_vertical_scale() {
        let mut c = camera();
        let top = ground(&c, 800.0, 0.0);
        c.resize(800, 900);
        assert!(close(ground(&c, 400.0, 450.0), c.focus(), 1e-2));
        assert!(close(ground(&c, 400.0, 0.0), top, 1e-2));
        c.resize(0, 0);
        assert_eq!(c.viewport(), (1, 1));
    }

    #[test]
    fn pan_and_zoom_anchor_the_same_point_on_a_slope() {
        let mut c = Camera::new(terrain::point(4050.0, 7250.0), 210.0, 1600, 900);
        let p = ground(&c, 970.0, 410.0);
        assert!((p[1] - c.focus()[1]).abs() > 1.0);
        c.pan((970.0, 410.0), (630.0, 500.0));
        c.zoom_at(630.0, 500.0, 0.4);
        c.settle();
        assert!(close(p, ground(&c, 630.0, 500.0), 0.1));
        let (x, y) = c.project(p);
        assert!(
            (x - 630.0).abs() < 1.0 && (y - 500.0).abs() < 1.0,
            "{x} {y}"
        );
    }

    #[test]
    fn sky_has_no_ground() {
        let mut c = camera();
        c.orbit(0.0, -1.0);
        c.zoom_at(800.0, 450.0, 0.1);
        c.settle();
        assert_eq!(c.ground_point(800.0, 0.0), None);
    }

    #[test]
    fn overview_keeps_the_whole_map_in_view_and_depth_range() {
        let mut c = camera();
        c.set_left_inset(300.0);
        c.overview();
        c.settle();
        for corner in [
            terrain::point(0.0, 0.0),
            terrain::point(WORLD_METRES, WORLD_METRES),
            terrain::point(0.0, WORLD_METRES),
            terrain::point(WORLD_METRES, 0.0),
        ] {
            let d = c.depth(corner);
            assert!(d > 0.0 && d < 1.0, "{corner:?} depth {d}");
            let (px, py) = c.project(corner);
            assert!((300.0..1600.0).contains(&px) && (0.0..900.0).contains(&py));
        }
        let f = c.frustum();
        assert!(f.intersects([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]));
        let a = add(c.eye(), scale(c.pose.basis().forward, -100.0));
        let b = add(c.eye(), scale(c.pose.basis().forward, -90.0));
        let lo = [0, 1, 2].map(|i| a[i].min(b[i]));
        let hi = [0, 1, 2].map(|i| a[i].max(b[i]));
        assert!(!f.intersects(lo, hi), "nothing behind the eye");
    }
}
