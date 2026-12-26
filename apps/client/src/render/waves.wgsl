// Waves of the wind, worked out anew for each frame. A sea is thousands of waves of
// every length and direction, each at the speed that its length has on deep water. A
// Fourier transform adds them up on squares that repeat (Tessendorf 2001), a layer
// for each range of lengths. `water.wgsl` lays the layers over each other.
//
// A texel holds how the surface leans along x and z, the mean square of that, and how
// far the crests crowd together. In the smaller pictures the mean square goes on to
// count the waves that have melted into one, so that they still roughen the light.
const SIDE: u32 = 256u;
// Metres that each square covers. Matches `SPANS` in `waves.rs`.
const SPANS = array<f32, 3>(410., 61., 9.);

@group(0) @binding(0) var<uniform> now: vec4<f32>; // x seconds
// Each wave at the start, and the one that runs the other way, mirrored.
@group(0) @binding(1) var<storage, read> begun: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read_write> summed: array<vec4<f32>>;
@group(0) @binding(3) var smaller: texture_storage_2d_array<rgba16float, write>;
@group(0) @binding(4) var larger: texture_2d_array<f32>;

// Two halves that take turns in being read and written.
var<workgroup> room: array<vec4<f32>, 512>;

// Two complex numbers, both turned by an angle.
fn turned(v: vec4<f32>, by: f32) -> vec4<f32> {
    let c = cos(by);
    let s = sin(by);
    return vec4(v.x*c - v.y*s, v.x*s + v.y*c, v.z*c - v.w*s, v.z*s + v.w*c);
}

// One of 64 parts of a step that joins four sums of `p` waves each (Stockham).
fn join_four(i: u32, p: u32, at: u32) {
    let k = i & (p - 1u);
    let by = 6.2831853*f32(k)/f32(4u*p);
    let a = room[at + i];
    let b = turned(room[at + i + 64u], by);
    let c = turned(room[at + i + 128u], 2.*by);
    let d = turned(room[at + i + 192u], 3.*by);
    let gap = b - d;
    let quarter = vec4(-gap.y, gap.x, -gap.w, gap.z);
    let to = 256u - at + ((i - k) << 2u) + k;
    room[to] = a + c + b + d;
    room[to + p] = a - c + quarter;
    room[to + 2u*p] = a + c - b - d;
    room[to + 3u*p] = a - c - quarter;
}

fn number(n: u32) -> f32 { return select(f32(n), f32(n) - f32(SIDE), n >= SIDE/2u); }

// The waves of one row, as they are now.
@compute @workgroup_size(64)
fn cs_rows(@builtin(local_invocation_index) i: u32, @builtin(workgroup_id) group: vec3<u32>) {
    let base = (group.y*SIDE + group.x)*SIDE;
    for (var j = 0u; j < 4u; j++) {
        let n = i + 64u*j;
        let k = 6.2831853/SPANS[group.y]*vec2(number(n), number(group.x));
        let long = length(k);
        let both = begun[base + n];
        let turn = sqrt(9.81*long)*now.x;
        let c = cos(turn);
        let s = sin(turn);
        let h = vec2(both.x*c + both.y*s, both.y*c - both.x*s)
            + vec2(both.z*c - both.w*s, both.z*s + both.w*c);
        // Both slopes in one complex number, then the height and the crowding.
        let lean = vec2(-k.y*h.x - k.x*h.y, k.x*h.x - k.y*h.y);
        room[n] = vec4(lean, h.x - long*h.y, h.y + long*h.x);
    }
    workgroupBarrier();
    join_four(i, 1u, 0u);
    workgroupBarrier();
    join_four(i, 4u, 256u);
    workgroupBarrier();
    join_four(i, 16u, 0u);
    workgroupBarrier();
    join_four(i, 64u, 256u);
    workgroupBarrier();
    for (var j = 0u; j < 4u; j++) { summed[base + i + 64u*j] = room[i + 64u*j]; }
}

@compute @workgroup_size(64)
fn cs_columns(@builtin(local_invocation_index) i: u32, @builtin(workgroup_id) group: vec3<u32>) {
    let base = group.y*SIDE*SIDE + group.x;
    for (var j = 0u; j < 4u; j++) { room[i + 64u*j] = summed[base + (i + 64u*j)*SIDE]; }
    workgroupBarrier();
    join_four(i, 1u, 0u);
    workgroupBarrier();
    join_four(i, 4u, 256u);
    workgroupBarrier();
    join_four(i, 16u, 0u);
    workgroupBarrier();
    join_four(i, 64u, 256u);
    workgroupBarrier();
    for (var j = 0u; j < 4u; j++) {
        let z = i + 64u*j;
        let v = room[z];
        textureStore(smaller, vec2(group.x, z), group.y, vec4(v.xy, dot(v.xy, v.xy), v.w));
    }
}

// Each picture half as large as the one before.
@compute @workgroup_size(8, 8)
fn cs_halve(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= textureDimensions(smaller)) { return; }
    let at = id.xy*2u;
    var sum = vec4(0.);
    for (var k = 0u; k < 4u; k++) {
        sum += textureLoad(larger, at + vec2(k & 1u, k >> 1u), id.z, 0);
    }
    textureStore(smaller, id.xy, id.z, sum*0.25);
}
