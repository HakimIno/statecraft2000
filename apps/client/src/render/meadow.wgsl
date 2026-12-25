// Long grass, blade by blade. Everything about a blade comes from the place where
// it stands: the height of the ground, its colour, how dry it is, whether somebody
// mows there. So a meadow has no edge against the ground, near or far. Matches
// `render/meadow.rs`, which makes the mesh of one square.
//
// A corner tells where its blade stands in the square, how far up the blade it is,
// which side it is on, and four numbers of the blade's own.

// Metres per pixel up to which every blade is drawn, and the size of a square.
const FULL_GRASS: f32 = 0.016;
const FEWER_GRASS: f32 = 1.35;
const GRASS_SIDE: f32 = 8.0;
const GRASS_PARTS: f32 = 4.;

struct BladeOut {
    @builtin(position) @invariant clip: vec4<f32>,
    // A blade is often thinner than a pixel. Taken at the middle of one, these would
    // lie far outside of it.
    @location(0) @interpolate(perspective, centroid) normal: vec3<f32>,
    @location(1) @interpolate(perspective, centroid) color: vec3<f32>,
    @location(2) @interpolate(perspective, centroid) world: vec3<f32>,
    @location(3) @interpolate(perspective, centroid) up: f32, // how far up its blade
};

struct Footing {
    height: f32,
    normal: vec3<f32>,
    above: f32, // the water
};

fn corner_normal(p: vec2<i32>) -> vec3<f32> {
    return normalize(vec3(elevation(p - vec2(1,0)) - elevation(p + vec2(1,0)), 32.,
                          elevation(p - vec2(0,1)) - elevation(p + vec2(0,1))));
}

// The ground as `vs_ground` lays it: two triangles for a cell.
fn footing(p: vec2<f32>) -> Footing {
    let q = p/16.;
    let k = vec2<i32>(floor(q));
    let t = q - floor(q);
    var w = vec4(1. - t.x - t.y, t.x, t.y, 0.);
    if t.x + t.y > 1. { w = vec4(0., 1. - t.y, 1. - t.x, t.x + t.y - 1.); }
    let a = levels(k);
    let b = levels(k + vec2(1,0));
    let c = levels(k + vec2(0,1));
    let d = levels(k + vec2(1,1));
    let land = dot(w, vec4(a.x, b.x, c.x, d.x));
    let n = corner_normal(k)*w.x + corner_normal(k + vec2(1,0))*w.y + corner_normal(k + vec2(0,1))*w.z + corner_normal(k + vec2(1,1))*w.w;
    return Footing(land, normalize(n), land - dot(w, vec4(a.y, b.y, c.y, d.y)));
}

// Blades grow in clumps a hand or two wide: those of one are alike, and lean out
// from its middle.
struct Clump {
    away: vec2<f32>,
    own: f32,
};

fn clump_at(p: vec2<f32>) -> Clump {
    let q = p/0.46;
    let base = floor(q - 0.5);
    var least = 9.;
    var out = Clump(vec2(0.), 0.);
    for (var k = 0u; k < 4u; k++) {
        let c = base + vec2(f32(k & 1u), f32(k >> 1u));
        let own = hash(c);
        let way = q - c - 0.14 - 0.72*vec2(own, hash(c + 31.7));
        let far = dot(way, way);
        if far < least {
            least = far;
            out = Clump(way, fract(own*57.3));
        }
    }
    return out;
}

// The share of the blades that is left at a scale. Those are as much wider, so that they
// cover as much ground, and so wide that each still shows.
fn grass_left(scale: f32) -> f32 {
    return pow(FULL_GRASS/max(scale, FULL_GRASS), FEWER_GRASS);
}

@vertex
fn vs_meadow(v: ModelIn) -> BladeOut {
    var gone = BladeOut(vec4(0., 0., -1., 1.), vec3(0., 1., 0.), vec3(0.), vec3(0.), 0.);
    // The same square turned and mirrored, so that no two beside each other match.
    let way = u32(hash(v.center.xz)*7.99);
    var root = v.position.xz;
    var lean = v.normal.xz;
    if (way & 1u) == 1u { root = root.yx; lean = lean.yx; }
    if (way & 2u) == 2u { root.x = -root.x; lean.x = -lean.x; }
    if (way & 4u) == 4u { root.y = -root.y; lean.y = -lean.y; }
    let part = vec2<u32>(clamp((root + 1.)*0.5*GRASS_PARTS, vec2(0.), vec2(GRASS_PARTS - 1.)));
    if ((v.kind >> (part.y*u32(GRASS_PARTS) + part.x)) & 1u) == 0u { return gone; }
    let p = v.center.xz + root*0.5*GRASS_SIDE;
    // Most of the blades that will not show are known by the distance alone, or because
    // somebody mows there.
    let around = v.center.xyz - vec3(v.center.x - p.x, 0., v.center.z - p.y);
    let nearest = scale_at(around) - v.half_size.y*g.sky.w;
    let town = town_at(p);
    let beside = beside_quay(p);
    if beside < 0.12 { return gone; }
    if nearest > g.memory.z || v.uv.y > grass_left(nearest) || (town.y > 0.73 && beside > 7.) { return gone; }
    let foot = footing(p);
    var at = vec3(p.x, foot.height, p.y);
    let scale = scale_at(at);
    // Fewer and wider with distance. The last of those that go sink first.
    let left = grass_left(scale);
    let slope = length(foot.normal.xz);
    let place = growth(p, town, slope, foot.above, scale);
    // Little grows in the shade of trees.
    let most = left*(1. - 0.72*place.under);
    let tall = place.tall*(1. - smoothstep(0.82*most, most, v.uv.y));
    if tall < 0.04 { return gone; }

    let one = v.shade;
    let clump = clump_at(p);
    // Taller in some places than in others, from one step to the next and over
    // the whole field.
    let field = 0.55 + 0.75*noise(p*0.17 + 3.) + 0.35*(noise(p*0.045 + 9.) - 0.5);
    let ear = one.w < mix(0.012, 0.085, smoothstep(0.25, 0.75, place.dry));
    var high = 0.46*tall*field*(0.55 + 0.55*one.x)*(0.72 + 0.56*clump.own);
    if ear { high *= 1.38; }
    // Gusts run over the field.
    let t = g.ground.w;
    let gust = noise(p*0.055 - t*vec2(0.62, 0.36))*g.season.x;
    let stir = 0.10*sin(t*(2.1 + one.y) + 6.28*one.z + dot(p, vec2(0.7, 0.4)))*g.season.x;
    var out_ = normalize(lean + 1.5*clump.away + 0.9*WIND.xz + vec2(1e-4, 0.));
    let bend = clamp((0.34 + 0.72*one.z)*select(1., 0.38, ear) + 0.42*gust + stir, 0.05, 1.25);
    out_ = normalize(out_ + 1.1*gust*WIND.xz);
    let up = v.position.y;
    let along = vec3(out_.x, 0., out_.y);
    let stem = normalize(mix(vec3(0., 1., 0.), foot.normal, 0.35));
    at += stem*(high*up*(1. - 0.36*bend*up)) + along*(0.86*high*bend*up*up);
    // Always its broad side to the eye, or half of the blades would be lines.
    let rise = normalize(stem*(1. - 0.72*bend*up) + along*(1.72*bend*up));
    let side = normalize(cross(rise, eye_direction(at)) + vec3(1e-5, 0., 0.));
    var broad = 1. - 0.45*up;
    if ear { broad = select(0.42, 1.25, up > 0.6); }
    let wide = 0.5*(0.017 + 0.010*one.y)*broad/left;
    at += side*(v.uv.x*wide);

    // The colour of the ground there, drier or greener and in more or less light from
    // blade to blade.
    let tuft = tufts(p, scale);
    let dry = place.dry + 1.35*tuft.x - 0.30*place.under + 0.22*(clump.own - 0.5) + 0.42*(one.y - 0.5);
    var c = ripened(place.tone, dry)*(1. + 1.45*tuft.y)*(0.70 + 0.62*one.x);
    if ear { c = mix(c, ripened(place.tone, dry + 0.34)*1.22, smoothstep(0.4, 0.8, up)); }
    // Little light reaches the foot where it stands high, and tips dry out.
    // From far up that is finer than a pixel, and would only make it glitter.
    let near = 1. - smoothstep(0.024, 0.085, scale);
    let deep = mix(0.92, 0.46, smoothstep(0.10, 0.45, high));
    c *= mix(vec3(1.06), vec3(mix(deep, 1.22, pow(up, 0.75))), 0.25 + 0.75*near)*(1. - 0.42*place.under);
    let n = normalize(foot.normal + (0.24*along*bend + 0.26*side*v.uv.x)*(0.3 + 0.7*near));
    return BladeOut(g.view_proj*vec4(at, 1.), n, c, at, up);
}

@fragment
fn fs_meadow(i: BladeOut) -> @location(0) vec4<f32> {
    look_around(i.clip);
    let n = normalize(i.normal);
    let vis = visibility(i.world, n);
    let view = eye_direction(i.world);
    // From afar a field takes light as the ground does that goes on behind it.
    let up = mix(i.up, 0.95, smoothstep(0.02, 0.06, scale_at(i.world)));
    // What stands near in the picture is mostly the next blade, and those let the sky
    // through. How deep one looks into the grass tells more.
    open_sky = mix(open_sky, 1., 0.75)*mix(0.60, 1., up);
    let c = i.color*(1. - 0.24*g.fall.x);
    let sun = g.tone.rgb*g.sun.w*vis;
    // Blades are thin: some of the light on the back of one gets through, and against
    // the light they glow.
    let toward = dot(n, g.sun.xyz);
    let face = max(toward, -0.6*toward);
    let through = pow(max(dot(-view, g.sun.xyz), 0.), 2.)*(0.3 + 0.7*up);
    let shine = pow(max(dot(n, normalize(g.sun.xyz + view)), 0.), 24.)*up;
    let lit = c*(ambient(n) + sun*(face*mix(0.70, 1.04, up) + 0.62*through*vec3(1.02,1.06,0.45)))
        + sun*0.018*shine;
    return vec4(air(lit, i.world), 1.);
}

struct Growth {
    tall: f32, // from 0 where none stands to 1
    under: f32, // how far trees stand over it
    dry: f32,
    tone: vec3<f32>, // of the ground, before it ripens
};

// How high grass stands: not where somebody mows or where it is paved, less under
// trees and on slopes, none on sand, and it lies under snow. It makes way while the
// player plans, and sinks where it gets too small to see.
fn long_grass(slope: f32, stand: f32, town: vec2<f32>, clumps: f32, above: f32, scale: f32, foot: Foot) -> f32 {
    // Nothing takes root in the chippings, and little where people walk. The foot of a
    // quay is sheltered, so there it grows closer to the sea.
    let mown = max(smoothstep(0.34, 0.62, town.y + 0.22*(clumps - 0.5)), 0.9*foot.soil)*(1. - foot.weeds);
    let paved = smoothstep(-6., -2., (town.x - 0.5)*70.);
    // Short while the player plans, and gone below a map in colours.
    let planned = clamp(max(max(g.chart.y, g.chart.z), max(0.7*min(g.chart.w, 1.), g.chart.w - 1.)), 0., 1.);
    return (1. - mown)*(1. - paved)*(1. - smoothstep(0.26, 0.42, slope))*(1. - 0.5*smoothstep(0.30, 0.48, stand))
        *max(smoothstep(1.9, 3., above), foot.weeds*smoothstep(0.6, 1.2, above))*(1. - smoothstep(0.35, 0.8, g.fall.y))*(1. - planned)
        *(1. - smoothstep(0.66*g.memory.z, g.memory.z, scale));
}

// The picture of a meadow in the large, without the blades in it.
fn meadow_tone(p: vec2<f32>) -> vec3<f32> {
    let turn = mat2x2<f32>(cos(1.13), -sin(1.13), sin(1.13), cos(1.13));
    let far = textureSampleLevel(land_colour, material_filter, turn*p/(LAND_METRES[MEADOW]*11.7) + 1.13*vec2(3.7, 5.3), MEADOW, 1.).rgb;
    return mix(vec3(1.), far/MEADOW_MEAN, 0.45)*mix(vec3(1.), meadow_patches(p)/MEADOW_MEAN, 0.25)*MEADOW_MEAN;
}

fn meadow_patches(p: vec2<f32>) -> vec3<f32> {
    let turn = mat2x2<f32>(cos(0.35), -sin(0.35), sin(0.35), cos(0.35));
    return textureSampleLevel(land_colour, material_filter, turn*p/LAND_METRES[MEADOW] + 0.35*vec2(3.7, 5.3), MEADOW, 4.).rgb;
}

fn growth(p: vec2<f32>, town: vec2<f32>, slope: f32, above: f32, scale: f32) -> Growth {
    let broad = noise(p*0.0019);
    let grove = noise(p*0.007 + 1.8*broad);
    let clumps = noise(p*0.039 + grove);
    let stand = fact_at(p).woods + 0.26*(clumps - 0.5);
    let tall = long_grass(slope, stand, town, clumps, above, scale, at_foot(p));
    let dry = ripeness(broad, grove, clumps, noise(p*0.075 + 3.*grove)) + 0.9*(slope - 0.10) - 0.20*clamp(1. - above/7., 0., 1.);
    return Growth(tall, smoothstep(0.30, 0.48, stand), dry, meadow_tone(p));
}
