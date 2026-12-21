// All passes share a fixed orthographic view and world-space lighting.
struct Globals {
    view_proj: mat4x4<f32>,
    sun: vec4<f32>,     // xyz toward the sun, w intensity
    sky: vec4<f32>,     // w metres per pixel
    ground: vec4<f32>,
    focus: vec4<f32>, // xyz camera focus, w half height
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

fn air(c: vec3<f32>, pos: vec3<f32>) -> vec3<f32> {
    let distance = dot(g.focus.xyz-pos,vec3(0.711,0.53,0.462));
    let amount = smoothstep(-0.45,2.25,distance / max(g.focus.w,50.));
    return mix(c, vec3(0.43,0.54,0.68),0.018+amount*0.19*(1.-smoothstep(420.,1600.,g.focus.w)));
}

fn missing(c: vec4<f32>) -> bool {
    return all(c.rgb == vec3(0.8, 0., 0.8));
}

fn solid_position(v: VertexIn) -> vec3<f32> {
    var p = v.center + v.position * v.half_size;
    if v.kind >= 8u && v.kind <= 11u {
        let t = select(v.position.z,v.position.x,v.kind>=10u);
        p.y += select(-0.8,0.8,(v.kind & 1u)==1u)*t;
    }
    return p;
}

@vertex
fn vs_caster(v: VertexIn) -> @builtin(position) vec4<f32> {
    return sun_clip(solid_position(v));
}

@vertex
fn vs_main(v: VertexIn) -> VertexOut {
    var out = vertex(v, solid_position(v), v.normal);
    if v.kind == 5u || v.kind == 6u { out.contact = hash(v.center.xz); }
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
    if shell {
        let seed = i.contact;
        let detail = 1. - smoothstep(0.45, 2., g.sky.w);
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
    @location(7) shade: vec4<f32>, // linear rgb, surface: 0 plain, 1 kit wall, 2 glass, 3 plaster, 4 trim, 5 tile, 6 stucco, 7 modular brick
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
fn eye_direction() -> vec3<f32> {
    return -normalize(vec3(g.view_proj[0].z,g.view_proj[1].z,g.view_proj[2].z));
}

fn glazing(i: ModelOut, n: vec3<f32>, vis: f32) -> vec3<f32> {
    let along = select(i.local.x,i.local.z,abs(i.facade.x)>0.5);
    let pane = hash(vec2(floor(along/1.5),floor(i.height/3.)) + i.seed*41.);
    let level = fract(i.height/3.);
    let blind = pane > 0.72 && level > 0.58 && level < 0.85;
    let inside = select(vec3(0.012,0.026,0.032),vec3(0.23,0.19,0.13),blind);
    let view = eye_direction();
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
    let view = eye_direction();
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
    let xz = v.center.xz + rot * (p.xz * v.half_size.xz);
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

fn river(p: vec2<f32>, base: vec3<f32>) -> vec3<f32> {
    let bend = 20.*sin(p.x*0.008) + 8.*sin(p.x*0.021) + 4.*sin(p.x*0.031);
    let mid = (floor(p.y / 8000.)+1.) * 8000.-80.;
    let bank = abs(p.y - mid - bend) - 36. - 6.*sin(p.x*0.012)
        + 5.*(noise(p*0.08)-0.5) + 1.5*(noise(p*0.45)-0.5);
    let ripples = mix(noise(p*vec2(0.67,1.75)) + 0.6*noise(p*vec2(0.13,0.6)),0.8,smoothstep(0.4,3.,g.sky.w));
    let deep = mix(vec3(0.041,0.134,0.212), vec3(0.073,0.265,0.345),noise(p*0.014));
    var water = mix(deep,vec3(0.15,0.48,0.43),smoothstep(-19.,1.,bank));
    water += (ripples-0.8)*vec3(0.05,0.09,0.12) + 0.40*smoothstep(1.24,1.52,ripples);
    water *= mix(vec3(0.57,0.69,0.77),vec3(1.),visibility(vec3(p.x,0.,p.y),vec3(0.,1.,0.)));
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
        return vec4(air(landscape(i),i.world),1.);
    }
    if i.kind == 3u || i.kind == 7u || i.kind >= 16u {
        let pos = i.world.xz;
        let uv = select(i.local.zx,i.local.xz,i.size.x >= i.size.z);
        let d = abs(uv.y);
        let tile = fract(pos * 0.63);
        let seam = min(tile.x,tile.y)<0.023;
        let concrete = vec3(0.445,0.442,0.418)*select(1.,0.84,seam);
        let tar = vec3(0.145,0.155,0.165)*(0.91+0.16*noise(pos*0.44));
        let white = vec3(0.74,0.72,0.64);
        var c = select(tar,concrete,d>5.4);
        if i.kind == 7u {
            c = concrete*0.82;
            let edge = max(abs(uv.x),abs(uv.y));
            c *= 0.61+0.39*smoothstep(5.4,7.9,edge);
        } else if i.kind >= 16u {
            let mask = i.kind-16u;
            let q = abs(i.local.xz);
            let x = (mask & select(1u,2u,i.local.x>0.))!=0u;
            let z = (mask & select(4u,8u,i.local.z>0.))!=0u;
            c = concrete;
            if (q.x<5.4 || x) && (q.y<5.4 || z) && min(q.x,q.y)<5.4 {
                c=tar;
                if (x && abs(q.x-6.6)<0.9 && q.y<4.7 && fract(pos.y)>0.54) ||
                   (z && abs(q.y-6.6)<0.9 && q.x<4.7 && fract(pos.x)>0.54) {c=white;}
            }
        } else {
            if abs(d-5.4)<0.16 {c*=0.51;}
            if abs(d-4.92)<0.074 || (abs(d-2.53)<0.068 && fract(uv.x/6.)<0.45) { c=white; }
            if abs(d-0.122)<0.066 { c=vec3(0.71,0.51,0.18); }
        }
        c *= 0.88+0.22*noise(pos*3.);
        return vec4(air(c*light(normalize(i.normal),i.world),i.world),1.);
    }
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
