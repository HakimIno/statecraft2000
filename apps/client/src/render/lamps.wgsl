// The light of lamps, seen from straight above: every lamp adds its pool to a
// map of the town. Surfaces then read one place of it, however many lamps burn.
// The fourth number is the height of the ground under the lamps, weighted by
// how bright each one is.
override LAYER: u32 = 0u;

struct Lamp {
    @location(0) at: vec4<f32>,     // xyz the ground below, w metres that it reaches
    @location(1) colour: vec4<f32>, // w is one for a beam and zero for a pool
    @location(2) way: vec2<f32>,    // where a beam points
};

struct Lit {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec2<f32>,     // metres from the lamp, to the side and ahead
    @location(1) @interpolate(flat) colour: vec4<f32>,
    @location(2) @interpolate(flat) reach: f32,
    @location(3) @interpolate(flat) ground: f32,
};

@vertex
fn vs(@builtin(vertex_index) i: u32, lamp: Lamp) -> Lit {
    let corner = vec2(f32(i & 1u), f32(i >> 1u))*2. - 1.;
    var at = corner*lamp.at.w;
    // A beam is narrower than it is long, and starts at the lamp.
    if lamp.colour.w > 0.5 { at = vec2(corner.x*0.42, corner.y*0.5 + 0.5)*lamp.at.w; }
    let world = lamp.at.xz + vec2(lamp.way.y, -lamp.way.x)*at.x + lamp.way*at.y;
    let pool = g.pools[LAYER];
    let place = (world - pool.middle)/pool.radius;
    return Lit(vec4(place.x, -place.y, 0., 1.), at, lamp.colour, lamp.at.w, lamp.at.y);
}

@fragment
fn fs(i: Lit) -> @location(0) vec4<f32> {
    var fall: f32;
    if i.colour.w > 0.5 {
        let ahead = i.at.y/i.reach;
        let wide = 0.35 + 0.30*i.at.y;
        let across = i.at.x/wide;
        fall = exp(-across*across*1.6)*smoothstep(0., 0.09, ahead)*pow(1. - ahead, 1.6);
    } else {
        // From a height, so that the light spreads out below.
        let r = dot(i.at, i.at);
        let rim = clamp(1. - r/(i.reach*i.reach), 0., 1.);
        fall = pow(1. + r/(0.09*i.reach*i.reach), -1.5)*rim*rim;
    }
    let c = i.colour.rgb*fall;
    return vec4(c, (c.r + c.g + c.b)*(i.ground - g.focus.y)*0.01);
}
