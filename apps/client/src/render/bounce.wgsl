// Fills what `relief.wgsl` and `light.wgsl` read. First the smaller pictures of the
// heights and the height from which on each place lies in the sun. Then the light in
// the air of the town: from places on a grid, rays go out all ways over the heights
// and bring back what they meet.

// ---- Heights ----
@group(2) @binding(0) var finer: texture_2d<u32>;
@group(2) @binding(1) var coarser: texture_storage_2d<r32uint, write>;

@compute @workgroup_size(8, 8)
fn cs_shrink(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= textureDimensions(coarser)) { return; }
    let at = vec2<i32>(id.xy)*2;
    var high = -1e4;
    for (var k = 0; k < 4; k++) {
        high = max(high, bitcast<f32>(textureLoad(finer, at + vec2(k & 1, k >> 1u), 0).r));
    }
    textureStore(coarser, id.xy, vec4(bitcast<u32>(high)));
}

override SQUARE: u32 = 0u;
@group(2) @binding(2) var heights_only: texture_2d_array<u32>;

// Look toward the sun: whatever stands there keeps it from a place up to where the
// line from its top comes down.
@compute @workgroup_size(8, 8)
fn cs_shade(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= textureDimensions(coarser)) { return; }
    let from_ = (vec2<f32>(id.xy) + 0.5)*2.;
    let texel = g.relief[SQUARE].texel;
    let flat = max(length(g.sun.xz), 1e-4);
    let way = g.sun.xz/flat;
    let rise = max(g.sun.y, 0.02)/flat;
    var high = -1e4;
    var far = 2.2;
    for (var k = 0; k < 56; k++) {
        let p = from_ + way*far;
        if any(p < vec2(0.)) || any(p >= vec2(RELIEF_SIDE)) { break; }
        // Steps grow, and so do the places that each looks at.
        let mip = u32(clamp(log2(far*0.05), 0., 3.));
        let h = bitcast<f32>(textureLoad(heights_only, vec2<i32>(p) >> vec2(mip), SQUARE, i32(mip)).r);
        high = max(high, h - far*texel*rise);
        far += max(1., far*0.075);
    }
    textureStore(coarser, id.xy, vec4(bitcast<u32>(high)));
}

// ---- Light in the air ----
struct Task {
    level: u32,
    turn: u32,
    turns: u32,
    all: u32,
    held: vec4<f32>, // the lowest place of the grid when it was filled last
};
@group(2) @binding(3) var<uniform> task: Task;
@group(2) @binding(4) var air_: texture_storage_3d<rgba16float, write>;

const RAYS: i32 = 48;

// Those places whose turn it is. Neighbours take turns far apart, so nobody sees a
// front move over the town.
@compute @workgroup_size(64)
fn cs_turn(@builtin(global_invocation_id) id: vec3<u32>) {
    let side = u32(AIR_SIDE);
    let count = side*side*u32(AIR_LAYERS);
    let own = id.x*task.turns + task.turn;
    if own >= count { return; }
    // It shares no factor with their number, so each place comes up once.
    let k = (own*7919u) % count;
    look_out(vec3(k % side, (k/side) % side, k/(side*side)));
}

// The grid wraps around, so that a place keeps its light while the view moves.
fn cell_of(id: vec3<u32>) -> vec3<i32> {
    let side = i32(AIR_SIDE);
    let low = vec3<i32>(g.air[task.level].xyz);
    let past = ((vec2<i32>(id.xy) - low.xz) % side + side) % side;
    return vec3(low.x + past.x, low.y + i32(id.z), low.z + past.y);
}

// All places, or those that the grid did not reach before it moved.
@compute @workgroup_size(4, 4, 4)
fn cs_fresh(@builtin(global_invocation_id) id: vec3<u32>) {
    let gap = cell_of(id).xz - vec2<i32>(task.held.xz);
    let side = i32(AIR_SIDE);
    if task.all != 0u || any(gap < vec2(0)) || any(gap >= vec2(side)) { look_out(id); }
}

fn look_out(id: vec3<u32>) {
    let at = vec2<i32>(id.xy);
    let cell = cell_of(id);
    let step_ = AIR_STEPS[task.level];
    let p = (vec3<f32>(cell) + 0.5)*step_.xyx;
    let blocks = i32(AIR_LAYERS)*4*i32(task.level) + i32(id.z);
    let h = stands(vec2<i32>(in_relief(p.xz, task.level)), task.level, 0);
    var sum = array<vec3<f32>, 4>();
    // Within a building there is nothing to see, and nobody asks.
    let open = p.y > h + 0.2;
    if open {
        for (var k = 0; k < RAYS; k++) {
            let y = 1. - (2.*f32(k) + 1.)/f32(RAYS);
            let a = f32(k)*2.3999632;
            let r = sqrt(max(1. - y*y, 0.));
            let dir = vec3(r*cos(a), y, r*sin(a));
            let hit = trace(p, dir, task.level, 40, 0.);
            var c = hemisphere(dir);
            if hit.far >= 0. { c = min(sent_out(hit, 40.), vec3(6.)); }
            sum[0] += c;
            sum[1] += c*dir.x;
            sum[2] += c*dir.y;
            sum[3] += c*dir.z;
        }
    }
    for (var k = 0; k < 4; k++) {
        let c = sum[k]*select(3., 1., k == 0)/f32(RAYS);
        textureStore(air_, vec3(at, blocks + k*i32(AIR_LAYERS)), vec4(c, select(0., 1., open)));
    }
}
