// The light of a scene: sun and its shadows, sky, what lies between buildings
// and what polished surfaces mirror. Colours are light, without an upper limit.
// `post.wgsl` turns them into a picture.
@group(1) @binding(0) var sun_depth: texture_depth_2d_array;
@group(1) @binding(1) var sun_filter: sampler_comparison;
@group(1) @binding(2) var openness: texture_2d<f32>;
// While the sun's own view is drawn: the square that it fills.
@group(1) @binding(3) var<uniform> caster: Cascade;

const SUNLIGHT: vec3<f32> = vec3(1.0, 0.915, 0.79);

fn hash(p: vec2<f32>) -> f32 {
    var q = fract(p.xyx * vec3(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f*f*(3.-2.*f);
    return mix(mix(hash(i), hash(i+vec2(1.,0.)), u.x),
               mix(hash(i+vec2(0.,1.)), hash(i+vec2(1.)), u.x), u.y);
}

// Where a point's shadow falls on the ground plane at height zero.
fn slid(world: vec3<f32>) -> vec2<f32> {
    return world.xz - world.y*g.sun.xz/g.sun.y;
}

fn sun_height(y: f32) -> f32 { return 0.5 - (y - g.focus.y)/4096.; }

fn sun_clip(world: vec3<f32>) -> vec4<f32> {
    let at = (slid(world) - caster.middle)/caster.radius;
    return vec4(at.x, -at.y, sun_height(world.y), 1.);
}

// A smooth shadow edge two and a half texels wide, from nine reads.
fn shaded(at: vec2<f32>, layer: u32, depth: f32) -> f32 {
    let size = f32(textureDimensions(sun_depth).x);
    let uv = (at*0.5 + 0.5)*size;
    let base = floor(uv + 0.5);
    let f = uv + 0.5 - base;
    let wide_x = vec3(4. - 3.*f.x, 7., 1. + 3.*f.x);
    let wide_y = vec3(4. - 3.*f.y, 7., 1. + 3.*f.y);
    let x = vec3((3. - 2.*f.x)/wide_x.x - 2., (3. + f.x)/7., f.x/wide_x.z + 2.);
    let y = vec3((3. - 2.*f.y)/wide_y.x - 2., (3. + f.y)/7., f.y/wide_y.z + 2.);
    var total = 0.;
    for (var j = 0; j < 3; j++) {
        for (var i = 0; i < 3; i++) {
            let pos = (base - 0.5 + vec2(x[i], y[j]))/size;
            total += wide_x[i]*wide_y[j]*textureSampleCompareLevel(sun_depth, sun_filter, pos, layer, depth);
        }
    }
    return total/144.;
}

// How much of the sun reaches a point, from the finest square that holds it.
fn visibility(world: vec3<f32>, n: vec3<f32>) -> f32 {
    for (var k = 0u; k < CASCADES; k++) {
        let c = g.cascades[k];
        if c.radius <= 0. { break; }
        // Step off the surface, or it shades itself in a fine pattern. A wall
        // that the sun grazes must clear the whole filter.
        let p = world + n*(0.02 + c.texel*mix(2.4, 0.8, abs(n.y)));
        let at = (slid(p) - c.middle)/c.radius;
        let edge = max(abs(at.x), abs(at.y));
        if edge > 0.99 { continue; }
        let vis = shaded(at, k, sun_height(p.y) - 0.000009);
        let last = k + 1u == CASCADES || g.cascades[min(k + 1u, CASCADES - 1u)].radius <= 0.;
        return select(vis, mix(vis, 1., smoothstep(0.85, 0.99, edge)), last);
    }
    return 1.;
}

// The share of the sky that a pixel sees past its surroundings. Set first in a
// fragment shader.
var<private> open_sky: f32 = 1.;

fn look_around(clip: vec4<f32>) {
    open_sky = textureLoad(openness, vec2<i32>(clip.xy), 0).r;
}

// Light from everywhere but the sun: blue from above, warm from sunlit ground.
// Corners keep some of what bounces between their walls.
fn ambient(n: vec3<f32>) -> vec3<f32> {
    let sunny = 1. + 0.22*dot(n.xz, normalize(g.sun.xz));
    let c = mix(g.ground.rgb, g.sky.rgb, n.y*0.5 + 0.5)*sunny;
    let bounced = mix(vec3(1.10, 1.02, 0.92), vec3(1.), open_sky);
    return c*bounced*(0.12*(1. - open_sky) + open_sky);
}

fn sunshine(n: vec3<f32>, vis: f32) -> vec3<f32> {
    return SUNLIGHT*max(dot(n, g.sun.xyz), 0.)*g.sun.w*vis;
}

fn diffuse(n: vec3<f32>, vis: f32) -> vec3<f32> {
    return ambient(n) + sunshine(n, vis);
}

fn light(n: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    return diffuse(n, visibility(world, n));
}

// Metres covered by one pixel at a world point.
fn scale_at(p: vec3<f32>) -> f32 {
    return distance(p, g.eye.xyz) * g.sky.w;
}

// Toward the eye from a world point. The camera has perspective, so the
// direction differs per fragment.
fn eye_direction(world: vec3<f32>) -> vec3<f32> {
    return normalize(g.eye.xyz - world);
}

// Sky at the horizon in the direction of `dir`, warmer toward the sun.
fn horizon(dir: vec3<f32>) -> vec3<f32> {
    let flat = normalize(vec3(dir.x, 0., dir.z) + vec3(0., 1e-4, 0.));
    let glow = pow(max(dot(flat, normalize(vec3(g.sun.x, 0., g.sun.z))), 0.), 3.);
    return mix(vec3(0.52,0.66,0.84), vec3(0.95,0.86,0.72), glow*0.5);
}

fn billow(p: vec2<f32>) -> f32 {
    return noise(p)*0.54 + noise(p*2.13 + 7.1)*0.29 + noise(p*4.7 + 3.7)*0.17;
}

// Fair-weather clouds on a plane high above. w is how much they cover.
fn clouds(dir: vec3<f32>) -> vec4<f32> {
    if dir.y < 0.015 { return vec4(0.); }
    let p = dir.xz/(dir.y + 0.16)*1.25 + vec2(g.forward.w*0.0035, 3.);
    let d = billow(p);
    let lit = clamp(0.62 + 2.6*(d - billow(p + normalize(g.sun.xz)*0.16)), 0., 1.);
    let cover = smoothstep(0.50, 0.70, d)*smoothstep(0.015, 0.16, dir.y);
    return vec4(mix(vec3(0.60,0.67,0.77), vec3(1.30,1.25,1.16), lit), cover);
}

fn clear_sky(dir: vec3<f32>) -> vec3<f32> {
    return mix(horizon(dir), vec3(0.085,0.215,0.52), pow(clamp(dir.y,0.,1.),0.55));
}

fn sky(dir: vec3<f32>) -> vec3<f32> {
    let h = horizon(dir);
    // Below the horizon the haze stands in for land beyond the map.
    let below = mix(h, h*vec3(0.80,0.86,0.88), smoothstep(0.,0.06,-dir.y));
    let c = select(below, clear_sky(dir), dir.y >= 0.);
    let near = max(dot(dir, g.sun.xyz), 0.);
    let puffs = clouds(dir);
    return mix(c + pow(near, 24.)*vec3(0.5,0.42,0.3), puffs.rgb, puffs.w*0.92)
        + pow(near, 2600.)*vec3(22.,19.,15.)*(1. - puffs.w);
}

// What stands around a surface as a mirror would show it: sky over a soft line
// of roofs, and the other side of the street below. `rough` blurs it.
fn mirrored(ray: vec3<f32>, height: f32, rough: f32, seed: f32) -> vec3<f32> {
    let turn = atan2(ray.x, ray.z);
    // Higher up more of the roofs lie below the eye of the surface.
    let up = ray.y + 0.012*height;
    let roofs = 0.13 + 0.22*noise(vec2(turn*4., seed*9.));
    let soft = 0.03 + 0.5*rough;
    let above = smoothstep(roofs - soft, roofs + soft, up);
    let dir = normalize(vec3(ray.x, max(up, 0.02), ray.z));
    var heaven = clear_sky(dir);
    if rough < 0.4 {
        let puffs = clouds(dir);
        heaven = mix(heaven, puffs.rgb*0.8, puffs.w*puffs.w*0.7);
    }
    let street = 0.15 + 0.17*noise(vec2(turn*9., height*0.5 + ray.y*11.));
    return mix(street*vec3(1.05,1.0,0.93), heaven, above);
}

// How a surface of a given roughness reflects what is around it (Karis 2014).
fn sheen(f0: f32, rough: f32, facing: f32) -> f32 {
    let r = rough*vec4(-1.,-0.0275,-0.572,0.022) + vec4(1.,0.0425,1.04,-0.04);
    let a = min(r.x*r.x, exp2(-9.28*facing))*r.x + r.y;
    return max(f0*(r.z - 1.04*a) + r.w + 1.04*a, 0.);
}

// The sun in a surface: Trowbridge-Reitz with Smith and Schlick.
fn glint(n: vec3<f32>, view: vec3<f32>, rough: f32, f0: f32) -> f32 {
    let h = normalize(g.sun.xyz + view);
    let nl = max(dot(n, g.sun.xyz), 0.);
    let nv = max(dot(n, view), 1e-3);
    let nh = max(dot(n, h), 0.);
    let a = max(rough*rough, 0.012);
    let d = nh*nh*(a*a - 1.) + 1.;
    let k = a*0.5;
    let shape = a*a/(3.14159*d*d);
    let hidden = 0.25/((nl*(1. - k) + k)*(nv*(1. - k) + k));
    let edge = f0 + (1. - f0)*pow(1. - max(dot(view, h), 0.), 5.);
    return shape*hidden*edge*nl;
}

// Aerial perspective. Distant land fades into the horizon, and nothing is
// drawn past the view distance, so the haze is complete before it.
fn air(c: vec3<f32>, pos: vec3<f32>) -> vec3<f32> {
    let to = pos - g.eye.xyz;
    let d = length(to);
    let haze = 1. - exp(-d / g.eye.w);
    let edge = smoothstep(0.7*g.up.w, g.up.w, d);
    return mix(c, horizon(to / max(d, 1e-3)), max(0.9*haze, edge));
}

struct SkyOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

// Drawn at infinite depth.
@vertex
fn vs_sky(@builtin(vertex_index) i: u32) -> SkyOut {
    let p = covering(i);
    return SkyOut(vec4(p, 0., 1.), p);
}

// The slope of small waves at a point: three sets that cross, each fading out
// before it is smaller than a pixel.
fn ripples(p: vec2<f32>, scale: f32) -> vec2<f32> {
    var slope = vec2(0.);
    let t = g.forward.w;
    let ways = array<vec4<f32>, 3>(vec4(0.92, 0.39, 0.021, 1.9), vec4(-0.35, 0.94, 0.073, 1.3),
                                   vec4(0.62, -0.78, 0.31, 0.8));
    for (var k = 0; k < 3; k++) {
        let w = ways[k];
        let seen = 1. - smoothstep(0.10, 0.42, scale*w.z);
        if seen <= 0. { continue; }
        let turn = mat2x2<f32>(w.x, w.y, -w.y, w.x);
        let q = turn*p*vec2(1., 0.55)*w.z + vec2(t*w.w*w.z, 0.);
        let e = 0.12;
        let a = noise(q);
        let d = vec2(noise(q + vec2(e, 0.)) - a, noise(q + vec2(0., e)) - a)/e;
        slope += (d*turn)*(0.045 + 0.035*f32(k))*seen;
    }
    return slope;
}

// Water with its bottom `depth` metres below: green over sand, blue where it is
// deep, with the sky and the sun in it.
fn sea(p: vec3<f32>, depth: f32, vis: f32) -> vec3<f32> {
    let scale = scale_at(p);
    let view = eye_direction(p);
    let slope = ripples(p.xz, scale);
    let n = normalize(vec3(-slope.x, 1., -slope.y));
    let up = vec3(0.,1.,0.);
    let broad = noise(p.xz*0.0016 + 0.3*noise(p.xz*0.006));
    let deep = mix(vec3(0.010,0.052,0.092), vec3(0.016,0.080,0.118), broad);
    var body = mix(vec3(0.225,0.300,0.215), vec3(0.036,0.180,0.190), 1. - exp(-max(depth, 0.)*0.75));
    body = mix(body, deep, 1. - exp(-max(depth, 0.)*0.095));
    var c = body*(ambient(up) + sunshine(up, vis));
    // Far away the waves that a pixel holds blur what the water mirrors.
    let rough = mix(0.10, 0.34, smoothstep(0.2, 6., scale));
    var ray = reflect(-view, n);
    ray = normalize(vec3(ray.x, max(ray.y, 0.03), ray.z));
    let shine = min(sheen(0.02, rough, max(dot(n, view), 0.04)), 0.62);
    var heaven = clear_sky(ray);
    let puffs = clouds(ray);
    heaven = mix(heaven, puffs.rgb*0.85, puffs.w*0.55*(1. - rough));
    c = mix(c, heaven, shine*open_sky);
    c += SUNLIGHT*g.sun.w*vis*min(glint(n, view, rough, 0.02), 6.)*0.55;
    // Waves run up the shore and break.
    let near = (1. - smoothstep(0.55, 1.25, depth))*(1. - smoothstep(0.02, 0.22, p.y))*(1. - smoothstep(2., 7., scale));
    if near > 0. {
        let run = sin(depth*8.5 + g.forward.w*0.75 + 5.*noise(p.xz*0.035));
        let lace = noise(p.xz*0.55 + g.forward.w*0.10)*0.6 + noise(p.xz*1.7)*0.4;
        let foam = near*smoothstep(0.35, 0.95, run*0.5 + 0.5 + 0.5*(lace - 0.5))*smoothstep(0.30, 0.62, lace + 0.25*near);
        let line = 1. - smoothstep(0., 0.20, depth + 0.20*(lace - 0.4));
        c = mix(c, vec3(0.80,0.84,0.84)*(ambient(up) + sunshine(up, vis)), clamp(0.6*max(foam, 0.6*line), 0., 1.));
    }
    return c;
}

// Metres to the bottom, with the open sea outside the map. It deepens on the
// way to the edge, so that none shows.
const OFFSHORE: f32 = 60.;
fn sounding(p: vec2<f32>, depth: f32) -> f32 {
    let edge = min(min(p.x, p.y), min(16000. - p.x, 16000. - p.y));
    return mix(depth, OFFSHORE, 1. - smoothstep(0., 250., edge));
}

@fragment
fn fs_sky(i: SkyOut) -> @location(0) vec4<f32> {
    let dir = normalize(g.forward.xyz + g.right.xyz*(i.ndc.x - g.right.w) + g.up.xyz*i.ndc.y);
    var c = sky(dir);
    if dir.y < 0. && g.eye.y > 0. {
        let p = g.eye.xyz - dir*(g.eye.y/dir.y);
        c = air(sea(p, OFFSHORE, 1.), p);
    }
    return vec4(c, 1.);
}
