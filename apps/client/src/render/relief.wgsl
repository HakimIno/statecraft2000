// The town as seen from straight above: how high it stands at each place, and the
// colours of its roofs and fronts. Rays are followed over it, so glass mirrors what
// really stands across the street, also where the picture does not show it, and
// light finds its way from a sunny front into the shade. Matches `render/relief.rs`.
//
// Two squares, a fine one and a wide one. Their layers hold heights in metres, with
// the highest of four places in each smaller picture, then fronts, then roofs. The
// smaller picture of a front holds the height from which on a place lies in the sun.
@group(1) @binding(6) var relief: texture_2d_array<u32>;

const RELIEF_SIDE: f32 = 1280.;
const RELIEF_TOP: i32 = 6;
const FRONTS: u32 = 2u;
const ROOFS: u32 = 4u;
const SHADES: u32 = FRONTS;
// Metres from floor to floor and from window to window in what a mirror shows.
const MIRROR_STOREY: f32 = 3.5;
const MIRROR_BAY: f32 = 3.1;

struct Hit {
    at: vec3<f32>,
    // Metres to it, negative where the ray meets nothing.
    far: f32,
    cell: vec2<i32>,
    level: u32,
    wall: bool,
    // How far it covers the ray: an edge that the ray just passes covers it in part.
    cover: f32,
};

fn in_relief(p: vec2<f32>, level: u32) -> vec2<f32> {
    let s = g.relief[level];
    return (p - s.middle)/s.texel + RELIEF_SIDE*0.5;
}

fn stands(cell: vec2<i32>, level: u32, mip: i32) -> f32 {
    return bitcast<f32>(textureLoad(relief, cell, level, mip).r);
}

// Whether a square holds a place, with some room around it.
fn is_held(p: vec2<f32>, level: u32) -> bool {
    let s = g.relief[level];
    let gap = abs(p - s.middle);
    return s.radius > 0. && max(gap.x, gap.y) < s.radius*0.94;
}

// Follow a ray over the heights, in large steps where it passes above everything.
// A ray that starts within a wall leaves it first. `soft` is how much wider the ray
// gets with every metre: roofs that it passes that close are kept in `passed`, so
// that the line of roofs against the sky is no staircase.
var<private> passed: Hit;

fn trace(start: vec3<f32>, dir: vec3<f32>, level: u32, most: i32, soft: f32) -> Hit {
    let s = g.relief[level];
    let o = in_relief(start.xz, level);
    let slow = vec2(1e-5);
    let way = select(min(dir.xz, -slow), max(dir.xz, slow), dir.xz >= vec2(0.))/s.texel;
    let ahead = step(vec2(0.), way);
    let nudge = 0.004*s.texel/max(length(dir.xz), 0.02);
    var hit = Hit(start, -1., vec2(0), level, false, 0.);
    passed = hit;
    var t = 0.;
    var mip = 1;
    var free = false;
    for (var i = 0; i < most; i++) {
        let q = o + way*t;
        if any(q < vec2(0.)) || any(q >= vec2(RELIEF_SIDE)) { break; }
        let wide = f32(1 << u32(mip));
        let cell = floor(q/wide);
        let ends = ((cell + ahead)*wide - o)/way;
        let next = max(min(ends.x, ends.y), t) + nudge;
        let h = stands(vec2<i32>(cell), level, mip);
        let y = start.y + dir.y*t;
        let least = min(y, start.y + dir.y*next);
        let edge = select(0., 0.45*s.texel + soft*t, soft > 0. && free);
        if least > h + edge {
            free = true;
            t = next;
            mip = min(mip + 1, RELIEF_TOP);
            continue;
        }
        if mip > 0 { mip -= 1; continue; }
        if least > h {
            // Past its edge. Only what stands above its surroundings has one.
            let cover = 1. - (least - h)/edge;
            if cover > passed.cover { passed = Hit(vec3(start.xz + dir.xz*t, h).xzy, t, vec2<i32>(cell), level, true, cover); }
            free = true;
            t = next;
            continue;
        }
        if y <= h && !free { t = next; continue; }
        hit.cell = vec2<i32>(cell);
        // Ground that rises is no wall.
        hit.wall = h - y > 0.8*s.texel;
        hit.far = select((h - start.y)/min(dir.y, -1e-5), t, y <= h);
        hit.at = start + dir*hit.far;
        hit.cover = 1.;
        break;
    }
    return hit;
}

// Which way a wall faces, by what stands higher around the place.
fn faces(h: Hit) -> vec3<f32> {
    var into = vec2(0.);
    for (var z = -1; z <= 1; z++) {
        for (var x = -1; x <= 1; x++) {
            if x == 0 && z == 0 { continue; }
            // Two places away, or a wall that runs aslant would face in steps.
            let there = vec2(x, z)*2;
            let high = step(h.at.y, stands(clamp(h.cell + there, vec2(0), vec2(i32(RELIEF_SIDE) - 1)), h.level, 0));
            into += normalize(vec2<f32>(there))*high;
        }
    }
    let long = length(into);
    return select(vec3(0., 0., 1.), vec3(-into.x, 0., -into.y)/max(long, 1e-3), long > 0.05);
}

// How much of the sun reaches a place in the town. Every place has a height from
// which on it does.
fn sunlit(p: vec3<f32>, level: u32) -> f32 {
    let q = in_relief(p.xz, level)*0.5 - 0.5;
    let base = floor(q);
    let f = q - base;
    let last = vec2(i32(RELIEF_SIDE*0.5) - 1);
    var total = 0.;
    for (var k = 0u; k < 4u; k++) {
        let corner = vec2(i32(k & 1u), i32(k >> 1u));
        let from_ = bitcast<f32>(textureLoad(relief, clamp(vec2<i32>(base) + corner, vec2(0), last), SHADES + level, 1).r);
        let w = select(1. - f, f, vec2<f32>(corner) > vec2(0.5));
        total += w.x*w.y*smoothstep(-0.9, 1.4, p.y - from_);
    }
    return total;
}

// The light that a place in the town sends out. `wide` are the metres of it in one
// pixel: windows that are smaller melt into their wall.
fn sent_out(h: Hit, wide: f32) -> vec3<f32> {
    let packed = select(ROOFS, FRONTS, h.wall) + h.level;
    let own = unpack4x8unorm(textureLoad(relief, h.cell, packed, 0).r);
    var c = own.rgb*own.rgb;
    var n = vec3(0., 1., 0.);
    var shine = vec3(0.);
    if h.wall {
        n = faces(h);
        let along = dot(h.at.xz, vec2(n.z, -n.x));
        if own.a > 0.99 {
            // A wall of lamps, with pictures that move. Much of a picture is dark.
            let moving = noise(vec2(along*0.13, h.at.y*0.11 - g.forward.w*0.35));
            return c*screenlight()*(0.20 + 0.55*moving);
        }
        let place = vec2(along/MIRROR_BAY, h.at.y/MIRROR_STOREY);
        let cell = floor(place);
        let at = abs(fract(place) - 0.5);
        let fine = 1. - smoothstep(0.7, 2.6, wide);
        // Its glass is as wide as its share of the wall.
        let half = 0.5*sqrt(own.a)*vec2(0.98, 0.94);
        let soft = max(vec2(wide)/vec2(MIRROR_BAY, MIRROR_STOREY), vec2(0.02));
        let window = (1. - smoothstep(half - soft*0.5, half + soft*0.5, at));
        let glass = mix(own.a, window.x*window.y, fine);
        let pick = hash(cell + 7.);
        let pane = mix(vec3(0.022,0.028,0.034)*daylight(), g.sky.rgb*0.26, 0.30 + 0.45*pick*fine);
        shine = glass*(pane + mix(rooms_light(true)*0.5, room_light(pick, true)*1.1, fine));
        c *= 1. - glass;
    }
    let sun = max(dot(n, g.sun.xyz), 0.);
    // Light that has bounced more than once is guessed.
    var light = hemisphere(n)*0.72;
    if sun > 0. && g.sun.w > 0.004 {
        light += g.tone.rgb*g.sun.w*sun*sunlit(h.at + n*1.6*g.relief[h.level].texel, h.level)*under_clouds(h.at);
    }
    return c*(light + lamplight(h.at, n)) + shine;
}

// The view looks down on the town, where a true mirror would show little but the
// street before it. So panes that look down show as much of what lies above.
fn raised(ray: vec3<f32>) -> vec3<f32> {
    return normalize(vec3(ray.x, 0.35*ray.y + 0.65*sqrt(ray.y*ray.y + 0.01), ray.z));
}

// What a polished surface at `world` mirrors, with the sky that it shows where
// nothing stands. `scale` are the metres of the surface in one pixel.
fn town_mirror(world: vec3<f32>, n: vec3<f32>, ray: vec3<f32>, heaven: vec3<f32>, scale: f32) -> vec3<f32> {
    // Texels of the fine square would be smaller than a pixel from afar.
    let level = select(1u, 0u, scale < 0.45 && is_held(world.xz, 0u));
    if !is_held(world.xz, level) { return heaven; }
    let start = world + n*g.relief[level].texel*1.2;
    let soft = max(g.sky.w, 0.0015);
    var hit = trace(start, ray, level, select(24, 40, level == 0u), soft);
    let edge = passed;
    if hit.far < 0. && level == 0u && ray.y < 0.35 {
        // Past the fine square the wide one goes on.
        let gone = 0.48*g.relief[0].radius/max(length(ray.xz), 0.05);
        hit = trace(start + ray*gone, ray, 1u, 16, 0.);
        if hit.far >= 0. { hit.far += gone; }
    }
    var c = heaven;
    if hit.far >= 0. { c = in_haze(hit, ray, scale); }
    if edge.cover > 0. && (hit.far < 0. || hit.far > edge.far) { c = mix(c, in_haze(edge, ray, scale), edge.cover); }
    return c;
}

// Haze lies before what is far away.
fn in_haze(hit: Hit, ray: vec3<f32>, scale: f32) -> vec3<f32> {
    let wide = scale + hit.far*g.sky.w*1.5;
    return mix(sent_out(hit, wide), horizon(ray), 1. - exp(-hit.far/(g.eye.w*g.shade.w)));
}
