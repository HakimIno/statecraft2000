// All passes share one perspective view and world-space lighting.
// Depth is reversed: one at the near plane, zero at infinity.
struct Globals {
    view_proj: mat4x4<f32>,
    sun: vec4<f32>,     // xyz toward the sun, w intensity
    sky: vec4<f32>,     // w metres per pixel per metre from the eye
    ground: vec4<f32>,
    focus: vec4<f32>,   // xyz camera focus, w half height
    eye: vec4<f32>,     // xyz eye, w haze distance
    right: vec4<f32>,   // xyz right * tan, w clip-space x of the focus
    up: vec4<f32>,      // xyz up * tan, w view distance
    forward: vec4<f32>, // xyz forward, w seconds for ambient motion
};
@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var<storage, read> heights: array<f32>;

@group(1) @binding(0) var sun_depth: texture_depth_2d;
@group(1) @binding(1) var sun_filter: sampler_comparison;
@group(2) @binding(0) var albedo_ao: texture_2d_array<f32>;
@group(2) @binding(1) var normal_rm: texture_2d_array<f32>;
@group(2) @binding(2) var material_filter: sampler;

struct VertexIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) center: vec3<f32>,
    @location(3) contact: f32,
    @location(4) half_size: vec3<f32>,
    @location(5) color: vec4<f32>,
    @location(6) kind: u32,
};

struct VertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) color: vec4<f32>,
    @location(2) world: vec3<f32>,
    @location(3) local: vec3<f32>,
    @location(4) @interpolate(flat) kind: u32,
    @location(5) @interpolate(flat) size: vec3<f32>,
    @location(6) @interpolate(flat) contact: f32,
};

fn vertex(v: VertexIn, pos: vec3<f32>, n: vec3<f32>) -> VertexOut {
    return VertexOut(g.view_proj * vec4(pos, 1.), n, v.color, pos, pos - v.center,
                     v.kind, v.half_size, v.contact);
}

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

// Layers of the shared materials, in the order of `material_maps.rs`.
const GRAVEL: u32 = 10u;
const PAVING: u32 = 11u;
const LEAVES: u32 = 12u;
const GRASS: u32 = 17u;
const ASPHALT: u32 = 18u;

// How a world point moves from pixel to pixel. Set first in a fragment
// shader, so a texture can be read inside a branch.
var<private> step_x: vec3<f32>;
var<private> step_y: vec3<f32>;

// A material laid flat on the ground, one on average. Its occlusion is in it.
fn laid(p: vec2<f32>, layer: u32, metres: f32) -> vec3<f32> {
    let t = textureSampleGrad(albedo_ao, material_filter, p/metres, layer,
                              step_x.xz/metres*0.75, step_y.xz/metres*0.75);
    return t.rgb*2.*t.a;
}

// Project along the sun onto a horizontal plane. Snap the origin to
// the shadow texel grid to keep still objects stable while panning.
fn sun_radius() -> f32 { return max(55., g.focus.w * 2.5); }

fn sun_clip(world: vec3<f32>) -> vec4<f32> {
    let radius = sun_radius();
    let step = 2.*radius / g.ground.w;
    let slant = g.sun.xz / g.sun.y;
    let origin = round((g.focus.xz-g.focus.y*slant) / step)*step;
    let uv = (world.xz - world.y*slant - origin) / radius;
    return vec4(uv.x,-uv.y,0.5 - (world.y-g.focus.y)/4096.,1.);
}

fn visibility(world: vec3<f32>, n: vec3<f32>) -> f32 {
    if g.focus.w >= 620. { return 1.; }
    // Step off the surface, or it shades itself in a fine pattern. A wall
    // that the sun grazes must clear the whole filter, two texels wide.
    let texel = 2. * sun_radius() / g.ground.w;
    let clip = sun_clip(world + n * (0.024 + texel * mix(2.2, 0.7, abs(n.y))));
    let uv = clip.xy*vec2(0.5,-0.5)+0.5;
    let fade = max(smoothstep(0.83,1.,max(abs(clip.x),abs(clip.y))),smoothstep(400.,620.,g.focus.w));
    var total = 0.;
    let offset = 0.68 / f32(textureDimensions(sun_depth).x);
    for (var j=0u; j<4u; j++) {
        let pos = uv + (vec2<f32>(f32(j & 1u), f32(j >> 1u))*2.-1.)*offset;
        total += textureSampleCompareLevel(sun_depth, sun_filter, pos, clip.z-0.000009);
    }
    return mix(total * 0.25,1.,fade);
}

fn diffuse(n: vec3<f32>, vis: f32) -> vec3<f32> {
    let direct = max(dot(n, g.sun.xyz),0.) * g.sun.w * vis;
    let ambient = mix(g.ground.rgb, g.sky.rgb, n.y*0.5+0.5);
    return ambient * mix(vec3(0.83,0.87,0.94),vec3(0.96),vis) + direct*vec3(1.30,1.16,0.98);
}

// The last step for every colour: a little more colour, and a soft shoulder so
// that white walls in the sun keep their detail.
fn grade(c: vec3<f32>) -> vec3<f32> {
    let rich = max(mix(vec3(dot(c, vec3(0.2126,0.7152,0.0722))), c, 1.09), vec3(0.));
    let over = max(rich - 0.62, vec3(0.));
    return min(rich, vec3(0.62)) + 0.38*(1. - exp(-over/0.38));
}

fn light(n: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    return diffuse(n, visibility(world, n));
}

// Metres covered by one pixel at a world point.
fn scale_at(p: vec3<f32>) -> f32 {
    return distance(p, g.eye.xyz) * g.sky.w;
}

// Sky at the horizon in the direction of `dir`, warmer toward the sun.
fn horizon(dir: vec3<f32>) -> vec3<f32> {
    let flat = normalize(vec3(dir.x, 0., dir.z) + vec3(0., 1e-4, 0.));
    let sun = normalize(vec3(g.sun.x, 0., g.sun.z));
    let glow = pow(max(dot(flat, sun), 0.), 3.);
    return mix(vec3(0.50,0.60,0.72), vec3(0.80,0.70,0.56), glow*0.55);
}

fn sky(dir: vec3<f32>) -> vec3<f32> {
    let h = horizon(dir);
    let above = mix(h, vec3(0.10,0.23,0.50), pow(clamp(dir.y,0.,1.),0.6));
    // Below the horizon the haze stands in for land beyond the map.
    let below = mix(h, h*vec3(0.80,0.86,0.88), smoothstep(0.,0.06,-dir.y));
    let sun = pow(max(dot(dir, normalize(g.sun.xyz)),0.),24.)*vec3(0.5,0.42,0.3);
    return select(below, above, dir.y >= 0.) + sun;
}

// Aerial perspective. Distant land fades into the horizon, and nothing is
// drawn past the view distance, so the haze is complete before it.
fn air(c: vec3<f32>, pos: vec3<f32>) -> vec3<f32> {
    let to = pos - g.eye.xyz;
    let d = length(to);
    let haze = 1. - exp(-d / g.eye.w);
    let edge = smoothstep(0.7*g.up.w, g.up.w, d);
    return grade(mix(c, horizon(to / max(d, 1e-3)), max(0.01 + 0.9*haze, edge)));
}

struct SkyOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

// One triangle covering the screen at infinite depth.
@vertex
fn vs_sky(@builtin(vertex_index) i: u32) -> SkyOut {
    let p = vec2(f32((i << 1u) & 2u), f32(i & 2u)) * 2. - 1.;
    return SkyOut(vec4(p, 0., 1.), p);
}

// Muted country around the map, so the valley never floats in the sky.
const OUTSIDE_HEIGHT: f32 = -30.;

@fragment
fn fs_sky(i: SkyOut) -> @location(0) vec4<f32> {
    let dir = normalize(g.forward.xyz + g.right.xyz*(i.ndc.x - g.right.w) + g.up.xyz*i.ndc.y);
    var c = grade(sky(dir));
    if dir.y < 0. && g.eye.y > OUTSIDE_HEIGHT {
        let p = g.eye.xyz + dir * ((OUTSIDE_HEIGHT - g.eye.y) / dir.y);
        let land = vec3(0.085,0.115,0.07) * (0.8 + 0.4*noise(p.xz*0.0011));
        c = air(land, p);
    }
    // Dither away banding in the smooth gradients.
    c += (hash(i.clip.xy) - 0.5) / 255.;
    return vec4(c, 1.);
}

fn missing(c: vec4<f32>) -> bool {
    return all(c.rgb == vec3(0.8, 0., 0.8));
}

// Ground height with the same diagonal as the client's terrain module.
fn ground_at(p: vec2<f32>) -> f32 {
    let t = clamp(p / 16., vec2(0.), vec2(1000.));
    let k = min(floor(t), vec2(999.));
    let f = t - k;
    let c = vec2<i32>(k);
    let a = elevation(c);
    let b = elevation(c + vec2(1,0));
    let d = elevation(c + vec2(0,1));
    let e = elevation(c + vec2(1,1));
    if f.x + f.y <= 1. { return a + f.x*(b-a) + f.y*(d-a); }
    return e + (1.-f.x)*(d-e) + (1.-f.y)*(b-e);
}

// The sides of a road cell: west, east, north, south.
fn side(k: u32) -> vec2<f32> {
    let s = select(-1., 1., (k & 1u) == 1u);
    return select(vec2(s, 0.), vec2(0., s), k >= 2u);
}

struct Course {
    at: vec2<f32>,  // metres from the cell centre
    way: vec2<f32>, // unit direction of travel
};

// The middle line of a road from side `a` to side `b` at `t` in 0..1. It
// crosses a side squarely, or at 45 degrees where the road slants, so it joins
// the next cell without a corner. Matches `roads::Shape` and `roads::Hop`.
fn course(a: vec2<f32>, b: vec2<f32>, slant_a: bool, slant_b: bool, t: f32) -> Course {
    let turn = normalize(b - a);
    let reach = select(4.4, 16./3., dot(a, b) < -0.5);
    let p0 = a*8.;
    let p3 = b*8.;
    let p1 = p0 + reach*select(-a, turn, slant_a);
    let p2 = p3 - reach*select(b, turn, slant_b);
    let s = 1. - t;
    return Course(s*s*s*p0 + 3.*s*s*t*p1 + 3.*s*t*t*p2 + t*t*t*p3,
                  normalize(s*s*(p1-p0) + 2.*s*t*(p2-p1) + t*t*(p3-p2)));
}

// Walkers use kinds 41 and 43 in the low byte: bodies and heads. The high bits
// are a `roads::Hop`. The client places vehicles itself.
fn is_mover(kind: u32) -> bool { return (kind & 255u) == 41u || (kind & 255u) == 43u; }

struct Mover {
    t: f32,       // the way through the cell, 0 to 1
    id: f32,      // stable index of the walker in its stream
    shown: bool,
};

// Walkers of a stream keep their distance and take the same time for
// every cell. A cell's place in the stream delays it, so a mover leaves one
// cell as it enters the next. Ambient only: no simulated trips.
fn mover(v: VertexIn) -> Mover {
    let hop = v.kind >> 8u;
    let gap = max(v.contact, 16.) / 16.;
    let stream = f32((hop >> 20u) & 15u) + 16.;
    let x = g.forward.w*1.3/16. + hash(vec2(stream, 3.))*gap - f32((hop >> 8u) & 4095u);
    let id = floor(x / gap);
    let t = x - id*gap;
    return Mover(t, id, t < 1.);
}

struct Placed {
    pos: vec3<f32>,
    normal: vec3<f32>,
};

fn mover_position(v: VertexIn) -> Placed {
    let m = mover(v);
    let hop = v.kind >> 8u;
    let c = course(side(hop & 3u), side((hop >> 2u) & 3u),
                   (hop & 16u) != 0u, (hop & 32u) != 0u, m.t);
    let right = vec2(-c.way.y, c.way.x);
    // Where a stream begins or ends its movers grow and shrink out of sight.
    let start = select(1., smoothstep(0., 0.4, m.t), (hop & 64u) != 0u);
    let end = select(1., smoothstep(0., 0.4, 1. - m.t), (hop & 128u) != 0u);
    let size = start * end;
    let middle = v.center.xz + c.at + right*4.75;
    let local = v.position * v.half_size * size;
    let xz = middle + c.way*local.x + right*local.z;
    let y = ground_at(middle) + v.center.y*size + local.y;
    let n = c.way*v.normal.x + right*v.normal.z;
    let hidden = !m.shown || size < 0.05;
    return Placed(select(vec3(xz.x, y, xz.y), vec3(v.center.x, -1e4, v.center.z), hidden),
                  vec3(n.x, v.normal.y, n.y));
}

fn solid_position(v: VertexIn) -> Placed {
    if is_mover(v.kind) { return mover_position(v); }
    var q = v.position * v.half_size;
    var n = v.normal;
    if v.kind >= 8u && v.kind <= 11u {
        let t = select(v.position.z,v.position.x,v.kind>=10u);
        q.y += select(-0.8,0.8,(v.kind & 1u)==1u)*t;
    }
    if v.kind == 16u {
        // A distant roof: the top closes to a ridge along the longer side.
        let across = v.half_size.x < v.half_size.z;
        if v.position.y > 0. {
            if across { q.x = 0.; } else { q.z = 0.; }
        }
        let half = select(v.half_size.z, v.half_size.x, across);
        if across && abs(n.x) > 0.5 { n = normalize(vec3(n.x*v.half_size.y*2., half, 0.)); }
        if !across && abs(n.z) > 0.5 { n = normalize(vec3(0., half, n.z*v.half_size.y*2.)); }
    }
    return Placed(v.center + q, n);
}

const SHIRTS = array<vec3<f32>, 6>(
    vec3(0.69,0.66,0.56), vec3(0.04,0.08,0.16), vec3(0.40,0.07,0.045),
    vec3(0.11,0.15,0.065), vec3(0.58,0.36,0.065), vec3(0.025,0.025,0.03));

@vertex
fn vs_caster(v: VertexIn) -> @builtin(position) vec4<f32> {
    return sun_clip(solid_position(v).pos);
}

@vertex
fn vs_main(v: VertexIn) -> VertexOut {
    let placed = solid_position(v);
    var out = vertex(v, placed.pos, placed.normal);
    if v.kind == 5u || v.kind == 6u || v.kind == 16u { out.contact = hash(v.center.xz); }
    if is_mover(v.kind) {
        out.contact = 0.;
        if !missing(v.color) && (v.kind & 255u) == 41u {
            let pick = hash(vec2(mover(v).id, f32((v.kind >> 28u) + 16u)));
            out.color = vec4(SHIRTS[u32(pick * 5.99)], 1.);
        }
    }
    return out;
}

@fragment
fn fs_main(i: VertexOut) -> @location(0) vec4<f32> {
    if missing(i.color) { return i.color; }
    let n = i.normal;
    let shell = i.kind==5u || i.kind==6u;
    let y = i.local.y + i.size.y;
    var occlusion = mix(1., clamp(0.60 + y*0.13,0.60,1.),select(i.contact,1.,shell));
    var c = i.color.rgb;
    if i.kind == 16u { occlusion = 1.; }
    if shell {
        let seed = i.contact;
        let detail = 1. - smoothstep(0.45, 2., scale_at(i.world));
        let homes = i.kind == 5u;
        if n.y>0.5 {
            let edge = min(i.size.x - abs(i.local.x), i.size.z - abs(i.local.z));
            c = mix(vec3(0.20,0.23,0.25),vec3(0.68,0.66,0.60),fract(seed*5.3));
            c *= (0.84+0.14*noise(i.world.xz*2.1)) * (0.7+0.3*smoothstep(0.,0.86,edge));
        } else {
            let width = select(i.size.x,i.size.z,abs(n.x)>0.5);
            let u = select(i.local.x,i.local.z,abs(n.x)>0.5);
            let row = (i.local.y-i.size.y)/3.;
            let bay = (u/width + 1.) * select(3.,2.,homes);
            let uv = fract(vec2(bay,row));
            let pane = hash(floor(vec2(bay,row))+seed*19.);
            let ribbon = !homes && seed>0.42;
            let size = select(vec2(0.305,0.305),vec2(0.457,0.367),ribbon);
            let edge = size - abs(uv-vec2(0.5,0.545));
            let trim = min(edge.x,edge.y);
            let reflection = 0.65+0.22*n.z+0.35*uv.y+0.45*pane;
            let glass = mix(vec3(0.038,0.078,0.105),vec3(0.16,0.24,0.28),seed)*reflection;
            let blind = select(glass, glass*1.35+vec3(0.075,0.069,0.045),pane>0.67 && uv.y>0.46);
            if trim > -0.028 { c=mix(c,c*0.53,detail); }
            if trim > 0. {
                c=mix(c,blind*(0.63+0.37*smoothstep(0.,0.085,trim)),detail);
                if abs(uv.x-0.5)<0.017 || abs(uv.y-0.74)<0.014 { c*=0.52; }
            }
            if uv.y>0.958 {c*=0.82;}
            if y<2.7 && abs(u)<1.6 {c=glass*0.72;}
            if y<0.48 {c*=0.61;}
            occlusion *= 0.87 + 0.13*smoothstep(0.,1.,width-abs(u));
        }
    }
    return vec4(air(c * light(n,i.world) * occlusion,i.world), i.color.a);
}

// Models share an array of mipmapped materials. Each vertex carries its own
// colour, how open it is to the sky, a texture layer and a surface class.
// Instances hold the turned bounds' centre, a quarter turn in `kind`, the
// floors below in `contact`, and the colours of walls, roof and accents as
// 24-bit numbers in `color`.
struct ModelIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec4<f32>,
    @location(7) shade: vec4<f32>, // gamma-encoded rgb, openness
    @location(8) uv: vec2<f32>,
    @location(9) finish: vec4<u32>, // layer, class: 0 plain, 1 wall, 2 roof, 3 accent, 4 glass
    @location(2) center: vec3<f32>,
    @location(3) contact: f32,
    @location(4) half_size: vec3<f32>,
    @location(5) color: vec4<f32>,
    @location(6) kind: u32,
};

struct ModelOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) @interpolate(flat) tint: vec4<f32>, // what the builder paints it
    @location(2) world: vec3<f32>,
    @location(3) shade: vec4<f32>, // linear rgb, or a glass pane's room and size
    @location(4) @interpolate(flat) seed: f32,
    @location(5) height: f32,
    @location(6) uv: vec2<f32>,
    @location(7) @interpolate(flat) finish: vec2<u32>,
};

// Matches `Facing::rotate`: the front turns from +Z toward +X, -Z, -X.
fn turn(p: vec3<f32>, k: u32) -> vec3<f32> {
    switch k & 3u {
        case 1u: { return vec3(p.z, p.y, -p.x); }
        case 2u: { return vec3(-p.x, p.y, -p.z); }
        case 3u: { return vec3(-p.z, p.y, p.x); }
        default: { return p; }
    }
}

@vertex
fn vs_model_caster(v: ModelIn) -> @builtin(position) vec4<f32> {
    return sun_clip(v.center + turn(v.position, v.kind));
}

@vertex
fn vs_model(v: ModelIn) -> ModelOut {
    let world = v.center + turn(v.position, v.kind);
    let glass = v.finish.y == 4u;
    let shade = select(pow(v.shade.rgb, vec3(2.2)), v.shade.rgb, glass);
    var tint = vec4(1.);
    if missing(v.color) {
        tint = v.color;
    } else if v.finish.y >= 1u && v.finish.y <= 3u {
        let c = u32(v.color[v.finish.y - 1u]);
        let bytes = vec3(f32(c >> 16u), f32((c >> 8u) & 255u), f32(c & 255u));
        tint = vec4(pow(bytes/255., vec3(2.2)), 1.);
    }
    // Two floors of the same make have other rooms behind their windows.
    let seed = fract(hash(v.center.xz) + v.contact*0.618);
    let height = v.contact*3. + v.position.y + v.half_size.y;
    return ModelOut(g.view_proj * vec4(world, 1.), turn(v.normal.xyz, v.kind), tint, world,
                    vec4(shade, v.shade.a), seed, height, v.uv, v.finish.xy);
}

// Toward the eye from a world point. The camera has perspective, so the
// direction differs per fragment.
fn eye_direction(world: vec3<f32>) -> vec3<f32> {
    return normalize(g.eye.xyz - world);
}

// The room behind a pane, found by following the view ray into a box as wide
// as the window. Curtains and blinds hang just behind the glass.
fn room(i: ModelOut, n: vec3<f32>, view: vec3<f32>) -> vec3<f32> {
    let pick = fract(f32(u32(i.shade.r*255. + 0.5) >> 4u)/16. + i.seed*31.);
    let other = fract(pick*57.31);
    let size = i.shade.gb*16.;
    let at = vec2(i.uv.x, 1.-i.uv.y)*size;
    let right = normalize(cross(vec3(0.,1.,0.), n));
    let ray = vec3(-dot(view,right), -view.y, max(dot(view,n),0.02));
    let low = vec3(-0.6, -0.9, 0.);
    let high = vec3(size.x+0.6, size.y+0.35, 4.2);
    let ahead = ray > vec3(0.);
    // Keep the sign of a ray that runs along a wall, so it never points back.
    let safe = select(min(ray, vec3(-1e-4)), max(ray, vec3(1e-4)), ahead);
    let reach = (select(low, high, ahead) - vec3(at,0.)) / safe;
    let t = min(min(reach.x,reach.y),reach.z);
    let hit = vec3(at,0.) + ray*t;
    let paint = mix(vec3(0.40,0.33,0.25), vec3(0.36,0.40,0.42), other);
    var c = paint*0.8;
    if t == reach.y {
        c = select(vec3(0.17,0.10,0.055), vec3(0.62,0.61,0.57), ray.y > 0.);
    } else if t == reach.z {
        // A low cupboard and a picture against the far wall.
        c = paint;
        let x = fract((hit.x+pick*3.)/2.3);
        if hit.y < 0.05 && x < 0.66 { c = vec3(0.13,0.075,0.04); }
        if hit.y > 0.5 && hit.y < 1.15 && abs(x-0.33) < 0.13 { c = mix(vec3(0.35,0.12,0.07),vec3(0.07,0.17,0.22),other); }
    }
    let lamp = step(0.86, fract(pick*91.7));
    c *= 0.10 + 0.34*exp(-hit.z*0.55) + lamp*vec3(1.0,0.72,0.40);
    let cloth = mix(vec3(0.66,0.61,0.52), vec3(0.42,0.47,0.50), other)*0.62;
    if size.x < 3.4 {
        let side = select(0., 0.13+0.16*other, pick < 0.42);
        if min(i.uv.x, 1.-i.uv.x) < side { c = cloth*(0.82+0.18*sin(at.x*42.)); }
    }
    if pick > 0.60 && pick < 0.88 && i.uv.y < 0.12+0.55*other {
        c = cloth*(0.86+0.14*step(0.35,fract(at.y*9.)));
    }
    return c;
}

fn glazing(i: ModelOut, n: vec3<f32>, vis: f32) -> vec3<f32> {
    let view = eye_direction(i.world);
    var inside = vec3(0.03,0.045,0.05);
    if abs(n.y) < 0.7 { inside = room(i, n, view)*0.72; }
    // Panes never hang quite true and are never quite the same glass, so each
    // one has its own tone. A building keeps to one family, green or blue.
    let code = u32(i.shade.r*255. + 0.5);
    let pane = fract(f32(code & 15u)/16. + f32(code >> 4u)*0.37 + i.seed*3.1);
    let coat = mix(vec3(0.70,0.98,0.90), vec3(0.78,0.92,1.10), step(0.5,fract(i.seed*7.3)))
        *(0.50 + 0.85*pane);
    let ray = reflect(-view, normalize(n + vec3(0.,(pane-0.5)*0.09,0.)));
    let fresnel = 0.10 + 0.90*pow(1.-clamp(dot(n,view),0.,1.),5.);
    // The view looks down on the city. Lift the ray so that glass still
    // mirrors the sky above a soft line of roofs.
    let lift = abs(ray.y)*0.75 + 0.02 + 0.012*i.height;
    let roofs = 0.10 + 0.10*noise(vec2(atan2(ray.x,ray.z)*5., i.seed*9.));
    let above = smoothstep(roofs-0.05, roofs+0.09, lift);
    let heaven = mix(vec3(0.62,0.74,0.84), vec3(0.20,0.40,0.66), clamp(lift*1.15,0.,1.));
    // Below the roofs the other side of the street shows, storey by storey.
    let across = 0.19 + 0.17*noise(vec2(atan2(ray.x,ray.z)*9., i.height*0.7 + ray.y*14.));
    let env = mix(across*vec3(1.02,1.0,0.95), heaven, above)*coat;
    let glare = pow(max(dot(ray,g.sun.xyz),0.),90.)*vis;
    return inside*(1.-fresnel)*mix(vec3(1.),coat,0.4) + env*(fresnel+0.34)*(0.80+0.20*vis)
        + vec3(1.,0.85,0.69)*glare;
}

// A normal from a texture, without stored tangents. Screen derivatives give
// the directions in which the texture's two axes grow.
fn bumped(n: vec3<f32>, world: vec3<f32>, uv: vec2<f32>, xy: vec2<f32>) -> vec3<f32> {
    let p = dpdx(world);
    let q = dpdy(world);
    let a = dpdx(uv);
    let b = dpdy(uv);
    let across = cross(q, n);
    let along = cross(n, p);
    let hand = sign(dot(p, across));
    let t = (across*a.x + along*b.x)*hand;
    let s = (across*a.y + along*b.y)*hand;
    let scale = inverseSqrt(max(max(dot(t,t),dot(s,s)),1e-20));
    // Images run downward and their normals upward.
    return normalize((t*xy.x - s*xy.y)*scale + n*sqrt(max(0.05,1.-dot(xy,xy))));
}

@fragment
fn fs_model(i: ModelOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    // Sample before divergent material branches so derivatives select the right
    // mip. Laid courses move on by whole bricks from floor to floor, or every
    // floor would show the same odd brick in the same place.
    let layer = i.finish.x;
    let coursed = (layer >= 2u && layer <= 4u) || layer == 15u;
    let rows = select(0.25, 1./3., layer == 4u);
    let uv = i.uv + select(vec2(0.), vec2(0.5,rows)*floor(i.seed*23.), coursed);
    // Half a mip sharper than the default. Anisotropy and MSAA hold it still.
    let base = textureSampleBias(albedo_ao,material_filter,uv,layer,-0.5);
    let detail = textureSampleBias(normal_rm,material_filter,uv,layer,-0.5);
    let geometric = normalize(i.normal)*select(-1.,1.,front);
    let relief = bumped(geometric,i.world,i.uv,detail.rg*2.-1.);
    if missing(i.tint) { return i.tint; }
    let vis = visibility(i.world,geometric);
    let open = i.shade.a*mix(0.72,1.,smoothstep(0.,1.8,i.height));
    if i.finish.y == 4u {
        return vec4(air(glazing(i,geometric,vis)*open,i.world),1.);
    }
    let paint = i.shade.rgb*i.tint.rgb;
    let scale = scale_at(i.world);
    // Tinted texels average one half, and the mask spares mortar and the like.
    var c = base.rgb*mix(vec3(1.),paint*2.,detail.a);
    // Weather: broad patches wider than a texture, and splashes near the ground.
    let along = i.world.x + i.world.z;
    if scale < 0.25 {
        c *= 0.90 + 0.17*noise(vec2(along*0.23, i.world.y*0.17 + i.seed*40.));
        if i.height < 0.9 {
            c *= 1. - 0.16*(1.-abs(geometric.y))*(1.-smoothstep(0.,0.9,i.height + 0.5*noise(vec2(along*1.7,i.seed))));
        }
    }
    let rough = clamp(detail.b,0.15,1.);
    let view = eye_direction(i.world);
    let h = normalize(g.sun.xyz + view);
    let spec = pow(max(dot(relief,h),0.),mix(160.,5.,rough*rough));
    let sun = spec*vis*max(0.,dot(g.sun.xyz,relief))*(1.-rough)*3.;
    let ambient = vec3(0.32,0.46,0.6)*(0.3+0.5*relief.y)*(1.-rough*0.8);
    let lit = c*diffuse(relief,vis) + 0.04*(sun+ambient);
    return vec4(air(lit*base.a*open,i.world),1.);
}

// Vehicles. Corners carry a colour, how open they are to the sky and a class:
// 0 paint and 1 band, which take the two colours of the vehicle, 2 matte,
// 3 glass, 4 chrome, 5 lamp. Noses point along `forward`.
struct VehicleIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec4<f32>,
    @location(7) shade: vec4<f32>,   // gamma-encoded rgb, openness
    @location(9) finish: vec4<u32>,
    @location(2) place: vec4<f32>,   // xyz on the road, w size
    @location(3) forward: vec4<f32>, // w paint as a 24-bit number
    @location(4) up: vec4<f32>,      // w band
};

struct VehicleOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) world: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) open: f32,
    @location(4) @interpolate(flat) surface: u32,
};

fn vehicle_turn(v: VehicleIn, p: vec3<f32>) -> vec3<f32> {
    return cross(v.up.xyz, v.forward.xyz)*p.x + v.up.xyz*p.y + v.forward.xyz*p.z;
}

@vertex
fn vs_vehicle_caster(v: VehicleIn) -> @builtin(position) vec4<f32> {
    return sun_clip(v.place.xyz + vehicle_turn(v, v.position)*v.place.w);
}

@vertex
fn vs_vehicle(v: VehicleIn) -> VehicleOut {
    let world = v.place.xyz + vehicle_turn(v, v.position)*v.place.w;
    var color = pow(v.shade.rgb, vec3(2.2));
    var surface = v.finish.x;
    if v.forward.w < 0. {
        color = vec3(0.8, 0., 0.8);
        surface = 9u;
    } else if surface < 2u {
        let c = u32(select(v.up.w, v.forward.w, surface == 0u));
        let bytes = vec3(f32(c >> 16u), f32((c >> 8u) & 255u), f32(c & 255u));
        color *= pow(bytes/255., vec3(2.2));
    }
    return VehicleOut(g.view_proj * vec4(world, 1.), vehicle_turn(v, v.normal.xyz), world,
                      color, v.shade.a, surface);
}

// What a polished surface mirrors: tar below, a soft line of houses, then sky.
fn street_mirror(ray: vec3<f32>) -> vec3<f32> {
    let houses = mix(vec3(0.13,0.13,0.125), vec3(0.30,0.29,0.27), smoothstep(-0.12, 0.05, ray.y));
    let heaven = mix(vec3(0.66,0.75,0.83), vec3(0.24,0.42,0.66), clamp(ray.y*1.2, 0., 1.));
    return mix(houses, heaven, smoothstep(0.10, 0.34, ray.y));
}

@fragment
fn fs_vehicle(i: VehicleOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    if i.surface == 9u { return vec4(i.color, 1.); }
    let n = normalize(i.normal)*select(-1.,1.,front);
    let vis = visibility(i.world, n);
    let view = eye_direction(i.world);
    let ray = reflect(-view, n);
    let edge = pow(1. - clamp(dot(n, view), 0., 1.), 5.);
    let sun = max(dot(ray, normalize(g.sun.xyz)), 0.);
    let mirror = street_mirror(ray)*(0.45 + 0.55*i.open)*(0.75 + 0.25*vis);
    let glare = vec3(1.,0.88,0.72)*vis;
    var c = i.color*diffuse(n, vis)*i.open;
    switch i.surface {
        case 0u, 1u: {
            // Clear lacquer over the paint, with a broad sheen from its flakes.
            c += mirror*(0.045 + 0.60*edge) + glare*(1.1*pow(sun, 260.) + (0.03 + 0.16*i.color)*pow(sun, 16.));
        }
        case 3u: {
            c = i.color*0.5 + mirror*(0.11 + 0.75*edge) + glare*1.4*pow(sun, 320.);
        }
        case 4u: {
            c = c*0.35 + i.color*mirror*0.95 + glare*pow(sun, 60.)*0.8;
        }
        case 5u: {
            c = c*0.85 + i.color*0.16 + mirror*(0.05 + 0.4*edge) + glare*0.6*pow(sun, 120.);
        }
        default: {
            c += mirror*edge*0.08;
        }
    }
    return vec4(air(c, i.world), 1.);
}

fn tree_vertex(v: VertexIn) -> VertexOut {
    let seed = hash(v.center.xz);
    let spin = seed * 6.28318;
    let rot = mat2x2<f32>(cos(spin),sin(spin),-sin(spin),cos(spin));
    let p = v.position;
    // A light breeze bends the crown, never the foot of the trunk.
    let sway = sin(g.forward.w * 1.1 + seed * 6.2832) * 0.035 * max(p.y + 0.3, 0.) * v.half_size.y;
    let xz = v.center.xz + rot * (p.xz * v.half_size.xz) + vec2(sway, sway * 0.4);
    let n = rot * v.normal.xz;
    var out = vertex(v,vec3(xz.x, v.center.y + p.y * v.half_size.y, xz.y),
                     vec3(n.x, v.normal.y, n.y));
    if !missing(v.color) {
        let leaf = mix(vec3(0.018,0.066,0.036),vec3(0.125,0.205,0.050),seed*seed);
        let trunk = abs(v.normal.y)<0.01;
        out.color = vec4(select(leaf * (0.47 + p.y*0.88),vec3(0.14,0.084,0.04),trunk),1.);
    }
    return out;
}

@vertex
fn vs_canopy(v: VertexIn) -> @builtin(position) vec4<f32> {
    return sun_clip(tree_vertex(v).world);
}

@vertex
fn vs_tree(v: VertexIn) -> VertexOut { return tree_vertex(v); }

@fragment
fn fs_tree(i: VertexOut) -> @location(0) vec4<f32> {
    if missing(i.color) { return i.color; }
    let bark = i.color.r > i.color.g;
    let dx = dpdx(i.local)/2.6*0.7;
    let dy = dpdy(i.local)/2.6*0.7;
    let n = normalize(i.normal);
    let near = 1. - smoothstep(0.12, 0.4, scale_at(i.world));
    var leaf = vec3(1.);
    if near > 0. {
        // Leaves laid on from the side that the crown faces.
        let q = i.local/2.6;
        let a = abs(i.normal);
        var uv = q.xz;
        var ux = dx.xz;
        var uy = dy.xz;
        if a.x > a.y && a.x > a.z { uv = q.zy; ux = dx.zy; uy = dy.zy; }
        else if a.z > a.y { uv = q.xy; ux = dx.xy; uy = dy.xy; }
        let t = textureSampleGrad(albedo_ao, material_filter, uv, LEAVES, ux, uy);
        leaf = mix(leaf, t.rgb*2.3*t.a, near);
    }
    let sunlight = normalize(n + (leaf.g-1.)*vec3(0.5,0.6,-0.5));
    let clump = 0.72 + 0.56*noise((i.world.xz + i.world.y)*0.9);
    let c = i.color.rgb * select(leaf, vec3(0.8+0.4*leaf.g), bark);
    return vec4(air(c * light(sunlight,i.world) * clump,i.world),1.);
}

// Each merged rectangle covers at most one chunk. Use the same world grid
// on either side of a chunk seam. Extra vertices collapse onto the far edge.
fn elevation(cell: vec2<i32>) -> f32 {
    let q = clamp(cell, vec2(0), vec2(1000));
    return heights[q.y * 1001 + q.x];
}

@vertex
fn vs_ground(v: VertexIn) -> VertexOut {
    let lo = floor((v.center.xz - v.half_size.xz) / 16.);
    let hi = ceil((v.center.xz + v.half_size.xz) / 16.);
    let cell = min(lo + v.position.xz, hi);
    let p = vec2<i32>(cell);
    let h = elevation(p);
    let dx = elevation(p-vec2(1,0)) - elevation(p+vec2(1,0));
    let dz = elevation(p-vec2(0,1)) - elevation(p+vec2(0,1));
    let pos = vec3(cell.x*16., h + v.center.y + v.half_size.y, cell.y*16.);
    return vertex(v,pos,vec3(dx,32.,dz));
}

fn river(p: vec2<f32>, base: vec3<f32>, scale: f32) -> vec3<f32> {
    let bend = 20.*sin(p.x*0.008) + 8.*sin(p.x*0.021) + 4.*sin(p.x*0.031);
    let mid = (floor(p.y / 8000.)+1.) * 8000.-80.;
    let bank = abs(p.y - mid - bend) - 36. - 6.*sin(p.x*0.012)
        + 5.*(noise(p*0.08)-0.5) + 1.5*(noise(p*0.45)-0.5);
    let flow = p - vec2(g.forward.w * 1.4, 0.);
    let ripples = mix(noise(flow*vec2(0.67,1.75)) + 0.6*noise(flow*vec2(0.13,0.6)),0.8,smoothstep(0.4,3.,scale));
    let deep = mix(vec3(0.041,0.134,0.212), vec3(0.073,0.265,0.345),noise(p*0.014));
    var water = mix(deep,vec3(0.15,0.48,0.43),smoothstep(-19.,1.,bank));
    water += (ripples-0.8)*vec3(0.05,0.09,0.12) + 0.40*smoothstep(1.24,1.52,ripples);
    water *= mix(vec3(0.57,0.69,0.77),vec3(1.),visibility(vec3(p.x,0.,p.y),vec3(0.,1.,0.)));
    let beach = mix(vec3(0.69,0.63,0.41), base, smoothstep(0.,6.,bank));
    return mix(water,beach,smoothstep(-1.1,0.35,bank));
}

fn landscape(i: VertexOut) -> vec3<f32> {
    let p = i.world.xz;
    let scale = scale_at(i.world);
    let n = normalize(i.normal);
    let slope = length(n.xz);
    let broad = noise(p*0.0019);
    let grove = noise(p*0.007 + 1.8*broad);
    let clumps = mix(noise(p*0.039 + grove), noise(p*0.012 + grove),smoothstep(4.,15.,scale));
    let grain = (noise(p*0.31) - 0.5) * (1.-smoothstep(0.9,5.,scale));
    let close = 1.-smoothstep(0.25,0.8,scale);
    let m = 0.47*broad + 0.34*grove + 0.19*clumps;
    let alpine = smoothstep(350., 1000., i.world.y);
    let meadow = mix(vec3(0.145,0.243,0.077),vec3(0.47,0.408,0.15),smoothstep(0.35,0.8,m));
    let woods = mix(vec3(0.018,0.086,0.064),vec3(0.095,0.18,0.069),clumps);
    let forest = smoothstep(0.43,0.61, m + 0.13*alpine + 0.055*grain);
    let rock = smoothstep(0.315,0.46,slope+0.053*grain+0.053*(grove-0.5));
    var c = mix(meadow, woods, forest * (0.72+0.28*smoothstep(1.,4.,scale)));
    c = mix(c,vec3(0.36,0.31,0.235) * (0.68+clumps*0.75),rock);
    c *= 0.88 + 0.28*clumps + 0.32*grain;
    if close > 0. {
        var turf = laid(p, GRASS, 5.);
        if rock > 0.01 { turf = mix(turf, laid(p, GRAVEL, 6.), rock); }
        c *= mix(vec3(1.), turf, close);
    }
    // Stronger light on the western ridges, cool fill in the valleys.
    let hill = normalize(vec3(n.x*3.6,n.y,n.z*3.6));
    c *= light(hill,i.world);
    let strategic = smoothstep(1.1,9.,scale);
    let tint = mix(vec3(1.),0.18 + i.color.rgb*3.4,0.09 + strategic*0.83);
    c *= tint;
    c = mix(c, vec3(0.24,0.32,0.34), alpine * strategic * 0.21);
    if i.kind == 2u {
        c *= vec3(0.87,0.97,0.94);
        let row = p.y - floor(p.y/8000.)*8000.;
        if row >= 7840. {
            let edge = smoothstep(0.,26.,min(row-7840.,8000.-row));
            c = river(p,mix(c / tint, c * vec3(0.67,0.87,0.72),edge),scale);
        }
    }
    return c;
}

struct Track {
    d: f32,    // metres from the middle line
    u: f32,    // metres along it
    out: f32,  // metres from the cell centre along the nearest arm of a junction
};

fn track(p: vec2<f32>, arms: u32, slants: u32) -> Track {
    let count = countOneBits(arms);
    let row = arms & 3u;
    let column = arms >> 2u;
    if arms == 3u { return Track(abs(p.y), p.x, 0.); }
    if arms == 12u { return Track(abs(p.x), p.y, 0.); }
    if count == 2u {
        let a = side(row - 1u);
        let b = side(column + 1u);
        var best = Track(100., 0., 0.);
        var last = a*8.;
        for (var i = 1; i <= 8; i++) {
            let next = course(a, b, (slants & 1u) != 0u, (slants & 2u) != 0u, f32(i)/8.).at;
            let leg = next - last;
            let t = clamp(dot(p - last, leg)/dot(leg, leg), 0., 1.);
            let d = distance(p, last + leg*t);
            if d < best.d { best = Track(d, (f32(i) - 1. + t)*1.55, 0.); }
            last = next;
        }
        return best;
    }
    // A dead end widens to turn round. Junctions round off their corners.
    var d = select(100., length(p) - 2., count < 2u);
    var near = 100.;
    var out = 0.;
    for (var k = 0u; k < 4u; k++) {
        if ((arms >> k) & 1u) == 0u { continue; }
        let along = dot(p, side(k));
        let arm = distance(p, side(k)*max(along, 0.));
        let h = clamp(0.5 + 0.5*(d - arm)/2.2, 0., 1.);
        d = mix(d, arm, h) - 2.2*h*(1. - h);
        if arm < near { near = arm; out = along; }
    }
    return Track(d, out, select(0., out, count > 2u));
}

const TAR: f32 = 3.9;
const KERB: f32 = 5.6;

fn road(i: VertexOut) -> vec4<f32> {
    let pos = i.world.xz;
    let p = i.local.xz;
    let works = i.kind >= 192u;
    let bits = select(i.kind - 64u, (i.kind - 192u) | 64u, works);
    let country = (bits & 64u) != 0u;
    let scale = scale_at(i.world);
    let k = track(p, bits & 15u, (bits >> 4u) & 3u);
    let blur = max(scale*0.8, 0.06);
    let half = select(KERB, TAR + 0.75, country);
    let alpha = 1. - smoothstep(half - blur, half + blur, k.d);
    let near = 1. - smoothstep(0.08, 0.35, scale);
    var concrete = vec3(0.445,0.436,0.410);
    var tar = vec3(0.135,0.139,0.143)*(0.88+0.24*noise(pos*0.21));
    // From afar both average out to their plain colours.
    let rough = scale < 0.5;
    if rough && k.d > TAR - blur && !country { concrete *= laid(pos, PAVING, 2.4); }
    if rough && k.d < TAR + blur { tar *= laid(pos, ASPHALT, 5.); }
    // Wheels polish two paler tracks into each lane.
    tar *= 1. + 0.10*(1.-smoothstep(0.2,0.75,abs(abs(k.d-1.95)-0.8)));
    if works {
        tar = vec3(0.30,0.205,0.115)*(0.75+0.5*noise(pos*0.9));
        let c = tar*(0.88+0.22*noise(pos*3.));
        return vec4(air(c*light(normalize(i.normal),i.world),i.world), alpha);
    }
    var gravel = vec3(0.32,0.29,0.22);
    if rough && country { gravel *= laid(pos, GRAVEL, 2.4); }
    let white = vec3(0.74,0.72,0.64);
    let arms = countOneBits(bits & 15u);
    if arms > 2u {
        // Crossings, on the way of the people on the sidewalk.
        if !country && abs(k.out - 4.9) < 0.95 && k.d < 3.5 {
            let across = select(pos.x, pos.y, abs(p.x) > abs(p.y));
            tar = mix(tar, white, near*step(0.5, fract(across)));
        }
    } else if arms == 2u {
        let dash = step(fract(k.u/5.333), 0.45);
        let line = 1. - smoothstep(0.07, 0.07 + blur, k.d);
        tar = mix(tar, white, line*dash*(1. - smoothstep(0.15, 0.7, scale))*0.85);
        if country {
            let edge = 1. - smoothstep(0.06, 0.06 + blur, abs(k.d - 3.45));
            tar = mix(tar, white, edge*(1. - smoothstep(0.15, 0.7, scale))*0.7);
        }
    }
    let border = select(concrete, gravel, country);
    var c = mix(tar, border, smoothstep(TAR - blur, TAR + blur, k.d));
    if !country {
        // A kerb of pale stones, a dark gutter and a joint every metre.
        let kerb = smoothstep(TAR-0.02,TAR+0.02,k.d)*(1.-smoothstep(TAR+0.22,TAR+0.26,k.d));
        let joint = 1. - 0.45*step(fract(k.u), 0.03);
        c = mix(c, vec3(0.56,0.55,0.52)*joint, kerb*near);
        c *= 1. - 0.5*near*(1. - smoothstep(0.03, 0.14, abs(k.d - TAR + 0.08)));
    }
    c *= 0.94+0.11*noise(pos*0.6);
    return vec4(air(c*light(normalize(i.normal),i.world),i.world), alpha);
}

// The ground of a lot: paving or lawn.
fn lot(i: VertexOut) -> vec4<f32> {
    let pos = i.world.xz;
    var c = vec3(0.445,0.436,0.410)*0.86;
    if i.kind == 14u {
        c = mix(vec3(0.110,0.180,0.058), vec3(0.185,0.245,0.090), noise(pos*0.09));
        c *= laid(pos, GRASS, 4.);
    } else {
        c *= laid(pos, PAVING, 2.4)*(0.92+0.14*noise(pos*0.35));
    }
    return vec4(air(c*light(normalize(i.normal),i.world),i.world), 1.);
}

@fragment
fn fs_ground(i: VertexOut) -> @location(0) vec4<f32> {
    step_x = dpdx(i.world);
    step_y = dpdy(i.world);
    let ground = i.kind == 7u || i.kind == 14u;
    if (i.kind == 0u || i.kind == 4u || ground) && any(abs(i.local.xz) > i.size.xz) { discard; }
    if missing(i.color) { return i.color; }
    if i.kind == 1u || i.kind == 2u {
        return vec4(air(landscape(i),i.world),1.);
    }
    if ground { return lot(i); }
    if i.kind >= 64u { return road(i); }
    if i.kind == 13u {
        let edge = abs(i.local.xz)-i.size.xz+1.5;
        let d = length(max(edge,vec2(0.)))+min(max(edge.x,edge.y),0.);
        return vec4(i.color.rgb,i.color.a*(1.-smoothstep(-0.6,1.5,d)));
    }
    if i.kind == 4u {
        let uv = i.local.xz / i.size.xz;
        return vec4(i.color.rgb,i.color.a * (1.-smoothstep(0.35,1.,length(uv))));
    }
    return i.color;
}
