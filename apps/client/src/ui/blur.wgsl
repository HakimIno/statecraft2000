// Shrinks and blurs a copy of the scene for the panels of the interface. Each
// pass covers its whole target with one triangle and reads one texture.

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var smooth_sampler: sampler;

struct Varying {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
}

@vertex
fn vs(@builtin(vertex_index) i: u32) -> Varying {
    let uv = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return Varying(vec4f(uv * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0), uv);
}

fn at(uv: vec2f) -> vec4f {
    return textureSampleLevel(source, smooth_sampler, uv, 0.0);
}

// Four filtered reads average a block of 4 x 4 pixels.
@fragment
fn shrink(in: Varying) -> @location(0) vec4f {
    let t = 1.0 / vec2f(textureDimensions(source));
    return 0.25 * (at(in.uv + t * vec2f(-1.0, -1.0)) + at(in.uv + t * vec2f(1.0, -1.0))
        + at(in.uv + t * vec2f(-1.0, 1.0)) + at(in.uv + t));
}

fn gauss(uv: vec2f, step: vec2f) -> vec4f {
    var sum = vec4f(0.0);
    var weight = 0.0;
    for (var i = -8; i <= 8; i++) {
        let w = exp(-f32(i * i) / 18.0);
        sum += at(uv + step * f32(i)) * w;
        weight += w;
    }
    return sum / weight;
}

@fragment
fn across(in: Varying) -> @location(0) vec4f {
    return gauss(in.uv, vec2f(1.0 / f32(textureDimensions(source).x), 0.0));
}

@fragment
fn down(in: Varying) -> @location(0) vec4f {
    return gauss(in.uv, vec2f(0.0, 1.0 / f32(textureDimensions(source).y)));
}
