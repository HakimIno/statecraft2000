// From the light of the scene to the picture on the screen.
@group(0) @binding(0) var samples: texture_multisampled_2d<f32>;
@group(0) @binding(1) var source: texture_2d<f32>;
@group(0) @binding(2) var glow: texture_2d<f32>;
@group(0) @binding(3) var smooth_: sampler;

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

// One triangle that covers the target.
fn covering(i: u32) -> Out {
    let p = vec2(f32((i << 1u) & 2u), f32(i & 2u));
    return Out(vec4(p*2. - 1., 0., 1.), vec2(p.x, 1. - p.y));
}

@vertex
fn vs(@builtin(vertex_index) i: u32) -> Out { return covering(i); }

fn brightest(c: vec3<f32>) -> f32 { return max(c.r, max(c.g, c.b)); }

// Average the samples of a pixel by what they add to the picture. A plain mean
// would let one bright sample turn a smooth edge into a hard one.
@fragment
fn fs_resolve(i: Out) -> @location(0) vec4<f32> {
    let px = vec2<i32>(i.clip.xy);
    var total = vec4(0.);
    var weights = 0.;
    for (var s = 0; s < 4; s++) {
        let c = min(textureLoad(samples, px, s), vec4(60.));
        let w = 1./(1. + brightest(c.rgb));
        total += c*w;
        weights += w;
    }
    return total/weights;
}

fn at(uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(source, smooth_, uv, 0.).rgb;
}

// Half the size from thirteen reads (Jimenez 2014). Overlapping squares keep a
// small bright spot from flickering as it moves.
fn shrink(uv: vec2<f32>, first: bool) -> vec3<f32> {
    let t = 1./vec2<f32>(textureDimensions(source));
    let e = at(uv);
    let a = at(uv + t*vec2(-2.,-2.)); let b = at(uv + t*vec2(0.,-2.)); let c = at(uv + t*vec2(2.,-2.));
    let d = at(uv + t*vec2(-2.,0.)); let f = at(uv + t*vec2(2.,0.));
    let h = at(uv + t*vec2(-2.,2.)); let k = at(uv + t*vec2(0.,2.)); let l = at(uv + t*vec2(2.,2.));
    let m = at(uv + t*vec2(-1.,-1.)); let n = at(uv + t*vec2(1.,-1.));
    let o = at(uv + t*vec2(-1.,1.)); let p = at(uv + t*vec2(1.,1.));
    var squares = array(vec4((m+n+o+p)*0.25, 0.5), vec4((a+b+d+e)*0.25, 0.125),
                        vec4((b+c+e+f)*0.25, 0.125), vec4((d+e+h+k)*0.25, 0.125),
                        vec4((e+f+k+l)*0.25, 0.125));
    var total = vec4(0.);
    for (var i = 0; i < 5; i++) {
        let s = squares[i];
        total += vec4(s.rgb, 1.)*s.w*select(1., 1./(1. + brightest(s.rgb)), first);
    }
    return total.rgb/total.w;
}

@fragment
fn fs_first(i: Out) -> @location(0) vec4<f32> { return vec4(shrink(i.uv, true), 1.); }

@fragment
fn fs_shrink(i: Out) -> @location(0) vec4<f32> { return vec4(shrink(i.uv, false), 1.); }

@fragment
fn fs_grow(i: Out) -> @location(0) vec4<f32> {
    let t = 1./vec2<f32>(textureDimensions(source));
    var c = at(i.uv)*4.;
    c += (at(i.uv + t*vec2(-1.,0.)) + at(i.uv + t*vec2(1.,0.))
        + at(i.uv + t*vec2(0.,-1.)) + at(i.uv + t*vec2(0.,1.)))*2.;
    c += at(i.uv + t*vec2(-1.,-1.)) + at(i.uv + t*vec2(1.,-1.))
       + at(i.uv + t*vec2(-1.,1.)) + at(i.uv + t*vec2(1.,1.));
    return vec4(c/16., 1.);
}

// A short toe, a straight middle and a long shoulder (Uchimura 2017): colours
// stay as they were painted, and white walls in the sun keep their detail.
fn film(x: vec3<f32>) -> vec3<f32> {
    let start = 0.18;     // where the straight part begins
    let long = 0.36;      // how far it goes
    let bend = 1.30;      // how dark the toe is
    let end = start + (1. - start)*long;
    let toe = start*pow(max(x, vec3(0.))/start, vec3(bend));
    let shoulder = 1. - (1. - end)*exp(-(x - end)/(1. - end));
    let low = 1. - smoothstep(vec3(0.), vec3(start), x);
    let high = step(vec3(end), x);
    return toe*low + x*(1. - low - high) + shoulder*high;
}

fn picture(light: vec3<f32>) -> vec3<f32> {
    let c = max(mix(vec3(dot(light, vec3(0.2126,0.7152,0.0722))), light, 1.10), vec3(0.));
    // Very bright colours turn white, as they do on film.
    let b = brightest(c);
    return film(mix(c, vec3(b), 0.55*smoothstep(1.2, 7., b)));
}

fn hash(p: vec2<f32>) -> f32 {
    var q = fract(p.xyx * vec3(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

struct Finish {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) exposure: f32,
};

// The brightness that a view should have on average, and how far exposure may
// move to reach it. A shaded street opens up, and a sunny square stays sunny.
const MIDDLE: f32 = 0.27;

@vertex
fn vs_finish(@builtin(vertex_index) i: u32) -> Finish {
    let corner = covering(i);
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
    let mean = exp2(total/weights);
    return Finish(corner.clip, corner.uv, clamp(pow(MIDDLE/mean, 0.62), 0.86, 1.9));
}

const GLOW: f32 = 0.045;
const CRISP: f32 = 0.34;

@fragment
fn fs_finish(i: Finish) -> @location(0) vec4<f32> {
    let px = vec2<i32>(i.clip.xy);
    let last = vec2<i32>(textureDimensions(source)) - 1;
    let halo = textureSampleLevel(glow, smooth_, i.uv, 0.).rgb*i.exposure;
    let c = picture(mix(textureLoad(source, px, 0).rgb*i.exposure, halo, GLOW));
    // Sharpen by the four neighbours, never past the range that they span.
    var low = c;
    var high = c;
    var around = vec3(0.);
    for (var k = 0; k < 4; k++) {
        let way = select(vec2(0, (k & 1)*2 - 1), vec2((k & 1)*2 - 1, 0), k < 2);
        let n = picture(mix(textureLoad(source, clamp(px + way, vec2(0), last), 0).rgb*i.exposure, halo, GLOW));
        low = min(low, n);
        high = max(high, n);
        around += n*0.25;
    }
    let crisp = clamp(c + (c - around)*CRISP, max(low*0.96, vec3(0.)), high*1.04);
    // Dither away banding in the smooth gradients.
    return vec4(crisp + (hash(i.clip.xy) - 0.5)/300., 1.);
}

// A picture for the interface: what nothing covers stays transparent.
@fragment
fn fs_cutout(i: Out) -> @location(0) vec4<f32> {
    let c = textureLoad(source, vec2<i32>(i.clip.xy), 0);
    return vec4(picture(c.rgb/max(c.a, 1e-3))*c.a, c.a);
}
