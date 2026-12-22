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

// Project along the sun onto a horizontal plane. Snap the origin to
// the shadow texel grid to keep still objects stable while panning.
fn sun_clip(world: vec3<f32>) -> vec4<f32> {
    let radius = max(55., g.focus.w * 2.5);
    let step = 2.*radius / g.ground.w;
    let slant = g.sun.xz / g.sun.y;
    let origin = round((g.focus.xz-g.focus.y*slant) / step)*step;
    let uv = (world.xz - world.y*slant - origin) / radius;
    return vec4(uv.x,-uv.y,0.5 - (world.y-g.focus.y)/4096.,1.);
}

fn visibility(world: vec3<f32>, n: vec3<f32>) -> f32 {
    if g.focus.w >= 620. { return 1.; }
    let clip = sun_clip(world + n * (0.024 + g.focus.w*0.00085));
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
    return ambient * mix(vec3(0.66,0.73,0.88),vec3(0.93),vis) + direct*vec3(1.28,1.15,1.01);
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
    return mix(c, horizon(to / max(d, 1e-3)), max(0.02 + 0.9*haze, edge));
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
    var c = sky(dir);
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

// Movers use kinds 40 to 43 in the low byte: car bodies, walkers, car cabins
// and walker heads. The high bits are a `roads::Hop`.
fn is_mover(kind: u32) -> bool { return (kind & 255u) >= 40u && (kind & 255u) <= 43u; }
fn is_walker(kind: u32) -> bool { return (kind & 1u) == 1u; }

struct Mover {
    t: f32,       // the way through the cell, 0 to 1
    id: f32,      // stable index of the car or walker in its stream
    shown: bool,
};

// Cars and walkers of a stream keep their distance and take the same time for
// every cell. A cell's place in the stream delays it, so a mover leaves one
// cell as it enters the next. Ambient only: no simulated trips.
fn mover(v: VertexIn) -> Mover {
    let hop = v.kind >> 8u;
    let speed = select(8.5, 1.3, is_walker(v.kind));
    let gap = max(v.contact, 16.) / 16.;
    let stream = f32((hop >> 20u) & 15u) + select(0., 16., is_walker(v.kind));
    let x = g.forward.w*speed/16. + hash(vec2(stream, 3.))*gap - f32((hop >> 8u) & 4095u);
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
    let lane = select(1.95, 4.75, is_walker(v.kind));
    let middle = v.center.xz + c.at + right*lane;
    var local = v.position * v.half_size * size;
    if (v.kind & 255u) == 42u { local.x -= 0.3*size; }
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

const PAINTS = array<vec3<f32>, 8>(
    vec3(0.80,0.79,0.76), vec3(0.015,0.017,0.02), vec3(0.39,0.42,0.45), vec3(0.33,0.025,0.026),
    vec3(0.028,0.08,0.22), vec3(0.57,0.45,0.27), vec3(0.075,0.10,0.046), vec3(0.80,0.79,0.76));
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
        let group = (v.kind & 255u) - 40u;
        if !missing(v.color) && group < 2u {
            let pick = hash(vec2(mover(v).id, f32((v.kind >> 28u) + 16u*group)));
            if group == 0u {
                out.color = vec4(PAINTS[u32(pick * 7.99)], 1.);
            } else {
                out.color = vec4(SHIRTS[u32(pick * 5.99)], 1.);
            }
        }
    }
    return out;
}

fn facade_color(seed: f32, homes: bool) -> vec3<f32> {
    if seed < 0.16 { return vec3(0.49,0.31,0.23); }
    let stone = mix(vec3(0.57,0.48,0.41),vec3(0.86,0.83,0.74),seed);
    let stucco = mix(vec3(0.32,0.38,0.42),vec3(0.78,0.78,0.73),seed);
    return select(stucco,stone,homes);
}

@fragment
fn fs_main(i: VertexOut) -> @location(0) vec4<f32> {
    if missing(i.color) { return i.color; }
    let n = i.normal;
    let shell = i.kind==5u || i.kind==6u;
    let y = i.local.y + i.size.y;
    var occlusion = mix(1., clamp(0.60 + y*0.13,0.60,1.),select(i.contact,1.,shell));
    var c = i.color.rgb;
    if i.kind == 16u {
        // The same tiles as the model's roof.
        if i.contact < 0.35 { c = vec3(0.11,0.16,0.19); }
        occlusion = 1.;
    }
    if shell {
        let seed = i.contact;
        let detail = 1. - smoothstep(0.45, 2., scale_at(i.world));
        let homes = i.kind == 5u;
        c = facade_color(seed, homes);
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

// All models use a shared array of mipmapped materials.
// Instances hold the turned bounds' centre and a quarter turn in `kind`.
struct ModelIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(7) shade: vec4<f32>, // linear rgb, surface: 0 plain, 1 kit wall, 2 glass, 3 plaster, 4 trim, 5 tile, 6 stucco, 7 modular brick, 8 painted
    @location(8) uv_layer: vec3<f32>,
    @location(9) tangent: vec4<f32>,
    @location(2) center: vec3<f32>,
    @location(3) contact: f32,
    @location(4) half_size: vec3<f32>,
    @location(5) color: vec4<f32>,
    @location(6) kind: u32,
};

struct ModelOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) color: vec4<f32>,
    @location(2) world: vec3<f32>,
    @location(3) shade: vec4<f32>,
    @location(4) @interpolate(flat) seed: f32,
    @location(5) height: f32,
    @location(6) local: vec3<f32>,  // model space, before the turn
    @location(7) facade: vec3<f32>, // model-space normal
    @location(8) @interpolate(flat) extent: vec3<f32>, // model-space half size
    @location(9) uv_layer: vec3<f32>,
    @location(10) tangent: vec4<f32>,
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
    // Same seed as the distant block, so the wall colour holds across detail levels.
    let extent = select(v.half_size, v.half_size.zyx, (v.kind & 1u) == 1u);
    return ModelOut(g.view_proj * vec4(world, 1.), turn(v.normal, v.kind), v.color, world,
                    v.shade, hash(v.center.xz), v.position.y + v.half_size.y,
                    v.position, v.normal, extent, v.uv_layer, vec4(turn(v.tangent.xyz,v.kind), v.tangent.w));
}

// The kit's side and back walls are blank party walls. A quiet grid of whole
// windows lets a home read as housing on both faces the camera sees.
fn party_windows(i: ModelOut, c: vec3<f32>) -> vec3<f32> {
    if i.facade.z > 0.5 || abs(i.facade.y) > 0.5 { return c; }
    let side = abs(i.facade.x) > 0.5;
    let along = select(i.local.x, i.local.z, side);
    let width = select(i.extent.x, i.extent.z, side);
    let bay = round(along / 3.2);
    let row = floor((i.height - 0.6) / 3.4);
    if abs(bay)*3.2 + 1.3 > width || row < 1. || row*3.4 + 4. > i.extent.y*2. - 0.8 { return c; }
    let uv = vec2(along - bay*3.2, i.height - 2.5 - row*3.4);
    let edge = min(0.62 - abs(uv.x), 0.78 - abs(uv.y));
    if edge < -0.09 { return c; }
    if edge < 0. { return c * 0.62; }
    let pane = hash(vec2(bay, row) + i.seed*19.);
    return mix(vec3(0.038,0.078,0.105),vec3(0.16,0.24,0.28),i.seed) * (0.8 + 0.4*pane + 0.15*uv.y);
}

// Orthographic view direction, taken from the depth row of the camera matrix.
// Toward the eye from a world point. The camera has perspective, so the
// direction differs per fragment.
fn eye_direction(world: vec3<f32>) -> vec3<f32> {
    return normalize(g.eye.xyz - world);
}

fn glazing(i: ModelOut, n: vec3<f32>, vis: f32) -> vec3<f32> {
    let along = select(i.local.x,i.local.z,abs(i.facade.x)>0.5);
    let pane = hash(vec2(floor(along/1.5),floor(i.height/3.)) + i.seed*41.);
    let level = fract(i.height/3.);
    let blind = pane > 0.72 && level > 0.58 && level < 0.85;
    let inside = select(vec3(0.012,0.026,0.032),vec3(0.23,0.19,0.13),blind);
    let view = eye_direction(i.world);
    let ray = reflect(-view,n);
    let fresnel = 0.12+0.88*pow(1.-clamp(dot(n,view),0.,1.),5.);
    // Approximate the reflected skyline in world space. Higher panes see more sky.
    let u = dot(i.world.xz,vec2(-ray.z,ray.x));
    let horizon = 3.+12.*hash(vec2(floor(u/5.),i.seed));
    let sky = smoothstep(horizon-2.,horizon+5.,i.height);
    let env = mix(vec3(0.075,0.14,0.17),vec3(0.41,0.63,0.79),sky);
    let reflection = env*(0.63+0.58*pane+0.29*n.z+0.35*noise(vec2(u,i.height)*0.3));
    let glare = pow(max(dot(ray,g.sun.xyz),0.),80.)*vis;
    return vec3(1.,0.85,0.69)*glare + inside*(0.58+0.38*vis) + reflection*(fresnel+0.13)*(0.7+0.3*vis);
}

@fragment
fn fs_model(i: ModelOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let layer = i32(round(i.uv_layer.z));
    let uv = i.uv_layer.xy;
    // Sample before divergent material branches so derivatives select the right mip.
    let base = textureSample(albedo_ao,material_filter,uv,max(layer,0));
    let detail = textureSample(normal_rm,material_filter,uv,max(layer,0));
    if missing(i.color) { return i.color; }
    let geometric = normalize(i.normal)*select(-1.,1.,front);
    let vis = visibility(i.world,geometric);
    let surface = u32(round(i.shade.a));
    let contact = mix(0.56,1.,smoothstep(0.,2.7,i.height));
    if surface == 2u {
        return vec4(air(glazing(i,geometric,vis)*contact,i.world),1.);
    }
    var c = i.shade.rgb;
    if surface == 1u || surface == 7u {
        // Keep the brick bond and mortar visible under the district tint.
        let tint = mix(vec3(1.6,1.2,0.93),vec3(3.05,4.2,5.15),i.seed);
        c = base.rgb*tint;
        if surface == 1u { c = party_windows(i,c); }
    } else if surface == 3u || surface == 6u {
        c = facade_color(i.seed,surface != 6u)*(0.42+base.rgb*2.55);
    } else if surface == 4u {
        if i.seed < 0.28 { c = vec3(0.12,0.21,0.21); }
        if i.seed > 0.72 { c = vec3(0.22,0.13,0.075); }
    } else if surface == 5u {
        if i.seed < 0.35 { c = vec3(0.11,0.16,0.19); }
        c *= 0.82 + 0.32*noise(i.local.xz*4.);
    } else if surface == 8u {
        c *= 0.42+base.rgb*2.55;
    } else if layer >= 0 {
        c = mix(c,base.rgb*1.6,0.64);
    }
    var n = geometric;
    var ao = 1.;
    var rough = 0.8;
    var metal = 0.;
    if layer >= 0 {
        let t = normalize(i.tangent.xyz - geometric*dot(i.tangent.xyz,geometric));
        let b = cross(geometric,t)*i.tangent.w;
        let xy = detail.rg*2.-1.;
        n = normalize(t*xy.x+b*xy.y+geometric*sqrt(max(0.01,1.-dot(xy,xy))));
        ao = base.a;
        rough = clamp(detail.b,0.15,1.);
        metal = detail.a;
    }
    let view = eye_direction(i.world);
    let h = normalize(g.sun.xyz + view);
    let spec = pow(max(dot(n,h),0.),mix(160.,5.,rough*rough));
    let f0 = mix(vec3(0.04),c,metal);
    let sun = spec*vis*max(0.,dot(g.sun.xyz,n))*(1.-rough)*3.;
    let ambient = vec3(0.32,0.46,0.6)*(0.3+0.5*n.y)*(1.-rough*0.8);
    let lit = c*(1.-metal)*diffuse(n,vis) + f0*(sun+ambient);
    return vec4(air(lit*ao*contact,i.world),1.);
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
        let leaf = mix(vec3(0.018,0.066,0.036),vec3(0.15,0.235,0.046),seed*seed);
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
    let grain = noise((i.world.xz + i.world.y)*3.5);
    let sunlight = normalize(i.normal + (grain-0.5)*vec3(0.8,0.9,-0.8));
    return vec4(air(i.color.rgb * light(sunlight,i.world) * (0.40 + grain*1.20),i.world),1.);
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
    let fine = (noise(p*2.3)-0.5) * (1.-smoothstep(0.18,0.85,scale));
    let m = 0.47*broad + 0.34*grove + 0.19*clumps;
    let alpine = smoothstep(350., 1000., i.world.y);
    let meadow = mix(vec3(0.145,0.243,0.077),vec3(0.47,0.408,0.15),smoothstep(0.35,0.8,m));
    let woods = mix(vec3(0.018,0.086,0.064),vec3(0.095,0.18,0.069),clumps);
    let forest = smoothstep(0.43,0.61, m + 0.13*alpine + 0.055*grain);
    let rock = smoothstep(0.315,0.46,slope+0.053*grain+0.053*(grove-0.5));
    var c = mix(meadow, woods, forest * (0.72+0.28*smoothstep(1.,4.,scale)));
    c = mix(c,vec3(0.36,0.31,0.235) * (0.68+clumps*0.75),rock);
    c *= 0.88 + 0.28*clumps + 0.32*grain + 0.43*fine;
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
    let tile = fract(pos * 0.63);
    let near = 1. - smoothstep(0.08, 0.35, scale);
    let seam = select(0., 0.16*near, min(tile.x,tile.y) < 0.023);
    let concrete = vec3(0.445,0.442,0.418)*(1. - seam);
    var tar = vec3(0.145,0.155,0.165)*(0.91+0.16*noise(pos*0.44));
    if works {
        tar = vec3(0.30,0.205,0.115)*(0.75+0.5*noise(pos*0.9));
        let c = tar*(0.88+0.22*noise(pos*3.));
        return vec4(air(c*light(normalize(i.normal),i.world),i.world), alpha);
    }
    let gravel = vec3(0.32,0.29,0.22)*(0.8+0.4*noise(pos*1.7));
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
    c *= 1. - 0.45*near*(1. - smoothstep(0.1, 0.22, abs(k.d - TAR)));
    c *= 0.88+0.22*noise(pos*3.);
    return vec4(air(c*light(normalize(i.normal),i.world),i.world), alpha);
}

// The ground of a lot: paving, lawn or a drive.
fn lot(i: VertexOut) -> vec4<f32> {
    let pos = i.world.xz;
    let scale = scale_at(i.world);
    var c = vec3(0.445,0.442,0.418)*0.80;
    if i.kind == 14u {
        let blades = (noise(pos*2.6)-0.5)*(1. - smoothstep(0.1,0.7,scale));
        c = mix(vec3(0.115,0.205,0.052), vec3(0.20,0.275,0.085), noise(pos*0.09));
        c *= 0.9 + 0.5*blades + 0.12*noise(pos*0.5);
    } else if i.kind == 15u {
        c = vec3(0.40,0.375,0.32)*(0.85+0.2*noise(pos*2.));
    } else {
        let tile = fract(pos*0.63);
        if min(tile.x,tile.y) < 0.023 { c *= 1. - 0.16*(1. - smoothstep(0.08,0.35,scale)); }
        c *= 0.88+0.22*noise(pos*3.);
    }
    return vec4(air(c*light(normalize(i.normal),i.world),i.world), 1.);
}

@fragment
fn fs_ground(i: VertexOut) -> @location(0) vec4<f32> {
    let ground = i.kind == 7u || i.kind == 14u || i.kind == 15u;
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
