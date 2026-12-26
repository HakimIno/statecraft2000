// What the last frame knew keeps this one still: edges and rails finer than a
// pixel come and go between frames, and a mean over several frames does not.
// Nothing here changes a picture that stands still.
@group(1) @binding(0) var light: texture_2d<f32>;
@group(1) @binding(1) var past: texture_2d<f32>;
@group(1) @binding(2) var metres: texture_2d<f32>;
@group(1) @binding(3) var smooth_: sampler;
// The glow and the exposure of the last frame, for `fs_expose`.
@group(1) @binding(4) var glow: texture_2d<f32>;
@group(1) @binding(5) var exposed: texture_2d<f32>;

// The least and the greatest share of the new frame. The past only has to last for
// as long as an edge takes to cross a pixel, so between the two the share is as many
// pixels as the view moves in a frame. A past that is kept for longer is read between
// its pixels too often, and loses all that is finer than four of them.
const SLOW: f32 = 0.10;
const FAST: f32 = 0.40;
// Pixels from one frame to the next at which it rushes.
const RUSH: f32 = 24.;
// Metres from which on nothing was drawn but the sky, and the sea below it.
const NOTHING: f32 = 1e5;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return vec4(covering(i), 0., 1.);
}

fn brightest(c: vec3<f32>) -> f32 { return max(c.r, max(c.g, c.b)); }
// One lamp must not outweigh all else in a mean.
fn pressed(c: vec3<f32>) -> vec3<f32> { return c/(1. + brightest(c)); }
fn released(c: vec3<f32>) -> vec3<f32> { return c/max(1. - brightest(c), 0.01); }

fn ahead(px: vec2<i32>) -> f32 {
    return textureLoad(metres, clamp(px, vec2(0), vec2<i32>(textureDimensions(metres)) - 1), 0).r;
}

// The past between its pixels with a filter that keeps it sharp, from five reads
// (Jimenez 2016). A `keen` of 0.5 is Catmull-Rom. More makes up for what a view that
// moves loses in each frame, and would draw rims in one that creeps.
fn remembered(at: vec2<f32>, size: vec2<f32>, keen: f32) -> vec3<f32> {
    let middle = floor(at - 0.5) + 0.5;
    let f = at - middle;
    let w0 = -keen*f*(1. - f)*(1. - f);
    let w1 = 1. + f*f*((2. - keen)*f - (3. - keen));
    let w3 = -keen*f*f*(1. - f);
    let w2 = 1. - w0 - w1 - w3;
    let w12 = w1 + w2;
    let a = (middle - 1.)/size;
    let b = (middle + w2/w12)/size;
    let c = (middle + 2.)/size;
    var total = vec4(textureSampleLevel(past, smooth_, b, 0.).rgb, 1.)*w12.x*w12.y;
    total += vec4(textureSampleLevel(past, smooth_, vec2(b.x, a.y), 0.).rgb, 1.)*w12.x*w0.y;
    total += vec4(textureSampleLevel(past, smooth_, vec2(a.x, b.y), 0.).rgb, 1.)*w0.x*w12.y;
    total += vec4(textureSampleLevel(past, smooth_, vec2(c.x, b.y), 0.).rgb, 1.)*w3.x*w12.y;
    total += vec4(textureSampleLevel(past, smooth_, vec2(b.x, c.y), 0.).rgb, 1.)*w12.x*w3.y;
    return max(total.rgb/total.w, vec3(0.));
}

// Alpha above one marks what moves by itself: 1.25 for traffic and people, 1.17 for
// water, 1.1 for video.
fn moving(alpha: f32) -> f32 { return clamp((alpha - 1.)*4., 0., 1.); }

// Alpha of the past: how much moved by itself in thirds, before the point, and
// behind it how far off it was, in sixteenths of the way from 0.5 m to 32 km.
fn noted(busy: f32, metres_: f32) -> f32 {
    return round(busy*3.) + clamp((log2(metres_) + 1.)/16., 0., 1.)*0.95;
}
fn noted_busy(a: f32) -> f32 { return floor(a)/3.; }
// The nearest of four neighbours.
fn noted_metres(a: vec4<f32>) -> f32 {
    let f = fract(a);
    return exp2(min(min(f.x, f.y), min(f.z, f.w))/0.95*16. - 1.);
}

@fragment
fn fs_steady(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let px = vec2<i32>(at.xy);
    let now = textureLoad(light, px, 0);
    let last = vec2<i32>(textureDimensions(light)) - 1;
    let size = vec2<f32>(textureDimensions(light));

    // An edge moves with what stands in front.
    var spot = px;
    var near = ahead(px);
    for (var k = 0; k < 4; k++) {
        let q = px + vec2((k & 1)*2 - 1, (k & 2) - 1);
        let w = ahead(q);
        if w < near { near = w; spot = q; }
    }
    let ndc = (vec2<f32>(spot) + 0.5)/size*vec2(2.,-2.) + vec2(-1.,1.);
    let ray = g.forward.xyz + (ndc.x - g.right.w)*g.right.xyz + ndc.y*g.up.xyz;
    // The sea outside the map has no depth. It lies at height zero.
    if near > NOTHING && ray.y < 0. { near = min(-g.eye.y/ray.y, near); }
    let world = g.eye.xyz + near*ray;
    let own_way = moving(now.a);
    let first = vec4(now.rgb, noted(own_way, near));
    if g.memory.x >= 1. { return first; }
    let was = g.last_view_proj*vec4(world, 1.);
    let motion = (was.xy/was.w - ndc)*vec2(0.5,-0.5)*size;
    let from_ = at.xy + motion;
    if was.w <= 0. || any(from_ < vec2(0.5)) || any(from_ > size - 0.5) { return first; }

    // The colours around it now say what may have been here before.
    let own = pressed(now.rgb);
    var low = own;
    var high = own;
    var sum = vec3(0.);
    var squares = vec3(0.);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let c = pressed(textureLoad(light, clamp(px + vec2(x, y), vec2(0), last), 0).rgb);
            low = min(low, c);
            high = max(high, c);
            sum += c;
            squares += c*c;
        }
    }
    let speed = length(motion);
    let still = speed < 0.01;
    let fresh = clamp(speed, SLOW, FAST);
    let at_past = clamp(vec2<i32>(from_), vec2(0), last);
    let before = textureLoad(past, at_past, 0);
    let busy = max(noted_busy(before.a), own_way);
    var old = pressed(select(remembered(from_, size, mix(0.5, 0.8, (fresh - SLOW)/(FAST - SLOW))), before.rgb, still));
    // What stands keeps a rail that no sample of this frame has hit. What moves
    // keeps close to its surroundings, or it would drag a shadow behind it.
    let mean = sum/9.;
    let spread = sqrt(max(squares/9. - mean*mean, vec3(0.)));
    let slack = (high - low)*0.35*(1. - clamp(speed/RUSH, 0., 1.));
    old = clamp(old, mix(low - slack, max(low, mean - spread), busy),
                     mix(high + slack, min(high, mean + spread), busy));
    // Something nearer stood before this place and has moved on. Its colour would
    // stay behind as a trail. In a slow view it may be a rail that no sample hit.
    let stood = noted_metres(textureGather(3, past, smooth_, from_/size));
    let its = g.last_view_proj*vec4(g.eye.xyz + stood*ray, 1.);
    let its_speed = length((its.xy/its.w - ndc)*0.5*size);
    let uncovered = smoothstep(0.05, 0.10, 1. - stood/was.w)*smoothstep(1., 4., its_speed);
    let share = mix(max(fresh, busy*0.6), 1., uncovered);
    return vec4(released(clamp(mix(old, own, share), vec3(0.), vec3(0.985))), first.a);
}

// The brightness that a view should have on average, and how far exposure may
// move to reach it. A shaded street opens up, and a sunny square stays sunny.
const MIDDLE: f32 = 0.19;

// The exposure follows the view slowly, as an eye does. Otherwise every bus and
// every new scene on a video wall would make the whole picture pulse.
@fragment
fn fs_expose() -> @location(0) f32 {
    // The centre of the view counts most.
    var total = 0.;
    var weights = 0.;
    for (var y = 0; y < 8; y++) {
        for (var x = 0; x < 12; x++) {
            let uv = (vec2(f32(x), f32(y)) + 0.5)/vec2(12., 8.);
            let c = textureSampleLevel(glow, smooth_, uv, 0.).rgb;
            let w = 1.2 - length(uv - 0.5);
            total += log2(max(dot(c, vec3(0.2126,0.7152,0.0722)), 0.004))*w;
            weights += w;
        }
    }
    let wanted = clamp(pow(MIDDLE/exp2(total/weights), 0.62), 0.80, 1.9);
    if g.memory.y >= 1. { return wanted; }
    return mix(textureLoad(exposed, vec2(0), 0).r, wanted, g.memory.y);
}
