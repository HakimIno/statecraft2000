// What every pass of a frame knows. Depth is reversed: one at the near plane,
// zero at infinity.
const CASCADES: u32 = 3u;
const POOLS: u32 = 2u;
const WAKES: u32 = 12u;
const QUAYS: u32 = 4u;

// A square of the sun's view. Its middle is a point on the ground plane that
// height moves along the sun's rays.
struct Cascade {
    middle: vec2<f32>,
    radius: f32,        // half a side in metres, zero for none
    texel: f32,         // metres
};

// A ship that moves through the water. Matches `render/ships.rs`.
struct Wake {
    at: vec2<f32>,
    way: vec2<f32>,     // where the bow points
    half: vec2<f32>,    // of its length and its width, zero for none
    speed: f32,         // metres a second
    bend: f32,          // one over the radius of its way, which turns to the right
};

// The ground that the quay of a harbour covers. Matches `Footprint` in `harbour.rs`.
struct Quay {
    at: vec2<f32>,      // its middle
    way: vec2<f32>,     // straight out to sea
    half: vec2<f32>,    // along the shore and out to sea, zero for none
    spare: vec2<f32>,
};

struct Globals {
    view_proj: mat4x4<f32>,
    // From here to `spring` as `Look` in `sky.rs`: what the sky does now.
    sun: vec4<f32>,     // xyz toward the sun, or the moon at night, w intensity
    sky: vec4<f32>,     // light from above, w metres per pixel per metre from the eye
    ground: vec4<f32>,  // light from below, w seconds for wind and water, which never pause
    tone: vec4<f32>,    // colour of the sun, w how far clouds have closed to one sheet
    zenith: vec4<f32>,  // w how clear the stars are
    horizon: vec4<f32>, // away from the sun, w fog per metre near the ground
    glow: vec4<f32>,    // the horizon toward the sun, w how much of it glows
    disc: vec4<f32>,    // xyz toward the sun itself, also below the horizon, w how clear it is
    moon: vec4<f32>,    // the same for the moon
    puffs: vec4<f32>,   // clouds in the sun, w how much of the sky they cover
    shade: vec4<f32>,   // clouds in their own shade, w how far one sees, one on a clear day
    fall: vec4<f32>,    // how wet and how white the ground is, then falling rain and snow
    lamps: vec4<f32>,   // street lamps, the share of homes and of offices with light, video walls
    season: vec4<f32>,  // wind, how far leaves have turned, how far grass has faded, lightning
    spring: vec4<f32>,  // how far trees are in blossom
    focus: vec4<f32>,   // xyz camera focus, w half height
    eye: vec4<f32>,     // xyz eye, w haze distance
    right: vec4<f32>,   // xyz right * tan, w clip-space x of the focus
    up: vec4<f32>,      // xyz up * tan, w view distance
    forward: vec4<f32>, // xyz forward, w seconds for people, traffic and video walls
    cascades: array<Cascade, CASCADES>,
    // Squares of the map of lamplight, as `render/lamps.rs` lays them.
    pools: array<Cascade, POOLS>,
    last_view_proj: mat4x4<f32>,
    // How much of the new frame counts, and how far exposure moves toward what
    // it wants. One forgets the last frame. Then the metres per pixel at which long
    // grass has sunk into the ground.
    memory: vec4<f32>,
    // Whether borders are known, whether the ground shows whose it is, whether it
    // shows what it holds, and how clear the lines of height are. Beyond one they
    // come with the colours of a map by height.
    chart: vec4<f32>,
    // The colour of what it holds, and of each country.
    wealth: vec4<f32>,
    countries: array<vec4<f32>, 4>,
    // Squares of the town as `render/relief.rs` sees it from above, and the lowest
    // places of the two grids of light in its air, w how much they count.
    relief: array<Cascade, 2>,
    air: array<vec4<f32>, 2>,
    // The nearest first.
    wakes: array<Wake, WAKES>,
    // Those of the harbours in view, and then none.
    quays: array<Quay, QUAYS>,
};
@group(0) @binding(0) var<uniform> g: Globals;

// The distance ahead of the eye at which depth is one.
const NEAR: f32 = 0.5;

// One triangle that covers the screen.
fn covering(i: u32) -> vec2<f32> {
    return vec2(f32((i << 1u) & 2u), f32(i & 2u)) * 2. - 1.;
}
