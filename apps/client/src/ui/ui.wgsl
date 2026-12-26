// Every interface mark is one instanced quad: signed distances for shapes,
// atlas coverage for text and pictograms, the blurred scene for panels and
// pictures of buildings. Coordinates are physical pixels. Colours are sRGB
// and blend in sRGB, on a view without automatic conversion.

struct Screen { size: vec2f, pad: vec2f }
@group(0) @binding(0) var<uniform> screen: Screen;
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var backdrop: texture_2d<f32>;
@group(0) @binding(3) var smooth_sampler: sampler;
@group(0) @binding(4) var portraits: texture_2d_array<f32>;
@group(0) @binding(5) var icons: texture_2d_array<f32>;
@group(0) @binding(6) var icon_sampler: sampler;

struct Shape {
    @location(0) rect: vec4f,
    @location(1) clip: vec4f,
    @location(2) a: vec4f,
    @location(3) b: vec4f,
    // Two fills, nothing and the kind.
    @location(4) paint: vec4u,
}

struct Varying {
    @builtin(position) position: vec4f,
    @location(0) @interpolate(flat) rect: vec4f,
    @location(1) @interpolate(flat) clip: vec4f,
    @location(2) @interpolate(flat) a: vec4f,
    @location(3) @interpolate(flat) b: vec4f,
    @location(4) @interpolate(flat) paint: vec4u,
}

const BOX = 0u;
const SPRITE = 1u;
const PANEL = 2u;
const PICTURE = 3u;
const RIBBON = 4u;
const CURVE = 5u;
const TRIANGLE = 6u;
const ICON = 7u;
const LUMA = vec3f(0.2126, 0.7152, 0.0722);

@vertex
fn vs(@builtin(vertex_index) i: u32, s: Shape) -> Varying {
    let corner = vec2f(f32(i & 1u), f32(i >> 1u));
    let kind = s.paint.w;
    // Room for antialiasing and soft shadows.
    var pad = 1.0;
    if kind == SPRITE || kind == PICTURE || kind == ICON { pad = 0.0; }
    if kind == BOX { pad += s.a.z; }
    let p = mix(s.rect.xy - pad, s.rect.zw + pad, corner);
    var out: Varying;
    out.position = vec4f(p / screen.size * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0);
    out.rect = s.rect;
    out.clip = s.clip;
    out.a = s.a;
    out.b = s.b;
    out.paint = s.paint;
    return out;
}

fn unpack(c: u32) -> vec4f {
    return unpack4x8unorm(c).wzyx;
}

// A step of noise finer than one colour level, so dark gradients never band.
fn grain(p: vec2f) -> f32 {
    return (fract(52.9829189 * fract(dot(p, vec2f(0.06711056, 0.00583715)))) - 0.5) / 255.0;
}

fn cross2(a: vec2f, b: vec2f) -> f32 {
    return a.x * b.y - a.y * b.x;
}

// Distance to a quadratic curve through 24 chords. Flow arrows bend gently.
fn curve_distance(p: vec2f, a: vec2f, b: vec2f, c: vec2f) -> f32 {
    var best = 1e9;
    var start = a;
    for (var i = 1; i <= 24; i++) {
        let t = f32(i) / 24.0;
        let to = mix(mix(a, b, t), mix(b, c, t), t);
        let d = to - start;
        let k = clamp(dot(p - start, d) / max(dot(d, d), 1e-6), 0.0, 1.0);
        best = min(best, distance(p, start + d * k));
        start = to;
    }
    return best;
}

fn segment_side(p: vec2f, a: vec2f, b: vec2f) -> f32 {
    return cross2(normalize(b - a), p - a);
}

// Distance to a rectangle with round corners around the origin.
fn rounded(q: vec2f, half: vec2f, radius: f32) -> f32 {
    let r = clamp(radius, 0.0, min(half.x, half.y));
    let d = abs(q) - half + r;
    return length(max(d, vec2f(0.0))) + min(max(d.x, d.y), 0.0) - r;
}

// Coverage by a signed distance, over `soft` pixels each way.
fn shaded(d: f32, fill: vec4f, soft: f32) -> vec4f {
    let blur = max(soft, 0.5);
    let alpha = fill.a * (1.0 - smoothstep(-blur, blur, d));
    return vec4f(fill.rgb * alpha, alpha);
}

fn encoded(c: vec3f) -> vec3f {
    let low = c * 12.92;
    let high = 1.055 * pow(max(c, vec3f(1e-6)), vec3f(1.0 / 2.4)) - 0.055;
    return select(high, low, c <= vec3f(0.0031308));
}

@fragment
fn fs(in: Varying) -> @location(0) vec4f {
    let p = in.position.xy;
    if any(p < in.clip.xy) || any(p > in.clip.zw) { discard; }
    let kind = in.paint.w & 255u;
    let first = unpack(in.paint.x);
    let second = unpack(in.paint.y);
    let middle = (in.rect.xy + in.rect.zw) * 0.5;
    let half = (in.rect.zw - in.rect.xy) * 0.5;
    let q = p - middle;
    let down = clamp((p.y - in.rect.y) / max(half.y * 2.0, 1.0), 0.0, 1.0);
    var fill = mix(first, second, down);
    if in.paint.x != in.paint.y { fill = vec4f(fill.rgb + grain(p), fill.a); }
    switch kind {
        case BOX: {
            return shaded(rounded(q, half, in.a.x), fill, in.a.z);
        }
        case SPRITE: {
            let texel = vec2i(floor(p - in.rect.xy) + in.b.xy);
            let t = clamp((p.y - in.a.x) / max(in.a.y - in.a.x, 1.0), 0.0, 1.0);
            let color = mix(first, second, t);
            // Pale strokes on ink need a little weight in sRGB blending.
            let coverage = pow(textureLoad(atlas, texel, 0).r, 0.85);
            let alpha = color.a * coverage;
            return vec4f(color.rgb * alpha, alpha);
        }
        case PANEL: {
            // The scene behind, blurred, under a black tint that keeps text
            // readable on any ground. Paler than it is, so grass does not
            // turn the black green. `a.z` lets it come in from the top.
            let c = textureSampleLevel(backdrop, smooth_sampler, p / screen.size, 0.0).rgb;
            let pale = mix(vec3f(dot(c, LUMA)), c, 0.7);
            let ground = mix(pale, fill.rgb, fill.a) + grain(p);
            let seen = in.a.y * mix(1.0, down, in.a.z);
            return shaded(rounded(q, half, in.a.x), vec4f(ground, seen), 0.0);
        }
        case PICTURE: {
            // Sixteen reads average what a pixel covers, since pictures are
            // larger than they show. Their light is linear and premultiplied.
            let size = in.rect.zw - in.rect.xy;
            var sum = vec4f(0.0);
            for (var i = 0; i < 16; i++) {
                let step = (vec2f(f32(i & 3), f32(i >> 2u)) - 1.5) * 0.25;
                let uv = (p + step - in.rect.xy) / size;
                sum += textureSampleLevel(portraits, smooth_sampler, uv, i32(in.a.x), 0.0);
            }
            sum /= 16.0;
            // A longer exposure than the map's, to stand out on a dark panel.
            let c = encoded(min(sum.rgb / max(sum.a, 1e-4) * 1.7, vec3f(1.0)));
            let grey = vec3f(dot(c, LUMA)) * 0.8;
            let alpha = sum.a * first.a;
            return vec4f(mix(c, grey, in.a.y) * alpha, alpha);
        }
        case RIBBON: {
            // The outer end is cut to two points: the left one, or the right.
            let depth = in.a.x * (1.0 - abs(q.y) / half.y);
            let end = half.x + q.x * in.a.y;
            let cut = (depth - end) / length(vec2f(1.0, in.a.x / half.y));
            return shaded(max(rounded(q, half, 0.0), cut), fill, 0.0);
        }
        case CURVE: {
            let d = curve_distance(p, in.a.xy, in.a.zw, in.b.xy) - in.b.z * 0.5;
            return shaded(d, first, 0.0);
        }
        case TRIANGLE: {
            let a = in.a.xy;
            let b = in.a.zw;
            let c = in.b.xy;
            let turn = sign(cross2(b - a, c - a));
            let inside = min(segment_side(p, a, b) * turn,
                min(segment_side(p, b, c) * turn, segment_side(p, c, a) * turn));
            return shaded(-inside, first, 0.0);
        }
        case ICON: {
            // Premultiplied sRGB icon layers with analytical trilinear mip
            // selection and 4-tap supersampling for crisp edges at any size.
            let size = max(in.rect.zw - in.rect.xy, vec2f(1.0));
            let uv = (p - in.rect.xy) / size;
            let lod = max(log2(128.0 / max(size.x, size.y)) - 0.5, 0.0);
            let d = vec2f(0.25) / size;
            let layer = i32(in.a.x);
            var c = textureSampleLevel(icons, icon_sampler, uv + vec2f(-d.x, -d.y), layer, lod);
            c += textureSampleLevel(icons, icon_sampler, uv + vec2f(d.x, -d.y), layer, lod);
            c += textureSampleLevel(icons, icon_sampler, uv + vec2f(-d.x, d.y), layer, lod);
            c += textureSampleLevel(icons, icon_sampler, uv + vec2f(d.x, d.y), layer, lod);
            c *= 0.25;
            let grey = vec3f(dot(c.rgb, LUMA));
            let rgb = mix(c.rgb, grey, in.a.y);
            return vec4f(rgb, c.a) * first.a;
        }
        default: { return vec4f(0.0); }
    }
}
