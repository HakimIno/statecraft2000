// Everything that stands or lies in the scene. The globals and the light come
// from `render/globals.wgsl` and `render/light.wgsl`, the water from
// `render/water.wgsl` and the land from `render/land.wgsl`, joined to this.
// The ground at each corner of a cell, the level of water there and which way
// it moves. Matches `terrain::GRID` and `terrain::WAYS`.
@group(0) @binding(1) var<storage, read> heights: array<vec4<f32>>;
// One shape of the road surface. Matches `Shape` in `roads/surface.rs`, which
// tells what the numbers mean.
struct Shape {
    ends: vec4<f32>,
    more: vec4<f32>,
    look: vec4<f32>,
    bed: vec4<f32>,
};
@group(0) @binding(2) var<storage, read> shapes: array<Shape>;
// What each cell is, by its middle. Matches `Atlas::facts`.
@group(0) @binding(3) var<storage, read> facts: array<u32>;
// How close buildings stand, four cells to a number. Matches `Town::cells`.
@group(0) @binding(4) var<storage, read> towns: array<u32>;
// Three rows of a matrix for each bone, by the moments of all recordings of people.
@group(0) @binding(5) var<storage, read> poses: array<vec4<f32>>;
const BONES = 22u;
@group(2) @binding(0) var albedo_ao: texture_2d_array<f32>;
@group(2) @binding(1) var normal_rm: texture_2d_array<f32>;
@group(2) @binding(2) var material_filter: sampler;
// The clips on video walls, a layer for each.
@group(2) @binding(3) var wide_clips: texture_2d_array<f32>;
@group(2) @binding(4) var tall_clips: texture_2d_array<f32>;
// High-resolution (1024 px) core building, roof, timber, masonry and yard arrays.
@group(2) @binding(5) var albedo_ao_hi: texture_2d_array<f32>;
@group(2) @binding(6) var normal_rm_hi: texture_2d_array<f32>;
// The boards of shops, a sheet for each country.
@group(2) @binding(9) var signs: texture_2d_array<f32>;

// The low half of `kind` tells what it is, and the high half how far it is
// turned about the vertical. `half_size` is measured before the turn.
struct VertexIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) center: vec3<f32>,
    @location(3) contact: f32,
    @location(4) half_size: vec3<f32>,
    @location(5) color: vec4<f32>,
    @location(6) kind: u32,
};

// Positions are invariant: depth is drawn before colour and must match.
struct VertexOut {
    @builtin(position) @invariant clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) color: vec4<f32>,
    @location(2) world: vec3<f32>,
    @location(3) local: vec3<f32>, // before the turn
    @location(4) @interpolate(flat) kind: u32,
    @location(5) @interpolate(flat) size: vec3<f32>,
    @location(6) @interpolate(flat) contact: f32,
    @location(7) @interpolate(flat) turn: f32,
};

fn vertex(v: VertexIn, pos: vec3<f32>, n: vec3<f32>, local: vec3<f32>) -> VertexOut {
    return VertexOut(g.view_proj * vec4(pos, 1.), n, v.color, pos, local,
                     v.kind & 0xffffu, v.half_size, v.contact, angle(v.kind));
}

fn angle(kind: u32) -> f32 { return f32(kind >> 16u)*(6.2831853/65536.); }

// From the south toward the east. Matches `scene::turned`.
fn turned(p: vec3<f32>, by: f32) -> vec3<f32> {
    let s = sin(by);
    let c = cos(by);
    return vec3(p.x*c + p.z*s, p.y, p.z*c - p.x*s);
}

// Layers of the shared materials, in the order of `material_maps.rs`.
const SMOOTH: u32 = 0u;
const TILES: u32 = 6u;
const SLATE: u32 = 7u;
const SEAM: u32 = 8u;
const CORRUGATED: u32 = 9u;
const GRAVEL: u32 = 10u;
const PAVING: u32 = 11u;
const CAST: u32 = 16u;
const GRASS: u32 = 17u;
const ASPHALT: u32 = 18u;
const PAINTED: u32 = 20u;
const PANEL: u32 = 21u;
const FELT: u32 = 22u;
const RIBBED: u32 = 30u;
const PLATING: u32 = 31u;
const CONTAINER: u32 = 32u;
const YARD: u32 = 33u;
const GIRDER: u32 = 34u;
const PLAZA: u32 = 35u;
// The first of the sidewalks, one for each country.
const FLAGS: u32 = 36u;
const CLAPBOARD: u32 = 40u;
const SHINGLE: u32 = 41u;
const FACING: u32 = 42u;
const SLAT: u32 = 44u;
const METAL: u32 = 45u;
const GRILLE: u32 = 46u;
// Boughs in winter, for the cards of a crown.
const TWIGS: u32 = 47u;
// Poured broom-finished exterior concrete floor, driveway and courtyard slab.
const SLAB: u32 = 49u;
// From here on what the sea has worn: see `weathered`.
const SEAWALL: u32 = 50u;
const RUSTED: u32 = 52u;
const LINES: u32 = 56u;
const LAST_MATERIAL: u32 = 56u;

// Maps a `MATERIALS` index to its texture array slot (bit 7 = 1024 px array).
// Verified by unit test against `material_maps::SLOTS`.
const MATERIAL_SLOT = array<u32, 57>(
    0u, 128u, 129u, 130u, 131u, 132u, 133u, 134u, 135u, 136u,
    137u, 138u, 1u, 2u, 139u, 140u, 141u, 142u, 143u, 3u,
    144u, 145u, 146u, 4u, 5u, 6u, 7u, 147u, 148u, 149u,
    150u, 8u, 9u, 151u, 10u, 11u, 12u, 13u, 14u, 15u,
    152u, 153u, 154u, 155u, 156u, 157u, 16u, 17u, 18u, 158u,
    159u, 160u, 19u, 20u, 21u, 22u, 23u
);

fn sample_albedo(uv: vec2<f32>, layer: u32, gx: vec2<f32>, gy: vec2<f32>) -> vec4<f32> {
    let slot = MATERIAL_SLOT[min(layer, LAST_MATERIAL)];
    if (slot & 128u) != 0u {
        return textureSampleGrad(albedo_ao_hi, material_filter, uv, slot & 127u, gx, gy);
    }
    return textureSampleGrad(albedo_ao, material_filter, uv, slot, gx, gy);
}

fn sample_surface(uv: vec2<f32>, layer: u32, gx: vec2<f32>, gy: vec2<f32>) -> vec4<f32> {
    let slot = MATERIAL_SLOT[min(layer, LAST_MATERIAL)];
    if (slot & 128u) != 0u {
        return textureSampleGrad(normal_rm_hi, material_filter, uv, slot & 127u, gx, gy);
    }
    return textureSampleGrad(normal_rm, material_filter, uv, slot, gx, gy);
}

// How a world point moves from pixel to pixel. Set first in a fragment
// shader, so a texture can be read inside a branch.
var<private> step_x: vec3<f32>;
var<private> step_y: vec3<f32>;

// A material laid flat on the ground, one on average. Its occlusion is in it.
fn laid(p: vec2<f32>, layer: u32, metres: f32) -> vec3<f32> {
    let t = sample_albedo(p/metres, layer, step_x.xz/metres*0.75, step_y.xz/metres*0.75);
    return t.rgb*2.*t.a;
}

// The same with its bumps: how it leans along and across, in place of a normal.
struct Course {
    colour: vec3<f32>,
    lean: vec2<f32>,
};

// A material laid along a road: `at` are metres along and across, and `way` where
// along lies on the map.
fn paved(at: vec2<f32>, way: vec2<f32>, layer: u32, metres: f32) -> Course {
    let across = vec2(-way.y, way.x);
    let gx = vec2(dot(step_x.xz, way), dot(step_x.xz, across))/metres*0.75;
    let gy = vec2(dot(step_y.xz, way), dot(step_y.xz, across))/metres*0.75;
    let t = sample_albedo(at/metres, layer, gx, gy);
    let b = sample_surface(at/metres, layer, gx, gy).rg*2. - 1.;
    // Images run downward and their normals upward.
    return Course(t.rgb*2.*t.a, way*b.x - across*b.y);
}

// Grass without a visible repeat: two sizes at two angles, with micro-normal relief.
fn turf_course(p: vec2<f32>) -> Course {
    let turn = mat2x2<f32>(0.788, 0.616, -0.616, 0.788);
    let q = turn*p;
    let part = smoothstep(0.32, 0.68, noise(q*0.21));
    let gx_a = step_x.xz*(0.75/3.0);
    let gy_a = step_y.xz*(0.75/3.0);
    let gx_b = turn*step_x.xz*(0.75/4.6);
    let gy_b = turn*step_y.xz*(0.75/4.6);
    let a = sample_albedo(p/3.0, GRASS, gx_a, gy_a);
    let b = sample_albedo(q/4.6 + 0.37, GRASS, gx_b, gy_b);
    let sa = sample_surface(p/3.0, GRASS, gx_a, gy_a).rg*2. - 1.;
    let sb = sample_surface(q/4.6 + 0.37, GRASS, gx_b, gy_b).rg*2. - 1.;
    let sb_world = vec2(0.788*sb.x - 0.616*sb.y, 0.616*sb.x + 0.788*sb.y);
    let t = mix(a, b, part);
    let lean = mix(vec2(sa.x, -sa.y), vec2(sb_world.x, -sb_world.y), part);
    return Course(t.rgb*2.*t.a, lean);
}

// What a lawn shows from where its blades are finer than a pixel, about 1. Their mean
// is one flat colour. So the same picture lies there once more, larger the farther one
// looks, as the tufts and patches of a real lawn. While the view draws back one size
// gives way to the next.
fn grass_from_afar(p: vec2<f32>) -> vec3<f32> {
    let far = max(log2(length(step_x.xz)/0.009), 1.);
    let size = floor(far);
    let next = smoothstep(0.25, 0.75, far - size);
    if next <= 0. { return grass_of(p, size); }
    if next >= 1. { return grass_of(p, size + 1.); }
    return mix(grass_of(p, size), grass_of(p, size + 1.), next);
}

fn grass_of(p: vec2<f32>, size: f32) -> vec3<f32> {
    let by = 2.4*size;
    let turn = mat2x2<f32>(cos(by), sin(by), -sin(by), cos(by))*(exp2(-size)/3.0);
    let at = turn*p + 0.19*size;
    let gx = turn*step_x.xz*0.8;
    let gy = turn*step_y.xz*0.8;
    let t = sample_albedo(at, GRASS, gx, gy);
    // Only the lines of it, or its spots would show how often it repeats.
    let spots = sample_albedo(at, GRASS, gx*24., gy*24.);
    return clamp(0.85*t.rgb*t.a/(spots.rgb*spots.a) + 0.15, vec3(0.4), vec3(1.8));
}

fn turf_at(p: vec2<f32>) -> vec3<f32> {
    return turf_course(p).colour;
}

// Boxes that climb along their length, and the roads on a cell and on a piece of
// a bridge. Match `render.rs`.
const SLOPING: u32 = 17u;
// A video wall from afar. Matches `render.rs`.
const SCREEN: u32 = 18u;
// The head of a street lamp, which shines after dark.
const LANTERN: u32 = 19u;
// The squares of a zone, each with a firm edge.
const LOT: u32 = 20u;
// The slab under a building.
const FORECOURT: u32 = 21u;
// Poured-concrete boxes (outdoor house steps, parapets).
const CONCRETE_BOX: u32 = 22u;
// Models that bend along a piece of road: stretched to its width, or beside it.
const BENT: u32 = 23u;
const BESIDE: u32 = 24u;
// The lawn and the beds within the walls of a garden.
const GARDEN: u32 = 25u;
const ROAD: u32 = 64u;
const DECK: u32 = 65u;

fn missing(c: vec4<f32>) -> bool {
    return all(c.rgb == vec3(0.8, 0., 0.8));
}

struct Placed {
    pos: vec3<f32>,
    normal: vec3<f32>,
};

// A box before its turn, around its own middle.
fn solid_position(v: VertexIn) -> Placed {
    let kind = v.kind & 0xffffu;
    var q = v.position * v.half_size;
    var n = v.normal;
    if kind == SLOPING {
        // A part of a bridge climbs along its length.
        q.y += v.contact*q.z;
        if n.y != 0. { n = normalize(vec3(0., n.y, -v.contact*n.y)); }
    }
    if kind == 16u {
        // A distant roof: the top closes to a ridge along the longer side.
        let across = v.half_size.x < v.half_size.z;
        if v.position.y > 0. {
            if across { q.x = 0.; } else { q.z = 0.; }
        }
        let half = select(v.half_size.z, v.half_size.x, across);
        if across && abs(n.x) > 0.5 { n = normalize(vec3(n.x*v.half_size.y*2., half, 0.)); }
        if !across && abs(n.z) > 0.5 { n = normalize(vec3(0., half, n.z*v.half_size.y*2.)); }
    }
    return Placed(q, n);
}

// Light that runs along a line of lamps, `run` metres from its start. Each
// building has a colour of its own.
fn running(run: f32, show: u32) -> vec3<f32> {
    var tones = array(vec3(0.10,0.75,1.00), vec3(1.00,0.52,0.10), vec3(1.00,0.12,0.45),
                      vec3(0.15,0.95,0.55), vec3(0.45,0.30,1.00));
    let a = tones[show % 5u];
    let b = tones[(show/5u + show + 1u) % 5u];
    let wave = 0.5 + 0.5*sin(run*0.16 - g.forward.w*0.9);
    let pulse = pow(0.5 + 0.5*sin(run*0.42 - g.forward.w*3.1), 6.);
    return (mix(a, b, wave)*(1. + 0.5*wave) + vec3(0.45)*pulse)*g.lamps.w;
}

// What a video wall shows at a place on its clip, which starts at the top left.
// `step_u` and `step_v` tell how the place moves from pixel to pixel.
fn clip_at(uv: vec2<f32>, show: u32, tall: bool, step_u: vec2<f32>, step_v: vec2<f32>) -> vec3<f32> {
    let size = select(vec2(256.,144.), vec2(144.,256.), tall);
    // A wall may show a clip several times over, without a seam between them.
    let at = clamp(fract(uv), 0.5/size, 1. - 0.5/size);
    var c: vec3<f32>;
    if tall {
        c = textureSampleGrad(tall_clips, material_filter, at, show % textureNumLayers(tall_clips), step_u, step_v).rgb;
    } else {
        c = textureSampleGrad(wide_clips, material_filter, at, show % textureNumLayers(wide_clips), step_u, step_v).rgb;
    }
    // Up close the picture falls apart into its lamps.
    let wide = max(length(step_u*size), length(step_v*size));
    let close = 1. - smoothstep(0.16, 0.42, wide);
    if close > 0. {
        let lamp = 1. - smoothstep(0.24, 0.52, length(fract(uv*size) - 0.5));
        c *= mix(1., 0.22 + 1.35*lamp, close);
    }
    return c*screenlight();
}

// Whole walls of lamps. A building that is one screen shows a clip, or light
// that this shader draws: it has no pixels, so it stays sharp at any size. `u`
// goes around the building and comes back to its start after every whole number,
// `v` runs from the roof, 0, to the foot, 1. Repeats of `size` metres.
const SHOWS: u32 = 8u;

// Noise that repeats after `around` steps along x.
fn looped(p: vec2<f32>, around: f32) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f*f*(3. - 2.*f);
    let a = i.x - around*floor(i.x/around);
    let b = (a + 1.) - around*floor((a + 1.)/around);
    return mix(mix(hash(vec2(a, i.y)), hash(vec2(b, i.y)), u.x),
               mix(hash(vec2(a, i.y + 1.)), hash(vec2(b, i.y + 1.)), u.x), u.y);
}

fn rainbow(t: f32, base: vec3<f32>, swing: vec3<f32>, phase: vec3<f32>) -> vec3<f32> {
    return base + swing*cos(6.2832*(t + phase));
}

// Bands of silk that fold over each other.
fn silk(u: f32, v: f32, t: f32, seed: f32) -> vec3<f32> {
    let a = 6.2832*u;
    let fold = v*3.1 + 0.55*sin(a + t*0.5 + seed) + 0.32*sin(2.*a - t*0.37 + v*5.) + 0.16*sin(3.*a + t*0.61 - v*9.);
    let shade = 0.62 + 0.38*sin(fold*9. + 1.4*sin(a + v*4. + t*0.3));
    let tone = rainbow(fold*0.23 + seed*0.13, vec3(0.52,0.30,0.46), vec3(0.48,0.32,0.40), vec3(0.02,0.36,0.62));
    let edge = pow(0.5 + 0.5*sin(fold*9. + 1.2), 14.);
    return max(tone, vec3(0.))*shade*1.15 + vec3(0.9,0.75,0.6)*edge*0.55;
}

// Mountains in mist behind each other, under a large sun.
fn mountains(u: f32, v: f32, t: f32, seed: f32, wide: f32) -> vec3<f32> {
    let dusk = step(0.5, fract(seed*0.37));
    var c = mix(mix(vec3(0.01,0.13,0.30), vec3(0.26,0.03,0.18), dusk), mix(vec3(0.20,0.68,0.74), vec3(1.0,0.42,0.14), dusk), smoothstep(0., 0.62, v));
    let sun = vec2((fract(u + 0.5) - 0.5)*wide, v - 0.27 - 0.02*sin(t*0.2));
    let disc = length(sun);
    c = mix(c, mix(vec3(1.0,0.90,0.55), vec3(1.0,0.30,0.12), dusk), smoothstep(0.125, 0.118, disc));
    c += vec3(0.5,0.32,0.14)*exp(-disc*7.)*0.6;
    for (var k = 0; k < 5; k++) {
        let f = f32(k);
        let many = 5. + 2.*f;
        let x = u*many;
        let high = 0.40 + 0.125*f - 0.20*looped(vec2(x, f*7. + seed), many) - 0.07*looped(vec2(x*3., f*3.), many*3.)
            - 0.022*looped(vec2(x*9., f), many*9.);
        let rock = mix(mix(vec3(0.16,0.52,0.56), vec3(0.78,0.26,0.20), dusk), mix(vec3(0.00,0.07,0.12), vec3(0.09,0.01,0.07), dusk), f/4.);
        let below = smoothstep(high, high + 0.006, v);
        let mist = 0.42*smoothstep(high + 0.02, high + 0.17, v)*looped(vec2(u*4., v*9. - t*0.05 + f), 4.);
        c = mix(c, mix(rock, vec3(0.80,0.88,0.84), mist*(0.8 - f*0.15)), below);
    }
    return c;
}

// Fish of light that swim around the building through deep water.
fn shoal(u: f32, v: f32, t: f32, seed: f32, size: vec2<f32>) -> vec3<f32> {
    var c = mix(vec3(0.02,0.46,0.62), vec3(0.00,0.04,0.17), smoothstep(0., 1., v));
    // Light that falls in from above.
    let ray = pow(0.5 + 0.5*sin(6.2832*(u*5.) + 2.*v + 0.5*t), 3.)*pow(0.5 + 0.5*sin(6.2832*u*3. - 0.4*t), 2.);
    c += vec3(0.25,0.75,0.75)*ray*exp(-v*2.6)*0.8;
    let web = abs(sin(6.2832*u*4. + 2.*sin(v*17. + t*0.8)) + sin(v*31. - t*0.6 + 2.*sin(6.2832*u*3. + t*0.4)));
    c += vec3(0.10,0.42,0.44)*exp(-web*5.)*(1. - v*0.7);
    let tall = size.y/size.x;
    for (var k = 0; k < 9; k++) {
        let f = f32(k);
        let big = select(0.055, 0.15, k == 0)*(0.8 + 0.5*hash(vec2(f, seed)));
        let speed = (0.020 + 0.03*hash(vec2(f, 3.)))*select(1., 0.55, k == 0);
        let way = select(-1., 1., hash(vec2(f + 3., seed)) > 0.4);
        let y = 0.10 + 0.82*fract(hash(vec2(f, 9.)) + 0.38*seed) + 0.02*sin(t*0.5 + f);
        var p = vec2((fract(u - way*t*speed - hash(vec2(f, 5.)) + 0.5) - 0.5)*way, (v - y)*tall)/big;
        p.y += 0.16*sin(p.x*3.2 + t*3. + f)*smoothstep(0.6, -1.4, p.x);
        // A body that narrows to its tail, and the fin at its end.
        let body = abs(p.y) - 0.34*sqrt(max(1. - p.x*p.x, 0.))*smoothstep(-1.25, 0.5, p.x);
        let tail = max(abs(p.y) - 0.42*clamp(-0.72 - p.x, 0., 1.), abs(p.x + 1.05) - 0.34);
        let inside = 1. - smoothstep(-0.02, 0.03, min(select(1., body, abs(p.x) < 1.), tail));
        let gold = select(vec3(1.0,0.42,0.06), vec3(0.96,0.93,0.86), hash(vec2(f, 21.)) > 0.55);
        let mark = step(0.52, noise(p*vec2(2.1,3.) + f*9.));
        let skin = mix(gold, mix(vec3(1.0,0.16,0.03), vec3(1.0,0.72,0.16), hash(vec2(f, 8.))), mark);
        c = mix(c, skin*(0.80 + 0.5*clamp(-p.y*2., -0.6, 0.8)), inside);
    }
    return c;
}

// Columns that rise and fall as to music.
fn beat(u: f32, v: f32, t: f32, seed: f32, size: vec2<f32>) -> vec3<f32> {
    let many = round(size.x/2.4);
    let x = u*many;
    let own = floor(x) - many*floor(floor(x)/many);
    let level = 0.24 + 0.30*(0.5 + 0.5*sin(own*0.9 + t*1.7)) + 0.26*(0.5 + 0.5*sin(own*2.3 - t*2.6 + seed)) + 0.16*(0.5 + 0.5*sin(t*4.1 + own*5.));
    let up = 1. - v;
    let row = up*size.y/1.6;
    let cell = step(0.14, fract(x))*step(0.22, fract(row));
    let on = step(floor(row)*1.6/size.y, level);
    let tone = rainbow(up*0.62 + seed*0.17 + 0.05*sin(t*0.3), vec3(0.50,0.36,0.50), vec3(0.50,0.36,0.50), vec3(0.95,0.55,0.25));
    let glow = exp(-max(up - level, 0.)*14.)*0.22;
    return tone*(on*cell*1.15 + glow) + vec3(0.012,0.012,0.045);
}

// Lanterns and sparks that rise over red.
fn lanterns(u: f32, v: f32, t: f32, seed: f32, size: vec2<f32>) -> vec3<f32> {
    var c = mix(vec3(0.62,0.015,0.02), vec3(0.20,0.00,0.03), smoothstep(0.05, 1., v));
    // Clouds in the old way, drawn as rings within rings.
    let many = round(size.x/7.);
    let q = vec2(u*many, v*size.y/7.*1.7);
    let row = floor(q.y);
    let x = q.x + 0.5*(row - 2.*floor(row*0.5));
    let ring = length(vec2(fract(x) - 0.5, (1. - fract(q.y))*0.52));
    c += vec3(0.55,0.20,0.03)*smoothstep(0.35, 0.65, sin(ring*31.))*smoothstep(0.52, 0.44, ring)*0.36;
    let tall = size.y/size.x;
    for (var k = 0; k < 12; k++) {
        let f = f32(k);
        let near = 0.45 + 0.55*hash(vec2(f, 4. + seed));
        let y = 1.12 - 1.24*fract(t*0.022*near + hash(vec2(f, 1.)));
        let at = hash(vec2(f, 2. + seed)) + 0.02*sin(t*0.5 + f*2.);
        let p = vec2(fract(u - at + 0.5) - 0.5, (v - y)*tall)/(0.075*near);
        let body = length(p*vec2(0.92,1.12)) - 0.72;
        let rib = 0.80 + 0.20*cos(p.x*9.);
        let lit = vec3(1.0,0.50,0.12)*(1.25 - 0.55*dot(p, p))*rib;
        c += vec3(0.55,0.17,0.03)*exp(-max(body, 0.)*3.2)*0.55*near;
        c = mix(c, max(lit, vec3(0.7,0.08,0.02)), smoothstep(0.05, -0.02, body));
        let cap = max(abs(p.x) - 0.34, abs(abs(p.y) - 0.70) - 0.07);
        c = mix(c, vec3(1.0,0.76,0.28), smoothstep(0.03, -0.02, cap));
        let tassel = max(abs(p.x) - 0.05, abs(p.y - 1.10) - 0.34);
        c = mix(c, vec3(1.0,0.62,0.16), smoothstep(0.03, -0.02, tassel));
    }
    return c;
}

// Large tiles that turn from one colour to the next in waves.
fn mosaic(u: f32, v: f32, t: f32, seed: f32, size: vec2<f32>) -> vec3<f32> {
    let many = round(size.x/4.5);
    let p = vec2(u*many, v*size.y/4.5);
    let cell = vec2(floor(p.x) - many*floor(floor(p.x)/many), floor(p.y));
    let f = fract(p) - 0.5;
    let wave = 0.5 + 0.5*sin(6.2832*cell.x/many*2. + cell.y*0.42 - t*0.9 + seed);
    let turn = smoothstep(0.25, 0.75, wave);
    let flip = select(f, vec2(-f.x, f.y), hash(cell + seed) > 0.5);
    let half = smoothstep(-0.03, 0.03, flip.x + flip.y);
    var tones = array(vec3(0.02,0.16,0.62), vec3(0.00,0.62,0.66), vec3(1.00,0.74,0.10), vec3(0.98,0.24,0.14),
                      vec3(0.90,0.10,0.42), vec3(0.96,0.93,0.86));
    let k = u32(hash(cell*1.7 + seed + floor(t*0.12))*5.99);
    let a = tones[k];
    let b = tones[(k + 1u + u32(turn*2.)) % 6u];
    let rim = smoothstep(0.5, 0.465, max(abs(f.x), abs(f.y)));
    return mix(a, b, half)*(0.62 + 0.55*turn)*rim;
}

// Drops of light that run down, and rings where they meet the ground.
fn cascade(u: f32, v: f32, t: f32, seed: f32, size: vec2<f32>) -> vec3<f32> {
    let many = round(size.x/1.5);
    let x = u*many;
    let own = floor(x) - many*floor(floor(x)/many);
    let pick = hash(vec2(own, seed));
    let fall = fract(v*(0.7 + 0.6*pick) - t*(0.10 + 0.16*pick) + pick*7.);
    let line = smoothstep(0.5, 0.1, abs(fract(x) - 0.5));
    let drop = pow(fall, 7.)*line;
    let tone = mix(vec3(0.10,0.55,1.00), vec3(0.72,0.25,1.00), 0.5 + 0.5*sin(6.2832*u + t*0.2 + seed));
    let aura = 0.5 + 0.5*sin(6.2832*u*2. + 3.*sin(v*3. + t*0.3) + t*0.25);
    return tone*drop*2.2 + vec3(0.9)*pow(fall, 40.)*line
        + mix(vec3(0.01,0.02,0.13), vec3(0.10,0.04,0.34), aura)*(1.15 - 0.6*v);
}

// What a building that is one screen shows at a place on it.
fn show_at(uv: vec2<f32>, size: vec2<f32>, show: u32, step_u: vec2<f32>, step_v: vec2<f32>) -> vec3<f32> {
    let t = g.forward.w;
    let seed = f32(show/SHOWS);
    // A half turn puts the middle of the picture on the front.
    let u = uv.x + 0.25;
    switch show % SHOWS {
        case 0u: { return silk(u, uv.y, t, seed); }
        case 1u: { return mountains(u, uv.y, t, seed, size.x/size.y); }
        case 2u: { return shoal(u, uv.y, t, seed, size); }
        case 3u: { return beat(u, uv.y, t, seed, size); }
        case 4u: { return lanterns(u, uv.y, t, seed, size); }
        case 5u: { return mosaic(u, uv.y, t, seed, size); }
        case 6u: { return cascade(u, uv.y, t, seed, size); }
        default: {
            // A clip as high as the building.
            let high = size.x*16./9.;
            let at = vec2(uv.x, uv.y*size.y/high);
            let layers = textureNumLayers(tall_clips);
            let still = 0.5/vec2(144.,256.);
            return textureSampleGrad(tall_clips, material_filter, clamp(fract(at), still, 1. - still),
                                     (show/SHOWS) % layers, step_u, step_v*size.y/high).rgb;
        }
    }
}

@vertex
fn vs_caster(v: VertexIn) -> @builtin(position) vec4<f32> {
    return sun_clip(v.center + turned(solid_position(v).pos, angle(v.kind)));
}

@vertex
fn vs_main(v: VertexIn) -> VertexOut {
    let placed = solid_position(v);
    let by = angle(v.kind);
    var out = vertex(v, v.center + turned(placed.pos, by), turned(placed.normal, by), placed.pos);
    if out.kind == 5u || out.kind == 6u || out.kind == 16u { out.contact = hash(v.center.xz); }
    if out.kind == SLOPING { out.contact = 0.; }
    return out;
}

@fragment
fn fs_main(i: VertexOut) -> @location(0) vec4<f32> {
    look_around(i.clip);
    step_x = dpdx(i.world);
    step_y = dpdy(i.world);
    if missing(i.color) { return i.color; }
    let n = i.normal;
    if i.kind == FORECOURT { return forecourt(i); }
    let concrete_ramp = i.kind == SLOPING && i.color.r > 0.30 && i.color.r > i.color.b + 0.02;
    if i.kind == CONCRETE_BOX || concrete_ramp { return concrete_solid(i); }
    let shell = i.kind==5u || i.kind==6u;
    let y = i.local.y + i.size.y;
    var occlusion = mix(1., clamp(0.60 + y*0.13,0.60,1.),select(i.contact,1.,shell));
    var c = i.color.rgb;
    if i.kind == SCREEN {
        // The block faces along its axes. Only its walls shine.
        let side = turned(n, -i.turn);
        if abs(side.y) > 0.5 { return vec4(air(vec3(0.02),i.world), 1.); }
        let along = abs(side.x) > 0.5;
        let half = select(i.size.x, i.size.z, along);
        let u = select(i.local.x*sign(side.z), -i.local.z*sign(side.x), along);
        let uv = vec2(u/half, -i.local.y/i.size.y)*0.5 + 0.5;
        // Seen from afar its slant hardly matters.
        let pixel = scale_at(i.world)*0.5;
        if i.color.r > 255.5 {
            // A building that is one screen, twice around its four sides.
            let face = select(select(1., 0., side.z > 0.), select(1.5, 0.5, side.x > 0.), along);
            let size = vec2((i.size.x + i.size.z)*2., i.size.y*2.);
            let at = vec2((face + uv.x)*0.5, uv.y);
            let c = show_at(at, size, u32(i.color.r - 255.5), vec2(pixel/size.x, 0.), vec2(0., pixel/size.y));
            return vec4(air(c*screenlight(), i.world), 1.);
        }
        return vec4(air(clip_at(uv, u32(i.color.r + 0.5), i.size.y > half, vec2(pixel/half, 0.),
                                vec2(0., pixel/i.size.y)), i.world), 1.);
    }
    if i.kind == 16u { occlusion = 1.; }
    if i.kind == LANTERN && n.y < 0.5 {
        let own = hash(floor(i.world.xz*0.2));
        return vec4(air(c*light(n, i.world) + WARM*(7. + 2.*own)*g.lamps.x, i.world), i.color.a);
    }
    var shine = vec3(0.);
    if shell {
        let seed = i.contact;
        let detail = 1. - smoothstep(0.45, 2., scale_at(i.world));
        let homes = i.kind == 5u;
        let side = turned(n, -i.turn);
        if n.y>0.5 {
            let edge = min(i.size.x - abs(i.local.x), i.size.z - abs(i.local.z));
            c = mix(vec3(0.20,0.23,0.25),vec3(0.68,0.66,0.60),fract(seed*5.3));
            c *= (0.84+0.14*noise(i.world.xz*2.1)) * (0.7+0.3*smoothstep(0.,0.86,edge));
        } else {
            let width = select(i.size.x,i.size.z,abs(side.x)>0.5);
            let u = select(i.local.x,i.local.z,abs(side.x)>0.5);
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
            // From afar the windows are a share of the wall.
            shine = rooms_light(!homes)*0.17*(1. - detail);
            if trim > -0.028 { c=mix(c,c*0.53,detail); }
            if trim > 0. {
                c=mix(c,blind*(0.63+0.37*smoothstep(0.,0.085,trim)),detail);
                shine += room_light(pane, !homes)*0.55*detail*smoothstep(0.,0.03,trim);
                if abs(uv.x-0.5)<0.017 || abs(uv.y-0.74)<0.014 { c*=0.52; shine*=0.2; }
            }
            if uv.y>0.958 {c*=0.82;}
            if y<2.7 && abs(u)<1.6 {c=glass*0.72;}
            if y<0.48 {c*=0.61;}
            occlusion *= 0.87 + 0.13*smoothstep(0.,1.,width-abs(u));
        }
    }
    c = snowed(c, n.y, i.world.xz, 1.);
    return vec4(air(c * light(n,i.world) * occlusion + shine,i.world), i.color.a);
}

// What ground is paved with. `paving.rs` picks it for each street and yard.
const POURED: u32 = 0u;
const TAR: u32 = 1u;
const BLOCKS: u32 = 2u;
const LOOSE: u32 = 3u;
// How it is used.
const STRIP: u32 = 1u;
const DRIVE: u32 = 2u;
const TRACKS: u32 = 3u;
// Sides that end on land without paving, as bits from the eleventh on.
const EAST: u32 = 1u;
const WEST: u32 = 2u;
const BEHIND: u32 = 4u;
// Only beds of a garden lie there.
const AHEAD: u32 = 8u;

struct Finish {
    what: u32,
    age: f32, // from 0, which is new, to 1
    own: f32, // below 1, and another for the next one
    wear: u32,
};

// Matches `Paving::code`.
fn finish_of(code: u32) -> Finish {
    return Finish(code & 3u, f32((code >> 2u) & 3u)/3., f32((code >> 4u) & 15u)/16., (code >> 8u) & 3u);
}

// Its colour from afar.
fn tone_of(f: Finish, nation: u32) -> vec3<f32> {
    var fresh = vec3(0.283,0.280,0.269);
    var old = vec3(0.199,0.196,0.186);
    if f.what == TAR { fresh = vec3(0.106,0.107,0.110); old = vec3(0.170,0.168,0.163); }
    if f.what == LOOSE { fresh = vec3(0.262,0.251,0.228); old = vec3(0.205,0.195,0.172); }
    if f.what == BLOCKS { fresh = sidewalk(nation); old = fresh*0.78; }
    // One load of cement or tar is warmer than the next.
    let load = mix(vec3(0.98,0.997,1.025), vec3(1.025,1.0,0.965), fract(f.own*7.));
    return mix(fresh, old, f.age)*load*(0.94 + 0.12*f.own);
}

// How far a groove, `half` as wide to both sides, darkens a point `d` metres from its
// middle. One thinner than a pixel grows faint, or it would flicker.
fn groove(d: f32, half: f32, blur: f32) -> f32 {
    return band(d, max(half, 0.5*blur), blur)*min(1., 2.*half/blur);
}

// Where something dripped and dried: a soft round mark on a few places.
fn dripped(pos: vec2<f32>) -> f32 {
    let q = pos*0.7;
    let pick = hash(floor(q) + 71.3);
    if pick > 0.16 { return 0.; }
    let aside = 0.6*vec2(fract(pick*57.), fract(pick*131.)) + 0.2;
    let size = 0.04 + 0.10*fract(pick*17.);
    let r = length(fract(q) - aside)/size + 0.7*(noise(pos*11.) - 0.5);
    return 1. - smoothstep(0.35, 1.15, r);
}

// A thin crack here and there, one long line that wanders.
fn cracked(pos: vec2<f32>, scale: f32) -> f32 {
    let there = smoothstep(0.60, 0.74, noise(pos*0.085 + 19.));
    if there <= 0. { return 0.; }
    let q = pos*0.31 + 0.13*vec2(noise(pos*1.7), noise(pos*1.7 + 40.)) + 0.03*noise(pos*7.);
    // The line lies where the noise is a half, about so many metres away.
    return there*groove(abs(noise(q) - 0.5)*2.6, 0.003, max(scale, 0.006));
}

// Rain, soles and soil darken what is paved, in soft patches of every size.
fn soiled(pos: vec2<f32>, f: Finish) -> vec3<f32> {
    let patches = 0.42*noise(pos*0.17 + 29.*f.own) + 0.36*noise(pos*0.61 + 2.7) + 0.22*noise(pos*2.3 + 5.1);
    let low = mix(0.56, 0.34, f.age);
    let much = smoothstep(low, low + 0.36, patches)*mix(0.45, 1., f.age);
    return mix(vec3(1.), vec3(0.76,0.753,0.715), much);
}

// Ground that somebody poured in one go some time ago: plain, but nowhere the same.
fn poured_course(f: Finish, at: vec2<f32>, way: vec2<f32>, pos: vec2<f32>, scale: f32) -> Course {
    let raw = paved(at, way, SLAB, 3.2);
    // A second size at another angle, so that nothing is seen to come again.
    let turn = mat2x2<f32>(0.829, 0.559, -0.559, 0.829);
    let wide = sample_albedo(turn*pos/7.3 + 0.41, SLAB, turn*step_x.xz*0.103, turn*step_y.xz*0.103);
    var c = tone_of(f, 0u)*mix(raw.colour, wide.rgb*2.*wide.a, 0.45)*soiled(pos, f);
    let close = 1. - smoothstep(0.02, 0.10, scale);
    if close > 0. {
        c *= 1. - (0.13*dripped(pos) + 0.34*cracked(pos, scale)*smoothstep(0.5, 1., f.age))*close;
    }
    let bump = 1. - smoothstep(0.05, 0.26, scale);
    return Course(c, raw.lean*0.75*bump);
}

// Tar that was laid for feet, or for the cars of one house. It turns grey with age.
fn blacktop(f: Finish, pos: vec2<f32>, scale: f32) -> Course {
    let turn = mat2x2<f32>(0.829, 0.559, -0.559, 0.829);
    let wide = sample_albedo(turn*pos/2.3 + 0.41, ASPHALT, turn*step_x.xz*0.326, turn*step_y.xz*0.326);
    var c = tone_of(f, 0u)*mix(laid(pos, ASPHALT, 3.7), wide.rgb*2.*wide.a, 0.5);
    c *= 0.86 + 0.28*noise(pos*0.19 + 31.*f.own);
    let close = 1. - smoothstep(0.02, 0.10, scale);
    if close > 0. {
        c *= 1. - 0.45*cracked(pos + 57., scale)*smoothstep(0.3, 0.9, f.age)*close;
    }
    return Course(c, vec2(0.));
}

// The blocks or slabs of a country after years of feet and rain. Their colours fade,
// and sand fills the joints.
fn block_course(f: Finish, nation: u32, at: vec2<f32>, way: vec2<f32>, pos: vec2<f32>) -> Course {
    let metres = select(1.6, 2.4, nation == CHINA || nation == SINGAPORE);
    let raw = paved(at, way, FLAGS + nation, metres);
    let grey = vec3(dot(raw.colour, vec3(0.3, 0.5, 0.2)));
    let faded = mix(mix(raw.colour, grey, 0.40 + 0.30*f.age), vec3(1.), 0.20 + 0.20*f.age);
    let c = tone_of(f, nation)*faded*soiled(pos, f)*(0.90 + 0.20*noise(pos*0.23 + 31.*f.own));
    return Course(c, raw.lean*0.8);
}

// Loose stones. The soil shows where they lie thin.
fn loose(f: Finish, pos: vec2<f32>) -> Course {
    let raw = paved(pos, vec2(1., 0.), GRAVEL, 2.4);
    let thin = smoothstep(0.50, 0.78, 0.6*noise(pos*0.9 + 7.) + 0.4*noise(pos*3.1));
    let c = mix(tone_of(f, 0u), vec3(0.150,0.124,0.088), 0.45*thin)*raw.colour;
    return Course(c*(0.86 + 0.28*noise(pos*0.5)), raw.lean);
}

// Paved ground. `at` are metres along and across it, and `way` where along lies.
fn finished(f: Finish, nation: u32, at: vec2<f32>, way: vec2<f32>, pos: vec2<f32>, scale: f32) -> Course {
    if f.what == TAR { return blacktop(f, pos, scale); }
    if f.what == BLOCKS { return block_course(f, nation, at, way, pos); }
    if f.what == LOOSE { return loose(f, pos); }
    return poured_course(f, at, way, pos, scale);
}

// Concrete is poured in lengths. Each sets a little paler or darker than the next, with
// a thin line between them that holds dust. It is all the pattern that there is.
fn lengths(along: f32, every: f32, own: f32, scale: f32) -> f32 {
    let part = floor(along/every);
    let d = (0.5 - abs(along/every - part - 0.5))*every;
    let pick = hash(vec2(part + 0.5, 53.*own + 0.7));
    // Now and then one broke and was poured again.
    let tone = 0.95 + 0.08*pick + 0.11*step(0.91, pick);
    let dust = 0.12*(1. - smoothstep(0., 0.10, d))*(1. - smoothstep(0.03, 0.12, scale));
    return tone*(1. - dust)*(1. - 0.42*groove(d, 0.005, max(scale, 0.01)));
}

// Where somebody dug and closed the ground again, in a few of the fields of `every`
// metres: how much of that a point is, and the seam around it.
fn mended(at: vec2<f32>, every: vec2<f32>, own: f32, scale: f32) -> vec2<f32> {
    let part = floor(at/every);
    let pick = hash(part + vec2(53.*own + 3.1, 7.7));
    if pick > 0.24 || scale > 0.2 { return vec2(0.); }
    let half = min(vec2(0.35 + 4.*pick, 0.25 + 0.75*fract(pick*97.)), every*0.45);
    let aside = vec2(fract(pick*41.), fract(pick*173.))*2. - 1.;
    let off = abs(at - (part + 0.5)*every - aside*(every*0.5 - half)) - half;
    let d = max(off.x, off.y);
    let blur = max(scale, 0.01);
    let there = 1. - smoothstep(-0.5*blur, 0.5*blur, d);
    return vec2(there, groove(d, 0.008, blur))*(1. - smoothstep(0.08, 0.2, scale));
}

fn patched(c: vec3<f32>, f: Finish, fix: vec2<f32>, pos: vec2<f32>) -> vec3<f32> {
    if fix.x + fix.y <= 0. { return c; }
    var later = c*select(1.10, 0.80, f.what == TAR);
    // Nobody keeps blocks to match.
    if f.what == BLOCKS { later = vec3(0.252,0.248,0.236)*laid(pos, SLAB, 3.2); }
    return mix(c, later, fix.x)*(1. - 0.32*fix.y);
}

// Stones along a road, which soot and rain have darkened.
fn kerbstone(pos: vec2<f32>) -> vec3<f32> {
    return vec3(0.263,0.260,0.249)*(0.80 + 0.26*noise(pos*vec2(2.3, 2.9)) + 0.14*noise(pos*0.37));
}

// Soft spots in space, from 0 to 1. They run on round every corner.
fn spots(p: vec3<f32>) -> f32 {
    let k = floor(p.y);
    let t = p.y - k;
    let low = noise(p.xz + k*vec2(37.3, 17.9));
    let high = noise(p.xz + (k + 1.)*vec2(37.3, 17.9));
    return mix(low, high, t*t*(3. - 2.*t));
}

// Plain concrete, cast in one piece: cloudy as it dried, with sand and a few pores in
// it, and paler and darker where rain runs down. No joint and no board shows.
fn poured(p: vec3<f32>, n: vec3<f32>, scale: f32) -> vec3<f32> {
    let clouds = 0.62*spots(p*0.42) + 0.38*spots(p*1.55 + 7.1) - 0.5;
    let upright = 1. - smoothstep(0.35, 0.80, abs(n.y));
    let run = spots(vec3(p.x*2.3, p.y*0.13, p.z*2.3) + 3.7);
    let thin = spots(vec3(p.x*7.5, p.y*0.22, p.z*7.5) + 11.3);
    let wet = smoothstep(0.50, 0.92, 0.66*run + 0.34*thin)*smoothstep(0.30, 0.72, spots(p*0.23 + 31.7));
    let near = 1. - smoothstep(0.02, 0.09, scale);
    let close = 1. - smoothstep(0.006, 0.028, scale);
    let sand = near*(spots(p*13.) - 0.5) + close*(spots(p*41.) - 0.5);
    let pores = close*smoothstep(0.86, 0.96, spots(p*31. + 5.3));
    let tone = (1. + 0.30*clouds)*(1. + 0.11*sand)*(1. - 0.16*pores);
    // Damp concrete is darker and warmer.
    return tone*mix(vec3(1.), vec3(0.71, 0.69, 0.64), 0.55*wet*upright);
}

// Poured concrete on box primitives: outdoor house steps, garage ramps and concrete
// structures. It is cast in one piece, so it is plain, without joints between slabs.
fn concrete_solid(i: VertexOut) -> vec4<f32> {
    let scale = scale_at(i.world);
    let base_n = normalize(i.normal);
    let n = base_n;
    let flat_ = abs(base_n.y) > 0.5;
    let side_u = dot(i.world.xz, normalize(vec2(base_n.z, -base_n.x) + vec2(1e-5, 0.)));
    let at = select(vec2(side_u, -i.world.y), i.world.xz, flat_);
    let gx = select(vec2(length(step_x.xz), abs(step_x.y)), step_x.xz, flat_);
    let gy = select(vec2(length(step_y.xz), abs(step_y.y)), step_y.xz, flat_);
    let t = sample_albedo(at/2., SMOOTH, gx/2.*0.75, gy/2.*0.75);
    var c = vec3(0.345, 0.335, 0.312)*(t.rgb*2.*t.a)*poured(i.world, n, scale)*mix(vec3(0.95), i.color.rgb*1.42, 0.40);
    let y = i.local.y + i.size.y;
    let base_damp = 1. - 0.26*(1. - smoothstep(0., 0.35, y));
    c *= base_damp;
    c = snowed(c, n.y, i.world.xz, 0.85)*(1. - 0.28*g.fall.x);
    let lit = c*light(n, i.world);
    return vec4(air(select(lit, soaked(lit, i.world, n, scale), n.y > 0.5), i.world), 1.);
}

// The ground that belongs to a building: mostly plain concrete, or large slabs of
// stone, behind a worn kerb with a drain.
fn forecourt(i: VertexOut) -> vec4<f32> {
    let scale = scale_at(i.world);
    let blur = max(scale, 0.01);
    var n = i.normal;
    var c = kerbstone(i.world.xz);
    if n.y > 0.5 {
        let edge = min(i.size.x - abs(i.local.x), i.size.z - abs(i.local.z));
        let nation = nation_at(i.world.xz);
        let way = turned(vec3(1., 0., 0.), i.turn).xz;
        let own = hash(floor((i.world.xz - turned(vec3(i.local.x, 0., i.local.z), i.turn).xz)*0.5 + 0.5));
        var inner: vec3<f32>;
        var lean: vec2<f32>;
        if i.color.r > 0.99 {
            // The ground of the lot goes on over it.
            let f = finish_of(u32(i.color.r - 0.5));
            let same = finished(f, nation, i.local.xz, way, i.world.xz, scale);
            inner = patched(same.colour, f, mended(i.world.xz, vec2(9.), f.own, scale), i.world.xz);
            lean = same.lean;
        } else if own < 0.8 {
            let slab = poured_course(Finish(POURED, 0.4, 0.5, 0u), i.local.xz, way, i.world.xz, scale);
            inner = slab.colour*mix(0.92, 1.06, fract(own*13.7));
            lean = slab.lean;
        } else {
            let stone = paved(i.local.xz, way, PAVING, 3.2);
            var tones = array<vec3<f32>, 4>(
                vec3(0.285, 0.273, 0.257), vec3(0.262, 0.258, 0.253), vec3(0.294, 0.290, 0.281), vec3(0.313, 0.296, 0.267));
            let grime = smoothstep(0.45, 0.86, noise(i.world.xz*0.24 + 5.1));
            inner = tones[nation]*stone.colour*(0.84 + 0.24*noise(i.world.xz*0.31))*mix(vec3(1.), vec3(0.76, 0.75, 0.70), 0.36*grime);
            lean = stone.lean;
        }
        // Dirt and damp accumulate along the kerb and drainage channel.
        let kerb_grime = (1. - smoothstep(0.34, 1.15, edge))*(0.45 + 0.55*noise(i.world.xz*1.1));
        inner *= 1. - 0.22*kerb_grime;
        // The ground of a small lot has neither, only a coping where it stands high.
        let terrace = i.color.r > 0.99;
        let wide = select(0.34, 0.16*step(0.12, i.size.y), terrace);
        let rim = 1. - smoothstep(wide - blur*0.5, wide + blur*0.5, edge);
        let drain = select(1., 0., terrace)*band(edge - 0.52, 0.05, blur)*(1. - smoothstep(0.06, 0.2, scale));
        c = mix(inner*(1. - 0.62*drain), c, select(rim, 0., wide <= 0.));
        n = normalize(n + vec3(lean.x, 0., lean.y)*0.65*(1. - rim)*(1. - smoothstep(0.04, 0.22, scale)));
    }
    c = snowed(c, n.y, i.world.xz, 0.8)*(1. - 0.30*g.fall.x);
    return vec4(air(soaked(c*light(n, i.world), i.world, n, scale), i.world), 1.);
}

// Models share an array of mipmapped materials. Each vertex carries its own
// colour, how open it is to the sky, a texture layer and a surface class.
// Instances hold the centre of the bounds, their turn in the high half of
// `kind`, the floors below in `contact`, and the colours of walls, roof and
// accents as 24-bit numbers in `color`, with the number of a clip.
struct ModelIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec4<f32>,
    @location(7) shade: vec4<f32>, // gamma-encoded rgb, openness
    @location(8) uv: vec2<f32>,
    @location(9) finish: vec4<u32>, // layer, class: 0 plain, 1 wall, 2 roof, 3 accent, 4 glass, 5 screen, 6 facade, 7 lamp; a facade's skin and 40ths of a metre in its texture
    @location(2) center: vec3<f32>,
    @location(3) contact: f32,
    @location(4) half_size: vec3<f32>,
    @location(5) color: vec4<f32>,
    @location(6) kind: u32,
};

struct ModelOut {
    @builtin(position) @invariant clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) @interpolate(flat) tint: vec4<f32>, // what the builder paints it
    @location(2) world: vec3<f32>,
    @location(3) shade: vec4<f32>, // linear rgb, or a glass pane's room and size, or what a screen shows
    @location(4) @interpolate(flat) seed: f32,
    @location(5) height: f32,
    @location(6) uv: vec2<f32>,
    @location(7) @interpolate(flat) finish: vec4<u32>,
    @location(8) @interpolate(flat) pane: vec3<f32>, // the tone of a facade's glass
};

// One of the three colours that a builder paints a model in.
fn painted(c: f32) -> vec3<f32> {
    let bits = u32(c);
    let bytes = vec3(f32(bits >> 16u), f32((bits >> 8u) & 255u), f32(bits & 255u));
    return pow(bytes/255., vec3(2.2));
}

// Flags, banners and washing. Corners tell how far they are from the pole and
// below the top, in metres, and `finish.z` how the sheet is held. Matches
// `models.rs`.
const CLOTH: u32 = 8u;
const FLAG: u32 = 0u;
const BANNER: u32 = 1u;
const NET: u32 = 3u;
// Metres between the pipes of a scaffold, along it and up, that a net is tied to.
// Matches `tools/buildings/construction.py`.
const TIES: vec2<f32> = vec2(1.5, 1.7);
// Where the wind blows, the way that trees sway.
const WIND: vec3<f32> = vec3(0.93, 0., 0.37);

// A place on a sheet from the corner `start` that it hangs from. `out` is where
// its front faces.
fn sheet(hold: u32, u: f32, down: f32, start: vec3<f32>, out: vec3<f32>) -> vec3<f32> {
    let t = g.ground.w;
    let up = vec3(0., 1., 0.);
    // Gusts cross the town. No two sheets move alike.
    let place = dot(start.xz, vec2(0.021, 0.034));
    let gust = 0.5 + 0.28*sin(t*0.43 - place) + 0.22*sin(t*1.07 - place*2.3 + 1.7);
    let own = dot(start.xz, vec2(2.1, 3.7));
    if hold == FLAG {
        // It turns with the wind. Waves run from the pole to the free end, which
        // hangs lower when the wind drops.
        let turn = 0.20*sin(t*0.37 - place) + 0.09*sin(t*1.3 + own);
        let along = vec3(WIND.x*cos(turn) - WIND.z*sin(turn), 0., WIND.x*sin(turn) + WIND.z*cos(turn));
        let a = 5.0*u + 1.5*down - 8.6*t + own;
        let b = 8.9*u - 2.3*down - 12.7*t + own*1.7;
        let wave = mix(0.085, 0.13, gust)*(1. - exp(-2.2*u))*(sin(a) + 0.32*sin(b));
        let limp = mix(0.20, 0.07, gust);
        return start + along*u*0.9 + cross(along, up)*wave - up*(down + limp*u*u);
    }
    let right = cross(up, out);
    let push = dot(WIND, out)*gust;
    if hold == NET {
        // Tied to every pipe, it swells only between them. Bays meet halfway from
        // one post to the next, and gusts run on over the whole wall.
        let swell = abs(cos(3.14159*u/TIES.x)*sin(3.14159*down/TIES.y));
        let at = start + right*u - up*down;
        let run = dot(at, vec3(0.62, 0.41, 0.77));
        let flap = 0.028*sin(run - 3.6*t) + 0.016*sin(2.7*run - 6.1*t + 1.3);
        return at + out*(swell*(0.035 + 0.085*push + flap*(0.4 + gust)));
    }
    var free = down/(down + 0.35);
    var wave = 0.;
    if hold == BANNER {
        free = down/(down + 0.5)*u/(u + 0.25);
        wave = 0.13*(sin(3.1*down + 2.4*u - 4.3*t + own) + 0.35*sin(5.6*down - 3.1*u - 6.9*t + own*1.7)) + 0.22*push;
    } else {
        // Washing keeps the folds that it dries in.
        wave = 0.05*sin(3.3*down + 2.0*u - 3.1*t + own) + 0.035*sin(11.*u + own*3.) + 0.16*push;
    }
    wave *= free*mix(0.55, 1., gust);
    // What swings out also rises.
    return start + right*u + out*wave - up*(down - 0.5*wave*wave/max(down, 0.3));
}

// Metres that a bending piece is modelled long. Matches `tools/buildings/viaduct.py`.
const PIECE: f32 = 4.0;

// What such a piece has for a tone of glass. Rain leaves no streaks on it: they are
// laid out for flat walls and would break up on a round pier.
const PLAIN: f32 = -1.;

fn bends(kind: u32) -> bool {
    return (kind & 0xffffu) == BENT || (kind & 0xffffu) == BESIDE;
}

// A corner of a piece of a bridge. Both of its ends lie on the line that halves the
// bend to the next piece, so the two meet there at any width.
fn along_road(v: ModelIn) -> Placed {
    let t = v.position.z/PIECE + 0.5;
    let aside = mix(v.color.z, v.color.w, t);
    let stretched = (v.kind & 0xffffu) == BENT;
    let wide = aside/max(v.half_size.x, 1e-3);
    let x = select(aside + v.position.x, v.position.x*wide, stretched);
    let lead = mix(v.color.x, v.color.y, t);
    let along = (t - 0.5)*2.*v.half_size.z + x*lead;
    var n = v.normal.xyz;
    if stretched { n.x /= max(wide, 1e-3); }
    // Light runs on round the bend, and up with the slope.
    n = normalize(vec3(n.x - n.z*lead, n.y, n.z + n.x*lead));
    n = normalize(vec3(n.x, n.y, n.z - v.contact*n.y));
    let by = angle(v.kind);
    let at = vec3(x, v.position.y + v.contact*along, along);
    return Placed(v.center + turned(at, by), turned(n, by));
}

// A corner of a model where it stands. Only cloth moves.
fn blown(v: ModelIn) -> Placed {
    if bends(v.kind) { return along_road(v); }
    let by = angle(v.kind);
    let at = v.center + turned(v.position, by);
    let n = turned(v.normal.xyz, by);
    if v.finish.y != CLOTH { return Placed(at, n); }
    let out = normalize(n);
    let u = v.uv.x;
    let down = v.uv.y;
    let start = at - cross(vec3(0., 1., 0.), out)*u + vec3(0., down, 0.);
    let pos = sheet(v.finish.z, u, down, start, out);
    let over = sheet(v.finish.z, u + 0.02, down, start, out) - pos;
    let below = sheet(v.finish.z, u, down + 0.02, start, out) - pos;
    return Placed(pos, normalize(cross(below, over)));
}

@vertex
fn vs_model_caster(v: ModelIn) -> @builtin(position) vec4<f32> {
    return sun_clip(blown(v).pos);
}

@vertex
fn vs_model(v: ModelIn) -> ModelOut {
    // One long thing in many pieces, all of the same age and far from the ground.
    if bends(v.kind) {
        var out = coated(v, blown(v), 0.37, 40.);
        out.pane.x = PLAIN;
        return out;
    }
    // Two floors of the same make have other rooms behind their windows.
    let seed = fract(hash(v.center.xz) + v.contact*0.618);
    return coated(v, blown(v), seed, v.contact*3.);
}

// A corner of a ship. The swell lifts it and tilts it as far as it reaches. What
// a place on the map decides for a house, its number decides for a ship.
fn afloat(v: ModelIn) -> Placed {
    var own = v;
    own.center = vec3(0., v.center.y, 0.);
    let stands = blown(own);
    let ahead = turned(vec3(1., 0., 0.), angle(v.kind));
    let right = vec3(-ahead.z, 0., ahead.x);
    let long = v.half_size.x*0.7;
    let wide = v.half_size.z;
    let at = v.center.xz;
    let bow = swell(at + ahead.xz*long, 0.);
    let stern = swell(at - ahead.xz*long, 0.);
    let one = swell(at + right.xz*wide, 0.);
    let other = swell(at - right.xz*wide, 0.);
    let up = normalize(vec3(0., 1., 0.) - ahead*(bow - stern)/(2.*long) - right*(one - other)/wide);
    let fore = normalize(ahead - up*dot(ahead, up));
    let side = cross(fore, up);
    let p = stands.pos;
    let pos = fore*dot(p, ahead) + up*p.y + side*dot(p, right);
    let n = stands.normal;
    return Placed(pos + vec3(at.x, (bow + stern + one + other)*0.25, at.y),
                  fore*dot(n, ahead) + up*n.y + side*dot(n, right));
}

@vertex
fn vs_model_afloat(v: ModelIn) -> ModelOut {
    var out = coated(v, afloat(v), fract(v.contact*0.618), 0.);
    // No facade needs this on a ship: whether it moves.
    if v.finish.y != FACADE { out.pane = vec3(v.color.w); }
    return out;
}

@vertex
fn vs_model_afloat_caster(v: ModelIn) -> @builtin(position) vec4<f32> {
    return sun_clip(afloat(v).pos);
}

// `above` are the metres of the storeys below it.
fn coated(v: ModelIn, stands: Placed, seed: f32, above: f32) -> ModelOut {
    let world = stands.pos;
    // Glass and screens hold numbers in place of a colour.
    let shade = select(pow(v.shade.rgb, vec3(2.2)), v.shade.rgb, v.finish.y == 4u || v.finish.y == 5u);
    var tint = vec4(1.);
    var pane = vec3(1.);
    if missing(v.color) {
        tint = v.color;
    } else if v.finish.y >= 1u && v.finish.y <= 3u {
        tint = vec4(painted(v.color[v.finish.y - 1u]), 1.);
    } else if v.finish.y == 5u || v.finish.y == LAMP {
        // Above the number of the clip comes the share of glass.
        tint.a = v.color.w % 256.;
    } else if v.finish.y == FACADE {
        // The wall or the second colour. The tone of the glass takes the place
        // of a roof's.
        tint = vec4(painted(v.color[select(0u, 2u, (v.finish.z & 16u) != 0u)]), 1.);
        pane = painted(v.color[1]);
    }
    // Houses reach into the ground, and count from where it is.
    let buried = select(0., BURIED, v.finish.y <= 3u && v.finish.z >= HOUSE);
    let height = above + v.position.y + v.half_size.y - buried;
    return ModelOut(g.view_proj * vec4(world, 1.), stands.normal, tint, world,
                    vec4(shade, v.shade.a), seed, height, v.uv, v.finish, pane);
}

// Goods on shelves `at` metres across and up: rows of packets, a few of a kind side
// by side. `neat` shelves hold white boxes with a coloured band.
fn goods(at: vec2<f32>, pick: f32, neat: f32, blur: f32) -> vec3<f32> {
    let tones = array<vec3<f32>, 10>(
        vec3(0.46,0.060,0.045), vec3(0.62,0.41,0.09), vec3(0.62,0.58,0.50), vec3(0.10,0.23,0.09), vec3(0.24,0.12,0.06),
        vec3(0.55,0.20,0.05), vec3(0.07,0.13,0.27), vec3(0.58,0.53,0.42), vec3(0.34,0.36,0.12), vec3(0.36,0.075,0.10));
    let row = floor(at.y/0.42);
    let up = fract(at.y/0.42);
    let wide = 0.10 + 0.13*hash(vec2(row, pick*31.));
    let one = floor(at.x/wide);
    // The same thing stands there four times.
    let some = hash(vec2(floor(one*0.25), row*7.3 + pick*17.));
    let tall = 0.50 + 0.34*fract(some*7.9);
    let tone = tones[u32(some*9.99)];
    let label = step(0.35*tall, up)*step(up, 0.62*tall);
    let packet = mix(mix(tone, vec3(0.62,0.59,0.53), 0.55*label), mix(vec3(0.66,0.65,0.62), tone, 0.75*label), neat)
        *(0.86 + 0.22*hash(vec2(one, row)));
    let gap = 1. - 0.5*step(0.90, fract(at.x/wide));
    var c = select(vec3(0.085,0.078,0.070)*(1. - 0.5*up), packet*gap, up < tall);
    // The board that they stand on.
    c = select(c, vec3(0.42,0.39,0.34), up > 0.93);
    // Small things blur into a tone before they flicker.
    return mix(c, mix(vec3(0.27,0.21,0.15), vec3(0.42,0.41,0.39), neat), smoothstep(0.05, 0.24, blur));
}

// The shop behind a pane, as `room` is the one of a flat: goods along the walls and
// on stands, clothes on rails, or a café with a counter and lamps over it. `at` is
// the place on the glass in metres, `blur` the size of a pixel there.
fn shop_room(pick: f32, size: vec2<f32>, at: vec2<f32>, n: vec3<f32>, view: vec3<f32>, blur: f32) -> vec3<f32> {
    let kind = floor(fract(pick*13.7)*4.);
    let neat = select(0.25, 0.85, kind == 3.);
    let right = normalize(cross(vec3(0.,1.,0.), n));
    let ray = vec3(-dot(view,right), -view.y, max(dot(view,n),0.04));
    let depth = 4.6 + 2.*fract(pick*7.1);
    let low = vec3(-0.12, -0.25, 0.);
    let high = vec3(size.x + 0.12, size.y - 0.25, depth);
    let ahead = ray > vec3(0.);
    let safe = select(min(ray, vec3(-1e-4)), max(ray, vec3(1e-4)), ahead);
    let reach = (select(low, high, ahead) - vec3(at,0.))/safe;
    let t = min(min(reach.x,reach.y),reach.z);
    let hit = vec3(at,0.) + ray*t;
    let cafe = kind == 2.;
    let wood = vec3(0.30,0.19,0.105);
    var c = vec3(0.);
    var lit = 1.;
    if t == reach.y {
        if ray.y > 0. {
            // Rows of lights in the ceiling.
            let strip = band(abs(fract(hit.z/1.5) - 0.5) - 0.02, 0.07, 0.02 + blur*0.5);
            c = select(vec3(0.62,0.61,0.58), vec3(0.16,0.13,0.10), cafe) + vec3(2.4,2.2,1.9)*strip*select(1., 0.35, cafe);
        } else {
            let tile = min(abs(fract(hit.x/0.6) - 0.5), abs(fract(hit.z/0.6) - 0.5));
            c = select(vec3(0.44,0.42,0.39)*(1. - 0.25*step(0.48, 0.5 - tile + 0.47)), wood*1.1, cafe);
            // It is polished: the lights stand in it.
            c += vec3(0.16)*band(abs(fract(hit.z/1.5) - 0.5) - 0.02, 0.16, 0.12);
        }
    } else {
        let across = select(hit.x + pick*9., hit.z + pick*5., t == reach.x);
        if cafe {
            // Boards on the wall, a shelf of cups and what the menu says.
            c = wood*(0.75 + 0.3*step(0.07, fract(across/0.28)));
            let menu = step(1.55, hit.y)*step(hit.y, 2.35)*step(fract(across/2.6), 0.62);
            let line = step(0.55, fract(hit.y/0.13))*step(0.25, hash(vec2(floor(across/0.09), floor(hit.y/0.13))));
            c = mix(c, vec3(0.045) + 0.5*line*(1. - smoothstep(0.02, 0.09, blur)), menu);
        } else {
            c = goods(vec2(across, hit.y + 0.25), pick, neat, blur);
            c = select(c, vec3(0.56,0.55,0.52), hit.y > 2.05);
        }
        lit = select(1., 0.8, t == reach.x);
    }
    // What stands in the room: a low stand at the window, and a higher one behind.
    for (var k = 1; k >= 0; k -= 1) {
        let z = select(1.0, 2.7, k == 1);
        if z >= hit.z { continue; }
        let p = at + ray.xy*(z/ray.z);
        let y = p.y + 0.25;
        let unit = select(1.55, 2.3, k == 1);
        let u = p.x + pick*4.3 + f32(k)*0.9;
        let place = floor(u/unit);
        let x = (fract(u/unit) - 0.5)*unit;
        let own = hash(vec2(place, pick*23. + f32(k)));
        if y < 0. || p.x < low.x || p.x > high.x { continue; }
        if cafe {
            // The counter, and small tables before it.
            if k == 1 && y < 1.08 { c = select(wood*1.35, vec3(0.62,0.60,0.56), y > 1.02); lit = 0.9; }
            if k == 0 && (band(y - 0.74, 0.02, blur) > 0.5 && abs(x) < 0.36 || abs(x) < 0.025 && y < 0.74) { c = vec3(0.10,0.075,0.055); }
            // Lamps that hang over the counter.
            if k == 1 && length(vec2(x, (y - 2.0)*0.9)) < 0.15 { c = vec3(3.0,2.2,1.25); lit = 1.; }
        } else if kind == 1. {
            // Clothes on a rail, and figures that wear some at the window.
            if k == 1 && abs(x) < 0.85 && y > 0.55 && y < 1.5 {
                let coat = floor(x/0.07);
                let tone = hash(vec2(coat, place + pick*3.));
                c = mix(vec3(0.10,0.11,0.14), vec3(0.62,0.54,0.46), tone*tone)*(0.75 + 0.5*fract(x/0.07));
            }
            if k == 0 && own > 0.35 {
                let trunk = abs(x)/mix(0.13, 0.20, smoothstep(0.75, 1.45, y));
                let body = trunk < 1. && y > 0.12 && y < 1.5;
                if body || length(vec2(x, y - 1.66)) < 0.10 {
                    let dress = mix(vec3(0.55,0.16,0.14), vec3(0.14,0.20,0.34), step(0.5, fract(own*5.)));
                    c = select(vec3(0.70,0.66,0.60), mix(dress, vec3(0.62,0.58,0.50), step(0.75, fract(own*9.))), body && y > 0.62)*(1.05 - 0.4*trunk*trunk*f32(body));
                }
            }
        } else if own > 0.3 && abs(x) < 0.42*unit && y < select(0.85, 1.5, k == 1) {
            c = goods(vec2(u, y), fract(pick + own), neat, blur);
            lit = 0.85;
        }
    }
    let corner = smoothstep(0., 0.4, min(hit.x - low.x, high.x - hit.x))*smoothstep(0., 0.5, hit.y - low.y);
    return c*lit*(0.62 + 0.38*corner)*(0.72 + 0.28*exp(-hit.z*0.25));
}

// The room behind a pane, found by following the view ray into a 3D parallax
// room box with a mid-depth furniture plane, wood floor/rug, recessed ceiling
// lamp, back-wall decor, inner frame shadow, and curtains/blinds.
// `at` is the place on the pane in metres from its lower left corner.
fn room(pick: f32, size: vec2<f32>, at: vec2<f32>, n: vec3<f32>, view: vec3<f32>) -> vec3<f32> {
    let other = fract(pick*57.31);
    let tone = fract(pick*19.73);
    let share = at/max(size, vec2(0.05));
    let right = normalize(cross(vec3(0.,1.,0.), n));
    let ray = vec3(-dot(view,right), -view.y, max(dot(view,n),0.04));
    let depth = 3.1 + 1.5*tone;
    let low = vec3(-0.65, -0.85, 0.);
    let high = vec3(size.x + 0.65, size.y + 0.42, depth);
    let ahead = ray > vec3(0.);
    // Keep the sign of a ray that runs along a wall, so it never points back.
    let safe = select(min(ray, vec3(-1e-4)), max(ray, vec3(1e-4)), ahead);
    let reach = (select(low, high, ahead) - vec3(at,0.)) / safe;
    let t = min(min(reach.x,reach.y),reach.z);
    let hit = vec3(at,0.) + ray*t;

    // Warm cream, soft greige, pale sage or warm oak wall palettes.
    let wall_a = mix(vec3(0.56,0.50,0.42), vec3(0.46,0.49,0.50), other);
    let wall_b = mix(vec3(0.60,0.56,0.48), vec3(0.40,0.44,0.42), tone);
    let paint = mix(wall_a, wall_b, 0.45);
    var c = paint*0.86;
    var emissive = vec3(0.);

    if t == reach.y {
        if ray.y > 0. {
            // Ceiling with subtle plaster gradient and recessed warm ceiling lamp / pendant glow.
            let mid = vec2(size.x*0.5, depth*0.46);
            let d_lamp = length((hit.xz - mid)/vec2(max(size.x*0.32, 0.45), 0.72));
            let fixture = smoothstep(0.42, 0.12, d_lamp);
            let halo = exp(-d_lamp*d_lamp*1.6);
            c = vec3(0.68,0.66,0.62)*(0.86 + 0.24*halo);
            emissive = vec3(1.0, 0.80, 0.52)*(fixture*1.45 + halo*0.28);
        } else {
            // Hardwood plank floorboards with optional woven area rug.
            let plank = 0.88 + 0.12*sin(hit.x*18. + floor(hit.z*4.)*1.7);
            let wood = mix(vec3(0.24,0.15,0.08), vec3(0.32,0.22,0.13), other)*plank;
            let rug = step(0.32, tone)
                * step(abs(hit.x - size.x*0.5), size.x*0.34)
                * step(abs(hit.z - depth*0.48), depth*0.26);
            let rug_col = mix(vec3(0.44,0.41,0.36), vec3(0.28,0.33,0.38), other);
            c = mix(wood, rug_col, rug);
        }
    } else if t == reach.z {
        // Back wall: baseboard, media console / bookshelf, framed art or doorway.
        c = paint*(0.92 + 0.08*smoothstep(-0.8, size.y + 0.3, hit.y));
        if hit.y < -0.62 { c = vec3(0.70,0.68,0.63)*0.75; } // baseboard
        let bx = fract((hit.x + pick*3.1)/2.4);
        if hit.y < 0.08 && bx < 0.62 {
            // Timber credenza / sideboard with subtle drawers.
            let drawer = 0.84 + 0.16*step(0.08, fract(hit.y*4.5));
            c = vec3(0.18,0.11,0.065)*drawer;
        }
        if hit.y > 0.32 && hit.y < 1.18 && abs(bx - 0.31) < 0.17 {
            // Framed painting or wall shelf.
            let border = step(0.145, abs(bx - 0.31)) + step(0.38, abs(hit.y - 0.75));
            let art = mix(vec3(0.46,0.20,0.13), vec3(0.14,0.28,0.36), other);
            c = select(art, vec3(0.16,0.12,0.09), border > 0.5);
        } else if tone > 0.65 && bx > 0.74 && bx < 0.96 && hit.y < 1.35 {
            // Interior timber door or sunlit inner hallway.
            c = vec3(0.24,0.17,0.11);
        }
    } else {
        // Side walls with subtle vertical light falloff and baseboard.
        c = paint*(0.76 + 0.16*smoothstep(-0.8, size.y + 0.3, hit.y));
        if hit.y < -0.62 { c *= 0.82; }
    }

    // Mid-depth 3D parallax silhouette plane (table, sofa back, floor lamp or shelving)
    // so objects clearly shift against the back wall as the camera orbits.
    let mid_z = depth*0.44;
    if ray.z > 0.05 && mid_z < hit.z {
        let tm = mid_z / ray.z;
        let mp = vec2(at.x + ray.x*tm, at.y + ray.y*tm);
        let mx = fract((mp.x + other*2.7)/2.1);
        if mp.y > -0.78 && mp.y < 0.06 && mx > 0.18 && mx < 0.72 {
            // Sofa / dining table silhouette in warm wood or upholstery.
            let furn = mix(vec3(0.20,0.18,0.17), vec3(0.26,0.18,0.12), tone);
            c = furn*(0.85 + 0.25*smoothstep(-0.78, 0.06, mp.y));
            emissive = vec3(0.);
        } else if tone < 0.45 && abs(mx - 0.84) < 0.08 && mp.y > -0.25 && mp.y < 0.58 {
            // Standing warm floor lamp shade inside the room.
            let shade_on = step(0.22, mp.y);
            c = mix(vec3(0.12,0.11,0.10), vec3(0.88,0.78,0.62), shade_on);
            emissive = vec3(1.0, 0.74, 0.40)*shade_on*0.85;
        }
    }

    // Depth attenuation + subtle inner corner AO + soft window reveal shadow.
    let corner_x = smoothstep(0., 0.32, min(hit.x - low.x, high.x - hit.x));
    let corner_y = smoothstep(0., 0.28, min(hit.y - low.y, high.y - hit.y));
    let room_ao = 0.70 + 0.30*corner_x*corner_y;
    let day_falloff = 0.24 + 0.56*exp(-hit.z*0.44);
    let lamp = step(0.80, fract(pick*91.7));
    c = c*room_ao*(day_falloff + lamp*vec3(0.82,0.58,0.32)) + emissive*(0.35 + 0.85*lamp);

    // Curtains and venetian blinds hang just behind the glass.
    let cloth = mix(vec3(0.76,0.72,0.64), vec3(0.54,0.58,0.61), other)*0.68;
    if size.x < 3.6 {
        let side = select(0., 0.12 + 0.16*other, pick < 0.48);
        let in_drape = min(share.x, 1. - share.x);
        if in_drape < side {
            let fold = 0.80 + 0.20*sin(at.x*38. + other*6.);
            // Sheer edge lets a hint of the room glow through.
            c = mix(cloth*fold, c*0.65 + cloth*0.55, smoothstep(side*0.72, side, in_drape));
        }
    }
    if pick > 0.56 && pick < 0.86 && 1. - share.y < 0.10 + 0.48*other {
        let slats = 0.78 + 0.22*step(0.32, fract(at.y*12.));
        c = mix(c*0.45, cloth*slats, 0.86);
    }

    // Soft inner reveal shadow right inside the window frame edges.
    let frame_x = smoothstep(0., 0.08, min(share.x, 1. - share.x));
    let frame_y = smoothstep(0., 0.09, min(share.y, 1. - share.y));
    let reveal_ao = 0.58 + 0.42*frame_x*frame_y;
    return c*reveal_ao;
}

// A great hall behind a wall of glass: a polished floor with stripes of sun, a gallery,
// columns, seats, counters under lit boards, people, and the daylight of the glass on
// its other side. `at` is the place on the wall in metres, `tall` and `deep` its size.
struct Hall {
    seen: vec3<f32>,
    shine: vec3<f32>,
};

// How far a ray goes until it meets a bar that runs along the whole hall, and whether
// from above.
fn bar_hit(p: vec3<f32>, ray: vec3<f32>, low: vec2<f32>, high: vec2<f32>) -> vec2<f32> {
    let a = (low - p.yz)/ray.yz;
    let b = (high - p.yz)/ray.yz;
    let near = min(a, b);
    let far = max(a, b);
    let t = max(near.x, near.y);
    if t > min(far.x, far.y) || t < 0. { return vec2(1e3, 0.); }
    return vec2(t, step2(near.x - near.y));
}

fn hall(at: vec2<f32>, tall: f32, deep: f32, n: vec3<f32>, view: vec3<f32>, vis: f32) -> Hall {
    let out = normalize(vec3(n.x, 0., n.z));
    let right = cross(vec3(0., 1., 0.), out);
    let wanted = vec3(-dot(view, right), -view.y, max(dot(view, out), 0.05));
    let ray = select(select(vec3(-1e-4), vec3(1e-4), wanted >= vec3(0.)), wanted, abs(wanted) > vec3(1e-4));
    let p = vec3(at, 0.);
    let ground = 0.16;
    let roof = max(tall, at.y + 0.4);
    let sun = vec3(dot(g.sun.xyz, right), g.sun.y, max(dot(g.sun.xyz, out), 0.));
    let sunlight = g.tone.rgb*g.sun.w*vis*step(0.06, sun.z);
    let day = daylight();
    let lamps = mix(vec3(1.0, 0.90, 0.76), vec3(1.0, 0.83, 0.60), g.lamps.x)*(0.20 + 0.62*g.lamps.x);
    // The other side of the hall is glass as well.
    let beyond = deep/ray.z;
    let above = select((roof - p.y)/ray.y, (ground - p.y)/ray.y, ray.y < 0.);
    var t = min(beyond, above);
    var hit = p + ray*t;
    var c = vec3(0.);
    var shine = vec3(0.);
    var sky = 0.;
    if beyond < above {
        let grid = min(abs(fract(hit.x*0.5) - 0.5)*2., min(abs(hit.y - 3.2), abs(hit.y - 6.0)));
        let trees = noise(vec2(hit.x*0.55, 3.)) + 0.5*noise(vec2(hit.x*2.3, hit.y*1.7));
        let green = smoothstep(2.4 + 1.6*trees, 2.0 + 1.6*trees, hit.y);
        let open = mix(vec3(0.60, 0.70, 0.78), vec3(0.17, 0.21, 0.12), green);
        shine = open*day*0.62*mix(0.18, 1., smoothstep(0.05, 0.10, grid));
    } else if ray.y < 0. {
        let tile = min(abs(fract(hit.x/1.2) - 0.5), abs(fract(hit.z/1.2) - 0.5));
        c = vec3(0.42, 0.405, 0.375)*(0.94 + 0.10*hash(floor(vec2(hit.x, hit.z)/1.2 + 0.5)))*mix(0.80, 1., smoothstep(0.0, 0.03, tile));
        // Where the sun comes through between the bars.
        let entry = hit.xy + sun.xy*(hit.z/max(sun.z, 0.06));
        let bars = smoothstep(0.05, 0.12, abs(fract(entry.x*0.5) - 0.5)*2.)*smoothstep(0.05, 0.12, abs(entry.y - 3.2));
        shine = c*sunlight*0.55*bars*step(0.4, entry.y)*step(entry.y, tall);
        // It is polished, and the far windows shine in it.
        let gloss = 0.05 + 0.5*pow(1. - abs(ray.y)/length(ray), 5.);
        shine += vec3(0.50, 0.54, 0.56)*day*gloss*smoothstep(0.05, 0.12, abs(fract((hit.x + ray.x*0.6)*0.5) - 0.5)*2.);
        sky = 1.;
    } else {
        let slat = 0.82 + 0.18*smoothstep(0.08, 0.16, abs(fract(hit.x*2.2) - 0.5));
        c = vec3(0.56, 0.55, 0.52)*slat;
        let strip = smoothstep(0.16, 0.12, abs(fract(hit.x*0.25) - 0.5)*4.);
        shine = lamps*strip*1.5;
    }
    // A gallery along the back, with a rail of glass.
    if tall > 6.4 {
        let slab = bar_hit(p, ray, vec2(4.25, deep*0.52), vec2(4.75, deep + 1.));
        if slab.x < t {
            t = slab.x; hit = p + ray*t; shine = vec3(0.); sky = slab.y;
            c = select(vec3(0.60, 0.59, 0.56), vec3(0.36, 0.34, 0.31), slab.y > 0.5);
            if slab.y < 0.5 && hit.y < 4.30 { shine = lamps*0.9; }
        }
        let rail = (deep*0.52 - p.z)/ray.z;
        let over = p.y + ray.y*rail;
        if rail < t && over > 4.75 && over < 5.75 {
            let hand = smoothstep(5.66, 5.70, over);
            let post = smoothstep(0.04, 0.02, abs(fract((p.x + ray.x*rail)/1.6) - 0.5)*1.6);
            c = mix(c*0.80 + vec3(0.03, 0.045, 0.045), vec3(0.20), max(hand, post));
            shine *= 0.8*(1. - max(hand, post));
        }
    }
    // Round columns in a row.
    let row = p.x + ray.x*(3.4/ray.z);
    let axis = vec2((floor(row/7.) + 0.5)*7., 3.4);
    let flat_ = ray.xz;
    let from_ = p.xz - axis;
    let half_b = dot(from_, flat_);
    let root = half_b*half_b - dot(flat_, flat_)*(dot(from_, from_) - 0.0625);
    if root > 0. {
        let q = (-half_b - sqrt(root))/dot(flat_, flat_);
        if q > 0. && q < t {
            t = q; hit = p + ray*t; shine = vec3(0.); sky = 0.6;
            let side = (hit.xz - axis)/0.25;
            c = vec3(0.60, 0.59, 0.57)*(0.45 + 0.55*clamp(0.35 - side.y*0.65, 0., 1.));
        }
    }
    // Counters before a wall with lit boards, in the middle of the depth.
    let desk = bar_hit(p, ray, vec2(ground, deep*0.60), vec2(1.24, deep*0.60 + 0.7));
    if desk.x < t {
        let x = p.x + ray.x*desk.x;
        let part = x/11. - floor(x/11.);
        if part > 0.14 && part < 0.80 {
            t = desk.x; hit = p + ray*t; shine = vec3(0.); sky = desk.y;
            let joint = smoothstep(0.01, 0.03, abs(fract(x/1.45) - 0.5)*1.45);
            c = select(mix(vec3(0.30, 0.20, 0.12), vec3(0.58, 0.57, 0.54), step(0.92, hit.y))*mix(0.55, 1., joint), vec3(0.50, 0.49, 0.47), desk.y > 0.5);
        }
    }
    let board = (deep*0.60 - p.z)/ray.z;
    if board < t {
        let q = p + ray*board;
        let part = fract(q.x/11.);
        let up = (q.y - 2.55)/0.62;
        if part > 0.14 && part < 0.80 && up > 0. && up < 1. {
            t = board; c = vec3(0.015, 0.045, 0.11); sky = 0.;
            let cell = floor(q.x/0.42);
            let ink = step(0.30, up)*step(up, 0.72)*step(0.18, fract(q.x/0.42))*step(0.25, hash(vec2(cell, 7.)))*step(0.22, fract(cell*0.2));
            shine = mix(vec3(0.020, 0.085, 0.20), vec3(0.85, 0.88, 0.90), ink)*(0.55 + 0.5*g.lamps.x);
        }
    }
    // A board with departures hangs nearer.
    let near = 5.2/ray.z;
    if near < t && tall > 5. {
        let q = p + ray*near;
        let part = abs(fract(q.x/14.) - 0.5)*14.;
        if part < 1.7 && q.y > 2.9 && q.y < 3.95 {
            t = near; c = vec3(0.012); sky = 0.;
            let line = fract((q.y - 2.95)*6.);
            let word = step(0.24, line)*step(line, 0.74)*step(0.35, hash(floor(vec2(q.x*3.2, (q.y - 2.95)*6.))))*step(part, 1.6);
            shine = mix(vec3(0.95, 0.55, 0.12), vec3(0.35, 0.80, 0.45), step(0.72, hash(vec2(floor((q.y - 2.95)*6.), 5.))))*word*(0.55 + 0.4*g.lamps.x);
        }
    }
    // Seats back to back.
    for (var k = 0; k < 2; k++) {
        let z = 2.0 + 2.6*f32(k);
        let seat = bar_hit(p, ray, vec2(0.40, z), vec2(0.48, z + 0.45));
        let back = bar_hit(p, ray, vec2(0.48, z + 0.42), vec2(0.96, z + 0.50));
        let q = min(seat.x, back.x);
        if q < t {
            let x = p.x + ray.x*q + 2.3*f32(k);
            let group_ = x/5.4 - floor(x/5.4);
            if group_ < 0.70 && fract(group_*7.7143/0.9) > 0.10 {
                t = q; hit = p + ray*q; shine = vec3(0.); sky = select(back.y, seat.y, seat.x < back.x);
                c = vec3(0.075, 0.125, 0.185)*(0.7 + 0.6*sky);
            }
        }
    }
    // Who waits, walks or asks.
    for (var k = 0; k < 3; k++) {
        let z = 1.25 + 2.35*f32(k);
        let q = z/ray.z;
        if q >= t { continue; }
        let x = p.x + ray.x*q;
        let y = p.y + ray.y*q - ground;
        let cell = floor(x/1.3);
        let own = hash(vec2(cell, 31.*f32(k) + 3.));
        if own > 0.27 || y > 1.8 || y < 0. { continue; }
        let off = x - (cell + 0.3 + 0.4*fract(own*37.))*1.3;
        let high = 1.56 + 0.18*fract(own*91.);
        // Seen from the front or, as they walk, from the side with one foot ahead.
        let aside = step(0.5, fract(own*29.));
        let wide = mix(0.205, 0.135, aside);
        let head = length(vec2(off - 0.02*aside, (y - high + 0.115)*0.86)) - 0.088;
        let neck = max(abs(off) - 0.045, abs(y - high + 0.24) - 0.06);
        let coat_end = mix(0.78, 0.52, step(0.7, fract(own*67.)));
        let trunk = max(abs(off) - mix(wide*0.80, wide, smoothstep(0.8, 1.32, y)) + 0.10*smoothstep(high - 0.34, high - 0.20, y), max(y - high + 0.24, coat_end - y));
        let arms = max(abs(abs(off) - wide - 0.02) - 0.038, abs(y - 1.05) - 0.27)*select(1., 1e3, aside > 0.5);
        let stride = (0.80 - y)*mix(0.03, 0.24, aside);
        let legs = max(abs(abs(off) - 0.06*(1. - aside) - stride) - 0.055, abs(y - 0.42) - 0.42);
        // Some of them pull a case.
        let case_ = max(abs(off + wide + 0.19) - 0.13, abs(y - 0.33) - 0.30) + step(0.4, fract(own*13.))*1e3;
        let body = min(min(trunk, legs), min(arms, min(neck, case_)));
        if min(head, body) > 0. { continue; }
        t = q; shine = vec3(0.); sky = 0.35;
        // Round bodies are lighter on the side of the glass that the sun is on.
        let round_ = 0.72 + 0.42*clamp(off/wide*select(-1., 1., sun.x > 0.) + 0.25, -0.8, 1.) - 0.18*smoothstep(1.2, 0.2, y);
        let dye = fract(own*53.);
        var coat = vec3(0.055, 0.060, 0.075);
        if dye > 0.35 { coat = vec3(0.23, 0.205, 0.17); }
        if dye > 0.55 { coat = vec3(0.10, 0.145, 0.20); }
        if dye > 0.72 { coat = vec3(0.40, 0.39, 0.37); }
        if dye > 0.90 { coat = vec3(0.27, 0.085, 0.07); }
        c = coat;
        if legs < 0. && trunk > 0. { c = mix(vec3(0.040, 0.042, 0.050), vec3(0.14, 0.12, 0.10), step(0.6, fract(own*7.))); }
        if case_ < 0. { c = vec3(0.10, 0.03, 0.03); }
        if head < 0. || neck < 0. { c = mix(vec3(0.33, 0.215, 0.15), vec3(0.016, 0.013, 0.012), step(high - 0.115 + 0.03*aside*sign(off), y)); }
        c *= round_;
    }
    // Daylight falls off from both sides.
    let z = p.z + ray.z*t;
    let falls = 0.20 + 0.52*exp(-0.30*z) + 0.30*exp(-0.30*(deep - z));
    // The light in there is warmer than the sky, from lamps and pale floors.
    let light = day*vec3(1.0, 0.93, 0.83)*falls*(0.62 + 0.38*sky)*1.05 + lamps*mix(0.46, 0.80, g.lamps.x);
    return Hall(c*light, shine);
}

fn glazing(i: ModelOut, n: vec3<f32>, vis: f32) -> vec3<f32> {
    let view = eye_direction(i.world);
    let own = fract(f32(u32(i.shade.r*255. + 0.5) >> 4u)/16. + i.seed*31.);
    let on = room_light(own, false);
    var inside = vec3(0.035,0.045,0.052)*daylight();
    var shine = on*0.48;
    // From afar rooms and panes run together into one calm dark sheet.
    var far = smoothstep(0.06, 0.26, scale_at(i.world));
    let great = i.finish.z == 1u;
    if great {
        far = smoothstep(0.16, 0.50, scale_at(i.world));
        // What is left of a hall from afar: a light depth, and its lamps after dark.
        inside = vec3(0.105, 0.112, 0.112)*daylight() + vec3(1.0, 0.86, 0.66)*(0.02 + 0.30*g.lamps.x);
        shine = vec3(0.);
        if far < 1. {
            let seen = hall(vec2(i.uv.x, 1. - i.uv.y), i.shade.g*16., i.shade.b*32., n, view, vis);
            inside = mix(seen.seen + seen.shine, inside, far);
        }
    } else if abs(n.y) < 0.7 && far < 1. {
        let pick = own;
        let size = i.shade.gb*16.;
        let deep = room(pick, size, vec2(i.uv.x, 1.-i.uv.y)*size, n, view);
        inside = mix(deep*0.86*daylight(), inside, far);
        shine = mix(deep*on*3.2, shine, far);
    }
    // Subtle per-pane glass tint & wave distortion without milky flat fog.
    let code = u32(i.shade.r*255. + 0.5);
    let pane = select(fract(f32(code & 15u)/16. + f32(code >> 4u)*0.37 + i.seed*3.1), i.shade.r, great);
    let coat = select(mix(vec3(0.80,0.96,0.94), vec3(0.84,0.93,1.05), step(0.5,fract(i.seed*7.3))), vec3(0.90, 0.96, 0.94), great)
        *(0.72 + 0.42*mix(pane, 0.40, far*0.6));
    let ray = reflect(-view, normalize(n + vec3(0.,(pane-0.5)*0.07,0.)));
    let nv = clamp(dot(n, view), 0., 1.);
    // Physically grounded architectural glass Fresnel: transparent straight-on,
    // crisp sky/cloud reflection at grazing angles.
    let fresnel = 0.055 + 0.88*pow(1. - nv, 4.4);
    let known = BOUNCES && bounced_share() > 0.;
    let up = select(normalize(vec3(ray.x, abs(ray.y)*0.82 + 0.04, ray.z)), raised(ray), known);
    let env = mirrored(i.world, n, up, i.height, 0.025, i.seed)*coat*mix(0.42, 1., open_sky);
    let glare = g.tone.rgb*g.sun.w*vis*3.4*pow(max(dot(ray,g.sun.xyz),0.),480.);
    let refl_weight = mix(fresnel + 0.055, fresnel + 0.18, far);
    return (inside + shine)*(1. - refl_weight*0.85)*mix(vec3(1.), coat, 0.28) + env*refl_weight + glare;
}

// Facades of buildings made by the client. A plain wall holds bays and storeys,
// each with an opening, its reveal, a frame and panes. `SKINS` comes from
// `buildings/skin.rs`. Places on the wall are in metres.
const FACADE: u32 = 6u;
const LAMP: u32 = 7u;
// When it shines: always, after dark, and the lights of a junction in turn. Matches
// `LAMPS` in `models.rs`.
const ALWAYS: u32 = 0u;
const AFTER_DARK: u32 = 1u;
const RED: u32 = 2u;
const AMBER: u32 = 3u;
const GO: u32 = 4u;
const WAIT: u32 = 5u;

// How far a light of a junction is lit. `green` tells when its way turns green, in
// quarters of a second. Matches `roads/lights.rs`: a cycle of 45 seconds, green up to
// 16.5 and amber up to 19. People have time to reach the other side before that.
fn signal(which: u32, green: f32) -> f32 {
    let since = fract((g.forward.w - green*0.25)/45.)*45.;
    let walks = since < 10.;
    let blinks = !walks && since < 15. && fract(since*2.) < 0.5;
    switch which {
        case RED: { return select(0., 1., since >= 19.); }
        case AMBER: { return select(0., 1., since >= 16.5 && since < 19.); }
        case GO: { return select(0., 1., since < 16.5); }
        case WAIT: { return select(0., 1., since >= 15.); }
        default: { return select(0., 1., walks || blinks); }
    }
}
const SIGNS: u32 = 12u;
const HOMES: u32 = 5u;
const DOORS: u32 = 6u;
const SHOPS: u32 = 7u;
const ARCH: u32 = 13u;
const STAGGER: u32 = 14u;
const MOSAIC: u32 = 15u;
const DISPLAY: u32 = 16u;
// Marks a screen that is a whole wall. Matches `buildings/mason.rs`.
const WHOLE: u32 = 1u;
// A printed board under lamps, and a screen that shows one print after another. Their
// `finish.w` names the piece. Both match `buildings/mason.rs`.
const PRINT: u32 = 2u;
const REEL: u32 = 3u;
// How long a screen shows a print, in seconds. All of them change at once.
const TURN: f32 = 7.;

// How much of a pixel as wide as `w` lies between two lines that come back
// every `step` metres. Where a pixel spans whole steps it is their mean share.
fn between(x: f32, low: f32, high: f32, w: f32, step: f32) -> f32 {
    let near = clamp((min(x + w*0.5, high) - max(x - w*0.5, low))/w, 0., 1.);
    return mix(near, (high - low)/step, smoothstep(0.35, 1.1, w/step));
}

fn within(p: vec2<f32>, low: vec2<f32>, high: vec2<f32>, w: vec2<f32>, step: vec2<f32>) -> f32 {
    return between(p.x, low.x, high.x, w.x, step.x)*between(p.y, low.y, high.y, w.y, step.y);
}

// What stands across the street in the glass of a tower. Where nothing is known of
// the town: a dark, uneven line of roofs with light windows, and the sky above. The
// view looks down on the city, where a true mirror would show little but the street,
// so the ray is lifted.
fn city_glass(world: vec3<f32>, n: vec3<f32>, ray: vec3<f32>, height: f32, seed: f32) -> vec3<f32> {
    if BOUNCES && bounced_share() > 0. {
        let way = raised(ray);
        let puffs = clouds(way);
        let heaven = mix(clear_sky(way), puffs.rgb*0.95, puffs.w*0.8);
        return town_mirror(world, n, way, heaven, scale_at(world));
    }
    let turn = atan2(ray.x, ray.z);
    let up = ray.y*0.5 + 0.46 + height*0.0045;
    let tall = 0.22 + 0.30*noise(vec2(turn*3.1, seed*17.)) + 0.12*step(0.62, noise(vec2(turn*7.3, seed*5.)));
    let dir = normalize(vec3(ray.x, clamp(up, 0.06, 0.95), ray.z));
    var heaven = mix(clear_sky(dir), vec3(0.50,0.62,0.74)*daylight(), 0.38);
    let puffs = clouds(dir);
    heaven = mix(heaven, puffs.rgb*0.95, puffs.w*0.80);
    // Fronts in the sun stand out from those in the shade.
    let sunny = 0.5 + 0.5*dot(normalize(ray.xz + vec2(1e-4)), -normalize(g.sun.xz));
    let front = mix(vec3(0.13,0.16,0.20), vec3(0.42,0.39,0.35), smoothstep(0.35, 0.9, sunny)*noise(vec2(turn*7.3 + 3., seed*5.)));
    var block = front*(0.70 + 0.6*noise(vec2(turn*13., up*9.)))*daylight();
    if g.lamps.x > 0. {
        // Light windows across the street.
        let cell = floor(vec2(turn*34., up*42.));
        block += room_light(hash(cell + seed*13.), true)*0.16;
    }
    return mix(block, heaven, smoothstep(tall - 0.05, tall + 0.05, up));
}

// Whether a place lies under the round head of a window.
fn arched(p: vec2<f32>, low: vec2<f32>, high: vec2<f32>, w: f32) -> f32 {
    let r = (high.x - low.x)*0.5;
    let q = p - vec2(low.x + r, high.y - r);
    let inside = clamp((r - length(q))/max(w, 1e-3) + 0.5, 0., 1.);
    return mix(select(inside, 1., q.y < 0.), 0.93, smoothstep(0.6, 2.0, w));
}

// A board of a shop, by a number from 0 to 1. `p` runs over it from its lower left
// corner, and `w` is how much of it a pixel covers. `tools/signs/build.py` lays out
// the sheets: 20 wide boards in the upper half, and 12 upright ones below them.
fn sign_at(nation: u32, upright: bool, pick: f32, p: vec2<f32>, w: vec2<f32>) -> vec3<f32> {
    let k = u32(pick*select(19.99, 11.99, upright));
    let size = select(vec2(0.25, 0.1), vec2(1./12., 0.5), upright);
    let corner = select(vec2(f32(k % 4u), f32(k/4u))*size, vec2(f32(k)*size.x, 0.5), upright);
    let texels = vec2(2048., 1024.);
    // The smallest pictures would mix it with its neighbours.
    let reach = min(w*size, 16./texels);
    let rim = max(reach, 1./texels)*0.6;
    let at = clamp(corner + vec2(p.x, 1. - p.y)*size, corner + rim, corner + size - rim);
    return textureSampleGrad(signs, material_filter, at, nation, vec2(reach.x, 0.), vec2(0., reach.y)).rgb;
}

// A place on a sheet of prints: posters, wide pictures, marks of brands and a line of
// words. `p` runs from the upper left corner of the piece, and `gx` and `gy` tell how it
// moves from pixel to pixel. Matches `Piece` in `buildings/mason.rs` and
// `tools/signs/posters.py`.
fn piece_at(nation: u32, kind: u32, number: u32, p: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>) -> vec3<f32> {
    var corner = vec2(0., 928.);
    var size = vec2(2048., 96.);
    switch kind {
        case 0u: { size = vec2(256., 384.); corner = vec2(f32(number % 8u)*256., 0.); }
        case 1u: { size = vec2(512., 288.); corner = vec2(f32(number % 4u)*512., 384.); }
        case 2u: { size = vec2(128., 128.); corner = vec2(f32(number % 16u), f32((number/16u) % 2u))*128. + vec2(0., 672.); }
        default: {}
    }
    // The smallest pictures would mix it with its neighbours.
    let most = max(max(length(gx*size), length(gy*size))/16., 1.);
    let dx = gx*size/most;
    let dy = gy*size/most;
    let rim = min(0.6*max(abs(dx) + abs(dy), vec2(1.)), size*0.5);
    let at = clamp(p*size, rim, size - rim);
    return textureSampleGrad(signs, material_filter, (corner + at)/vec2(2048.,1024.), nation + 4u,
                             dx/vec2(2048.,1024.), dy/vec2(2048.,1024.)).rgb;
}

// What a screen shows that goes through the prints of its kind. The next one pushes the
// last one out.
fn reel_at(nation: u32, piece: u32, show: u32, uv: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>) -> vec3<f32> {
    let clock = g.forward.w/TURN;
    let moved = smoothstep(0.93, 1., fract(clock));
    let along = uv.x + moved;
    let number = (piece & 63u) + show + u32(floor(clock)) + u32(floor(along));
    var c = piece_at(nation, piece >> 6u, number, vec2(fract(along), uv.y), gx, gy);
    // Up close it falls apart into its lamps.
    let lamps = select(vec2(512., 288.), vec2(256., 384.), (piece >> 6u) == 0u);
    let close = 1. - smoothstep(0.16, 0.42, max(length(gx*lamps), length(gy*lamps)));
    if close > 0. {
        let lamp = 1. - smoothstep(0.24, 0.52, length(fract(uv*lamps) - 0.5));
        c *= mix(1., 0.22 + 1.35*lamp, close);
    }
    return c*screenlight();
}

// The wall of a building that is one screen: rows of lamps on the frames before
// its glass, with a joint at every floor. Up close the glass shows between them.
fn media_wall(i: ModelOut, n: vec3<f32>, step_u: vec2<f32>, step_v: vec2<f32>) -> vec3<f32> {
    let size = i.shade.gb*255.;
    let uv = vec2(i.uv.x/size.x, 1. - i.uv.y/size.y);
    let light = show_at(uv, size, u32(i.tint.a + 0.5), step_u/size, step_v/size)*screenlight();
    let w = max(vec2(length(vec2(step_u.x, step_v.x)), length(vec2(step_u.y, step_v.y))), vec2(1e-3));
    let row = abs(fract(i.uv.y/0.30) - 0.5);
    let lamp = abs(fract(i.uv.x/0.30) - 0.5);
    let tubes = smoothstep(0.47, 0.30, row)*mix(1., smoothstep(0.52, 0.30, lamp), 1. - smoothstep(0.02, 0.06, w.x));
    let near = 1. - smoothstep(0.06, 0.20, w.y);
    let joints = (1. - 0.85*between(i.uv.y - 4.*floor(i.uv.y/4.), 0., 0.20, w.y, 4.))
        *(1. - 0.6*between(i.uv.x - 3.*floor(i.uv.x/3.), 0., 0.07, w.x, 3.));
    let on = mix(0.86, tubes*1.12, near)*joints;
    let view = eye_direction(i.world);
    let around = city_glass(i.world, n, reflect(-view, n), i.height, i.seed)*mix(0.45, 1., open_sky);
    let edge = pow(1. - clamp(dot(n, view), 0., 1.), 5.);
    return light*on + around*(0.10 + 0.22*(1. - on) + 0.4*edge);
}

struct Wall {
    albedo: vec3<f32>,
    openness: f32,       // what the reveal leaves of sky and sun
    glass: f32,          // share of the pixel that is glass
    behind: vec3<f32>,   // light that comes from the glass
    reveal_n: vec3<f32>, // analytical inner normal of the recessed window reveal
    reveal_mix: f32,     // blend from wall relief normal toward reveal_n
    cut: f32,            // share of the pixel within an opening, where no brick lies
};

fn facade(i: ModelOut, n: vec3<f32>, wall: vec3<f32>, vis: f32, w: vec2<f32>) -> Wall {
    let which = (i.finish.z & 15u) | ((i.finish.z >> 1u) & 16u);
    let s = SKINS[which];
    let step = vec2(s.bay, s.storey);
    var place = i.uv;
    if which == STAGGER {
        // Every other floor moves on by half a bay.
        let row = floor(place.y/step.y);
        place.x += 0.5*step.x*(row - 2.*floor(row*0.5));
    }
    let cell = floor(place/step);
    let at = place - cell*step;
    // A curtain wall is glass before its floors too.
    let low = vec2(s.pier, select(s.sill, 0., s.glassy > 0.5));
    let high = step - vec2(s.pier, s.head);
    let view = eye_direction(i.world);
    let right = normalize(cross(vec3(0.,1.,0.), n) + vec3(1e-5,0.,0.));
    let facing = max(dot(view, n), 0.08);
    // Through the opening the eye meets the glass farther along.
    let slip = clamp(-vec2(dot(view,right), view.y)/facing*s.deep, -step*0.45, step*0.45);
    let seen = at + slip;
    var opening = within(at, low, high, w, step);
    if which == ARCH { opening *= arched(at, low, high, w.x); }
    // Some fields of a mosaic are closed, each in a tone of its own.
    let field = hash(cell*1.9 + i.seed*61.);
    if which == MOSAIC { opening *= mix(step2(field - 0.40), 0.60, smoothstep(0.35, 1.1, max(w.x/step.x, w.y/step.y))); }
    // Seen from far away the reveal is a share of the opening as well.
    let hidden = 1. - clamp(abs(slip)/(high - low), vec2(0.), vec2(0.9));
    let round_ = select(1., arched(seen, low, high, w.x), which == ARCH);
    let clear = mix(within(seen, low, high, w, vec2(1e4))*round_, hidden.x*hidden.y,
                    smoothstep(0.35, 1.1, max(w.x/step.x, w.y/step.y)));
    // The sun gets past the reveal onto part of the glass only.
    let toward = dot(g.sun.xyz, n);
    var lit = 0.;
    if toward > 0.02 {
        let sunward = clamp(vec2(dot(g.sun.xyz,right), g.sun.y)/toward*s.deep, -step, step);
        lit = vis*mix(within(seen + sunward, low, high, w, vec2(1e4)), 0.5, smoothstep(0.35, 1.1, w.y/step.y));
    }

    let part = (high - low)/vec2(s.panes, s.rows);
    let inner = clamp(seen - low, vec2(0.), high - low - 1e-3);
    let pane = floor(inner/part);
    let spot = inner - pane*part;
    let rim = vec2(s.bar*0.5);
    var bare = within(spot, rim, part - rim, w, part);
    // One pane of a shop is its door, with a stronger frame, a light above it and a
    // bar to pull.
    if which == SHOPS && pane.x == floor(hash(cell*2.7 + i.seed*13.)*2.99) {
        let stile = within(spot, vec2(0.10, 0.12), vec2(part.x - 0.10, 2.22), w, part);
        let lamp = within(spot, vec2(0.10, 2.34), part - 0.08, w, part);
        let pull = within(spot, vec2(0.17, 0.85), vec2(0.20, 1.45), w, part);
        bare = min(bare, max(stile, lamp)*(1. - pull));
    }

    let id = cell*vec2(s.panes, s.rows) + pane;
    let far = smoothstep(0.10, 0.45, max(w.x, w.y));
    let tone = mix(hash(id + i.seed*53.), 0.5, far*0.75);
    let pick = hash(cell*1.37 + i.seed*31.);

    // Every pane leans a little its own way, less where panes merge.
    let lean = (vec2(hash(id + 3.7), hash(id + 9.1)) - 0.5)*0.035*(1. - 0.8*far);
    let true_n = normalize(n + right*lean.x + vec3(0., lean.y, 0.));
    let ray = reflect(-view, true_n);
    let nv = clamp(dot(n, view), 0., 1.);
    let edge = pow(1. - nv, 4.4);
    // Physically grounded dielectric Fresnel: deep clear interiors straight-on for
    // residential/masonry windows, richer architectural sky reflection on curtain walls.
    let base_refl = select(0.07, 0.20, s.glassy > 0.5);
    let fresnel = base_refl + (0.92 - base_refl)*edge;
    let coat = i.pane*(0.80 + 0.44*tone);
    // Most of a wall is no glass. What nobody sees is not worked out.
    let visible = opening*clear*bare > 0.004;
    var around = vec3(0.);
    if visible { around = city_glass(i.world, n, ray, i.height, i.seed)*mix(0.45, 1., open_sky); }

    // Some floors of an office are lit from end to end.
    let work = which != HOMES && which != DOORS;
    let whole = work && hash(vec2(cell.y, i.seed*43.)) < 0.45;
    let own_light = select(pick, hash(vec2(cell.y*3.1, i.seed*71.)), whole);
    let on = mix(room_light(own_light, work), rooms_light(work),
                 smoothstep(0.35, 1.1, max(w.x/step.x, w.y/step.y)))*f32(which != SIGNS);
    var shine = on*0.44;
    var inside = vec3(0.020,0.026,0.030)*daylight();
    let sells = which == SHOPS || which == DISPLAY;
    if visible && far < 1. && which != SIGNS && !sells {
        let size = vec2(high.x - low.x, high.y - low.y);
        let deep = room(pick, size, inner, n, view);
        inside = mix(deep*(0.38 + 0.36*lit)*daylight(), inside*(0.72 + 0.56*tone), max(far, s.glassy*0.60));
        shine = mix(deep*on*2.9, shine, max(far, s.glassy*0.30));
    }
    // Back-painted glass covers the floors of a curtain wall.
    let floors = s.glassy*(1. - between(at.y, s.sill, s.storey, w.y, s.storey));
    inside = mix(inside, i.pane*0.16*daylight(), floors*0.9);
    shine *= 1. - 0.92*floors;
    // Shops stay open into the evening.
    let shop = s.glow*vec3(1.05,0.80,0.52)*(0.45 + 0.75*hash(cell + 17.3 + i.seed*3.));
    // What stands in it shows against the light.
    let goods = 0.25 + 2.6*dot(inside, vec3(0.4))/max(daylight().g, 0.05);
    let glow = shop*mix(0.42, 1., g.lamps.x)*mix(1., min(goods, 1.35)*smoothstep(0.02, 0.24, g.lamps.z), g.lamps.x);
    if visible && far < 1. && sells {
        // Lit by its own lamps by day as well, and by what light falls in.
        let lamps = mix(vec3(1.05,0.98,0.88), vec3(1.10,0.86,0.60), hash(cell*5.3 + i.seed*3.));
        let open_ = mix(1., smoothstep(0.02, 0.24, g.lamps.z), g.lamps.x);
        let deep = shop_room(fract(pick*0.61 + i.seed), high - low, inner, n, view, max(w.x, w.y));
        let bright = daylight()*(0.20 + 0.55*lit) + lamps*mix(0.26, 0.44, g.lamps.x)*open_;
        inside = mix(deep*bright, inside + glow, far);
        shine *= far;
    } else {
        inside += glow;
    }

    let glare = g.tone.rgb*g.sun.w*lit*1.8*pow(max(dot(ray,g.sun.xyz),0.),500.);
    var out: Wall;
    out.behind = inside*(1. - fresnel*0.86) + shine*(1. - 0.52*edge) + around*coat*(fresnel*1.08 + 0.03) + glare;
    out.glass = opening*clear*bare;
    out.cut = opening;
    // Frames take a deeper anodized tone of the wall for sharp architectural contrast.
    let frame = opening*clear*(1. - bare);
    let reveal = opening*(1. - clear);
    // Analytical 3D normal of whichever recessed reveal face (jamb, sill or lintel) the
    // view ray intersects first, so deep windows catch crisp directional sun and shadow.
    let tx = select(select(2., (high.x - at.x)/max(slip.x, 1e-4), seen.x > high.x),
                    (at.x - low.x)/max(-slip.x, 1e-4), seen.x < low.x);
    let ty = select(select(2., (high.y - at.y)/max(slip.y, 1e-4), seen.y > high.y),
                    (at.y - low.y)/max(-slip.y, 1e-4), seen.y < low.y);
    let jamb_n = select(-right, right, slip.x < 0.);
    let sill_n = select(vec3(0., -1., 0.), vec3(0., 1., 0.), slip.y < 0.);
    let hit_jamb = smoothstep(-0.08, 0.08, ty - tx);
    out.reveal_n = normalize(mix(sill_n, jamb_n, hit_jamb));
    out.reveal_mix = clamp(reveal, 0., 1.)*(1. - far)*select(1., 0., which == SIGNS);
    let metal = mix(vec3(0.028), i.shade.rgb*i.tint.rgb, select(0.20, 0.48, s.glassy > 0.5));
    out.albedo = mix(mix(wall, wall*0.86, reveal), metal, frame/max(1. - out.glass, 1e-3)*step2(1. - out.glass));
    out.openness = mix(1., 0.54, clamp(reveal + frame*0.55, 0., 1.));
    if which == MOSAIC {
        let tone = mix(0.55 + 0.95*fract(field*7.3), 1., far*0.6);
        out.albedo = mix(out.albedo, wall*tone, step2(0.40 - field)*(1. - opening));
    } else if s.glassy < 0.5 && !sells && which != SIGNS {
        // A pale sill, rain-drip streaks from sill ends, lintel shade and storey line AO.
        let bare_wall = 1. - opening;
        let sill = between(at.y, low.y - 0.11, low.y, w.y, step.y)*between(at.x, low.x - 0.10, high.x + 0.10, w.x, step.x);
        let end_dist = min(abs(at.x - low.x), abs(at.x - high.x));
        let sill_ends = 0.45 + 0.85*exp(-end_dist*4.5);
        let run = noise(vec2(place.x*3.4, cell.y*7. + i.seed*9.))*between(at.x, low.x - 0.08, high.x + 0.08, w.x, step.x)
            *step2(low.y - 0.11 - at.y)*smoothstep(0., low.y, at.y)*sill_ends;
        let head = between(at.y, high.y, high.y + 0.09, w.y, step.y)*between(at.x, low.x - 0.04, high.x + 0.04, w.x, step.x);
        let spandrel = between(at.y, step.y - 0.14, step.y, w.y, step.y)*(1. - far*0.7);
        out.albedo *= 1. + bare_wall*(0.18*sill - 0.24*run - 0.26*head - 0.12*spandrel);
    }
    // Shops carry boards above their windows, each in its own colours.
    if which == SHOPS || which == SIGNS {
        let upright = which == SIGNS;
        let top = select(vec4(0.20, high.y + 0.13, step.x - 0.20, step.y - 0.14), vec4(0.03, 0.05, step.x - 0.03, step.y - 0.05), upright);
        let board = within(at, top.xy, top.zw, w, step)*step2(hash(cell + i.seed*77.) - select(0.12, -1., upright));
        // Neighbours never sell the same: 7 and 20 share no factor, nor 5 and 12.
        // The two sides of an upright board differ by where they face. Shops count
        // on around their building, since the wall of a round one faces everywhere.
        let begins = i.seed*3.7 + select(0., hash(round(n.xz*3.) + 5.), upright);
        let who = fract(begins + select(cell.x*7./20. + cell.y*3./20., cell.x*5./12., upright));
        let size = top.zw - top.xy;
        let paint = sign_at(nation_at(i.world.xz), upright, who, (at - top.xy)/size, w/size)*0.82;
        // After dark most of them are lit from behind.
        let lit_ = mix(0.05, select(0.10, 1.25, hash(cell*3.1 + i.seed*23.) > 0.22), g.lamps.x);
        out.behind = mix(out.behind, paint*(ambient(n) + sunshine(n, vis) + lit_), board);
        out.glass = max(out.glass, board);
    }
    return out;
}

fn step2(x: f32) -> f32 { return select(0., 1., x > 0.); }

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

// Light on a sheet of cloth, and the sun that shines through it.
fn woven(i: ModelOut, facing: vec3<f32>) -> vec3<f32> {
    var c = i.shade.rgb;
    let soft = max(scale_at(i.world), 0.002);
    // Small creases fan out from the corner that carries the sheet.
    let fan = atan2(i.uv.y + 0.15, i.uv.x + 0.15);
    let far = length(i.uv);
    let crease = noise(vec2(fan*9., far*1.6 + i.seed*31.)) - 0.5;
    let puck = noise(i.uv*vec2(5., 7.) + i.seed*57.) - 0.5;
    let close = 1. - smoothstep(0.01, 0.06, soft);
    var fold = crease*0.55 + puck*0.25;
    if i.finish.z == NET {
        // It is drawn tight from tie to tie. Every sheet has faded in its own way.
        let post = (fract(i.uv.x/TIES.x) - 0.5)*TIES.x;
        let lift = (fract(i.uv.y/TIES.y + 0.5) - 0.5)*TIES.y;
        let ray = atan2(lift, post);
        let near = 1. - smoothstep(0.05, 0.75, length(vec2(post, lift)));
        fold = 0.16*sin(ray*5. + i.seed*9.)*near + 0.35*puck;
        c *= 0.90 + 0.20*hash(floor(vec2(i.world.x + i.world.z, i.world.y)/vec2(3., 3.4)));
        // Pipes and boards show through as shadows.
        let pipe = 1. - smoothstep(0.03, 0.03 + max(soft, 0.02), abs(post));
        let board = 1. - smoothstep(0.05, 0.05 + max(soft, 0.05), abs(lift + 0.03));
        c *= 1. - 0.16*pipe - 0.24*board;
        // Open mesh, while a pixel is finer than it is.
        let mesh = 1. - smoothstep(0.004, 0.016, soft);
        let holes = sin(i.uv.x*157.)*sin(i.uv.y*157.);
        c *= 1. - mesh*(0.10 + 0.16*holes);
    } else if i.finish.z != FLAG && i.finish.z != BANNER {
        // Washing falls in upright folds, deeper toward its foot.
        let lie = i.uv.x + dot(c, vec3(3.1, 5.3, 7.7)) + i.seed;
        let deep = min(0.35 + i.uv.y, 1.)*close;
        fold += (0.75*sin(lie*27.) + 0.45*sin(lie*47. + 1.3))*deep;
        // Worn cotton is never as bright as fresh paint.
        c *= 0.80 - 0.12*deep*(sin(lie*27. + 1.) + 0.6*sin(lie*47. + 2.3));
    }
    let n = normalize(facing + cross(vec3(0., 1., 0.), facing)*fold*close);
    if i.finish.z == FLAG {
        // The town's own sign: three towers in a ring, on a flag of 1.6 by 1.06 m.
        let p = vec2(i.uv.x - 0.82, 0.53 - i.uv.y);
        let ring = abs(length(p) - 0.27) - 0.022;
        let q = abs(vec3(p.x + 0.115, p.x, p.x - 0.115)) - 0.040;
        let foot = -0.13 - p.y;
        let tower = max(q, max(vec3(foot), p.y - vec3(0.03, 0.16, 0.09)));
        let sign = min(ring, min(tower.x, min(tower.y, tower.z)));
        let ink = select(vec3(0.80, 0.78, 0.70), vec3(0.85, 0.52, 0.06), c.r > 3.*max(c.g, c.b));
        c = mix(ink, c, smoothstep(-0.5*soft, 0.5*soft, sign));
        // A strip of canvas holds the rope.
        c = mix(vec3(0.72, 0.70, 0.64), c, smoothstep(0.05 - soft, 0.05 + soft, i.uv.x));
        // The hem is folded over, so less light passes.
        let edge = min(1.6 - i.uv.x, min(i.uv.y, 1.06 - i.uv.y));
        c *= mix(1., 0.80 + 0.20*smoothstep(0.022, 0.022 + soft, edge), close);
    }
    // Threads, while a pixel is finer than they are.
    let thread = 1. - smoothstep(0.0008, 0.0022, scale_at(i.world));
    c *= 1. + 0.13*thread*sin(i.uv.x*900.)*sin(i.uv.y*900.);
    let sun = dot(n, g.sun.xyz);
    // The side in the sun decides whether something else shades it.
    let vis = visibility(i.world, select(-n, n, sun > 0.));
    open_sky *= i.shade.a;
    let through = g.tone.rgb*g.sun.w*vis*max(-sun, 0.);
    let glow = c*mix(c, vec3(1.), 0.45);
    return c*(ambient(n) + sunshine(n, vis)) + glow*(through*0.5 + ambient(-n)*0.12);
}

// What a wall of a house stands under, and how far houses reach into the ground, in
// metres. Matches `homes/kit.rs`.
const HOUSE: u32 = 1u;
const PLASTER: u32 = 1u;
const EAVE: u32 = 2u;
const SILL: u32 = 3u;
const CAP: u32 = 4u;
const BURIED: f32 = 1.2;

// Blocks along and up in the picture of a laid wall, how far every other row is moved,
// and how much their tones differ. Follows `tools/buildings/textures.py`.
fn blocks(layer: u32) -> vec4<f32> {
    switch layer {
        case 2u: { return vec4(8., 28., 0.5, 0.34); }
        case 3u: { return vec4(4., 8., 0.5, 0.12); }
        case 4u: { return vec4(2., 3., 0., 0.16); }
        case 6u: { return vec4(10., 8., 0., 0.26); }
        case 15u: { return vec4(16., 32., 0.5, 0.11); }
        case 20u: { return vec4(1., 2., 0., 0.11); }
        case 21u: { return vec4(2., 4., 0., 0.06); }
        case 27u: { return vec4(2., 4., 0.5, 0.09); }
        case 28u: { return vec4(3., 6., 0.5, 0.08); }
        case 29u: { return vec4(16., 4., 0., 0.12); }
        case 30u: { return vec4(8., 1., 0., 0.14); }
        case 41u: { return vec4(8., 12., 0.5, 0.16); }
        case 42u: { return vec4(8., 8., 0., 0.13); }
        case 43u: { return vec4(4., 8., 0.5, 0.10); }
        case 44u: { return vec4(2., 16., 0.5, 0.24); }
        case 45u: { return vec4(2., 4., 0., 0.10); }
        case 49u: { return vec4(2., 2., 0., 0.15); }
        default: { return vec4(0.); }
    }
}

// Per-brick / per-slab / per-cassette tonal variation so tiled architectural
// textures never visibly repeat across tall towers, houses or GLB facades.
fn block_variation(layer: u32, uv: vec2<f32>, seed: f32, spread: f32, coat: f32) -> vec3<f32> {
    let b = blocks(layer);
    if b.x <= 0. { return vec3(1.); }
    var high = uv.y*b.y;
    if layer == TILES {
        // A tile hangs further down on its roll.
        high -= 0.11*pow(max(sin(3.14159*min(fract(uv.x*b.x)/0.44, 1.)), 0.), 0.82);
    }
    let row = floor(high);
    let odd = row - 2.*floor(row*0.5);
    let block = vec2(floor(uv.x*b.x + odd*b.z), row) + floor(seed*97.)*vec2(13., 7.);
    let clear = coat*(1. - smoothstep(0.25, 0.7, spread*b.y));
    let hue = select(select(0.10, 0.22, layer == SLAT), 0.40, layer == 2u);
    let warm = (hash(block + 41.3) - 0.5)*vec3(hue, 0., -hue);
    return vec3(1.) + b.w*clear*(hash(block) - 0.5 + warm);
}

// How much of its own pattern a wall keeps. The slabs and panels of one building come
// from one quarry and one works: from across the street they are a calm surface.
fn figured(layer: u32) -> f32 {
    switch layer {
        case 3u, 28u: { return 0.42; }
        case 21u, 27u: { return 0.50; }
        default: { return 1.; }
    }
}

struct Worn {
    stain: vec3<f32>,
    chalk: f32, // how much of its colour the sun has taken
    pool: f32,  // water that stands on it
};

// What years by the sea do to a harbour, in patches wider than any texture: stains and
// puddles on the ground, and paint that the sun has bleached on steel.
// Tar that cars have driven over for years: lengths laid at different times, damp and
// dust in broad patches, and drops of oil. The roads of the map do this for themselves.
fn driven(p: vec2<f32>, layer: u32, scale: f32) -> Worn {
    let near = 1. - smoothstep(0.7, 1.6, scale);
    let broad = 0.55*noise(p*0.09 + 13.) + 0.30*noise(p*0.37 + 5.) + 0.15*noise(p*1.3);
    var tone = 0.80 + 0.40*broad;
    let drops = smoothstep(0.80, 0.90, noise(p*3.1 + 41.))*smoothstep(0.45, 0.70, noise(p*0.33 + 77.));
    let low = 0.62*noise(p*0.14 + 71.) + 0.38*noise(p*0.55 + 29.);
    let edge = mix(0.97, 0.56, g.fall.x);
    let pool = smoothstep(edge, edge + 0.03, low)*near;
    let damp = smoothstep(edge - 0.10, edge + 0.01, low)*near;
    tone *= (1. - 0.30*drops*near)*(1. - 0.16*damp - 0.20*pool);
    if layer == LINES { tone = mix(1., tone, 0.55); }
    let dust = smoothstep(0.52, 0.80, noise(p*0.21 + 55.));
    return Worn(vec3(tone)*mix(vec3(1.), vec3(1.04, 1.0, 0.94), dust), 0., pool);
}

// A lawn is never one green: some of it is dry, some of it grows faster, and it is
// darker where it is thick.
fn mown(p: vec2<f32>, scale: f32) -> Worn {
    let near = 1. - smoothstep(0.7, 1.6, scale);
    let dry = smoothstep(0.42, 0.80, 0.6*noise(p*0.23 + 9.) + 0.4*noise(p*0.9 + 31.));
    let thick = smoothstep(0.40, 0.75, 0.5*noise(p*0.55 + 3.) + 0.5*noise(p*2.4 + 17.));
    let fine = noise(p*7.3)*(1. - smoothstep(0.05, 0.2, scale));
    let tone = mix(vec3(1.), vec3(0.76, 0.80, 0.78), thick*near)*mix(vec3(1.), vec3(1.14, 0.98, 0.80), dry*near);
    return Worn(tone*(0.92 + 0.16*fine), 0., 0.);
}

fn weathered(layer: u32, up: f32, world: vec3<f32>, scale: f32) -> Worn {
    if up > 0.9 && (layer == ASPHALT || layer == LINES) { return driven(world.xz, layer, scale); }
    if up > 0.9 && layer == GRASS { return mown(world.xz, scale); }
    let ground = up > 0.9 && (layer == YARD || layer == PLAZA);
    let steel = layer == CONTAINER || layer == GIRDER || layer == PLATING || layer == RUSTED;
    if !(ground || steel) || scale > 1.6 { return Worn(vec3(1.), 0., 0.); }
    let near = 1. - smoothstep(0.7, 1.6, scale);
    let p = world.xz;
    if ground {
        let broad = noise(p*0.055 + 3.1);
        let cloud = 0.6*broad + 0.4*noise(p*0.31 + 17.);
        let dark = smoothstep(0.50, 0.78, cloud);
        let rusty = smoothstep(0.70, 0.86, 0.5*noise(p*0.12 + 41.) + 0.5*noise(p*0.9 + 5.));
        // Slabs have sunk a little here and there. More stands there in the rain.
        let low = 0.58*noise(p*0.10 + 71.) + 0.30*noise(p*0.42 + 29.) + 0.12*noise(p*1.9);
        let edge = mix(select(0.86, 0.92, layer == PLAZA), 0.52, g.fall.x);
        let pool = smoothstep(edge, edge + 0.025, low);
        let damp = smoothstep(edge - 0.09, edge + 0.01, low);
        var stain = mix(vec3(1.), vec3(0.89, 0.885, 0.87), dark*near);
        stain *= mix(vec3(1.), vec3(1.02, 0.90, 0.78), 0.30*rusty*near);
        stain *= 1. - (0.18*damp + 0.22*pool)*near;
        return Worn(stain, 0., pool*near);
    }
    let along = p.x*0.8 + p.y*0.6;
    let patch_ = 0.6*noise(vec2(along*0.23, world.y*0.19)) + 0.4*noise(vec2(along*0.9 + 7., world.y*0.7));
    let soot = smoothstep(0.42, 0.80, noise(vec2(along*2.3 + 13., world.y*0.11)))*(1. - abs(up));
    return Worn(vec3(1.) - vec3(0.06, 0.07, 0.085)*soot*near, 0.15*smoothstep(0.35, 0.80, patch_)*near, 0.);
}

struct Aged {
    colour: vec3<f32>,
    sky: f32,
    rough_add: f32,
};

// A roof after years of sun and rain: paler where it is dry, darker in runs that go down
// the slope, with moss where the sun comes last and in the corners, and spots of lichen.
fn aged_roof(world: vec3<f32>, n: vec3<f32>, bare: vec3<f32>, layer: u32, seed: f32, far: f32) -> Aged {
    if far > 1.35 { return Aged(bare, 1., 0.); }
    let macro_near = 1. - smoothstep(0.45, 1.35, far);
    let fine_near = 1. - smoothstep(0.18, 0.52, far);
    let age_h = fract(seed*7.31);
    let age = mix(0.45, 1.45, age_h*0.6 + age_h*age_h*0.4);
    let metal = layer == SEAM || layer == CORRUGATED;
    let p = world.xz;
    let broad = noise(p*0.26 + seed*19.);
    let med = noise(p*0.85 + 7.3);
    let fine = noise(p*2.6 + seed*5.);
    var c = bare;
    // Sun and dust take some of the colour, in patches.
    let luma = dot(c, vec3(0.2126, 0.7152, 0.0722));
    let dry = smoothstep(0.30, 0.85, broad*0.6 + med*0.4)*macro_near*age;
    c = mix(c, vec3(luma)*vec3(1.10, 1.07, 1.01), clamp(0.26*dry, 0., 0.36));
    // Rain runs down the slope, and leaves long dark marks.
    let way = normalize(n.xz + vec2(1e-5, 0.));
    let lies = vec2(dot(p, vec2(-way.y, way.x)), dot(p, way));
    let run = 0.62*noise(vec2(lies.x*1.9 + seed*31., lies.y*0.30)) + 0.38*noise(vec2(lies.x*5.3, lies.y*0.55 + seed*9.));
    let wet = smoothstep(0.50, 0.86, run)*macro_near*age*select(1., 0.45, metal);
    c *= mix(vec3(1.), vec3(0.72, 0.72, 0.71), clamp(0.62*wet, 0., 0.60));
    let north = smoothstep(0.30, -0.45, n.z)*0.65 + 0.35;
    let corner = clamp((1. - open_sky)*1.4, 0., 1.);
    var rough_add = 0.05*dry - 0.04*wet;
    if metal {
        // Only plain sheets rust, and only a little.
        let rust = smoothstep(0.66, 0.92, med*0.65 + fine*0.35)*macro_near*clamp(age - 0.7, 0., 0.8);
        if layer == CORRUGATED { c = mix(c, vec3(0.26, 0.14, 0.08), 0.12*rust); }
        c *= 1. - 0.18*corner*macro_near;
    } else {
        let moss = smoothstep(0.50, 0.86, broad*0.50 + med*0.28 + fine*0.22)*north + 0.40*corner;
        c *= mix(vec3(1.), vec3(0.60, 0.65, 0.46), clamp(0.40*moss*age*macro_near, 0., 0.50));
        let spots = smoothstep(0.76, 0.90, noise(p*7.7 + seed*3.))*smoothstep(0.40, 0.75, med)*fine_near;
        c = mix(c, vec3(luma)*vec3(1.50, 1.50, 1.36), 0.34*spots*age);
        rough_add += 0.08*spots;
    }
    return Aged(c, 1., rough_add);
}

// The wall or roof of a house after years of weather: distinct age per house,
// plaster blotching, repaint patches, runs of rain-dirt below eaves/sills/caps
// and rising damp/algae climbing cleanly above the plinth.
fn aged(i: ModelOut, bare: vec3<f32>, n: vec3<f32>, layer: u32) -> Aged {
    let far = scale_at(i.world);
    if n.y > 0.35 {
        return aged_roof(i.world, n, bare, layer, i.seed, far);
    }
    if abs(n.y) > 0.5 || far > 1.35 { return Aged(bare, 1., 0.); }
    let macro_near = 1. - smoothstep(0.45, 1.35, far);
    let fine_near = 1. - smoothstep(0.16, 0.46, far);
    let age_h = fract(i.seed*7.31);
    let age = mix(0.45, 1.55, age_h*0.6 + age_h*age_h*0.4);
    var c = bare;
    // Metres along the wall, whichever way it faces.
    let way = normalize(vec2(n.z, -n.x) + vec2(1e-5, 0.));
    let at = dot(i.world.xz, way) + i.seed*61.;
    let y = i.world.y;
    // Older plaster & paint softly chalks and fades in sunlight.
    let luma = dot(c, vec3(0.2126, 0.7152, 0.0722));
    c = mix(c, vec3(luma)*vec3(0.97, 0.95, 0.90), clamp(age - 0.60, 0., 0.95)*0.18*macro_near);
    // Render dries in broad mineral clouds and gets patched over the years.
    let cloud = 0.55*noise(vec2(at*0.38, y*0.48)) + 0.45*noise(vec2(at*1.45 + 9., y*1.65));
    let mend = smoothstep(0.68, 0.86, noise(vec2(at*0.24 + 31., y*0.30 + i.seed*13.)));
    c *= 1. + macro_near*0.24*(cloud - 0.5)*(0.72 + 0.30*age);
    c *= mix(vec3(1.), vec3(0.90, 0.89, 0.85), mend*0.32*macro_near*clamp(age - 0.45, 0., 1.));
    let thin = noise(vec2(at*7.2, y*0.28));
    let wide = noise(vec2(at*1.35 + 17., y*0.20));
    let below = max(f32(i.finish.w)*0.05 - i.height, 0.);
    var dirt = 0.;
    var sky = 1.;
    if i.finish.z == EAVE {
        sky = mix(0.50, 1., smoothstep(0., 1.75, below));
        dirt = 0.12*exp(-1.45*below)
            + (0.13*macro_near + 0.15*fine_near)*smoothstep(0.46, 0.86, mix(wide, thin, 0.55))*exp(-below/(0.45 + 2.1*wide));
    } else if i.finish.z == SILL {
        // Water runs off at both ends of a sill. The model says where they are.
        let ends = 1. - i.shade.a;
        dirt = ends*(0.16*macro_near + 0.34*fine_near*smoothstep(0.28, 0.74, thin))*exp(-below/(0.42 + 1.35*wide));
        sky = mix(0.68, 1., smoothstep(0., 0.40, below));
    } else if i.finish.z == CAP {
        dirt = (0.14*macro_near + 0.30*fine_near*smoothstep(0.28, 0.72, 0.5*thin + 0.5*wide))*exp(-below/(0.16 + 0.95*wide));
    } else {
        // Ambient vertical rainwash even on unsheltered masonry faces.
        dirt = 0.07*smoothstep(0.42, 0.84, wide*0.65 + thin*0.35*fine_near);
    }
    // Splashes, rising damp and humid moss climb cleanly above the foundation plinth.
    let climb = (0.34 + 0.95*noise(vec2(at*0.72, 3.7))*(0.35 + 0.65*noise(vec2(at*2.5, 8.1))))*(0.75 + 0.35*age);
    let damp = exp(-max(i.height - 0.18, 0.)/climb);
    let crevice_damp = clamp((1. - open_sky)*1.2, 0., 1.)*exp(-max(i.height, 0.)/1.6);
    let stain = clamp(dirt*age*macro_near, 0., 0.76);
    let wet_base = clamp((0.42*damp + 0.24*crevice_damp)*age*macro_near, 0., 0.60);
    c *= mix(vec3(1.), vec3(0.46, 0.44, 0.39), stain);
    c *= mix(vec3(1.), vec3(0.46, 0.47, 0.38), wet_base);
    let rough_add = 0.06*stain - 0.05*wet_base;
    return Aged(c, mix(1., sky, macro_near), rough_add);
}

@fragment
fn fs_model(i: ModelOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    return built(i, front, i.world.xz);
}

// Weather lies on a ship by its own measure, or it would slide along as it sails.
@fragment
fn fs_afloat(i: ModelOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    return vec4(built(i, front, i.uv*3.).rgb, mix(1., LIVELY, i.pane.x));
}

// `lies` is where stains and snow take their pattern from.
fn built(i: ModelOut, front: bool, lies: vec2<f32>) -> vec4<f32> {
    look_around(i.clip);
    // Sample before divergent material branches so derivatives select the right
    // mip. Laid courses move on by whole bricks from floor to floor, or every
    // floor would show the same odd brick in the same place.
    let layer = i.finish.x;
    let coursed = (layer >= 2u && layer <= 4u) || layer == 15u || layer == PANEL || layer == 27u || layer == 28u || layer == CLAPBOARD || layer == SHINGLE || (layer >= FACING && layer < SEAWALL);
    let rows = select(0.25, 1./3., layer == 4u);
    var shift = select(vec2(0.), vec2(0.5,rows), coursed);
    // One panel of painted render is as wide as the picture.
    if layer == PAINTED { shift = vec2(0., 0.5); }
    // Facades measure in metres, not in repeats of a texture.
    let made = i.finish.y == FACADE;
    let place = select(i.uv, i.uv/(f32(i.finish.w)*0.025), made);
    let uv = place + shift*floor(i.seed*23.);
    let step_u = dpdx(i.uv);
    let step_v = dpdy(i.uv);
    // Half a mip sharper than the default. Anisotropy and MSAA hold it still.
    let du = dpdx(place)*0.7071;
    let dv = dpdy(place)*0.7071;
    let base = sample_albedo(uv, layer, du, dv);
    let detail = sample_surface(uv, layer, du, dv);
    let geometric = normalize(i.normal)*select(-1.,1.,front);
    // The render of a house is floated smooth. In low sun its grain would look like stones.
    let floated = (layer == PLASTER || layer == SLAB) && i.finish.y <= 3u && i.finish.z >= HOUSE;
    let relief = bumped(geometric,i.world,place,(detail.rg*2.-1.)*select(1., 0.22, floated));
    if missing(i.tint) { return i.tint; }
    if i.finish.y == 5u {
        let show = u32(i.tint.a + 0.5);
        // Halves: a wide clip, a tall one, running light.
        let what = u32(i.shade.r*2. + 0.5);
        if i.finish.z == WHOLE { return vec4(air(media_wall(i,geometric,step_u,step_v),i.world),VIDEO); }
        if i.finish.z == PRINT {
            // Those of a building count on together, so none hangs twice side by side.
            let wide = i.finish.w >= 192u;
            let p = vec2(select(i.uv.x, fract(i.uv.x), wide), i.uv.y);
            let paint = piece_at(nation_at(i.world.xz), i.finish.w >> 6u, (i.finish.w & 63u) + show, p, step_u, step_v)*0.86;
            let sun = visibility(i.world, geometric);
            // Lamps along the upper edge light a large print, and a small one shines evenly.
            let lamps = select(0.62, mix(0.74, 0.30, sqrt(p.y)), i.finish.w < 128u);
            let c = paint*(ambient(geometric)*mix(0.7, 1., open_sky) + sunshine(geometric, sun) + mix(0.02, lamps, g.lamps.x));
            return vec4(air(c,i.world),1.);
        }
        if i.finish.z == REEL {
            let c = ambient(geometric)*0.03 + reel_at(nation_at(i.world.xz), i.finish.w, show, i.uv, step_u, step_v);
            return vec4(air(c,i.world),VIDEO);
        }
        // The dark front still catches a little of the sky.
        var c = ambient(geometric)*0.03;
        if what == 2u { c += running(1. - i.uv.y, show); }
        else { c += clip_at(i.uv, show, what == 1u, step_u, step_v); }
        return vec4(air(c,i.world),VIDEO);
    }
    if i.finish.y == LAMP {
        if i.finish.z == ALWAYS { return vec4(air(i.shade.rgb*2.6,i.world),1.); }
        let after = i.finish.z == AFTER_DARK;
        let on = select(signal(i.finish.z, i.tint.a), smoothstep(0.02, 0.6, g.lamps.x), after);
        // Frosted glass while it is out, and dark glass in front of a light that waits.
        let glass = i.shade.rgb*select(0.035, 0.62, after);
        let vis = visibility(i.world, geometric);
        let c = glass*(ambient(geometric) + sunshine(geometric, vis));
        // By day a light has to stand out against the sun.
        // Coloured silk stays coloured.
        let pale = min(i.shade.r, min(i.shade.g, i.shade.b));
        // A red that is too bright turns white in the picture.
        let bright = select(mix(1.15, 0.95, g.lamps.x), mix(0.95, 2.7, smoothstep(0.05, 0.6, pale)), after);
        let shine = i.shade.rgb - select(0.7*pale, 0., after);
        return vec4(air(c + shine*on*bright, i.world), 1.);
    }
    if i.finish.y == CLOTH { return vec4(air(woven(i,geometric),i.world),1.); }
    let vis = visibility(i.world,geometric);
    if i.pane.x == PLAIN {
        // The air under a road counts as within it, but for a few places at its edges.
        // Their light would lie on the girder in patches.
        let above = smoothstep(-0.25, -0.04, geometric.y);
        bounced.mean *= above;
        bounced.lean *= above;
        // It is still open to both sides.
        gridded *= mix(0.7, 1., above);
    }
    let house = i.finish.y <= 3u && i.finish.z >= HOUSE;
    // Below a sill, alpha says where water runs.
    let shaded = select(i.shade.a, 1., house && i.finish.z == SILL);
    var open = shaded*mix(0.72,1.,smoothstep(0.,1.8,i.height));
    if i.finish.y == 4u {
        open_sky *= open;
        return vec4(air(glazing(i,geometric,vis)*mix(0.7,1.,open),i.world),1.);
    }
    let paint = i.shade.rgb*i.tint.rgb;
    let scale = scale_at(i.world);
    // Tinted texels average one half, and the mask spares mortar and the like.
    let own = mix(vec3(0.5), base.rgb, select(figured(layer), 1., house));
    var c = own*mix(vec3(1.),paint*2.,detail.a);
    // Universal per-block tonal variation for houses, large towers and GLB models.
    c *= block_variation(layer, uv, i.seed, max(length(du), length(dv)), detail.a);
    var rough = clamp(detail.b, 0.14, 1.);
    // Weather: per-building age, broad patches wider than a texture, tangent-aware
    // vertical rainwash, ground-contact splash, pitched roof patina, and flat-roof grime.
    if house {
        let own = aged(i, c, geometric, layer);
        c = own.colour;
        open *= own.sky;
        rough = clamp(rough + own.rough_add, 0.14, 1.);
    } else if i.pane.x == PLAIN {
        if layer == SMOOTH {
            c *= poured(i.world, geometric, scale);
            // What the ground throws up is yellow. A girder stays as grey as its pier.
            c *= mix(vec3(1.), vec3(0.98, 1.05, 1.20), smoothstep(0.04, 0.6, -geometric.y));
            rough = 0.94;
        }
    } else if abs(geometric.y) < 0.7 && scale < 1.20 {
        let macro_near = 1. - smoothstep(0.42, 1.20, scale);
        let fine_near = 1. - smoothstep(0.18, 0.50, scale);
        let age_h = fract(i.seed*7.31);
        let age = mix(0.48, 1.48, age_h*0.65 + age_h*age_h*0.35);
        let way = normalize(vec2(geometric.z, -geometric.x) + vec2(1e-5, 0.));
        let wall_u = dot(lies, way) + i.seed*61.;
        let macro_var = 0.90 + 0.18*noise(vec2(wall_u*0.16, i.world.y*0.13 + i.seed*40.));
        let streak = 0.92 + 0.13*noise(vec2(wall_u*1.55 + i.seed*19., i.world.y*0.07));
        let grime_streaks = mix(1., streak, fine_near);
        c *= mix(vec3(1.), vec3(macro_var*grime_streaks), macro_near*clamp(0.65 + 0.35*age, 0.5, 1.25));
        // Subtle crevice/ledge drip darkening where baked AO drops below overhangs.
        let ledge_drip = smoothstep(0.92, 0.55, i.shade.a)*noise(vec2(wall_u*2.4, i.world.y*0.15))*macro_near;
        c *= mix(vec3(1.), vec3(0.62, 0.60, 0.55), clamp(0.42*ledge_drip*age, 0., 0.50));
        if i.height < 2.4 {
            let splash = 1. - smoothstep(0., 2.4, i.height + 0.65*noise(vec2(wall_u*1.7, i.seed)));
            let base_dirt = clamp(0.36*age*macro_near*(1. - abs(geometric.y))*splash, 0., 0.55);
            c *= mix(vec3(1.), vec3(0.55, 0.54, 0.47), base_dirt);
        }
    } else if !house && geometric.y > 0.35 && (layer == TILES || layer == SLATE || layer == SHINGLE || layer == SEAM || layer == CORRUGATED) && scale < 1.35 {
        let own = aged_roof(i.world, geometric, c, layer, i.seed, scale);
        c = own.colour;
        rough = clamp(rough + own.rough_add, 0.14, 1.);
    }
    // Flat roof edge grime & moisture pooling around parapets and rooftop HVAC pads.
    if geometric.y > 0.7 && (layer == FELT || layer == GRAVEL || layer == PAVING || layer == CAST || layer == SLAB) && scale < 0.85 {
        let roof_near = 1. - smoothstep(0.32, 0.85, scale);
        let pool = 0.60*noise(lies*0.13 + i.seed*19.) + 0.40*noise(lies*0.47 + 7.3);
        let damp = smoothstep(0.38, 0.82, pool);
        let edge_grime = clamp((1. - open_sky)*1.65 + (1. - i.shade.a)*0.95, 0., 1.);
        let stain = clamp(0.34*damp + 0.42*edge_grime, 0., 0.68)*roof_near;
        c *= mix(vec3(1.), vec3(0.60, 0.59, 0.55), stain);
        rough = clamp(rough - 0.16*damp*roof_near, 0.14, 1.);
    }
    let worn = weathered(layer, geometric.y, i.world, scale);
    c = mix(c, vec3(dot(c, vec3(0.3, 0.5, 0.2)))*1.12, worn.chalk)*worn.stain;
    rough = mix(rough, 0.07, worn.pool);
    // Rain throws soil against the foot of a wall, and moss likes it there.
    if layer == SEAWALL && scale < 1.2 {
        let ground = footing(lies);
        let along = lies.x + lies.y;
        let up_ = i.world.y - ground.height;
        let high = 0.16 + 0.5*noise(vec2(along*0.8, 3.)) + 0.12*noise(vec2(along*5., 9.));
        let splash = (1. - smoothstep(0.25*high, high, up_))*smoothstep(0.2, 0.6, ground.above);
        let earth = mix(vec3(0.115, 0.093, 0.064), vec3(0.070, 0.080, 0.034), smoothstep(0.45, 0.75, noise(vec2(along*0.35, 21.))));
        c = mix(c, mix(c, earth, 0.65), 0.75*splash*(1. - smoothstep(0.6, 1.2, scale)));
    }
    let view = eye_direction(i.world);
    // What the model itself shades counts against the sky, not against the sun.
    // Deepen base contact & soffit crevices for crisp architectural grounding.
    let eave_ao = mix(1., 0.76, smoothstep(-0.15, -0.75, geometric.y));
    open_sky *= open*eave_ao;
    var hollow = base.a;
    var front_glass = 0.;
    var behind = vec3(0.);
    var surf_n = normalize(mix(relief, geometric, worn.pool));
    if made {
        let width = vec2(length(vec2(step_u.x, step_v.x)), length(vec2(step_u.y, step_v.y)));
        let own = facade(i, geometric, c, vis, max(width, vec2(1e-3)));
        c = own.albedo;
        hollow *= own.openness;
        front_glass = own.glass;
        behind = own.behind*mix(0.7, 1., open);
        surf_n = normalize(mix(mix(relief, geometric, own.cut), own.reveal_n, own.reveal_mix));
    }
    c = snowed(c, geometric.y, lies, 1.);
    c *= 1. - 0.30*g.fall.x*max(geometric.y, 0.15);
    let facing = max(dot(surf_n, view), 0.);
    // Architectural metallic workflow for brushed aluminum, zinc seams, rainscreen panels, grilles & steel.
    let is_metal = layer == SEAM || layer == CORRUGATED || layer == PANEL || layer == RIBBED || layer == METAL || layer == GRILLE;
    let metalness = select(0., select(0.42, 0.58, layer == SEAM || layer == CORRUGATED), is_metal)*detail.a*(1. - front_glass);
    let dielec_f0 = select(0.04, 0.075, layer == 6u || layer == 15u || layer == SHINGLE || layer == FACING || layer == 29u);
    let f0 = mix(dielec_f0, 0.55, metalness);
    let spec_tint = mix(vec3(1.), clamp(c*1.25, vec3(0.28), vec3(1.0)), metalness);
    let diff_c = c*(1. - metalness*0.52);
    let mirror = mix(mirrored(i.world, geometric, reflect(-view, surf_n), i.height, rough, i.seed), ambient(surf_n), rough);
    let shine = (g.tone.rgb*g.sun.w*vis*min(glint(surf_n, view, rough, f0), 6.)
        + mirror*sheen(f0, rough, facing)*open_sky*hollow)*spec_tint;
    let lit = diff_c*(ambient(surf_n)*hollow + sunshine(surf_n, vis)*mix(1., hollow, 0.48));
    return vec4(air(mix(lit + shine, behind, front_glass),i.world),1.);
}

// Alpha that marks what moves by itself for `steady.wgsl`.
const VIDEO: f32 = 1.1;
const LIVELY: f32 = 1.25;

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
    @builtin(position) @invariant clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) world: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) open: f32,
    @location(4) @interpolate(flat) surface: u32,
    // Its own metres, and the way to the eye among them.
    @location(5) own: vec3<f32>,
    @location(6) eye: vec3<f32>,
    // What stands behind its glass, see `cabin`.
    @location(7) @interpolate(flat) cabin: vec4<f32>,
};

// What `Model.cabin` of `tools/vehicles/shell.py` wrote in place of the colour of the
// glass: the height of the sills, the place of the first seats, the rows and half the
// width. Glass without a cabin is darker than any height of a sill.
fn cabin(shade: vec4<f32>) -> vec4<f32> {
    let b = vec3<u32>(shade.rgb*255. + 0.5);
    if b.x < 40u { return vec4(0.); }
    return vec4(f32(b.x)/60., f32(b.y)/20. - 6.4, f32(b.z >> 4u), 0.55 + 0.06*f32(b.z & 15u));
}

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
    let eye = eye_direction(world);
    let side = cross(v.up.xyz, v.forward.xyz);
    return VehicleOut(g.view_proj * vec4(world, 1.), vehicle_turn(v, v.normal.xyz), world,
                      color, v.shade.a, surface, v.position,
                      vec3(dot(side, eye), dot(v.up.xyz, eye), dot(v.forward.xyz, eye)),
                      select(vec4(0.), cabin(v.shade), surface == 3u));
}

// Where a ray enters a block, and the way its face looks there. Far away where it misses.
fn block_hit(from_: vec3<f32>, way: vec3<f32>, middle: vec3<f32>, reach: vec3<f32>) -> vec2<f32> {
    let a = (middle - reach - from_)/way;
    let b = (middle + reach - from_)/way;
    let low = min(a, b);
    let high = max(a, b);
    let near = max(max(low.x, low.y), low.z);
    let far = min(min(high.x, high.y), high.z);
    if near > far || near < 0. { return vec2(1e3, 0.); }
    return vec2(near, select(select(0.62, 0.80, near == low.z), 1.25, near == low.y));
}

// Seats, a dashboard and the windows across, seen through the glass of a vehicle.
// `outside` is the light behind the far windows.
fn cabin_behind(at: vec3<f32>, eye: vec3<f32>, room: vec4<f32>, light: vec3<f32>, outside: vec3<f32>) -> vec3<f32> {
    let sill = room.x;
    let front = room.y;
    let half = room.w;
    let tall = mix(0.46, 0.98, smoothstep(0.78, 1.10, half));
    let bus = half > 0.95;
    let pitch = select(0.88, 0.86, bus);
    var way = -eye;
    way = select(min(way, vec3(-1e-4)), max(way, vec3(1e-4)), way > vec3(0.));
    let low = vec3(-half - 0.06, sill - 0.62, front - (room.z - 1.)*pitch - 0.42);
    let high = vec3(half + 0.06, sill + tall, front + 1.65);
    let from_ = clamp(at, low + 0.01, high - 0.01);
    let ends = (select(low, high, way > vec3(0.)) - from_)/way;
    let t = min(min(ends.x, ends.y), ends.z);
    let hit = from_ + way*t;
    let trim = vec3(0.070, 0.068, 0.066);
    // The walls: doors below the sills, windows with their posts above them.
    var c = trim*light*0.55;
    if t == ends.y { c = select(vec3(0.016), vec3(0.30, 0.29, 0.27), way.y > 0.)*light*0.6; }
    else if hit.y > sill + 0.03 && hit.y < high.y - 0.07 {
        let post = abs(fract((hit.z - front + 0.10)/(pitch*1.06) + 0.5) - 0.5)*pitch;
        c = mix(trim*light*0.4, outside*0.62, select(1., smoothstep(0.035, 0.055, post), t == ends.x));
    }
    var near = t;
    // Cloth or leather, by the vehicle.
    let tone = fract(room.x*7.31 + room.y*3.17);
    let cloth = mix(vec3(0.040, 0.040, 0.043), mix(vec3(0.130, 0.104, 0.076), vec3(0.060, 0.080, 0.125), step(0.5, fract(tone*7.))), select(step(0.62, tone), 1., bus));
    let rows = i32(room.z);
    let wide = half*0.33;
    for (var k = 0; k < rows; k++) {
        let z = front - f32(k)*pitch;
        for (var s = -1.; s < 2.; s += 2.) {
            let x = s*half*0.52;
            let back = block_hit(from_, way, vec3(x, sill - 0.20, z), vec3(wide, select(0.25, 0.42, bus), 0.055));
            if back.x < near { near = back.x; c = cloth*light*back.y; }
            let head = block_hit(from_, way, vec3(x, sill + select(0.145, 0.27, bus), z - 0.02), vec3(select(0.125, 0.16, bus), select(0.085, 0.06, bus), 0.045));
            if head.x < near { near = head.x; c = cloth*light*head.y*1.15; }
            let seat = block_hit(from_, way, vec3(x, sill - 0.42, z + 0.27), vec3(wide, 0.07, 0.25));
            if seat.x < near { near = seat.x; c = cloth*light*seat.y*0.8; }
        }
    }
    // The dashboard, and the wheel on the left.
    let dash = block_hit(from_, way, vec3(0., sill - 0.30, front + 1.18), vec3(half, 0.28, 0.34));
    if dash.x < near { near = dash.x; c = trim*light*dash.y; }
    let to = (front + 0.60 - from_.z)/way.z;
    let on = from_ + way*to;
    let ring = length((on.xy - vec2(half*0.52, sill - 0.05))*vec2(1., 1.15));
    if to > 0. && to < near && abs(ring - 0.17) < 0.017 { c = vec3(0.022)*light; }
    return c;
}

// What a polished surface mirrors: tar below, a soft line of houses, then sky.
fn street_mirror(world: vec3<f32>, n: vec3<f32>, ray: vec3<f32>) -> vec3<f32> {
    let scale = scale_at(world);
    if BOUNCES && bounced_share() > 0. && scale < 0.25 {
        let puffs = clouds(ray);
        return town_mirror(world, n, ray, mix(clear_sky(ray), puffs.rgb*0.95, puffs.w*0.8), scale) + lamplit*0.35;
    }
    let houses = mix(vec3(0.13,0.13,0.125), vec3(0.30,0.29,0.27), smoothstep(-0.12, 0.05, ray.y));
    let heaven = mix(vec3(0.66,0.75,0.83), vec3(0.24,0.42,0.66), clamp(ray.y*1.2, 0., 1.));
    return mix(houses, heaven, smoothstep(0.10, 0.34, ray.y))*daylight() + lamplit*0.35;
}

@fragment
fn fs_vehicle(i: VehicleOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    look_around(i.clip);
    if i.surface == 9u { return vec4(i.color, 1.); }
    let n = normalize(i.normal)*select(-1.,1.,front);
    let vis = visibility(i.world, n);
    let view = eye_direction(i.world);
    let ray = reflect(-view, n);
    let edge = pow(1. - clamp(dot(n, view), 0., 1.), 5.);
    let sun = max(dot(ray, normalize(g.sun.xyz)), 0.);
    let mirror = street_mirror(i.world, n, ray)*(0.45 + 0.55*i.open)*(0.75 + 0.25*vis);
    let glare = g.tone.rgb*g.sun.w*0.47*vis;
    open_sky *= i.open;
    let paint = snowed(i.color, n.y, i.world.xz, select(0.55, 0., i.surface == 5u));
    // Subtle lower-body road-dust grounding and photographic automotive paint restraint.
    let dust = smoothstep(0.82, 0.35, i.open)*0.22;
    let luma = dot(paint, vec3(0.2126, 0.7152, 0.0722));
    let toned = mix(vec3(luma), paint, 0.80);
    let body = mix(toned, toned*vec3(0.76, 0.74, 0.70), dust);
    var c = body*diffuse(n, vis)*mix(0.58, 1., i.open);
    switch i.surface {
        case 0u, 1u: {
            // Clear lacquer over metallic/automotive paint, damped near lower dusty sills.
            let coat = 1. - dust*1.6;
            c += mirror*(0.038 + 0.46*edge)*coat + glare*(0.85*pow(sun, 220.) + (0.025 + 0.12*body)*pow(sun, 18.))*coat;
        }
        case 3u: {
            var behind = vec3(0.0060, 0.0085, 0.0105);
            if i.cabin.x > 0. {
                let light = ambient(vec3(0., 1., 0.))*(0.55 + 0.45*i.open) + g.tone.rgb*g.sun.w*0.16*vis;
                // What lies beyond is a street in the shade of the same light.
                let outside = mix(vec3(0.16, 0.165, 0.16), vec3(0.40, 0.46, 0.52), smoothstep(-0.35, 0.10, -view.y))*light;
                let scale = scale_at(i.world);
                behind = 0.075*light;
                if scale < 0.09 {
                    let inside = cabin_behind(i.own, normalize(i.eye), i.cabin, light, outside);
                    behind = mix(inside, behind, smoothstep(0.045, 0.09, scale));
                }
                // The glass is a little green, and no lamp burns behind it.
                behind *= vec3(0.70, 0.76, 0.74);
            }
            c = behind*(1. - edge) + mirror*(0.075 + 0.70*edge) + glare*1.2*pow(sun, 280.);
        }
        case 4u: {
            c = c*0.35 + i.color*mirror*0.88 + glare*pow(sun, 60.)*0.75;
        }
        case 5u: {
            // Headlights and tail lights, with the glare that eyes and films add.
            c = c*0.85 + i.color*(0.14 + 7.*g.lamps.x) + mirror*(0.05 + 0.38*edge) + glare*0.55*pow(sun, 120.);
        }
        default: {
            c += mirror*edge*0.06;
        }
    }
    return vec4(air(c, i.world), LIVELY);
}

// Plants. A corner tells the layer of its picture and its part: bark, the plain
// shape of a crown, leaves that are cut out of the picture, or a pot. Bark and
// pots carry a colour. Leaves carry how bright they are, and how warm in `b`,
// and take the colours of leaf and flower from each plant. A picture says how
// much of each is where. Matches `plants.rs`.
const BARK: u32 = 0u;
const CROWN: u32 = 1u;
const LEAF: u32 = 2u;
const POT: u32 = 3u;
const ROCK: u32 = 4u;
// Stamens and twigs, which every plant has alike.
const STALK: vec3<f32> = vec3(0.45, 0.30, 0.12);
// Petals are held back, or a bed of flowers outshines the houses. Near and far alike.
const PETAL_LIGHT: f32 = 0.48;
// Leaves in autumn, by `Plant::autumn`.
const AUTUMN: array<vec3<f32>, 4> = array(vec3(0.52,0.31,0.030), vec3(0.40,0.055,0.020), vec3(0.37,0.155,0.035), vec3(0.44,0.140,0.030));

struct PlantOut {
    @builtin(position) @invariant clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) shade: vec4<f32>,
    @location(2) world: vec3<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) @interpolate(flat) leaf: vec3<f32>,
    @location(5) @interpolate(flat) petal: vec3<f32>,
    @location(6) @interpolate(flat) finish: vec2<u32>, // layer and part
    @location(7) @interpolate(flat) bare: f32,
};

// How far a tree has shed its leaves. Each has its own week for it.
fn bareness(v: ModelIn) -> f32 {
    if v.color.z < 0.5 { return 0.; }
    let late = 0.4*hash(v.center.xz + 5.);
    // Blossoms come before the leaves.
    let blossom = select(0., g.spring.x, v.color.z > 3.5);
    return smoothstep(late, late + 0.6, g.season.z)*(1. - blossom);
}

// Gusts run over the land and bend the crowns, never the foot of a trunk. `lift` is
// how far up the plant it is.
fn sway(at: vec2<f32>, high: f32, lift: f32) -> f32 {
    let t = g.ground.w;
    let gust = sin(t*1.1 - dot(at, vec2(0.093, 0.037))) + 0.35*sin(t*2.3 - dot(at, vec2(0.31, 0.17)));
    return 0.024*high*lift*sqrt(lift)*gust*g.season.x;
}

struct Dress {
    leaf: vec3<f32>,
    petal: vec3<f32>,
};

// The colours of a plant in its season.
fn dressed(v: ModelIn, bare: f32) -> Dress {
    if missing(v.color) { return Dress(v.color.rgb, v.color.rgb); }
    var out = Dress(painted(v.color.x), painted(v.color.y));
    if v.color.z > 0.5 {
        // Trees that shed their leaves turn one after another, each its own way.
        let own = hash(v.center.xz);
        var tones = AUTUMN;
        let tone = tones[u32(v.color.z) - 1u]*mix(vec3(0.82,0.66,0.70), vec3(1.14,1.34,1.30), fract(own*31.3));
        let late = fract(own*7.7);
        let turned_ = smoothstep(late*0.55, late*0.55 + 0.4, g.season.y);
        let brown = vec3(0.168,0.122,0.074)*(0.8 + 0.4*own);
        out.leaf = mix(mix(out.leaf, tone, turned_), brown, 0.94*bare);
        out.petal = mix(out.leaf, out.petal, g.spring.x);
    }
    return out;
}

// The layer of a card. Twigs are left when its leaves have fallen, but for a few
// dry ones that hang on until spring. `own` differs from card to card.
fn undressed(finish: vec2<u32>, own: f32, bare: f32) -> u32 {
    return select(finish.x, TWIGS, finish.y == LEAF && bare > 0.02 + 1.03*own);
}

// Twigs take less room than leaves: every other card goes with its leaves.
fn is_gone(finish: vec2<u32>, own: f32, bare: f32) -> bool {
    return fract(own*7.) < 0.52 && undressed(finish, own, bare) != finish.x;
}

fn plant_vertex(v: ModelIn) -> PlantOut {
    let turn = angle(v.kind);
    let p = v.position;
    let high = 2.*v.half_size.y;
    let foot = v.center.y - v.half_size.y;
    var lean = sway(v.center.xz, high, max(p.y, 0.));
    // Leaves stir on their own.
    var stir = 0.;
    if v.finish.y == LEAF {
        stir = clamp(high*0.006, 0.004, 0.032)*sin(g.ground.w*2.7 + p.x*9. + p.z*13. + v.center.x*3.);
    }
    if v.finish.y == POT || v.finish.y == ROCK { lean = 0.; }
    // The heart of a crown shrinks when its leaves are gone.
    let bare = bareness(v);
    let wide = select(1., 1. - 0.72*bare, v.finish.y == CROWN);
    let own = turned(vec3(p.x*v.half_size.x, 0., p.z*v.half_size.z)*wide, turn);
    let xz = v.center.xz + own.xz + WIND.xz*lean + stir;
    let world = vec3(xz.x, foot + p.y*high + stir, xz.y);
    let n = turned(normalize(v.normal.xyz), turn);
    let dress = dressed(v, bare);
    var clip = g.view_proj*vec4(world, 1.);
    if is_gone(v.finish.xy, v.shade.b, bare) { clip = vec4(0., 0., -1., 1.); }
    return PlantOut(clip, n, v.shade, world,
                    v.uv, dress.leaf, dress.petal, vec2(undressed(v.finish.xy, v.shade.b, bare), v.finish.y), bare);
}

@vertex
fn vs_plant(v: ModelIn) -> PlantOut { return plant_vertex(v); }

struct LeafShadow {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) finish: vec2<u32>,
};

@vertex
fn vs_canopy(v: ModelIn) -> LeafShadow {
    let plant = plant_vertex(v);
    let gone = is_gone(v.finish.xy, v.shade.b, plant.bare);
    return LeafShadow(select(sun_clip(plant.world), vec4(0., 0., -1., 1.), gone), plant.uv, plant.finish);
}

@fragment
fn fs_canopy(i: LeafShadow) {
    let mask = textureSample(normal_rm, material_filter, i.uv, MATERIAL_SLOT[min(i.finish.x, LAST_MATERIAL)] & 127u).a;
    if i.finish.y != LEAF { return; }
    // Bare twigs let light through, as many texels as they leave open.
    if mask < select(0.4, 0.15 + 0.65*hash(i.clip.xy), i.finish.x == TWIGS) { discard; }
}

// How much of a pixel leaves cover, as the share of its samples. Small leaves
// melt together in the coarse mips, so those count a little more.
@fragment
fn fs_cut_plant(i: PlantOut) -> @builtin(sample_mask) u32 {
    let mask = textureSampleBias(normal_rm, material_filter, i.uv, MATERIAL_SLOT[min(i.finish.x, LAST_MATERIAL)] & 127u, -0.5).a;
    if i.finish.y != LEAF { return 15u; }
    let texels = length(fwidth(i.uv))*512.;
    // One seen from its edge would be a bright line.
    let flat = normalize(cross(dpdx(i.world), dpdy(i.world)));
    let seen = smoothstep(0.05, 0.30, abs(dot(flat, eye_direction(i.world))));
    let small = max(log2(max(texels, 1.)), 0.);
    let full = mask*(1. + 0.11*small);
    var edge = clamp((full - 0.45)/max(fwidth(mask), 0.08) + 0.5, 0., 1.);
    // Bare twigs are thinner than a pixel sooner, and never close to a sheet.
    if i.finish.x == TWIGS { edge = mix(edge, mask, min(small, 1.)); }
    edge *= seen;
    return some_samples(edge, i.clip.xy);
}

// As many of the four samples of a pixel as a share asks for.
fn some_samples(share: f32, clip: vec2<f32>) -> u32 {
    let count = u32(share*4. + hash(clip)*0.999);
    let turn = (u32(clip.x) + 2u*u32(clip.y)) & 3u;
    let bits = (1u << min(count, 4u)) - 1u;
    return ((bits << turn) | (bits >> (4u - turn))) & 15u;
}

// Light on leaves of the colour `c`. `open` is how much of the sky their own crown
// leaves them, and `leafy` how much of `c` is leaf and not flower or wood.
fn foliage(c0: vec3<f32>, n: vec3<f32>, world: vec3<f32>, open_: f32, leafy: f32) -> vec3<f32> {
    // The heart of a crown is deep: light that gets there has met leaves before.
    let open = open_*mix(0.68, 1., smoothstep(0.25, 0.95, open_));
    let vis = visibility(world, n);
    let view = eye_direction(world);
    // Snow settles on the top of a crown, and rain darkens it.
    var c = mix(c0, vec3(0.76,0.80,0.87), 0.85*g.fall.y*smoothstep(0.05, 0.75, n.y + 0.5*(leafy - 0.5))*smoothstep(0.35, 0.8, open));
    c *= 1. - 0.18*g.fall.x;
    open_sky = mix(open_sky, 1., 0.25)*open;
    // Leaves are thin: light wraps round the crown and shines through it.
    let face = dot(n, g.sun.xyz);
    let sun = g.tone.rgb*g.sun.w*vis;
    let through = max(0., 0.35 - 0.65*face)*(0.35 + 0.9*pow(max(dot(-view, g.sun.xyz), 0.), 3.));
    let shine = max(dot(n, normalize(g.sun.xyz + view)), 0.);
    // In the shade they are bright as well, since the sky shines through them.
    return c*(ambient(n)*mix(vec3(1.), vec3(1.42,1.52,1.10), leafy) + sun*(max(face*0.74 + 0.16, 0.)*mix(0.42, 1.06, open)*vec3(0.99,1.,0.78) + through*vec3(0.86,1.06,0.30)))
        + sun*0.022*pow(shine, 18.)*open;
}

// Bark in ridges that run up the trunk and split, from two sides, so that no seam
// shows round it. The height of the ridges, from 0 to 1.
fn ridges(p: vec2<f32>) -> f32 {
    let bent = p.x*15. + 2.2*noise(p*vec2(4.5, 1.3));
    let one = 1. - abs(2.*noise(vec2(bent, p.y*1.9)) - 1.);
    let two = 1. - abs(2.*noise(vec2(bent*2.1 + 7., p.y*5.3)) - 1.);
    return one*0.66 + two*0.34;
}

fn bark(c: vec3<f32>, n: vec3<f32>, world: vec3<f32>) -> array<vec3<f32>, 2> {
    let near = 1. - smoothstep(0.012, 0.05, scale_at(world));
    let worn = noise(world.xz*1.7 + world.y*0.55);
    var h = 0.62;
    var up = n;
    if near > 0. {
        let side = smoothstep(0.35, 0.65, abs(n.x)/(abs(n.x) + abs(n.z) + 1e-4));
        h = mix(h, mix(ridges(world.xy), ridges(world.zy + 5.), side), near);
        let dx = dpdx(world);
        let dy = dpdy(world);
        let r1 = cross(dy, n);
        let r2 = cross(n, dx);
        let det = dot(dx, r1);
        up = normalize(abs(det)*n - 0.020*near*sign(det)*(dpdx(h)*r1 + dpdy(h)*r2) + 1e-9);
    }
    // Old bark is grey, the cracks in it are brown, and moss sits on its rainy side.
    var out = c*mix(vec3(0.42,0.35,0.28), vec3(1.10,1.08,1.05), smoothstep(0.18, 0.80, h))*(0.78 + 0.40*worn);
    out = mix(out, vec3(0.070,0.088,0.030), 0.55*smoothstep(0.52, 0.86, worn + 0.22*n.z + 0.25*(h - 0.5)));
    return array(out, up);
}

@fragment
fn fs_plant(i: PlantOut) -> @location(0) vec4<f32> {
    look_around(i.clip);
    let picture = textureSampleBias(albedo_ao, material_filter, i.uv, MATERIAL_SLOT[min(i.finish.x, LAST_MATERIAL)] & 127u, -0.5).rgb;
    if all(i.leaf == vec3(0.8, 0., 0.8)) { return vec4(i.leaf, 1.); }
    let n = normalize(i.normal);
    if i.finish.y == ROCK {
        step_x = dpdx(i.world);
        step_y = dpdy(i.world);
        return vec4(air(loose_rock(i.world, n, i.shade, visibility(i.world, n)), i.world), 1.);
    }
    if i.finish.y == BARK || i.finish.y == POT {
        let vis = visibility(i.world, n);
        let shine = max(dot(n, normalize(g.sun.xyz + eye_direction(i.world))), 0.);
        var c = pow(i.shade.rgb, vec3(2.2));
        if i.finish.y == BARK {
            let own = bark(c, n, i.world);
            return vec4(air(own[0]*diffuse(own[1], vis)*i.shade.a, i.world), 1.);
        }
        c = c*diffuse(n, vis)*i.shade.a + 0.35*pow(shine, 60.)*vis*g.tone.rgb;
        return vec4(air(c, i.world), 1.);
    }
    let warm = i.shade.b - 0.5;
    let leaf = i.leaf*(1. + warm*vec3(0.42, 0.05, -0.25));
    let c = 4.*i.shade.r*(picture.r*leaf + picture.g*i.petal*PETAL_LIGHT + picture.b*mix(STALK, TIMBER, i.bare));
    return vec4(air(foliage(c, n, i.world, i.shade.a, picture.r), i.world), 1.);
}

// People, in the clothes of our own models. A corner tells its class: 0 with a
// colour of its own, or 1 skin, 2 hair, 3 top and 4 bottom, which take the
// colours of each person. It also tells its limb, and in 85ths how far down the
// joints of it the corner hangs: up to 1 with the first, then the second, then
// the last. The client finds the angles. Matches `GpuPerson` and `people.rs`.
struct PersonIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec4<f32>,   // in the last, its class
    @location(7) shade: vec4<f32>,    // gamma-encoded rgb, openness
    @location(8) bones: vec4<u32>,
    @location(9) shares: vec4<f32>,   // the largest first
    @location(2) place: vec4<f32>,    // xyz on the ground, w size
    @location(3) look: vec4<f32>,     // xy forward, zw moments in the table of poses
    @location(4) held: vec2<f32>,     // share of the second moment, how broad they are
    @location(5) colors: vec4<f32>,   // 24-bit numbers
};

struct PersonOut {
    @builtin(position) @invariant clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) color: vec3<f32>,
    @location(2) world: vec3<f32>,
    @location(3) open: f32,
    @location(4) @interpolate(flat) surface: u32,
};

struct Posed {
    pos: vec3<f32>,
    normal: vec3<f32>,
};

// Rows of a matrix that takes a corner along with its bones at a moment.
fn moved(v: PersonIn, moment: f32) -> mat3x4<f32> {
    let row = u32(moment)*BONES;
    let on = fract(moment);
    var out = mat3x4<f32>();
    for (var i = 0u; i < 4u; i++) {
        let share = v.shares[i];
        if share == 0. { break; }
        let a = (row + v.bones[i])*3u;
        let b = a + BONES*3u;
        out += share*(mat3x4(poses[a], poses[a + 1u], poses[a + 2u])*(1. - on)
                    + mat3x4(poses[b], poses[b + 1u], poses[b + 2u])*on);
    }
    return out;
}

fn posed(v: PersonIn) -> Posed {
    var m = moved(v, v.look.z);
    if v.held.x > 0. { m = m*(1. - v.held.x) + moved(v, v.look.w)*v.held.x; }
    let wide = vec3(v.held.y, 1., 1.);
    let pos = (vec4(v.position, 1.)*m)*wide;
    let normal = normalize((vec4(v.normal.xyz, 0.)*m)/wide);
    // To the way they look.
    let ahead = vec3(v.look.x, 0., v.look.y);
    let aside = vec3(v.look.y, 0., -v.look.x);
    return Posed(v.place.xyz + (aside*pos.x + vec3(0., pos.y, 0.) + ahead*pos.z)*v.place.w,
                 aside*normal.x + vec3(0., normal.y, 0.) + ahead*normal.z);
}

@vertex
fn vs_person_caster(v: PersonIn) -> @builtin(position) vec4<f32> { return sun_clip(posed(v).pos); }

@vertex
fn vs_person(v: PersonIn) -> PersonOut {
    let q = posed(v);
    var color = pow(v.shade.rgb, vec3(2.2));
    let worn = u32(v.normal.w*127. + 0.5);
    let own = v.colors[max(worn, 1u) - 1u];
    if worn > 0u {
        let c = u32(max(own, 0.));
        color *= pow(vec3(f32(c >> 16u), f32(c >> 8u & 255u), f32(c & 255u))/255., vec3(2.2));
    }
    // A palette without people draws them magenta.
    let bare = v.colors.x < 0.;
    return PersonOut(g.view_proj*vec4(q.pos, 1.), q.normal, select(color, vec3(0.8, 0., 0.8), bare),
                     q.pos, v.shade.a, select(worn, 9u, bare));
}

@fragment
fn fs_person(i: PersonOut) -> @location(0) vec4<f32> {
    look_around(i.clip);
    if i.surface == 9u { return vec4(i.color, 1.); }
    let n = normalize(i.normal);
    let vis = visibility(i.world, n);
    let view = eye_direction(i.world);
    let facing = clamp(dot(n, view), 0., 1.);
    let sun = dot(n, g.sun.xyz);
    open_sky *= i.open;
    let light_ = g.tone.rgb*g.sun.w*vis;
    var c = i.color*diffuse(n, vis)*mix(0.72, 1., i.open);
    switch i.surface {
        case 1u: {
            // Light goes a little way into skin and comes out red.
            let round = max((sun + 0.35)/1.35, 0.) - max(sun, 0.);
            c += i.color*vec3(0.85, 0.32, 0.18)*light_*round;
            c += light_*glint(n, view, 0.55, 0.028)*i.open;
        }
        case 2u: {
            c += light_*glint(n, view, 0.42, 0.05)*i.open*0.8;
        }
        case 3u, 4u: {
            // The nap of cloth catches light at its edge.
            let nap = pow(1. - facing, 3.);
            c += (i.color*0.5 + 0.02)*nap*ambient(n);
        }
        default: {
            c += light_*glint(n, view, 0.5, 0.03)*i.open;
        }
    }
    return vec4(air(c, i.world), LIVELY);
}

fn levels(cell: vec2<i32>) -> vec4<f32> {
    let q = clamp(cell, vec2(0), vec2(1000));
    return heights[q.y * 1001 + q.x];
}

fn elevation(cell: vec2<i32>) -> f32 { return levels(cell).x; }

const WATER: u32 = 3u;

// Land and water carry in `local.x` how far they lie above the other, and then
// the way of the water. Water has its level in `normal.x`.
// Each merged rectangle covers at most one chunk, and a turned one is cut out of
// the cells that it touches. Use the same world grid on either side of a chunk
// seam. Extra vertices collapse onto the far edge.
@vertex
fn vs_ground(v: VertexIn) -> VertexOut { return laid_down(v); }

fn laid_down(v: VertexIn) -> VertexOut {
    let by = angle(v.kind);
    if (v.kind & 0xffffu) == DECK {
        let at = min(v.position.xz, vec2(1.))*2. - 1.;
        let side = at*v.half_size.xz;
        let local = vec3(side.x, v.contact*side.y, side.y);
        let up = normalize(vec3(0., 1., -v.contact));
        return vertex(v, v.center + turned(local, by), turned(up, by), local);
    }
    let across = abs(vec2(cos(by), sin(by)));
    let reach = vec2(dot(v.half_size.xz, across), dot(v.half_size.zx, across));
    let lo = floor((v.center.xz - reach) / 16.);
    let hi = ceil((v.center.xz + reach) / 16.);
    let cell = min(lo + v.position.xz, hi);
    let p = vec2<i32>(cell);
    let level = levels(p);
    let kind = v.kind & 0xffffu;
    if kind == WATER {
        let at = cell*16.;
        let pos = vec3(at.x, level.y + swell(at, level.y) + v.center.y + v.half_size.y, at.y);
        return vertex(v, pos, vec3(level.y, 1., 0.), vec3(level.y - level.x, level.zw));
    }
    // Nobody sees the bottom of deep water, but for its rim from outside the map.
    let h = max(level.x, level.y - 1.);
    let dx = elevation(p-vec2(1,0)) - elevation(p+vec2(1,0));
    let dz = elevation(p-vec2(0,1)) - elevation(p+vec2(0,1));
    let n = vec3(dx,32.,dz);
    var pos = vec3(cell.x*16., h + v.center.y + v.half_size.y, cell.y*16.);
    if kind == 1u || kind == 2u {
        pos.y -= give(p, h, level.x - level.y);
        return vertex(v, pos, n, vec3(level.x - level.y, level.zw));
    }
    return vertex(v,pos,n,turned(pos - v.center, -by));
}

// What the map knows about a place besides its height.
struct Fact {
    woods: f32,
    much: f32,   // of what the player asks for
    border: f32, // metres to it
    owner: u32,
};

// Evenly from one cell to the next. Across a border the way to it counts down
// to nothing and up again, so the border is a smooth line.
fn fact_at(p: vec2<f32>) -> Fact {
    let q = clamp(p/16. - 0.5, vec2(0.), vec2(998.999));
    let k = vec2<u32>(q);
    let t = fract(q);
    let i = k.y*1000u + k.x;
    let v = vec4<u32>(facts[i], facts[i + 1u], facts[i + 1000u], facts[i + 1001u]);
    let w = vec4((1. - t.x)*(1. - t.y), t.x*(1. - t.y), (1. - t.x)*t.y, t.x*t.y);
    let owners = v >> vec4(28u);
    var own = select(select(owners.x, owners.y, t.x > 0.5), select(owners.z, owners.w, t.x > 0.5), t.y > 0.5);
    let far = vec4<f32>((v >> vec4(16u)) & vec4(0xfffu))*0.25;
    let way = dot(w, select(-far, far, owners == vec4(own)));
    if way < 0. {
        for (var n = 0u; n < 4u; n++) {
            if owners[n] != own { own = owners[n]; break; }
        }
    }
    let woods = dot(w, vec4<f32>(v & vec4(0xffu)))/255.;
    let much = dot(w, vec4<f32>((v >> vec4(8u)) & vec4(0xffu)))/255.;
    return Fact(woods, much, abs(way), own);
}

fn town_of(cell: vec2<u32>) -> vec2<f32> {
    let i = cell.y*1000u + cell.x;
    let own = (towns[i/4u] >> ((i & 3u)*8u)) & 0xffu;
    return vec2(f32(own & 15u), f32(own >> 4u))/15.;
}

// How paved the ground is between buildings, and how well kept around them.
fn town_at(p: vec2<f32>) -> vec2<f32> {
    let q = clamp(p/16. - 0.5, vec2(0.), vec2(998.999));
    let k = vec2<u32>(q);
    let t = fract(q);
    let near = mix(town_of(k), town_of(k + vec2(1u, 0u)), t.x);
    return mix(near, mix(town_of(k + vec2(0u, 1u)), town_of(k + vec2(1u, 1u)), t.x), t.y);
}

fn nation_at(p: vec2<f32>) -> u32 {
    let k = vec2<u32>(clamp(p/16., vec2(0.), vec2(999.)));
    return min(facts[k.y*1000u + k.x] >> 28u, 3u);
}

// The ground between towers, which is part of no lot: concrete that was poured in many
// years and opened here and there.
fn court_course(p: vec2<f32>, scale: f32) -> Course {
    let f = Finish(POURED, 0.45 + 0.55*noise(p*0.011 + 13.7), 0.5, 0u);
    let own = poured_course(f, p, vec2(1., 0.), p, scale);
    var c = patched(own.colour, f, mended(p, vec2(13.), 0.5, scale), p);
    c = snowed(c, 1., p, 0.8)*(1. - 0.36*g.fall.x);
    return Course(c, own.lean);
}

// Turf that is mown: layered micro-blades, organic wear patches, soil in deep shade, and micro-normal relief.
fn lawn_course(p: vec2<f32>) -> Course {
    let broad = noise(p*0.068);
    let patch_ = noise(p*0.23 + 5.7);
    // Some of it dries out first, where the soil is thin and where people cut across.
    let wear = smoothstep(0.50, 0.86, 0.62*noise(p*0.047 + 11.3) + 0.38*noise(p*0.31 + 2.9));
    let turf = turf_course(p);
    var c = mix(vec3(0.062,0.108,0.036), vec3(0.128,0.160,0.062), smoothstep(0.12, 0.88, broad*0.60 + patch_*0.40));
    c = mix(c, vec3(0.158,0.146,0.078), 0.46*wear);
    c *= turf.colour*mix(vec3(1.), grass_from_afar(p), 0.80);
    c = mix(vec3(0.088,0.086,0.054), c, smoothstep(0.04, 0.45, open_sky));
    // What is mown turns to pale straw in winter, and stays greener in the lee.
    let straw = vec3(dot(c, vec3(0.30,0.60,0.10)))*vec3(1.66,1.48,0.84);
    c = mix(c, straw, (0.24 + 0.24*broad)*g.season.z);
    return Course(snowed(c, 1., p, 1.)*(1. - 0.26*g.fall.x), turf.lean*(1. - 0.7*g.fall.y));
}

fn lawn(p: vec2<f32>) -> vec3<f32> {
    return lawn_course(p).colour;
}

// The ground within the walls of a garden. Its people water and mow the lawn, so it is
// greener and more even than what lies outside, and along the walls they dug beds.
const BEDS: vec3<f32> = vec3(0.75, 1.05, 1.30);

fn garden(i: VertexOut, p: vec2<f32>, scale: f32) -> Course {
    let code = u32(i.color.x + 0.5);
    let care = clamp(code & 3u, 1u, 3u);
    let beds = code >> 3u;
    let kept = 0.5*f32(care - 1u);
    let blur = max(scale, 0.012);
    let broad = noise(p*0.11 + 2.3);
    let patch_ = noise(p*0.47 + 8.1);
    let turf = turf_course(p);
    var c = mix(vec3(0.062,0.122,0.034), vec3(0.096,0.160,0.048), 0.55*broad + 0.45*patch_);
    // Where nobody cares much, some of it is dry.
    c = mix(c, vec3(0.128,0.140,0.062), (0.42 - 0.34*kept)*smoothstep(0.52, 0.86, noise(p*0.31 + 4.4)));
    c *= turf.colour*mix(vec3(1.), grass_from_afar(p), 0.62);
    // The mower leaves a light row and a dark one.
    let at = select(i.local.x, i.local.z, (code & 4u) != 0u);
    let row = smoothstep(-0.4, 0.4, sin(at*5.7)) - 0.5;
    c *= 1. + 0.15*row*kept*(1. - smoothstep(0.12, 0.40, scale));
    // In the shade of walls it is dark and mossy, not bare.
    c = mix(vec3(0.050,0.072,0.030), c, smoothstep(0.02, 0.34, open_sky));
    let straw = vec3(dot(c, vec3(0.30,0.60,0.10)))*vec3(1.55,1.48,0.80);
    c = mix(c, straw, (0.22 - 0.10*kept)*g.season.z);
    var lean = turf.lean;

    let sides = sides_in(i);
    var edge = 9.;
    if (beds & EAST) != 0u { edge = min(edge, sides.x); }
    if (beds & WEST) != 0u { edge = min(edge, sides.y); }
    if (beds & BEHIND) != 0u { edge = min(edge, i.local.z + i.size.z); }
    if (beds & AHEAD) != 0u { edge = min(edge, i.size.z - i.local.z); }
    if edge < 2. {
        // Cut with a spade, so the edge is firm but never straight.
        let wide = BEDS[care - 1u] + 0.26*(noise(p*0.62 + 1.7) - 0.5) + 0.05*(noise(p*4.1) - 0.5);
        let over = edge - wide;
        let near = 1. - smoothstep(0.02, 0.10, scale);
        let crumbs = mix(1., 0.62 + 0.50*noise(p*13.) + 0.26*noise(p*37.), near);
        var soil = mix(vec3(0.066,0.049,0.034), vec3(0.092,0.071,0.050), noise(p*1.7 + 6.))*crumbs;
        soil *= mix(0.62, 1., smoothstep(0.05, 0.42, open_sky));
        // It lies a little lower than the lawn.
        soil *= 1. - 0.45*smoothstep(-0.09, 0., over)*near;
        let blades = 0.05*noise(p*19.)*near;
        var dug = 1. - smoothstep(-blur, blur, over + blades);
        // A wall may stand a little within the lot. Outside of it weeds come back.
        dug *= 1. - 0.85*(1. - smoothstep(0.12, 0.26, edge))*smoothstep(0.25, 0.50, noise(p*2.3));
        c = mix(c, soil, dug);
        lean *= 1. - dug;
    }
    return Course(snowed(c, 1., p, 1.)*(1. - 0.26*g.fall.x), lean*(1. - 0.7*g.fall.y));
}

// The colours that the player asks the map for, and the borders, over the lit
// ground or sea.
fn charted(lit: vec3<f32>, f: Fact, p: vec3<f32>, wet: bool) -> vec3<f32> {
    if g.chart.x == 0. { return lit; }
    let scale = scale_at(p);
    let grey = dot(lit, vec3(0.30,0.59,0.11));
    // Hills and coasts still show under a colour.
    let relief = clamp(grey*1.5, 0.25, 1.6);
    let own = g.countries[min(f.owner, 3u)].rgb;
    // Nobody owns the open sea, so all of it fades out toward the end of the map.
    let off = min(min(p.x, p.z), min(16000. - p.x, 16000. - p.z));
    let known = select(1., smoothstep(0., 1800., off), wet);
    var c = lit;
    if g.chart.y > 0. {
        c = mix(vec3(grey), c, 0.35);
        c = mix(c, own*relief*1.35, select(0.55, 0.16, wet));
    }
    if g.chart.z > 0. {
        // The rest stays dark, so that pale stone shows on pale ground.
        c = mix(vec3(grey), c, 0.22)*0.55;
        c = mix(c, g.wealth.rgb*(0.40 + 0.95*relief), 0.88*smoothstep(0.04, 0.85, f.much));
    }
    c = mix(lit, c, known);
    // A band in the colour of each country along its side, wide enough to see
    // from any height, and a light line between them.
    let asked = max(g.chart.y, g.chart.z*0.6);
    let afar = smoothstep(0.6, 5., scale);
    let band = max(9.*scale, 5.);
    let glow = 1. - smoothstep(0., band, f.border);
    let quiet = select(1., 0.55*known, wet);
    c = mix(c, own*(0.5 + relief), glow*glow*quiet*(0.16 + 0.16*afar + 0.45*asked));
    let half = max(1.1*scale, 0.6);
    let line = 1. - smoothstep(half - 0.6*scale, half + 0.6*scale, f.border);
    // At night it keeps to itself, unless the player asks for the map.
    let chalk = vec3(0.92,0.94,0.90)*max(asked, clamp(0.30 + 2.*grey, 0.30, 1.));
    return mix(c, chalk, line*quiet*mix(0.62, 0.85, max(afar, asked)));
}

// What the shapes of a cell tell about a point of the road.
struct Track {
    tar: f32,      // metres from the edge of the tar, negative on it
    edge: f32,     // metres from the outer edge of the sidewalk or shoulder
    half: f32,     // metres from the middle line to the edge of the tar
    over: u32,     // the class of road whose tar is nearest
    beside: u32,   // the class whose border is nearest
    aside: f32,    // metres from the nearest middle line, positive to its right
    along: f32,    // metres along it
    out: f32,      // metres past the junction, negative within it
    ahead: f32,    // the junction lies behind the line's direction, or ahead
    crossing: bool,
    left: bool,    // traffic keeps to the left
    back: bool,    // the line goes against the way of the road
    round: bool,   // in a turning place
    way: vec2<f32>,     // the way of the nearest line
    outward: vec2<f32>, // the way out over the nearest edge of the tar
    nation: u32,   // whose lines and blocks it has
    laid: u32,     // what its sidewalks are made of, see `finish_of`
};

const LEG: f32 = 0.;
const CORNER: f32 = 1.;
// A class of road is what is beside it, eight times its kind and more on a
// bridge. Matches `Class::number`.
const COUNTRY: u32 = 1u;
const PLAN: u32 = 4u;
const BRIDGE: u32 = 128u;
// Kinds of road, by their place in `RoadKind::ALL`.
const PATH: u32 = 0u;
const TRACK: u32 = 1u;
const NARROW: u32 = 2u;
const GREEN: u32 = 5u;
const MARKET: u32 = 6u;
const BUSES: u32 = 9u;
const EXPRESSWAY: u32 = 12u;
// Lanes one way and the other, half of what parts them and half of the tar, in
// metres. Matches `RoadKind::spec`, which a test compares.
const KINDS: array<vec4<f32>, 15> = array<vec4<f32>, 15>(
    vec4(0., 0., 0., 1.5),
    vec4(1., 1., 0., 2.6),
    vec4(1., 1., 0., 2.6),
    vec4(1., 1., 0., 3.9),
    vec4(2., 0., 0., 3.6),
    vec4(1., 1., 0., 5.2),
    vec4(0., 0., 0., 4.3),
    vec4(2., 2., 0., 6.6),
    vec4(3., 0., 0., 5.2),
    vec4(2., 2., 0., 7.),
    vec4(2., 2., 2.3, 8.9),
    vec4(3., 3., 0.6, 10.6),
    vec4(2., 2., 0.6, 9.2),
    vec4(2., 0., 0., 4.8),
    vec4(1., 0., 0., 2.6),
);
// Where the lane of a green road ends and the one for bicycles begins.
const CYCLES: f32 = 3.4;

fn setting(class_: u32) -> u32 { return class_ & 7u; }
fn kind_of(class_: u32) -> u32 { return min((class_ >> 3u) & 15u, 14u); }
fn is_fast(kind: u32) -> bool { return kind >= EXPRESSWAY; }

// Metres from a leg to a point.
fn away(p: vec2<f32>, s: Shape) -> f32 {
    let leg = s.ends.zw - s.ends.xy;
    let into = clamp(dot(p - s.ends.xy, leg)/max(dot(leg, leg), 1e-8), 0., 1.);
    return distance(p, s.ends.xy + leg*into);
}

// Pieces of a bridge reach into each other. Each point belongs to the nearest,
// and on a tie to the first.
fn others(p: vec2<f32>, first: u32, count: u32, own: u32) -> bool {
    let mine = away(p, shapes[first + own]);
    for (var i = 0u; i < count; i++) {
        let s = shapes[first + i];
        if i == own || s.look.x != LEG { continue; }
        let d = away(p, s);
        if (i < own && d <= mine + 1e-3) || d + 1e-3 < mine { return true; }
    }
    return false;
}

// The shapes of a cell on the ground, or of a piece of a bridge.
fn track(p: vec2<f32>, first: u32, count: u32, deck: bool) -> Track {
    var k = Track(1e3, 1e3, 3.9, 0u, 0u, 1e3, 0., 1e3, 0., false, false, false, false,
                  vec2(1., 0.), vec2(0., 1.), 0u, 0u);
    var closest = 1e3;
    var bridge = 1e3;
    var best = 1e3;
    var ring = vec3(0.);
    for (var i = first; i < first + count; i++) {
        let s = shapes[i];
        if !deck && u32(s.look.y) >= BRIDGE {
            // Beyond its end the road on land goes on round the bend.
            let leg = s.ends.zw - s.ends.xy;
            let into = dot(p - s.ends.xy, leg);
            if into > 0. && into < dot(leg, leg) { bridge = min(bridge, away(p, s)); }
            continue;
        }
        var tar = 0.;
        var border = s.bed.z;
        var outward = vec2(0., 1.);
        if s.look.x == CORNER {
            // Only between the feet of the kerb. Matches `Shape::edge`.
            let v = p - s.ends.xy;
            let ua = s.ends.zw;
            let ub = s.more.xy;
            tar = s.more.z - length(v);
            outward = -v/max(length(v), 1e-4);
            if ua.x*v.y - ua.y*v.x < 0. || v.x*ub.y - v.y*ub.x < 0. || tar < -1.5*s.more.w { continue; }
            tar = max(tar, -s.more.w);
        } else {
            let leg = s.ends.zw - s.ends.xy;
            let long = max(length(leg), 1e-4);
            let way = leg/long;
            let into = clamp(dot(p - s.ends.xy, way), 0., long);
            let off = p - s.ends.xy - way*into;
            let d = length(off);
            let half = mix(s.bed.x, s.bed.y, into/long);
            border = mix(s.bed.z, s.bed.w, into/long);
            tar = d - half;
            if d > 1e-4 { outward = off/d; }
            if s.look.x == LEG {
                if d < closest {
                    closest = d;
                    k.half = half;
                    k.aside = select(d, -d, dot(off, vec2(-way.y, way.x)) < 0.);
                    k.along = s.more.x + into;
                    k.out = s.more.y + s.more.z*into;
                    k.ahead = s.more.z;
                    k.crossing = s.look.z > 0.5;
                    k.left = (u32(s.look.w) & 1u) != 0u;
                    k.back = (u32(s.look.w) & 2u) != 0u;
                    k.way = way;
                }
            } else if tar < 0. {
                k.round = true;
            }
        }
        let class_ = u32(s.look.y);
        let edge = tar - border;
        if tar < k.tar { k.tar = tar; k.outward = outward; }
        // Where a road for people meets one for cars, that one goes on.
        let kind = kind_of(class_);
        let rank = select(tar, max(tar, -1e-3), kind == PATH || kind == MARKET);
        if rank < best { best = rank; k.over = class_; }
        if edge < k.edge {
            k.edge = edge;
            k.beside = class_;
            k.nation = (u32(s.look.w) >> 2u) & 3u;
            k.laid = u32(s.look.w) >> 4u;
            ring = select(vec3(0.), vec3(outward, s.bed.x + 1.5), s.look.x > CORNER);
        }
    }
    // Around a place to turn, what lies along the edge goes round with it.
    if ring.z > 0. && k.tar > -0.6 {
        k.along = -atan2(ring.y, ring.x)*ring.z;
        k.way = vec2(ring.y, -ring.x);
    }
    // The ground has no road where the bridge begins.
    if bridge + 1e-3 < closest { k.edge = 1e3; }
    return k;
}

fn band(x: f32, half: f32, blur: f32) -> f32 {
    return 1. - smoothstep(half - blur*0.5, half + blur*0.5, abs(x));
}

// Where a point lies among the lanes.
struct Lane {
    place: f32,   // lanes from the middle of the road, or from its left edge
    count: f32,   // how many lie there
    wide: f32,    // metres of each
    median: f32,  // half of what parts the two ways
    one_way: bool,
    way: f32,     // 1 where traffic goes along the line, and -1 against it
};

fn lane_of(k: Track) -> Lane {
    let kind = kind_of(k.over);
    let own = KINDS[kind];
    // The width changes where another kind of road begins.
    let size = k.half/own.w;
    let away = abs(k.aside);
    let way = select(1., -1., k.back);
    if own.x > 0. && own.y == 0. {
        let wide = 2.*k.half/own.x;
        return Lane((k.aside*way + k.half)/wide, own.x, wide, 0., true, way);
    }
    let count = max(own.x, 1.);
    let median = own.z*size;
    let outer = select(k.half, CYCLES*size, kind == GREEN);
    let wide = (outer - median)/count;
    return Lane((away - median)/wide, count, wide, median, false, way);
}

// Metres from the nearest line between two lanes.
fn off_line(l: Lane) -> f32 {
    let near = round(l.place);
    if near < 0.5 || near > l.count - 0.5 { return 1e3; }
    return (l.place - near)*l.wide;
}

// An arrow on the tar: metres to its right and forward from its foot.
fn arrow(p: vec2<f32>, blur: f32) -> f32 {
    let shaft = band(p.x, 0.09, blur)*band(p.y - 1., 1., blur);
    let head = band(p.x, 0.42*clamp((3.3 - p.y)/1.3, 0., 1.), blur)*band(p.y - 2.65, 0.65, blur);
    return max(shaft, head);
}

// Whose roads they are. Matches `Country` in `models.rs`.
const CHINA: u32 = 0u;
const JAPAN: u32 = 1u;
const KOREA: u32 = 2u;
const SINGAPORE: u32 = 3u;

// Whether people cross here on stripes.
fn has_zebra(k: Track) -> bool {
    let place = setting(k.over);
    return k.crossing && place != COUNTRY && place < PLAN;
}

// Lines, arrows and crossings on the tar: how much paint, and how yellow it is.
fn paint_on(k: Track, scale: f32) -> vec2<f32> {
    let far = 1. - smoothstep(0.15, 0.7, scale);
    let place = setting(k.over);
    let kind = kind_of(k.over);
    if far <= 0. || k.round || k.tar > -0.12 { return vec2(0.); }
    if kind == PATH || kind == TRACK || kind == MARKET { return vec2(0.); }
    let blur = max(scale, 0.02);
    let l = lane_of(k);
    let zebra = has_zebra(k);
    // Traffic of the two ways is parted by yellow on the mainland and in Korea.
    let golden = (k.nation == CHINA || k.nation == KOREA) && place < PLAN;
    var white = 0.;
    var yellow = 0.;
    // On the side of those who come to the junction.
    let side = k.aside*k.ahead*select(-1., 1., k.left);
    let comes = select(side > 0.1, k.ahead*l.way < 0., l.one_way);
    if zebra {
        // Bars along the road, between the ways of people on both sidewalks.
        let bars = band(abs(fract(k.aside) - 0.5) - 0.5, 0.25, blur);
        white = bars*band(k.out - 2.3, 1.35, blur)*step(k.tar, -0.35);
        // Whoever comes to the junction stops before it.
        white = max(white, band(k.out - 4.75, 0.2, blur)*select(0., 1., comes)*step(k.tar, -0.3));
    }
    let clear = select(0.8, 4.95, zebra);
    if k.out > clear {
        let away = abs(k.aside);
        let fast = is_fast(kind);
        // Whole where a junction is near, and broken elsewhere.
        let step_ = select(5.333, 12., fast);
        let dash = band(abs(fract(k.along/step_) - 0.5), select(0.225, 0.17, fast), blur/step_);
        let whole = select(dash, 1., zebra && k.out < 16.);
        // Buses have a lane of their own behind a line without gaps.
        let parted = select(whole, 1., kind == BUSES);
        white = max(white, band(off_line(l), select(0.07, 0.09, fast), blur)*parted);
        if !l.one_way {
            // Two lines part the ways of a wide road. A narrow lane has none.
            // Where the width changes they fade into each other.
            let wide = smoothstep(5.4, 6.2, k.half)*select(1., 0., kind == GREEN);
            let shown = smoothstep(3.0, 3.7, k.half);
            if l.median > 0. {
                white = max(white, band(away - l.median - 0.28, 0.07, blur));
            } else {
                let middle = max(band(away, 0.07, blur)*whole*(1. - wide)*shown,
                                 band(away - 0.17, 0.06, blur)*wide);
                white = max(white, middle);
                yellow = max(yellow, middle*select(0., 1., golden));
            }
        } else {
            // It shows which way it goes.
            let foot = fract(k.along*l.way/36. + 0.31)*36.;
            let aside = (fract(l.place) - 0.5)*l.wide;
            white = max(white, arrow(vec2(aside, foot), blur)*step(6., k.out));
        }
        if zebra && comes && l.place > 0. && l.place < l.count {
            // To the right of whoever comes, from the middle of the lane.
            let aside = (fract(l.place) - 0.5)*l.wide;
            if !l.one_way && l.count >= 2. {
                white = max(white, arrow(vec2(aside, 11.6 - k.out), blur));
            }
            if (k.nation == JAPAN || k.nation == KOREA) && kind != NARROW {
                // A diamond tells that people cross ahead.
                let gone = vec2(abs(aside), abs(k.out - 25.));
                let into = 1. - gone.x/0.62 - gone.y/1.75;
                white = max(white, band(into - 0.17, 0.13, blur*1.6));
            }
        }
        if kind == GREEN {
            white = max(white, band(away - CYCLES*k.half/KINDS[GREEN].w, 0.06, blur));
        }
        if fast || (place == COUNTRY && kind != NARROW) {
            white = max(white, band(k.tar + select(0.45, 0.6, fast), 0.07, blur)*0.9);
        } else if place == 0u && kind != GREEN && kind != NARROW {
            // What runs along the kerb: in Singapore nobody stops beside two yellow
            // lines, elsewhere one line shows where the lanes end.
            if k.nation == SINGAPORE {
                let two = band(abs(k.tar + 0.42) - 0.11, 0.05, blur);
                white = max(white, two);
                yellow = max(yellow, two);
            } else if k.nation != CHINA || k.half > 5. {
                let line = band(k.tar + 0.58, 0.06, blur);
                white = max(white, line);
                yellow = max(yellow, line*select(0., 1., k.nation == KOREA));
            }
        }
    }
    return vec2(white*far, yellow/max(white, 1e-3));
}

// How far from the middle of the lane that is driven here, across the road.
fn off_lane(k: Track) -> f32 {
    let l = lane_of(k);
    if l.place < 0. || l.place > l.count { return 1.5; }
    return abs(fract(l.place) - 0.5)*l.wide;
}

// What years of traffic and works leave on the tar, as a share of its colour.
fn worn(k: Track, l: Lane, pos: vec2<f32>) -> vec3<f32> {
    var c = vec3(1.);
    let lane = floor(l.place) + select(0., 8., k.aside > 0.);
    let aside = (fract(l.place) - 0.5)*l.wide;
    let inside = l.place > 0. && l.place < l.count;
    // Trenches that were dug and closed again, sealed along their edges.
    let part = floor(k.along/23.);
    let pick = hash(vec2(part*1.7 + 3.1, lane*5.3 + floor(k.half*7.)));
    if inside && pick < 0.30 && k.out > 6. {
        let long = 1.3 + pick*9.;
        let wide = min(0.5*l.wide - 0.12, 0.65 + 2.6*fract(pick*17.));
        let gone = vec2(abs((fract(k.along/23.) - 0.5)*23.) - long, abs(aside) - wide);
        let d = max(gone.x, gone.y) + 0.03*(noise(pos*3.) - 0.5);
        c *= 1. - 0.24*(1. - smoothstep(-0.02, 0.02, d));
        c *= 1. - 0.42*band(d, 0.035, 0.02);
    }
    // Bitumen in the cracks.
    let vein = abs(noise(pos*0.36 + 9.) - 0.5) + 0.05*abs(noise(pos*2.3) - 0.5);
    let old = smoothstep(0.52, 0.66, noise(pos*0.071 + 40.));
    c *= 1. - 0.45*old*(1. - smoothstep(0.004, 0.011, vein));
    // Oil drips where vehicles wait, and their tyres leave marks as they stop.
    let waits = smoothstep(4.9, 6., k.out)*(1. - smoothstep(9., 24., k.out));
    if inside && waits > 0. {
        c *= 1. - 0.30*waits*(1. - smoothstep(0.1, 0.75, abs(aside)))*(0.35 + noise(pos*1.7));
    }
    // A cover of iron in the middle of a wheel track, here and there.
    let spot = floor(k.along/37.);
    let own = hash(vec2(spot + 0.5, lane*3.1 + floor(k.half*11.)));
    if inside && own < 0.42 && k.out > 7. {
        let at = vec2((fract(k.along/37.) - 0.5)*37. - 6.*(own - 0.2), aside - 0.55);
        let r = length(at);
        let ribs = 0.80 + 0.32*step(0.5, fract((at.x + at.y)*9.))*step(0.5, fract((at.x - at.y)*9.));
        c = mix(c, vec3(0.92,0.90,0.88)*ribs, 1. - smoothstep(0.31, 0.325, r));
        c *= 1. - 0.6*band(r - 0.335, 0.014, 0.012);
        // The collar around it was laid later.
        c *= 1. - 0.20*band(r - 0.43, 0.085, 0.02);
    }
    return c;
}

// The surface that wheels or feet use, without its lines.
fn surface(k: Track, pos: vec2<f32>, scale: f32, near: f32) -> vec3<f32> {
    let kind = kind_of(k.over);
    let rough = scale < 0.5;
    let blur = max(scale, 0.04);
    if kind == MARKET || kind == PATH {
        let f = finish_of(k.laid);
        var ground = tone_of(f, k.nation);
        if rough { ground = finished(f, k.nation, vec2(k.along, k.aside), k.way, pos, scale).colour; }
        if kind == PATH {
            if rough && f.what == POURED { ground *= lengths(k.along, 4.2 + 2.*f.own, f.own, scale); }
            return ground;
        }
        // A street for walking is a little warmer, with bands of darker stones.
        let line = band(abs(k.aside) - 0.42*k.half, 0.16, blur);
        let cross_ = band(abs(fract(k.along/6.) - 0.5)*6. - 2.9, 0.16, blur);
        let dark = max(line, cross_*step(abs(k.aside), 0.42*k.half))*(1. - smoothstep(0.3, 1.2, scale));
        return ground*vec3(1.07, 1.0, 0.90)*(1. - 0.30*dark);
    }
    // Wheels run on both sides of the middle of a lane.
    let wheels = abs(off_lane(k) - 0.8);
    let open = smoothstep(-1., 3., k.out)*select(1., 0., k.round);
    if kind == TRACK {
        var soil = vec3(0.335,0.285,0.205)*(0.82+0.34*noise(pos*0.5));
        if rough { soil *= laid(pos, GRAVEL, 2.4); }
        // Grass grows between the ruts.
        let ruts = 1. - smoothstep(0.35, 0.75, abs(abs(k.aside) - 0.95));
        let green = (1. - ruts)*smoothstep(0.35, 0.62, noise(pos*0.55))*open;
        soil = mix(soil, vec3(0.150,0.205,0.075), 0.6*green*step(k.tar, -0.2));
        return soil*(1. - 0.13*ruts*open);
    }
    var tar = vec3(0.128,0.130,0.134)*(0.88+0.24*noise(pos*0.21));
    if rough {
        // Two sizes at two angles, so that no stain comes again.
        let turn = mat2x2<f32>(0.829, 0.559, -0.559, 0.829);
        let q = turn*pos;
        let other = sample_albedo(q/3.1 + 0.41, ASPHALT, turn*step_x.xz*0.24, turn*step_y.xz*0.24);
        tar *= mix(laid(pos, ASPHALT, 5.), other.rgb*2.*other.a, 0.55);
    }
    let l = lane_of(k);
    if near > 0. && !k.round && setting(k.over) < PLAN { tar = mix(tar, tar*worn(k, l, pos), near); }
    if kind == BUSES && !k.round {
        // The lane for buses is red.
        let own = smoothstep(-0.02, 0.02, l.place - 1.)*smoothstep(0., 2., k.out);
        tar = mix(tar, tar*vec3(2.5,1.05,0.80), 0.85*own);
    }
    if kind == GREEN && !k.round {
        let own = smoothstep(-0.02, 0.02, l.place - 1.)*smoothstep(0., 2., k.out);
        tar = mix(tar, tar*vec3(0.95,1.75,1.25), 0.85*own);
    }
    // Wheels polish two paler tracks into each lane.
    return tar*(1. + 0.10*open*(1.-smoothstep(0.2,0.75,wheels)));
}

// What a road that is only planned wears over its own surface: a clear colour,
// and how much of it.
fn planned(k: Track, scale: f32, blur: f32) -> vec4<f32> {
    let colours = array<vec4<f32>, 3>(
        vec4(0.10,0.62,0.24,0.30), vec4(0.85,0.42,0.045,0.42), vec4(0.72,0.045,0.035,0.62));
    let c = colours[min(setting(k.over) - PLAN, 2u)];
    // A bright rim, which stays in sight from afar.
    let rim = band(k.edge + max(0.3, scale*1.2), max(0.3, scale*1.2), blur);
    return vec4(mix(c.rgb, c.rgb*1.35 + 0.08, rim), max(c.a, 0.95*rim));
}

// Metres that a sidewalk lies above the tar. The ground below it is flat: the view
// looks over the edge as if it were not.
const KERB: f32 = 0.14;

// How tall the kerb is here. It goes down where people cross.
fn kerb_at(k: Track) -> f32 {
    if !has_zebra(k) { return KERB; }
    let past = max(0.75 - k.out, k.out - 3.85);
    return KERB*mix(0.10, 1., smoothstep(0., 0.7, past));
}

// The colours of the blocks of a country while they are new.
fn sidewalk(nation: u32) -> vec3<f32> {
    let colours = array<vec3<f32>, 4>(
        vec3(0.296,0.290,0.277), vec3(0.304,0.282,0.257), vec3(0.283,0.285,0.286), vec3(0.313,0.302,0.279));
    return colours[nation];
}

// The sidewalk `past` metres beyond the edge of the tar, and how it leans.
fn walkway(k: Track, past: f32, pos: vec2<f32>, scale: f32, near: f32) -> Course {
    let hangs = k.beside >= BRIDGE;
    var f = finish_of(k.laid);
    if hangs { f.what = POURED; }
    var c = tone_of(f, k.nation);
    var lean = vec2(0.);
    let blur = max(scale, 0.012);
    let at = vec2(k.along, past);
    if scale < 0.5 {
        let own = finished(f, k.nation, at, k.way, pos, scale);
        c = own.colour;
        lean = own.lean*near;
        if !hangs {
            // Some of it was poured in short lengths, and some all along the street.
            let every = select(3.1 + 2.*f.own, 19., fract(f.own*5.) < 0.45);
            if f.what == POURED { c *= lengths(k.along, every, f.own, scale); }
            c = patched(c, f, mended(at, vec2(11., max(k.tar - k.edge, 0.5)), f.own, scale), pos);
        }
    }
    // Feet darken the middle, and soil gathers at the back.
    let back = -k.edge;
    let trodden = 1. - 0.09*exp(-pow((past - 0.95)/0.65, 2.));
    let grime = 1. - 0.24*(1. - smoothstep(0.04, 0.50, back))*(0.5 + 0.5*noise(pos*1.4));
    c *= (0.91 + 0.18*noise(pos*0.45))*trodden*grime;
    // Beside gardens weeds and soil come over the edge.
    if f.what != BLOCKS && !hangs && near > 0. && back < 0.2 {
        let over = back - 0.11*noise(pos*1.9) - 0.07*noise(pos*8.7) + 0.05;
        let green = smoothstep(0.35, 0.65, noise(pos*1.3 + 5.));
        let earth = mix(vec3(0.120,0.098,0.070), vec3(0.085,0.112,0.045), green);
        let garden = 1. - smoothstep(0.30, 0.50, town_at(pos).x);
        c = mix(c, earth, 0.85*near*garden*(1. - smoothstep(-blur, blur, over)));
    }
    let walked = setting(k.beside) == 0u || setting(k.beside) >= PLAN;
    // A line of ribs that a stick can follow along the main streets, and studs before
    // every crossing.
    let zebra = has_zebra(k);
    let gate = band(k.out - 2.3, 1.45, 0.05)*select(0., 1., zebra);
    let guide = select(0.74, 0.70, k.nation == JAPAN);
    let guided = f.what == BLOCKS && k.nation != SINGAPORE && walked && k.edge < -0.35 && kind_of(k.beside) >= GREEN;
    var strip = select(0., 1., guided)*band(past - guide, 0.15, blur)*(1. - gate);
    strip *= smoothstep(-0.2, 0.2, k.out);
    let studs = gate*band(past - 0.52, 0.30, blur);
    let marked = max(strip, studs);
    if marked > 0. {
        var tone = vec3(0.455,0.338,0.112);
        if k.nation == SINGAPORE { tone = vec3(0.225,0.22,0.215); }
        // Soles rub the colour off.
        tone = mix(tone, vec3(0.285,0.262,0.205), 0.65*smoothstep(0.35, 0.75, noise(pos*0.8 + 3.)*0.6 + noise(pos*3.7)*0.4));
        let fine = 1. - smoothstep(0.008, 0.03, scale);
        // Four ribs along the way, or five rows of studs, on tiles of 30 cm.
        let rib = abs(fract((past - guide)/0.075) - 0.5)*2.;
        let dot_ = length(fract(vec2(k.along, past)/0.06) - 0.5)*2.;
        let raised = select(1. - smoothstep(0.35, 0.6, rib), 1. - smoothstep(0.45, 0.7, dot_), studs > strip);
        let joint = band(abs(fract(k.along/0.3) - 0.5) - 0.5, 0.02, blur/0.3);
        tone *= (1. + 0.22*fine*(raised - 0.4))*(1. - 0.35*joint*near)*(0.88 + 0.22*noise(pos*2.1));
        c = mix(c, tone, marked);
        lean *= 1. - marked;
    }
    // Stones along the edge of the tar. Blocks need a row of them at the back as well.
    let edge = 1. - smoothstep(0.185 - blur*0.5, 0.185 + blur*0.5, past);
    let stones = band(abs(fract(k.along) - 0.5) - 0.5, 0.008, blur)*near;
    let kerb = kerbstone(pos);
    c = mix(c, kerb*(1. - 0.45*stones), edge);
    c *= 1. - 0.36*near*band(past - 0.193, 0.007, blur);
    lean *= 1. - edge;
    // The edge of the stone is worn round and catches the light.
    c *= 1. + 0.14*near*(1. - smoothstep(0.0, 0.03, past));
    if f.what == BLOCKS {
        c = mix(c, kerb*0.9, near*(1. - smoothstep(0.09, 0.09 + blur, back)));
        c *= 1. - 0.35*near*band(k.edge + 0.1, 0.007, blur);
    }
    return Course(c, lean);
}

// The edge of the tar: a gutter of concrete with drains, and the dirt in it.
fn gutter(c: vec3<f32>, k: Track, pos: vec2<f32>, scale: f32, near: f32) -> vec3<f32> {
    let blur = max(scale, 0.012);
    let wide = select(0.30, 0.44, k.nation == JAPAN);
    let there = smoothstep(-wide - blur*0.5, -wide + blur*0.5, k.tar);
    var stone = vec3(0.237,0.235,0.225)*(0.82 + 0.34*noise(pos*vec2(1.9, 2.3)));
    stone *= 1. - 0.45*near*band(abs(fract(k.along/2.) - 0.5) - 0.5, 0.005, blur*0.5);
    // Leaves and sand gather against the kerb.
    stone *= 1. - 0.38*smoothstep(-0.16, 0., k.tar)*(0.5 + noise(pos*1.3));
    var out = mix(c, stone, there*0.92);
    // A grating every so often. On a street that bends it bends along.
    let at = (fract(k.along/24. + 0.37) - 0.5)*24.;
    if near > 0. && abs(at) < 0.5 && k.out > 7. {
        let within = band(at, 0.27, blur)*band(k.tar + wide*0.5, wide*0.42, blur);
        let slot = step(0.45, fract(at/0.054))*band(k.tar + wide*0.5, wide*0.33, blur)*band(at, 0.235, blur);
        out = mix(out, mix(vec3(0.115,0.112,0.108), vec3(0.012), slot), within*near);
    }
    return out;
}

fn road(i: VertexOut) -> vec4<f32> {
    let pos = i.world.xz;
    let scale = scale_at(i.world);
    // The patch of the cell. Colours blend between corners, so round.
    let deck = i.kind == DECK;
    let first = u32(i.color.x + 0.5);
    let count = u32(i.color.y + 0.5);
    if deck && others(pos, first, count, u32(i.color.z + 0.5)) { return vec4(0.); }
    var k = track(pos, first, count, deck);
    let blur = max(scale*0.8, 0.02);
    let soft_ = max(scale*0.8, 0.06);
    // One that is planned looks as it would in a town.
    let plan = setting(k.beside) >= PLAN;
    let normal = normalize(i.normal);
    let near = 1. - smoothstep(0.05, 0.20, scale);
    let kind = kind_of(k.beside);
    // What lies beside the tar. A bridge is all concrete.
    let fast = is_fast(kind);
    let stony = kind == TRACK || kind == PATH;
    let country = !deck && ((setting(k.beside) != 0u && !plan) || stony) && !fast && kind != MARKET
        && kind != GREEN;
    let kerbed = !country && !fast && kind != MARKET;
    let ragged = select(0., 0.5*(noise(pos*0.8) - 0.4) + 0.25*(noise(pos*3.1) - 0.5), country);
    let alpha = 1. - smoothstep(-soft_, soft_, k.edge + ragged);
    if alpha <= 0. { return vec4(0.); }
    // From afar all of them average out to their plain colours.
    let rough = scale < 0.5;
    // Where the view meets the top of a kerb in place of the ground.
    let view = eye_direction(i.world);
    let high = select(0., kerb_at(k)*(1. - smoothstep(0.08, 0.30, scale)), kerbed || (deck && !fast));
    let shift = view.xz/max(view.y, 0.16)*high;
    let past = k.tar + dot(k.outward, shift);
    let top = smoothstep(-blur*0.5, blur*0.5, past);
    let face = smoothstep(-blur*0.5, blur*0.5, k.tar)*(1. - top);

    var tar = surface(k, pos, scale, near);
    let paint = paint_on(k, scale);
    // Tar without a kerb crumbles along its edge.
    if country && !stony { k.tar += 0.16*(noise(pos*1.1) - 0.5) + 0.10*(noise(pos*4.3) - 0.5); }
    // Wheels wear it off, more in some places than in others.
    let thin = near*smoothstep(0.50, 0.85, noise(pos*5.1)*0.55 + noise(pos*0.9 + 5.)*0.6);
    let line = mix(vec3(0.72,0.71,0.66), vec3(0.74,0.47,0.075), paint.y);
    tar = mix(tar, line, paint.x*(0.90 - 0.45*thin));
    if kerbed { tar = mix(tar, gutter(tar, k, pos, scale, near), 1. - smoothstep(0.10, 0.32, scale)); }
    // The kerb throws a shadow on the tar when the sun stands behind it, and always
    // keeps some of the sky from it.
    var shaded = 1.;
    if kerbed && high > 0. {
        let long = high*dot(g.sun.xz, k.outward)/max(g.sun.y, 0.12);
        let behind = smoothstep(-long - 0.03 - blur, -long + blur, k.tar)*step(0.001, long);
        shaded = 1. - 0.55*behind*clamp(g.sun.w*1.5, 0., 1.);
        shaded *= 1. - 0.42*smoothstep(-0.17, 0., k.tar)*high/KERB;
    }
    tar *= mix(1., shaded, 1. - top);

    var lean = vec2(0.);
    var border = vec3(0.268,0.264,0.252);
    if country {
        border = vec3(0.32,0.29,0.22);
        if rough { border *= laid(pos, GRAVEL, 2.4); }
        // Grass takes the outer part back.
        let wild = smoothstep(0.42, 0.66, noise(pos*0.7) + 0.35*smoothstep(-0.7, 0., k.edge));
        if !stony { border = mix(border, vec3(0.150,0.205,0.075)*turf_at(pos), 0.65*wild); }
    } else if fast {
        border = vec3(0.225,0.225,0.220)*(0.92+0.14*noise(pos*0.3));
        if rough { border *= laid(pos, ASPHALT, 5.); }
    } else if kind != MARKET && past > -blur {
        let walk = walkway(k, past, pos + shift, scale, near);
        border = walk.colour;
        lean = walk.lean;
    } else if kind == MARKET && rough {
        border *= laid(pos, PAVING, 2.4);
    }
    // A strip of grass below the trees of a green road, and between the two
    // ways of the widest ones.
    var turf = 0.;
    var stone = 0.;
    if kind == GREEN && !deck && !country {
        turf = band(past - 0.85, 0.52, soft_)*smoothstep(1., 3., k.out)*select(1., 0., k.round);
    }
    let l = lane_of(k);
    var wall = 0.;
    if l.median > 0. && !k.round {
        let clear = smoothstep(4.6, 5.4, k.out);
        // The middle stands above the tar as the sidewalks do.
        let inward = vec2(k.way.y, -k.way.x)*sign(k.aside);
        let lift = KERB*(1. - smoothstep(0.08, 0.30, scale));
        let low = l.median - abs(k.aside);
        let into = low + dot(inward, view.xz/max(view.y, 0.16)*lift);
        let there = smoothstep(-blur*0.5, blur*0.5, into)*clear;
        wall = smoothstep(-blur*0.5, blur*0.5, low)*(1. - there)*clear;
        let rim = 1. - smoothstep(0.17, 0.17 + max(blur, 0.02), into);
        stone = there;
        turf = max(turf, there*(1. - rim)*select(1., 0., is_fast(kind_of(k.over)) || deck));
        tar *= 1. - 0.42*near*smoothstep(-0.16, 0., low)*clear*(1. - max(there, wall));
    }
    var c = mix(tar, border, select(smoothstep(-soft_, soft_, k.tar), top, kerbed));
    let pale = kerbstone(pos)*(1. - 0.45*near*band(abs(fract(k.along) - 0.5) - 0.5, 0.008, blur));
    c = mix(c, pale, stone);
    if turf > 0. {
        let grass = turf_at(pos)*mix(vec3(0.125,0.195,0.062), vec3(0.175,0.235,0.085), noise(pos*0.2));
        // Earth shows along the stones.
        c = mix(c, grass, turf);
    }
    c *= 0.94+0.11*noise(pos*0.6);
    // Wheels keep their tracks free of snow, and slush lies between them.
    let driven = KINDS[kind_of(k.over)].x > 0.;
    let on_tar = (1. - smoothstep(-0.3, 0.2, k.tar))*select(0.45, 1., driven)*(1. - max(turf, stone));
    let tracks = select(0., 1. - smoothstep(0.25, 0.75, abs(off_lane(k) - 0.8)), driven);
    c = snowed(c, normal.y, pos, mix(0.92, 0.50 - 0.42*tracks, on_tar));
    c *= 1. - 0.42*g.fall.x*(1. - 0.6*turf);
    let bent = normalize(normal + vec3(lean.x, 0., lean.y)*top*(1. - turf));
    c *= light(bent, i.world);
    // The side of a kerb faces the road.
    let sides = max(select(0., face, kerbed), wall);
    if sides > 0. {
        let inward = vec2(k.way.y, -k.way.x)*sign(k.aside);
        let out = select(-k.outward, -inward, wall > face);
        let side = normalize(vec3(out.x, 0.12, out.y));
        let own = snowed(pale*0.82, 0., pos, 0.)*(1. - 0.30*g.fall.x);
        c = mix(c, own*light(side, i.world), sides);
    }
    c = soaked(c, i.world, normal, scale);
    if plan {
        let own = planned(k, scale, soft_);
        // The ground shows through a little: nothing is built yet.
        return vec4(air(mix(c, own.rgb, own.a), i.world), alpha*max(0.90, own.a));
    }
    return vec4(air(c,i.world), alpha);
}

// The ground of a lot: a mown lawn, or what somebody paved, whole or in strips.
fn lot(i: VertexOut) -> vec4<f32> {
    let pos = i.world.xz;
    let scale = scale_at(i.world);
    let base_n = normalize(i.normal);
    var c: vec3<f32>;
    var n = base_n;
    var rough = 0.84;
    let green = i.kind == 14u || i.kind == GARDEN;
    if green {
        var turf: Course;
        if i.kind == GARDEN { turf = garden(i, pos, scale); } else { turf = lawn_course(pos); }
        c = turf.colour;
        n = normalize(base_n + vec3(turf.lean.x, 0., turf.lean.y)*0.65);
    } else {
        let f = finish_of(u32(i.color.x + 0.5));
        let way = turned(vec3(1., 0., 0.), i.turn).xz;
        let own = finished(f, nation_at(pos), i.local.xz, way, pos, scale);
        c = own.colour;
        if f.wear == 0u {
            c = patched(c, f, mended(pos, vec2(9.), f.own, scale), pos);
            c = overgrown(c, i, pos, scale);
        } else {
            let room = room_in(i);
            let blur = max(scale, 0.01);
            // Metres from the house.
            let along = i.local.z + i.size.z;
            if f.what == POURED && f.wear != TRACKS && fract(f.own*3.) > 0.35 {
                c *= lengths(along, 2.7 + 1.6*f.own, f.own, scale);
            }
            if f.wear >= DRIVE {
                // Tyres darken two tracks for each car, and it drips between them.
                let aside = select(abs(i.local.x), abs(abs(i.local.x) - 0.5*i.size.x), i.size.x > 2.1);
                let tyres = (1. - smoothstep(0.12, 0.40, abs(aside - 0.72)))*(0.55 + 0.45*noise(pos*0.8));
                let oil = exp(-pow(aside/0.33, 2.))*smoothstep(0.52, 0.80, noise(pos*0.9 + 3.7));
                if f.what == LOOSE {
                    c = mix(c, vec3(0.150,0.124,0.088), 0.40*tyres);
                } else {
                    c *= 1. - 0.13*tyres - 0.20*oil;
                    rough -= 0.10*tyres + 0.14*oil;
                }
            }
            if f.wear == TRACKS {
                c *= 1. - 0.36*groove(room.x, 0.005, blur);
            } else {
                // Soil darkens the sides, and grass creeps over them.
                let edge = select(min(room.x, room.y), room.x, f.wear == DRIVE);
                let damp = (1. - smoothstep(0.04, 0.42, edge))*(0.45 + 0.55*noise(pos*1.6));
                c *= mix(vec3(1.), vec3(0.68,0.69,0.58), 0.50*damp);
                let reach = select(1., 2.6, f.what == LOOSE);
                let over = edge - reach*(0.09*noise(pos*2.1) + 0.06*noise(pos*9.3) - 0.035);
                let grown = 1. - smoothstep(-blur, blur, over);
                if grown > 0. { c = mix(c, lawn(pos)*0.9, grown); }
            }
        }
        c = snowed(c, 1., pos, 0.85)*(1. - 0.34*g.fall.x);
        n = normalize(base_n + vec3(own.lean.x, 0., own.lean.y)*0.85);
    }
    let vis = visibility(i.world, n);
    var lit = c*(ambient(n) + sunshine(n, vis));
    if !green {
        let view = eye_direction(i.world);
        let facing = max(dot(n, view), 0.);
        let r = clamp(rough - 0.08*noise(pos*0.45), 0.55, 0.96);
        lit += g.tone.rgb*g.sun.w*vis*min(glint(n, view, r, 0.035), 2.)
            + ambient(n)*sheen(0.035, r, facing)*open_sky*0.35;
        lit = soaked(lit, i.world, n, scale);
    }
    return vec4(air(lit, i.world), 1.);
}

// A paved lot beside gardens ends in no line. Soil washes over its sides and grass
// follows, here a hand wide and there a step.
fn overgrown(c: vec3<f32>, i: VertexOut, pos: vec2<f32>, scale: f32) -> vec3<f32> {
    let open = u32(i.color.x + 0.5) >> 10u;
    if open == 0u { return c; }
    let sides = sides_in(i);
    var edge = 9.;
    if (open & EAST) != 0u { edge = min(edge, sides.x); }
    if (open & WEST) != 0u { edge = min(edge, sides.y); }
    if (open & BEHIND) != 0u { edge = min(edge, i.local.z + i.size.z); }
    if edge > 1.3 { return c; }
    let garden = 1. - smoothstep(0.30, 0.50, town_at(pos).x);
    if garden <= 0. { return c; }
    let blur = max(scale, 0.02);
    let damp = (1. - smoothstep(0.10, 1.25, edge))*(0.35 + 0.65*noise(pos*1.3 + 9.1));
    var out = c*mix(vec3(1.), vec3(0.66,0.655,0.56), 0.62*damp*garden);
    let over = edge - 0.46*smoothstep(0.30, 0.95, noise(pos*0.55 + 3.3)) - 0.15*noise(pos*2.9) - 0.09*noise(pos*11.) + 0.05;
    let earth = 1. - smoothstep(-blur, blur + 0.05, over - 0.07);
    out = mix(out, vec3(0.108,0.090,0.064)*(0.8 + 0.4*noise(pos*6.)), 0.75*earth*garden);
    let grown = (1. - smoothstep(-blur, blur, over))*garden;
    if grown > 0. { out = mix(out, lawn(pos)*0.94, grown); }
    return out;
}

// Metres from a point of flat ground to its sides in the east and in the west. The sides
// of a lot along a bend lean: `contact` holds how far each of them leads outward for a
// metre from the front to the back, as `render.rs` packs it.
fn sides_in(i: VertexOut) -> vec2<f32> {
    var edge = i.size.xx;
    if i.contact > 0. {
        let packed = u32(i.contact) - 1u;
        let lean = vec2<f32>(bitcast<vec2<i32>>(vec2(packed << 20u, packed << 8u)) >> vec2(20u))/2048.;
        // The box holds the whole of it, so each side touches it at one end.
        edge -= max(lean*(i.local.z + i.size.z), lean*(i.local.z - i.size.z));
    }
    return vec2(edge.x - i.local.x, edge.y + i.local.x);
}

// The same to the nearer one of both, and to its front or its back.
fn room_in(i: VertexOut) -> vec2<f32> {
    let sides = sides_in(i);
    return vec2(min(sides.x, sides.y), i.size.z - abs(i.local.z));
}

// The outline of a lot covers part of the grid that it is drawn with.
@fragment
fn fs_cut(i: VertexOut) {
    if i.kind == 0u && any(room_in(i) < vec2(0.)) { discard; }
}

@fragment
fn fs_ground(i: VertexOut) -> @location(0) vec4<f32> {
    look_around(i.clip);
    step_x = dpdx(i.world);
    step_y = dpdy(i.world);
    let across = fwidth(i.local.xz);
    let ground = i.kind == 7u || i.kind == 14u || i.kind == GARDEN;
    if (i.kind == 0u || ground) && any(room_in(i) < vec2(0.)) { discard; }
    if missing(i.color) { return i.color; }
    if (i.kind == 1u || i.kind == 2u) && i.local.x < -5. {
        let deep = sea(Water(i.world, OFFSHORE, i.world.y, vec2(0.)), under_clouds(i.world));
        return vec4(air(charted(deep, fact_at(i.world.xz), i.world, true), i.world), AFLOAT);
    }
    if i.kind == 1u || i.kind == 2u {
        let f = fact_at(i.world.xz);
        let c = charted(landscape(i, f), f, i.world, false);
        return vec4(air(contoured(c, i.world, scale_at(i.world)), i.world), 1.);
    }
    if i.kind == WATER {
        // It lies open, and must match the sea outside the map.
        open_sky = 1.;
        let vis = visibility(i.world, vec3(0.,1.,0.));
        let water = Water(i.world, i.local.x, i.normal.x, i.local.yz);
        let c = charted(sea(water, vis), fact_at(i.world.xz), i.world, true);
        return vec4(air(c, i.world), AFLOAT);
    }
    if ground { return lot(i); }
    if i.kind == ROAD || i.kind == DECK { return road(i); }
    if i.kind == LOT {
        // It holds squares of eight metres. Metres in from the edge of the one
        // here, round at the corners.
        // The grid that carries it is wider than the squares are.
        let room = room_in(i);
        if min(room.x, room.y) < 0. { discard; }
        var at = abs(fract((i.local.xz + i.size.xz)/8.) - 0.5)*8.;
        // Along a bend it is one column of them, as wide as that is.
        if i.contact > 0. { at.x = 4. - room.x; }
        let out = at - 3.8 + 0.7;
        let inside = 0.7 - length(max(out, vec2(0.))) - min(max(out.x, out.y), 0.);
        let pixel = select(across.y, across.x, out.x > out.y);
        let line = max(0.28, 1.2*pixel);
        // From afar the lines would hide the colour.
        let fine = 1. - smoothstep(0.9, 2.2, pixel);
        let edge = fine*(1. - smoothstep(line - 0.5*pixel, line + 0.5*pixel, inside));
        // Haze hides it as it hides the ground below.
        let to = i.world - g.eye.xyz;
        let seen = exp(-mist(to, length(to))) * mix(1., smoothstep(0., pixel, inside), fine);
        return vec4(i.color.rgb, seen * mix(i.color.a, min(1., i.color.a + 0.5), edge));
    }
    if i.kind == 13u {
        let edge = abs(i.local.xz)-i.size.xz+1.5;
        let d = length(max(edge,vec2(0.)))+min(max(edge.x,edge.y),0.);
        // Haze hides it as it hides the ground below.
        let to = i.world - g.eye.xyz;
        let seen = exp(-mist(to, length(to)));
        return vec4(i.color.rgb,i.color.a*seen*(1.-smoothstep(-0.6,1.5,d)));
    }
    return i.color;
}
