// The mean of squares of texels, for the smaller copies of a pair of pictures.
@group(0) @binding(0) var first: texture_2d<f32>;
@group(0) @binding(1) var second: texture_2d<f32>;
override BY: u32 = 2u;

@vertex
fn vs_all(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return vec4(vec2(f32((i << 1u) & 2u), f32(i & 2u))*2. - 1., 0., 1.);
}

struct Pair {
    @location(0) first: vec4<f32>,
    @location(1) second: vec4<f32>,
};

fn mean(clip: vec4<f32>) -> Pair {
    let corner = vec2<u32>(clip.xy)*BY;
    var out = Pair(vec4(0.), vec4(0.));
    for (var y = 0u; y < BY; y++) {
        for (var x = 0u; x < BY; x++) {
            out.first += textureLoad(first, corner + vec2(x, y), 0);
            out.second += textureLoad(second, corner + vec2(x, y), 0);
        }
    }
    let share = 1./f32(BY*BY);
    return Pair(out.first*share, out.second*share);
}

@fragment
fn fs_shrink(@builtin(position) clip: vec4<f32>) -> Pair { return mean(clip); }

// The same for a sheet of plants, `afar.rs` tells of what. What lies behind its
// surroundings sees less of the sky, which draws every gap in a crown.
override SIDES: f32 = 8.;
override RISES: f32 = 4.;

@fragment
fn fs_first(@builtin(position) clip: vec4<f32>) -> Pair {
    var out = mean(clip);
    if out.first.a < 0.02 { return out; }
    let size = vec2<f32>(textureDimensions(first));
    let part = size/vec2(SIDES, RISES);
    let at = clip.xy*f32(BY);
    let corner = floor(at/part)*part;
    let near = (out.second.b - 0.5)/out.first.a;
    var shut = 0.;
    for (var k = 0u; k < 24u; k++) {
        let r = part.y*(0.012 + 0.085*sqrt(f32(k)/24.));
        let a = f32(k)*2.39996;
        let place = at + r*vec2(cos(a), sin(a));
        if any(place < corner) || any(place >= corner + part) { continue; }
        let t = vec2<u32>(place);
        if textureLoad(first, t, 0).a < 0.5 { continue; }
        let above = textureLoad(second, t, 0).b - 0.5 - near;
        shut += clamp((above - 0.012)*11., 0., 1.);
    }
    out.second.a *= 1. - 0.78*min(shut/24.*1.25, 1.);
    return out;
}
