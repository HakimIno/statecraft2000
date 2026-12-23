// What every pass of a frame knows. Depth is reversed: one at the near plane,
// zero at infinity.
const CASCADES: u32 = 3u;

// A square of the sun's view. Its middle is a point on the ground plane that
// height moves along the sun's rays.
struct Cascade {
    middle: vec2<f32>,
    radius: f32,        // half a side in metres, zero for none
    texel: f32,         // metres
};

struct Globals {
    view_proj: mat4x4<f32>,
    sun: vec4<f32>,     // xyz toward the sun, w intensity
    sky: vec4<f32>,     // w metres per pixel per metre from the eye
    ground: vec4<f32>,  // w seconds for wind and water, which never pause
    focus: vec4<f32>,   // xyz camera focus, w half height
    eye: vec4<f32>,     // xyz eye, w haze distance
    right: vec4<f32>,   // xyz right * tan, w clip-space x of the focus
    up: vec4<f32>,      // xyz up * tan, w view distance
    forward: vec4<f32>, // xyz forward, w seconds for people, traffic and video walls
    cascades: array<Cascade, CASCADES>,
    last_view_proj: mat4x4<f32>,
    // How much of the new frame counts, and how far exposure moves toward what
    // it wants. One forgets the last frame.
    memory: vec4<f32>,
};
@group(0) @binding(0) var<uniform> g: Globals;

// The distance ahead of the eye at which depth is one.
const NEAR: f32 = 0.5;

// One triangle that covers the screen.
fn covering(i: u32) -> vec2<f32> {
    return vec2(f32((i << 1u) & 2u), f32(i & 2u)) * 2. - 1.;
}
