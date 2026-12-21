// All passes share a fixed orthographic view and world-space lighting.
struct Globals {
    view_proj: mat4x4<f32>,
    sun: vec4<f32>,     // xyz toward the sun, w intensity
    sky: vec4<f32>,     // w metres per pixel
    ground: vec4<f32>,
};
@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var<storage, read> heights: array<f32>;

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

fn light(n: vec3<f32>) -> vec3<f32> {
    let direct = max(dot(n, g.sun.xyz), 0.) * g.sun.w;
    return mix(g.ground.rgb, g.sky.rgb, n.y * 0.5 + 0.5) + direct * vec3(1., 0.94, 0.81);
}

fn missing(c: vec4<f32>) -> bool {
    return all(c.rgb == vec3(0.8, 0., 0.8));
}

@vertex
fn vs_main(v: VertexIn) -> VertexOut {
    var out = vertex(v, v.center + v.position * v.half_size, v.normal);
    if v.kind == 5u || v.kind == 6u { out.contact = hash(v.center.xz); }
    return out;
}

@fragment
fn fs_main(i: VertexOut) -> @location(0) vec4<f32> {
    if missing(i.color) { return i.color; }
    let n = i.normal;
    let y = i.local.y + i.size.y;
    let occlusion = mix(1., clamp(0.58 + y * 0.12, 0.58, 1.), select(i.contact,1.,i.kind >= 5u));
    var c = i.color.rgb;
    if i.kind == 5u || i.kind == 6u {
        let seed = i.contact;
        c *= 0.75 + seed * 0.36;
        let detail = 1. - smoothstep(0.45, 2., g.sky.w);
        if n.y > 0.5 {
            let edge = min(i.size.x - abs(i.local.x), i.size.z - abs(i.local.z));
            let roof = mix(vec3(0.29,0.31,0.30), c, 0.34);
            c = mix(c,roof, smoothstep(0.24,0.48,edge));
            if edge > 0.35 && edge < 0.7 { c *= 0.73; }
            let hatch = abs(i.local.xz - vec2((seed-0.5)*6., 2.));
            if all(hatch < vec2(1.65,1.1)) { c *= vec3(0.49,0.51,0.54); }
            if all(hatch < vec2(1.45,0.93)) { c += vec3(0.31); }
        } else {
            let x = i.local.x + i.local.z - 7. * (n.x+n.z);
            let uv = fract(vec2(x / 2.8, (i.local.y - i.size.y) / 3.));
            let glass = vec3(0.055,0.124,0.16) * (0.72 + 0.47*uv.y + 0.4*seed);
            let width = select(0.29,0.44,i.kind == 6u);
            if abs(uv.x-0.5) < width && abs(uv.y-0.54) < 0.28 {
                c = mix(c,glass,detail);
                if abs(uv.x-0.5)<0.016 { c += vec3(0.16*detail); }
            }
            if uv.y > 0.91 { c *= 1. - 0.33 * detail; }
        }
    }
    return vec4(c * light(n) * occlusion, i.color.a);
}

@vertex
fn vs_tree(v: VertexIn) -> VertexOut {
    let seed = hash(v.center.xz);
    let spin = seed * 6.28318;
    let rot = mat2x2<f32>(cos(spin),sin(spin),-sin(spin),cos(spin));
    let p = v.position;
    let xz = v.center.xz + rot * (p.xz * v.half_size.xz);
    let n = rot * v.normal.xz;
    var out = vertex(v,vec3(xz.x, v.center.y + p.y * v.half_size.y, xz.y),
                     vec3(n.x, v.normal.y, n.y));
    if !missing(v.color) {
        let leaf = mix(vec3(0.026,0.103,0.060),vec3(0.22,0.31,0.063), seed * seed);
        let trunk = length(p.xz) < 0.09 && p.y < 0.55;
        out.color = vec4(select(leaf * (0.47 + p.y*0.88),vec3(0.14,0.084,0.04),trunk),1.);
    }
    return out;
}

@fragment
fn fs_tree(i: VertexOut) -> @location(0) vec4<f32> {
    if missing(i.color) { return i.color; }
    let grain = noise((i.world.xz + i.world.y)*2.);
    return vec4(i.color.rgb * light(normalize(i.normal)) * (0.82 + grain*0.36),1.);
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

fn river(p: vec2<f32>, base: vec3<f32>) -> vec3<f32> {
    let bend = 20.*sin(p.x*0.008) + 8.*sin(p.x*0.021) + 4.*sin(p.x*0.031);
    let mid = (floor(p.y / 8000.)+1.) * 8000.-80.;
    let bank = abs(p.y - mid - bend) - 36. - 6.*sin(p.x*0.012)
        + 5.*(noise(p*0.08)-0.5) + 1.5*(noise(p*0.45)-0.5);
    let ripples = mix(noise(p*vec2(0.24,1.8)) + 0.6*noise(p*vec2(0.05,0.6)),0.8,smoothstep(0.4,3.,g.sky.w));
    let deep = mix(vec3(0.019,0.135,0.185), vec3(0.048,0.32,0.35),noise(p*0.014));
    var water = mix(deep,vec3(0.15,0.48,0.43),smoothstep(-13.,0.,bank));
    water += (ripples-0.8)*vec3(0.05,0.09,0.12) + 0.26*smoothstep(1.23,1.52,ripples);
    let beach = mix(vec3(0.69,0.63,0.41), base, smoothstep(0.,6.,bank));
    return mix(water,beach,smoothstep(-1.1,0.35,bank));
}

fn landscape(i: VertexOut) -> vec3<f32> {
    let p = i.world.xz;
    let scale = g.sky.w;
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
    c *= light(hill);
    let strategic = smoothstep(1.1,9.,scale);
    let tint = mix(vec3(1.),0.18 + i.color.rgb*3.4,0.09 + strategic*0.83);
    c *= tint;
    c = mix(c, vec3(0.24,0.32,0.34), alpine * strategic * 0.21);
    if i.kind == 2u {
        c *= vec3(0.87,0.97,0.94);
        let row = p.y - floor(p.y/8000.)*8000.;
        if row >= 7840. {
            let edge = smoothstep(0.,26.,min(row-7840.,8000.-row));
            c = river(p,mix(c / tint, c * vec3(0.67,0.87,0.72),edge));
        }
    }
    return c;
}

@fragment
fn fs_ground(i: VertexOut) -> @location(0) vec4<f32> {
    if (i.kind == 0u || i.kind == 4u) && any(abs(i.local.xz) > i.size.xz) { discard; }
    if missing(i.color) { return i.color; }
    if i.kind == 1u || i.kind == 2u {
        return vec4(landscape(i),1.);
    }
    if i.kind == 3u {
        let uv = select(i.local.zx, i.local.xz, i.size.x >= i.size.z);
        let d = abs(uv.y);
        var asphalt = mix(vec3(0.087,0.098,0.11),vec3(0.39,0.38,0.35),smoothstep(5.4,5.6,d));
        if abs(d-5.5)<0.24 { asphalt *= 0.53; }
        if abs(d-4.84)<0.1 || (d<0.1 && fract(uv.x/6.)<0.52) { asphalt += vec3(0.51,0.46,0.31); }
        return vec4(asphalt * (0.86+0.23*noise(i.world.xz*2.)),1.);
    }
    if i.kind == 4u {
        let uv = i.local.xz / i.size.xz;
        return vec4(i.color.rgb,i.color.a * (1.-smoothstep(0.35,1.,length(uv))));
    }
    return i.color;
}
