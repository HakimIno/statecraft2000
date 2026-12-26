// The light of a scene: sun and its shadows, sky, what lies between buildings
// and what polished surfaces mirror. Colours are light, without an upper limit.
// `post.wgsl` turns them into a picture.
@group(1) @binding(0) var sun_depth: texture_depth_2d_array;
@group(1) @binding(1) var sun_filter: sampler_comparison;
@group(1) @binding(2) var openness: texture_2d<f32>;
// While the sun's own view is drawn: the square that it fills.
@group(1) @binding(3) var<uniform> caster: Cascade;
// The light of lamps from above, a layer for each of `g.pools`. See `lamps.wgsl`.
@group(1) @binding(4) var lamp_map: texture_2d_array<f32>;
@group(1) @binding(5) var lamp_filter: sampler;
// Light in the air of the town. See `Bounced`.
@group(1) @binding(7) var air_light: texture_3d<f32>;
@group(1) @binding(8) var air_filter: sampler;

fn hash(p: vec2<f32>) -> f32 {
    var q = fract(p.xyx * vec3(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f*f*(3.-2.*f);
    // The next corner has to be the very number that the next square begins with.
    // Of a plain `i + 1` the compiler makes one step with the product in `hash`,
    // which rounds otherwise, and an edge shows between the squares.
    let j = floor(i + 1.5);
    return mix(mix(hash(i), hash(vec2(j.x, i.y)), u.x),
               mix(hash(vec2(i.x, j.y)), hash(j), u.x), u.y);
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

// The map of lamplight at a place: its light, and the ground under the lamps.
fn lamp_at(p: vec2<f32>) -> vec4<f32> {
    var c = vec4(0.);
    var rest = 1.;
    for (var k = 0u; k < POOLS; k++) {
        let pool = g.pools[k];
        let at = (p - pool.middle)/max(pool.radius, 1.);
        let inside = rest*(1. - smoothstep(0.86, 0.98, max(abs(at.x), abs(at.y))));
        if inside > 0. {
            c += inside*textureSampleLevel(lamp_map, lamp_filter, at*0.5 + 0.5, k, 0.);
            rest -= inside;
        }
    }
    return c;
}

// What lamps give a surface. They hang some six metres over the street, so walls
// catch their light up to a few floors, and only where they face it.
fn lamplight(world: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    if g.lamps.x <= 0. { return vec3(0.); }
    let c = lamp_at(world.xz + n.xz*2.4);
    let ground = c.a*100./max(c.r + c.g + c.b, 1e-4) + g.focus.y;
    let h = world.y - ground;
    let up = max(n.y, 0.)*(1. - smoothstep(4.6, 7.5, h));
    let side = (1. - abs(n.y))*0.55*(1. - smoothstep(2.5, 13., h));
    return c.rgb*g.lamps.x*(up + side + 0.05*max(-n.y, 0.));
}

// Shadows of single clouds that drift over the land.
fn under_clouds(world: vec3<f32>) -> f32 {
    let open = g.tone.w;
    let cover = g.puffs.w;
    if cover < 0.2 || open > 0.98 || g.sun.w < 0.2 { return 1.; }
    let p = slid(world)*0.0011 - vec2(g.ground.w*0.0060, -g.ground.w*0.0022);
    let d = noise(p)*0.66 + noise(p*2.7 + 5.3)*0.34;
    return 1. - 0.62*smoothstep(0.80 - 0.42*cover, 0.98 - 0.42*cover, d)*smoothstep(0.2, 0.36, cover)*(1. - open);
}

// What lamps give the surface that `visibility` was asked about last. `ambient`
// adds it, as it comes from many sides too.
var<private> lamplit: vec3<f32> = vec3(0.);

// How much of the sun reaches a point. Finds the light of lamps there as well.
fn visibility(world: vec3<f32>, n: vec3<f32>) -> f32 {
    lamplit = lamplight(world, n);
    find_bounced(world, n);
    if g.sun.w < 0.004 { return 0.; }
    // A low sun grazes walls for long, where shadows are coarse. They fade out
    // before the wall turns away.
    let low = max(0.55 - g.sun.y, 0.);
    let facing = select(1., smoothstep(0.1*low, 1.1*low, dot(n, g.sun.xyz)), low > 0.);
    return shadowed(world, n)*under_clouds(world)*facing;
}

// From the finest square that holds the point.
fn shadowed(world: vec3<f32>, n: vec3<f32>) -> f32 {
    for (var k = 0u; k < CASCADES; k++) {
        let c = g.cascades[k];
        if c.radius <= 0. { break; }
        // Step off the surface, or it shades itself in a fine pattern. A wall
        // that the sun grazes must clear the whole filter.
        let p = world + n*(0.02 + c.texel*mix(2.4, 0.8, abs(n.y))*(1. + 2.*max(0.55 - g.sun.y, 0.)));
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

// Light in the air, on two grids that follow the view, a fine one and a wide one.
// `BOUNCES` is set by the renderer: where it is false, compilers leave all of this out.
// `bounce.wgsl` fills them from what rays meet in the town: the sky above a street,
// a sunny front across it, a video wall at night. Each place holds the mean light and
// how it leans along each axis, all times one where the place lies in the open and
// times nothing within a building, so that walls let no light through.
const AIR_SIDE: f32 = 96.;
const AIR_LAYERS: f32 = 20.;
// Metres from place to place, across and up. Matches `render/relief.rs`.
const AIR_STEPS = array<vec2<f32>, 2>(vec2(8., 5.), vec2(32., 9.));

struct Bounced {
    mean: vec4<f32>,
    lean: mat3x3<f32>,
};
var<private> bounced: Bounced = Bounced(vec4(0.), mat3x3<f32>());
// How far the grids reach the place, whether or not they know of it.
var<private> gridded: f32 = 0.;

fn air_at(p: vec3<f32>, level: u32, k: f32) -> vec4<f32> {
    let step = AIR_STEPS[level];
    let layer = clamp(p.y/step.y - g.air[level].y, 0.5, AIR_LAYERS - 0.5);
    let block = (f32(level)*4. + k)*AIR_LAYERS;
    return textureSampleLevel(air_light, air_filter,
        vec3(p.xz/(step.x*AIR_SIDE), (block + layer)/(AIR_LAYERS*8.)), 0.);
}

// How much a grid says about a place: less toward its edges.
fn air_share(p: vec3<f32>, level: u32) -> f32 {
    let step = AIR_STEPS[level];
    let low = g.air[level];
    if low.w <= 0. { return 0.; }
    let gap = abs(p.xz/step.x - low.xz - 0.5*AIR_SIDE)/(0.5*AIR_SIDE);
    return low.w*(1. - smoothstep(0.80, 0.95, max(gap.x, gap.y)))*smoothstep(-0.5, 0.5, p.y/step.y - low.y);
}

// Set by `visibility`, for `ambient` and mirrors after it.
fn find_bounced(world: vec3<f32>, n: vec3<f32>) {
    if !BOUNCES { return; }
    bounced = Bounced(vec4(0.), mat3x3<f32>());
    var rest = 1.;
    for (var level = 0u; level < 2u; level++) {
        // Off the wall, toward the places that see what it sees.
        let p = world + n*AIR_STEPS[level].x*0.55;
        let share = rest*air_share(p, level);
        if share <= 0.002 { continue; }
        bounced.mean += share*air_at(p, level, 0.);
        bounced.lean += share*mat3x3<f32>(air_at(p, level, 1.).rgb, air_at(p, level, 2.).rgb, air_at(p, level, 3.).rgb);
        rest -= share;
        if rest <= 0.002 { break; }
    }
    gridded = 1. - rest;
}

// What light from everywhere is taken for. By day shade is cooler than sunlight, or white
// walls turn to cream. While the sun is low its gold reaches into the shade as well.
fn shade_white() -> vec3<f32> {
    let day = smoothstep(0.30, 0.72, g.tone.b/max(g.tone.r, 1e-3));
    return mix(vec3(1.05, 1.01, 0.97), vec3(0.89, 0.965, 1.09), day);
}

fn bounced_share() -> f32 {
    if !BOUNCES { return 0.; }
    return smoothstep(0.03, 0.30, bounced.mean.a);
}

// What of it falls on a surface that faces `n`, or comes from there where `sharp` is one.
fn from_air(n: vec3<f32>, sharp: f32) -> vec3<f32> {
    let one = shade_white()/max(bounced.mean.a, 1e-3);
    let mean = bounced.mean.rgb*one;
    return max(mean + (bounced.lean*n)*one*mix(2./3., 1., sharp), mean*0.12);
}

// The sky above and the ground below, where nothing else is known.
fn hemisphere(n: vec3<f32>) -> vec3<f32> {
    let sunny = 1. + 0.20*dot(n.xz, normalize(g.sun.xz + vec2(1e-4, 0.)));
    return 0.74*mix(g.ground.rgb, g.sky.rgb, n.y*0.5 + 0.5)*sunny;
}

// Light from everywhere but the sun. Outside the grids: cool sky from above, warm
// bounce from sunlit ground and paving. Multi-bounce GTAO deepens architectural
// crevices while keeping shadowed eaves and walls softly illuminated.
fn ambient(n: vec3<f32>) -> vec3<f32> {
    let sun_dir = normalize(g.sun.xz + vec2(1e-4, 0.));
    let known = bounced_share();
    // Warm sunlit ground bounce catches soffits, eaves and shadowed facades.
    let bounce_dir = max(-n.y, 0.)*0.42 + (1. - abs(n.y))*0.14*(0.55 - 0.45*dot(n.xz, sun_dir));
    var around = hemisphere(n) + g.tone.rgb*vec3(0.92, 0.88, 0.80)*g.sun.w*0.26*bounce_dir;
    // Where the grids reach but found no open place, walls stand close on all sides.
    if BOUNCES { around *= 1. - 0.6*gridded*(1. - known); }
    if BOUNCES && known > 0. { around = mix(around, from_air(n, 0.), known); }
    // Deepened architectural crevice occlusion with warm multi-bounce tint. The grids
    // know of whole streets already, so less of it is left to do.
    let ao = pow(clamp(open_sky, 0., 1.), mix(1.24, 1.0, known));
    let tinted = mix(vec3(1.06, 1.02, 0.97), vec3(1.), ao);
    let cavity = 0.09*(1. - ao) + ao;
    return around*tinted*cavity + lamplit*(0.35 + 0.65*open_sky);
}

// The light of the sky against that of a clear noon. It dims and tints what the
// shaders paint without asking the sky, such as houses in a mirror.
fn daylight() -> vec3<f32> { return g.sky.rgb/vec3(0.52, 0.62, 0.78); }

// Lamps in the sun's colour of a clear day, for windows and headlights.
const WARM: vec3<f32> = vec3(1.0, 0.72, 0.40);
const COOL: vec3<f32> = vec3(0.86, 0.95, 1.0);

// Light in a room after dark, by a number of its own from 0 to 1. Homes are
// warmer than offices.
fn room_light(pick: f32, work: bool) -> vec3<f32> {
    if g.lamps.x <= 0. { return vec3(0.); }
    let on = smoothstep(0., 0.03, select(g.lamps.y, g.lamps.z, work) - fract(pick*37.7 + 0.13));
    let cool = fract(pick*91.3)*select(0.45, 1.15, work);
    let c = mix(WARM, COOL, clamp(cool - select(0.2, 0.1, work), 0., 1.));
    return c*on*(0.55 + 0.9*fract(pick*13.9))*g.lamps.x;
}

// The same for many rooms in one pixel.
fn rooms_light(work: bool) -> vec3<f32> {
    let share = select(g.lamps.y, g.lamps.z, work);
    return mix(WARM, COOL, select(0.06, 0.45, work))*share*g.lamps.x;
}

// Video walls shine by themselves, bright enough for a sunny day, and dimmed at
// night.
fn screenlight() -> f32 { return 1.75*g.lamps.w; }

fn sunshine(n: vec3<f32>, vis: f32) -> vec3<f32> {
    return g.tone.rgb*max(dot(n, g.sun.xyz), 0.)*g.sun.w*vis;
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
    let near = pow(max(dot(flat, normalize(vec3(g.disc.x, 1e-4, g.disc.z))), 0.), 3.);
    return mix(g.horizon.rgb, g.glow.rgb, near*g.glow.w);
}

fn billow(p: vec2<f32>) -> f32 {
    return noise(p)*0.54 + noise(p*2.13 + 7.1)*0.29 + noise(p*4.7 + 3.7)*0.17;
}

// Clouds on a plane high above. w is how much they cover. They close to one
// sheet as more of the sky is covered.
fn clouds(dir: vec3<f32>) -> vec4<f32> {
    if dir.y < 0.015 { return vec4(0.); }
    let p = dir.xz/(dir.y + 0.16)*1.25 + vec2(g.ground.w*0.0035, 3.);
    let d = billow(p);
    let toward = normalize(g.disc.xz + vec2(1e-4, 0.))*0.16;
    let lit = clamp(0.62 + 2.6*(d - billow(p + toward)), 0., 1.);
    let sheet = g.tone.w;
    let least = mix(0.713 - 0.6*g.puffs.w, 0.02, sheet);
    let cover = smoothstep(least, least + 0.20, d)*smoothstep(0.015, 0.16, dir.y);
    // Their edges catch fire while the sun is low.
    let low = pow(max(dot(dir, g.disc.xyz), 0.), 5.)*(1. - smoothstep(0.05, 0.35, g.disc.y))*g.disc.w;
    let sunny = g.puffs.rgb + g.glow.rgb*0.55*low;
    return vec4(mix(g.shade.rgb, sunny, lit*mix(1., 0.6, sheet)), cover);
}

fn clear_sky(dir: vec3<f32>) -> vec3<f32> {
    return mix(horizon(dir), g.zenith.rgb, pow(clamp(dir.y,0.,1.),0.55));
}

// Points that hang still, of many brightnesses, and a few that twinkle.
fn stars(dir: vec3<f32>) -> vec3<f32> {
    if g.zenith.w <= 0. || dir.y <= 0.02 { return vec3(0.); }
    // Cells of a cube around the eye.
    let q = dir/max(abs(dir.x), max(abs(dir.y), abs(dir.z)))*90.;
    let axis = select(select(q.xy, q.xz, abs(dir.y) > max(abs(dir.x), abs(dir.z))), q.yz,
                      abs(dir.x) > max(abs(dir.y), abs(dir.z)));
    let cell = floor(axis);
    let own = hash(cell + 31.7);
    let at = fract(axis) - 0.25 - 0.5*vec2(hash(cell + 3.1), hash(cell + 9.7));
    let wide = max(0.035, 45.*g.sky.w);
    let point = exp(-dot(at, at)/(wide*wide))*min(0.0012/(wide*wide), 1.);
    let bright = pow(smoothstep(0.80, 1., own), 3.)*(0.8 + 0.2*sin(g.ground.w*(2. + 5.*own) + own*90.));
    let tint = mix(vec3(1.,0.86,0.72), vec3(0.78,0.88,1.), hash(cell + 77.));
    return tint*point*bright*1.6*g.zenith.w*smoothstep(0.02, 0.22, dir.y);
}

fn sky(dir: vec3<f32>) -> vec3<f32> {
    let h = horizon(dir);
    // Below the horizon the haze stands in for land beyond the map.
    let below = mix(h, h*vec3(0.80,0.86,0.88), smoothstep(0.,0.06,-dir.y));
    let c = select(below, clear_sky(dir), dir.y >= 0.);
    let near = max(dot(dir, g.disc.xyz), 0.)*step(-0.02, dir.y);
    let puffs = clouds(dir);
    let round = g.disc.w*g.tone.rgb;
    // The moon has a rim that a pixel may soften, and a pale ring of haze.
    let by = dot(dir, g.moon.xyz);
    let size = 0.99985;
    let moon = g.moon.w*(vec3(0.95,0.97,1.0)*1.5*smoothstep(size - 0.00004, size + 0.00004, by)
        *(0.80 + 0.35*noise(dir.xz*260.)) + vec3(0.05,0.07,0.11)*pow(max(by, 0.), 180.));
    let open = 1. - puffs.w;
    return mix(c + pow(near, 24.)*vec3(0.5,0.46,0.38)*round + stars(dir)*open, puffs.rgb, puffs.w*0.92)
        + pow(near, 2600.)*vec3(22.,20.8,19.)*round*open + moon*(1. - 0.85*puffs.w)*step(0., dir.y);
}

// What stands around a surface as a mirror would show it. `rough` blurs it. Where
// nothing is known of the town: sky over a soft line of roofs, and the other side
// of the street below.
fn mirrored(world: vec3<f32>, n: vec3<f32>, ray: vec3<f32>, height: f32, rough: f32, seed: f32) -> vec3<f32> {
    let known = bounced_share();
    if BOUNCES && known > 0. {
        let soft = from_air(ray, 1.);
        let blur = smoothstep(0.10, 0.24, rough);
        if blur >= 1. { return soft; }
        let puffs = clouds(ray);
        let heaven = mix(clear_sky(ray), puffs.rgb*0.95, puffs.w*0.8);
        return mix(town_mirror(world, n, ray, heaven, scale_at(world)), soft, blur);
    }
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
    return mix(street*vec3(1.05,1.0,0.93)*daylight() + lamplit*0.10, heaven, above);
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

// Fog between the eye and a place. It lies on the ground and thins out upward,
// so roofs stand out of it. The town in view never drowns: from high up the
// same fog is thinner.
const FOG_DEPTH: f32 = 38.;
fn mist(to: vec3<f32>, d: f32) -> f32 {
    if g.horizon.w <= 0. { return 0.; }
    let low = clamp((g.eye.y - g.focus.y)/FOG_DEPTH, -1., 30.);
    let end = clamp((g.eye.y + to.y - g.focus.y)/FOG_DEPTH, -1., 30.);
    let gap = end - low;
    let mean = select((exp(-low) - exp(-end))/gap, exp(-low), abs(gap) < 1e-3);
    let thin = 1./(1. + max(distance(g.eye.xyz, g.focus.xyz) - 40., 0.)*0.0045);
    return min(d*mean*g.horizon.w*thin, 1.2);
}

// Aerial perspective. Distant land fades into the horizon, and nothing is
// drawn past the view distance, so the haze is complete before it.
fn air(c: vec3<f32>, pos: vec3<f32>) -> vec3<f32> {
    let to = pos - g.eye.xyz;
    let d = length(to);
    let haze = 1. - exp(-d/(g.eye.w*g.shade.w) - mist(to, d));
    let edge = smoothstep(0.7*g.up.w, g.up.w, d);
    return mix(c, horizon(to / max(d, 1e-3)), max(0.9*haze, edge));
}

// Snow on a surface that faces up. `share` of it stays there, less where feet and
// wheels wear it away. It starts in patches and closes to one cover.
fn snowed(c: vec3<f32>, up: f32, p: vec2<f32>, share: f32) -> vec3<f32> {
    let lies = g.fall.y*share;
    if lies <= 0. { return c; }
    let uneven = 0.6*noise(p*0.21) + 0.4*noise(p*1.3);
    let cover = smoothstep(uneven*0.75, uneven*0.75 + 0.28, lies*1.08)*smoothstep(0.42, 0.78, up);
    return mix(c, vec3(0.78,0.82,0.88)*(0.94 + 0.10*uneven), cover*0.96);
}

// How deep the water stands in the hollows of a wet street, from 0 to 1.
fn puddle(p: vec2<f32>) -> f32 {
    let hollow = 0.62*noise(p*0.19) + 0.38*noise(p*0.71 + 4.);
    return smoothstep(0.66 - 0.16*g.fall.x, 0.74 - 0.13*g.fall.x, hollow);
}

// One at `at`, and falling to nothing on both sides. `pow` would not do: it has no
// result below zero, and what is lost there glows over the whole picture.
fn hump(x: f32, at: f32, wide: f32) -> f32 {
    let d = (x - at)/wide;
    return exp(-d*d);
}

// Rings where drops fall into standing water: how far they tilt it.
fn rings(p: vec2<f32>, scale: f32) -> vec2<f32> {
    let near = g.fall.z*(1. - smoothstep(0.015, 0.05, scale));
    if near <= 0. { return vec2(0.); }
    var tilt = vec2(0.);
    for (var k = 0; k < 2; k++) {
        let q = p*2.6 + f32(k)*vec2(0.37, 0.71);
        let cell = floor(q);
        let beat = g.ground.w*1.35 + hash(cell + f32(k)*17.);
        let off = fract(q) - 0.3 - 0.4*vec2(hash(cell + floor(beat)), hash(cell + floor(beat) + 5.));
        let r = length(off);
        let age = fract(beat);
        tilt += off/max(r, 1e-3)*sin((r - age*0.5)*48.)*hump(r, age*0.5, 1./13.)*(1. - age);
    }
    return tilt*0.16*near;
}

// Lamps in a mirror that lies on the ground. The ray meets them at the height at
// which they hang. Rough water smears them toward the eye, so the map is read for
// a few heights.
fn lamp_streaks(p: vec2<f32>, ray: vec3<f32>, scale: f32) -> vec3<f32> {
    if g.lamps.x <= 0. || ray.y < 0.03 || scale > 2.5 { return vec3(0.); }
    var streak = vec3(0.);
    for (var k = 0; k < 4; k++) {
        streak += lamp_at(p + ray.xz/ray.y*(1.6 + 2.3*f32(k))).rgb;
    }
    return streak*0.25*g.lamps.x;
}

// A street in the rain, on top of its lit colour `c`. A film of water mirrors
// the sky, and lamps draw long streaks toward the eye.
fn soaked(c: vec3<f32>, world: vec3<f32>, n: vec3<f32>, scale: f32) -> vec3<f32> {
    let wet = g.fall.x;
    if wet <= 0. { return c; }
    let p = world.xz;
    let stands = puddle(p)*(1. - smoothstep(0.4, 1.4, scale));
    let view = eye_direction(world);
    let ripple = rings(p, scale)*stands;
    let grain = (vec2(noise(p*7.), noise(p*7. + 31.)) - 0.5)*0.05*(1. - stands);
    let up = normalize(n + vec3(ripple.x + grain.x, 0., ripple.y + grain.y));
    let ray = normalize(reflect(-view, up) + vec3(0., 0.02, 0.));
    let facing = clamp(dot(up, view), 0., 1.);
    let film = wet*mix(0.25, 1., stands);
    let fresnel = 0.045 + 0.90*pow(1. - facing, 4.);
    let puffs = clouds(ray);
    var heaven = mix(clear_sky(ray), puffs.rgb, puffs.w*0.8);
    // Standing water shows the houses beside it, and a damp street a blur of them.
    let known = bounced_share();
    if BOUNCES && known > 0. && scale < 0.6 {
        let near = known*(1. - smoothstep(0.3, 0.6, scale));
        let soft = from_air(ray, 1.);
        let sharp = town_mirror(world, up, ray, heaven, scale);
        heaven = mix(heaven, mix(soft, sharp, 0.35 + 0.65*stands), near);
    }
    var out = c + heaven*fresnel*film*open_sky*mix(0.55, 1., stands);
    return out + lamp_streaks(p, ray, scale)*film*(0.02 + 1.1*fresnel)*mix(0.25, 1., stands);
}
