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
@group(0) @binding(7) var menu_bg: texture_2d<f32>;

struct Shape {
    @location(0) rect: vec4f,
    @location(1) clip: vec4f,
    @location(2) a: vec4f,
    @location(3) b: vec4f,
    // Two fills, optional border colour and the kind.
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
const CURVE = 4u;
const TRIANGLE = 5u;
const ICON = 6u;
const BACKDROP = 7u;
const LUMA = vec3f(0.2126, 0.7152, 0.0722);
const ICE = vec3f(0.86, 0.90, 0.97);

@vertex
fn vs(@builtin(vertex_index) i: u32, s: Shape) -> Varying {
    let corner = vec2f(f32(i & 1u), f32(i >> 1u));
    let kind = s.paint.w;
    // Room for antialiasing and soft shadows.
    var pad = 1.0;
    if kind == SPRITE || kind == PICTURE || kind == ICON || kind == BACKDROP { pad = 0.0; }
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

fn hash21(p: vec2f) -> f32 {
    let q = fract(p * vec2f(123.34, 456.21));
    let r = q + dot(q, q + 45.32);
    return fract(r.x * r.y);
}

fn vnoise(p: vec2f) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash21(i), hash21(i + vec2f(1.0, 0.0)), u.x),
        mix(hash21(i + vec2f(0.0, 1.0)), hash21(i + vec2f(1.0, 1.0)), u.x),
        u.y
    );
}

// Fine intersecting crystalline scratches and micro-frost along lit obsidian
// glass corners, keeping the interior clean and dark for text.
fn frost_etch(p: vec2f) -> f32 {
    let a1 = vec2f(p.x * 0.30 + p.y * 0.95, -p.x * 0.95 + p.y * 0.30);
    let n1 = vnoise(a1 * vec2f(0.34, 0.022));
    let s1 = pow(clamp(1.0 - abs(n1 * 2.0 - 1.0), 0.0, 1.0), 7.5);
    let m1 = smoothstep(0.28, 0.84, vnoise(a1 * vec2f(0.045, 0.055) + 17.3));

    let a2 = vec2f(p.x * 0.83 - p.y * 0.56, p.x * 0.56 + p.y * 0.83);
    let n2 = vnoise(a2 * vec2f(0.40, 0.028) + 41.7);
    let s2 = pow(clamp(1.0 - abs(n2 * 2.0 - 1.0), 0.0, 1.0), 8.5);
    let m2 = smoothstep(0.32, 0.88, vnoise(a2 * vec2f(0.05, 0.04) + 93.1));

    let a3 = vec2f(p.x * 0.91 + p.y * 0.41, -p.x * 0.41 + p.y * 0.91);
    let n3 = vnoise(a3 * vec2f(0.52, 0.044) + 128.4);
    let s3 = pow(clamp(1.0 - abs(n3 * 2.0 - 1.0), 0.0, 1.0), 9.0) * 0.65;

    let speck = pow(hash21(floor(p * 0.72)), 8.5) * 0.75 + vnoise(p * 0.14) * 0.28;
    return clamp(s1 * m1 * 0.95 + s2 * m2 * 0.80 + s3 + speck * 0.45, 0.0, 1.0);
}

// Etched obsidian finish: soft feathered top-right and bottom-left frost
// sheen with micro-scratched crystal texture near the corners. No hard border.
fn obsidian_finish(
    base: vec3f,
    local: vec2f,
    q: vec2f,
    half: vec2f,
    d: f32,
    scale: f32,
    frost_strength: f32,
) -> vec3f {
    let s = max(scale, 0.8);
    let edge_px = max(-d, 0.0);
    let min_dim = min(half.x, half.y);
    let max_dim = max(half.x, half.y);
    let frost_reach = clamp(min_dim * 0.72, 16.0 * s, 68.0 * s);
    let corner_span = clamp(max_dim * 0.44, 46.0 * s, 185.0 * s);

    // Soft directional sheen anchored to top-right and bottom-left corners.
    let tr_vec = max(vec2f(half.x - q.x, half.y + q.y), vec2f(0.0));
    let bl_vec = max(vec2f(half.x + q.x, half.y - q.y), vec2f(0.0));
    let tr = exp(-length(tr_vec * vec2f(0.72, 1.12)) / corner_span);
    let bl = exp(-length(bl_vec * vec2f(0.78, 1.12)) / (corner_span * 0.84));
    let corner_light = clamp(tr * 1.0 + bl * 0.78, 0.0, 1.1);

    let edge_band = exp(-edge_px / (frost_reach * 0.44));
    let frost_zone = corner_light
        * (0.22 + 0.78 * edge_band)
        * smoothstep(frost_reach * 1.5, 0.0, edge_px)
        * frost_strength;

    var color = base;
    // Gentle volumetric top ambient lift so surfaces feel carved, never outlined.
    let u_y = q.y / max(half.y, 1.0);
    color += vec3f(0.016, 0.020, 0.030) * smoothstep(0.4, -1.0, u_y);

    if frost_zone > 0.002 {
        let etch = frost_etch(local / s);
        let mist = frost_zone * 0.13;
        let scratches = frost_zone * etch * 0.30;
        color = mix(color, ICE, clamp(mist + scratches, 0.0, 0.40));
    }
    return color;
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

// Keep the city in proportion even on a wide or tall display.
fn cover_uv(p: vec2f) -> vec2f {
    let size = max(screen.size, vec2f(1.0));
    let uv = p / size;
    let view_aspect = size.x / size.y;
    let image = vec2f(textureDimensions(menu_bg, 0));
    let img_aspect = image.x / image.y;
    if view_aspect > img_aspect {
        let scale = img_aspect / view_aspect;
        return vec2f(uv.x, (uv.y - 0.5) * scale + 0.5);
    } else {
        let scale = view_aspect / img_aspect;
        return vec2f((uv.x - 0.5) * scale + 0.5, uv.y);
    }
}

// Compensate for bilinear softening on large screens. Bound the adjustment
// so thin dark lines and bright roofs don't acquire a halo.
fn title_art(p: vec2f) -> vec3f {
    let uv = cover_uv(p);
    let size = vec2f(textureDimensions(menu_bg, 0));
    let center = textureSampleLevel(menu_bg, icon_sampler, uv, 0.0).rgb;
    let scale = max(screen.size.x / size.x, screen.size.y / size.y);
    if scale <= 1.0 { return center; }
    let dx = vec2f(1.0 / size.x, 0.0);
    let dy = vec2f(0.0, 1.0 / size.y);
    let neighbors = textureSampleLevel(menu_bg, icon_sampler, uv + dx, 0.0).rgb
        + textureSampleLevel(menu_bg, icon_sampler, uv - dx, 0.0).rgb
        + textureSampleLevel(menu_bg, icon_sampler, uv + dy, 0.0).rgb
        + textureSampleLevel(menu_bg, icon_sampler, uv - dy, 0.0).rgb;
    let detail = clamp(center - 0.25 * neighbors, vec3f(-0.12), vec3f(0.12));
    return center + detail * min(0.45, scale - 1.0);
}

// Creamy 5-tap frosted blur sampled from the mipmapped menu key art.
fn blurred_menu_bg(p: vec2f, lod: f32) -> vec3f {
    let uv = cover_uv(p);
    let r = vec2f(0.012, 0.021);
    var c = textureSampleLevel(menu_bg, icon_sampler, uv, lod).rgb * 0.36;
    c += textureSampleLevel(menu_bg, icon_sampler, uv + vec2f(-r.x, -r.y), lod).rgb * 0.16;
    c += textureSampleLevel(menu_bg, icon_sampler, uv + vec2f(r.x, -r.y), lod).rgb * 0.16;
    c += textureSampleLevel(menu_bg, icon_sampler, uv + vec2f(-r.x, r.y), lod).rgb * 0.16;
    c += textureSampleLevel(menu_bg, icon_sampler, uv + vec2f(r.x, r.y), lod).rgb * 0.16;
    return c;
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
            let d = rounded(q, half, in.a.x);
            if in.b.z > 0.5 && in.a.z == 0.0 {
                // Borderless frosted obsidian glass over the East Asian key art.
                let bg = blurred_menu_bg(p, 3.0);
                let pale = mix(vec3f(dot(bg, LUMA)), bg, 0.72);
                var color = mix(pale, fill.rgb, fill.a);
                if in.b.x > 0.0 {
                    color = obsidian_finish(
                        color,
                        p - in.rect.xy,
                        q,
                        half,
                        d,
                        in.a.w,
                        in.b.x,
                    );
                }
                return shaded(d, vec4f(color + grain(p), 1.0), 0.0);
            }
            if in.b.x > 0.0 && in.a.z == 0.0 {
                let color = obsidian_finish(
                    fill.rgb,
                    p - in.rect.xy,
                    q,
                    half,
                    d,
                    in.a.w,
                    in.b.x,
                );
                return shaded(d, vec4f(color + grain(p), fill.a), 0.0);
            }
            return shaded(d, fill, in.a.z);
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
            // The scene behind, blurred, under smoked obsidian glass with a
            // frosted etched-crystal corner sheen and crisp specular rim.
            // `a.z` fades scroll edges without drawing a rim.
            let d = rounded(q, half, in.a.x);
            let c = textureSampleLevel(backdrop, smooth_sampler, p / screen.size, 0.0).rgb;
            let pale = mix(vec3f(dot(c, LUMA)), c, 0.58);
            var ground = mix(pale, fill.rgb, fill.a);
            if in.a.z < 0.5 {
                ground = obsidian_finish(ground, p - in.rect.xy, q, half, d, in.a.w, 1.0);
            }
            ground += grain(p);
            let seen = in.a.y * mix(1.0, down, in.a.z);
            return shaded(d, vec4f(ground, seen), 0.0);
        }
        case BACKDROP: {
            // The title uses sharp art. The other menus use the blurred city.
            let size = max(in.rect.zw - in.rect.xy, vec2f(1.0));
            let uv = (p - in.rect.xy) / size;
            let lod = in.a.y;
            let dim = in.a.z;
            var col: vec3f;
            var shade = dim;
            if lod < 0.5 {
                col = title_art(p);
                // Keep the sky behind the wordmark and the menu corner legible.
                let sky = 1.0 - smoothstep(0.19, 0.45, uv.y);
                let left = 1.0 - smoothstep(0.09, 0.38, uv.x);
                let lower = smoothstep(0.44, 0.78, uv.y);
                shade += 0.22 * sky + 0.76 * left * lower;
            } else {
                col = blurred_menu_bg(p, lod);
            }
            col = mix(col, vec3f(0.02, 0.08, 0.15), shade);
            return vec4f(col + grain(p), 1.0);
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
