// Plants in the distance: a card toward the eye with a picture of our own model.
// `afar.rs` takes the pictures when the game starts, from eight sides and four
// heights each. Between two of them both show, each shifted by how deep the plant
// is there, so that a twig stays in its place.
struct Card {
    size: vec4<f32>,                // radius, height and depth of the model, its bare layer
    rows: array<vec4<f32>, RISES>,  // by height of the eye: half its width, lower and upper end
};
// Shares of leaf, petal and wood, half of what they are, and how much is covered.
// After all of these layers comes a second one for each: where it faces to the east
// and south, how near it is and how open to the sky.
@group(2) @binding(10) var afar_pictures: texture_2d_array<f32>;
@group(2) @binding(12) var<storage, read> afar_cards: array<Card>;

const SIDES: u32 = 8u;
const RISES: u32 = 4u;
const RISE: f32 = 0.47124;
// Bark and bare twigs. Its brightness weighs what the pictures hold of wood.
const TIMBER: vec3<f32> = vec3(0.196, 0.182, 0.150);
const TIMBER_LIGHT: f32 = 0.1827;

fn brightness(c: vec3<f32>) -> f32 { return dot(c, vec3(0.30, 0.59, 0.11)); }

// Taking the pictures.

struct Shot {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec4<f32>,
    @location(7) shade: vec4<f32>,
    @location(8) uv: vec2<f32>,
    @location(9) finish: vec4<u32>,
    @location(2) right: vec4<f32>,
    @location(3) up: vec4<f32>,
    @location(4) toward: vec4<f32>,
    @location(5) size: vec4<f32>,
};

struct ShotOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) shade: vec4<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) near: f32,
    @location(4) high: f32,
    @location(5) @interpolate(flat) finish: vec2<u32>,
};

@vertex
fn vs_portray(v: Shot) -> ShotOut {
    let bare = v.size.z;
    let wide = select(1., 1. - 0.72*bare, v.finish.y == CROWN);
    let p = vec4(v.position.x*v.size.x*wide, (v.position.y - 0.5)*v.size.y, v.position.z*v.size.x*wide, 1.);
    let near = dot(p, v.toward);
    let clip = vec4(dot(p, v.right), dot(p, v.up), 0.5 - 0.499*near, 1.);
    let gone = is_gone(v.finish.xy, v.shade.b, bare);
    return ShotOut(select(clip, vec4(0., 0., -1., 1.), gone), v.normal.xyz, v.shade, v.uv,
                   near, p.y, vec2(undressed(v.finish.xy, v.shade.b, bare), v.finish.y));
}

struct ShotPair {
    @location(0) tones: vec4<f32>,
    @location(1) shape: vec4<f32>,
};

@fragment
fn fs_portray(i: ShotOut) -> ShotPair {
    let slot = MATERIAL_SLOT[min(i.finish.x, LAST_MATERIAL)] & 127u;
    let picture = textureSample(albedo_ao, material_filter, i.uv, slot).rgb;
    let mask = textureSample(normal_rm, material_filter, i.uv, slot).a;
    // As `fs_cut_plant` cuts them, or crowns would thin out where the pictures begin.
    // Of bare twigs as many texels as they cover, or their haze would close to a lump.
    let small = max(log2(max(length(fwidth(i.uv))*512., 1.)), 0.);
    let least = select(0.45/(1. + 0.11*small), 0.15 + 0.65*hash(i.clip.xy), i.finish.x == TWIGS);
    if i.finish.y == LEAF && mask < least { discard; }
    var tones = 2.*i.shade.r*picture;
    tones.b *= select(brightness(STALK)/TIMBER_LIGHT, 1., i.finish.x == TWIGS);
    if i.finish.y == BARK || i.finish.y == POT {
        let own = brightness(pow(i.shade.rgb, vec3(2.2)))*(0.62 + 0.76*noise(vec2(i.uv.x*24., i.high*3.)));
        tones = vec3(0., 0., 0.5*own/TIMBER_LIGHT);
    }
    let n = normalize(i.normal);
    return ShotPair(vec4(tones, 1.), vec4(n.x*0.5 + 0.5, n.z*0.5 + 0.5, i.near*0.5 + 0.5, i.shade.a));
}

// Showing them.

struct AfarOut {
    @builtin(position) @invariant clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    // Where the ray meets the middle of the plant in the four nearest pictures,
    // two sides below two sides, and how it moves there for each step nearer.
    @location(1) low: vec4<f32>,
    @location(2) high: vec4<f32>,
    @location(3) @interpolate(flat) low_slide: vec4<f32>,
    @location(4) @interpolate(flat) high_slide: vec4<f32>,
    @location(5) @interpolate(flat) share: vec4<f32>,
    @location(6) @interpolate(flat) cells: vec4<u32>,  // two sides and two heights
    @location(7) @interpolate(flat) layers: vec2<u32>, // with its leaves and without
    @location(8) @interpolate(flat) look: vec4<f32>,   // sine and cosine of its turn, how bare, the size of texels
    @location(9) @interpolate(flat) toward: vec3<f32>, // in the world, for each step nearer
    @location(10) @interpolate(flat) leaf: vec3<f32>,
    @location(11) @interpolate(flat) petal: vec3<f32>,
};

// A card that faces `way`, a direction in the world. `sharp` is how many metres a
// pixel covers there.
fn card(v: ModelIn, way: vec3<f32>, sharp: f32) -> AfarOut {
    let layer = v.kind & 0xffffu;
    let own = afar_cards[layer];
    let turn = angle(v.kind);
    // The plant may be stretched against its model.
    let scale = vec3(v.half_size.x/own.size.x, 2.*v.half_size.y/own.size.y, v.half_size.z/own.size.x);
    let eye = normalize(turned(way, -turn)/scale);
    let around = fract(atan2(eye.x, eye.z)/6.2831853 + 1.)*f32(SIDES);
    let above = clamp(asin(clamp(eye.y, -1., 1.))/RISE, 0., f32(RISES) - 1.001);
    let sides = vec2(u32(around) % SIDES, (u32(around) + 1u) % SIDES);
    let rises = vec2(u32(above), u32(above) + 1u);
    // Two pictures at once are a blur, so they mix only close to halfway between them.
    let s = smoothstep(0.40, 0.60, fract(around));
    let r = smoothstep(0.40, 0.60, fract(above));
    let a = own.rows[rises.x];
    let b = own.rows[rises.y];
    let half = max(a.x, b.x);
    let ends = vec2(min(a.y, b.y), max(a.z, b.z));
    // Where the eye is below it, the lowest pictures have to do.
    let level = max(eye.y, 0.);
    let flat_ = max(length(eye.xz), 1e-4);
    let right = vec3(eye.z, 0., -eye.x)/flat_;
    let up = normalize(vec3(-eye.x*level, flat_, -eye.z*level));
    let toward = normalize(cross(right, up));
    let at = right*v.position.x*half + up*mix(ends.x, ends.y, v.position.y*0.5 + 0.5);
    var places: array<vec2<f32>, 4>;
    var slides: array<vec2<f32>, 4>;
    for (var k = 0u; k < 4u; k++) {
        let side = f32(sides[k & 1u])*6.2831853/f32(SIDES);
        let rise = f32(rises[k >> 1u])*RISE;
        let row = own.rows[rises[k >> 1u]];
        let sr = sin(rise);
        let cr = cos(rise);
        let own_right = vec3(cos(side), 0., -sin(side));
        let own_up = vec3(-sin(side)*sr, cr, -cos(side)*sr);
        let own_toward = vec3(sin(side)*cr, sr, cos(side)*cr);
        // The ray through the picture, for each metre nearer.
        let along = 1./max(dot(toward, own_toward), 0.3);
        let step_ = vec2(dot(toward, own_right), dot(toward, own_up))*along;
        let still = vec2(dot(at, own_right), dot(at, own_up)) - dot(at, own_toward)*step_;
        let tall = row.z - row.y;
        places[k] = vec2(still.x/(2.*row.x) + 0.5, (row.z - still.y)/tall);
        slides[k] = vec2(step_.x/(2.*row.x), -step_.y/tall)*own.size.z;
    }
    let world = v.center + turned(at*scale, turn);
    let texel = (ends.y - ends.x)*scale.y*f32(RISES)/f32(textureDimensions(afar_pictures).y);
    let bare = bareness(v);
    let dress = dressed(v, bare);
    return AfarOut(vec4(0.), world, vec4(places[0], places[1]), vec4(places[2], places[3]),
                   vec4(slides[0], slides[1]), vec4(slides[2], slides[3]),
                   vec4((1. - s)*(1. - r), s*(1. - r), (1. - s)*r, s*r), vec4(sides, rises),
                   vec2(layer, u32(own.size.w)),
                   vec4(sin(turn), cos(turn), bare, max(log2(sharp/texel) - 0.9, 0.)),
                   turned(toward*scale, turn)*own.size.z, dress.leaf, dress.petal);
}

@vertex
fn vs_afar(v: ModelIn) -> AfarOut {
    let to = g.eye.xyz - v.center;
    let far = length(to);
    var out = card(v, to/far, far*g.sky.w);
    // As the detailed plants sway, though the whole card does.
    let high = 2.*v.half_size.y;
    let lift = clamp((out.world.y - v.center.y + v.half_size.y)/high, 0., 1.);
    out.world += WIND*sway(v.center.xz, high, lift);
    // Nearer to the eye along its rays, or the ground would cut the card. It looks
    // the same there.
    let pull = min(0.35*v.half_size.x + 0.75*v.half_size.x*max(to.y, 0.)/far, 0.5*far);
    out.clip = g.view_proj*vec4(mix(out.world, g.eye.xyz, pull/far), 1.);
    return out;
}

@vertex
fn vs_afar_caster(v: ModelIn) -> AfarOut {
    var out = card(v, normalize(g.sun.xyz), caster.texel);
    // What lies toward the sun from the middle of a crown is in its light, and so is
    // the rim that the eye sees against it.
    out.clip = sun_clip(out.world - normalize(g.sun.xyz)*0.45*v.half_size.x);
    return out;
}

struct Seen {
    tones: vec4<f32>,
    shape: vec4<f32>,
};

fn shape_of(layer: u32) -> u32 { return layer + textureNumLayers(afar_pictures)/2u; }

// How near a plant is around a place of its picture. Only the texels that it covers
// count, or a thin trunk would be missed wherever the first look falls beside it.
fn nearness(uv: vec2<f32>, layer: u32, level: f32) -> f32 {
    let cover = textureSampleLevel(afar_pictures, material_filter, uv, layer, level).a;
    // An empty texel holds the middle, which is 128 of 255.
    let sum = textureSampleLevel(afar_pictures, material_filter, uv, shape_of(layer), level).z*2. - 1.004;
    return clamp(sum/max(cover, 0.05), -1., 1.);
}

// What the pictures show. `whole` asks for more than how much is covered.
fn seen(i: AfarOut, whole: bool) -> Seen {
    var out = Seen(vec4(0.), vec4(0.));
    let grid = vec2(1./f32(SIDES), 1./f32(RISES));
    for (var k = 0u; k < 4u; k++) {
        let share = i.share[k];
        if share < 0.004 { continue; }
        let pair = select(i.low, i.high, k > 1u);
        let slides = select(i.low_slide, i.high_slide, k > 1u);
        let still = select(pair.xy, pair.zw, (k & 1u) == 1u);
        let slide = select(slides.xy, slides.zw, (k & 1u) == 1u);
        let corner = vec2(f32(i.cells[k & 1u]), f32(i.cells[2u + (k >> 1u)]));
        // Leaves fall one after another.
        let bare = i.look.z > 0.02 && hash(floor(still*37.) + 0.5) < i.look.z*1.02;
        let layer = select(i.layers.x, i.layers.y, bare);
        let first = (corner + clamp(still, vec2(0.012), vec2(0.988)))*grid;
        let place = still + slide*nearness(first, layer, i.look.w + 1.5);
        if any(abs(place - 0.5) > vec2(0.5)) { continue; }
        let uv = (corner + clamp(place, vec2(0.012), vec2(0.988)))*grid;
        out.tones += share*textureSampleLevel(afar_pictures, material_filter, uv, layer, i.look.w);
        if whole { out.shape += share*(textureSampleLevel(afar_pictures, material_filter, uv, shape_of(layer), i.look.w) - vec4(0.5, 0.5, 0.5, 0.)); }
    }
    return out;
}

@fragment
fn fs_cut_afar(i: AfarOut) -> @builtin(sample_mask) u32 {
    let cover = seen(i, false).tones.a;
    // Up close the edge is sharp. Farther out a pixel holds many twigs and gaps.
    let hard = 1. + 1.6*(1. - smoothstep(0., 2., i.look.w));
    let leafy = clamp((cover - 0.42)*hard + 0.48, 0., 1.)*step(0.03, cover);
    // Bare twigs always let through what lies behind them.
    return some_samples(mix(leafy, 0.94*cover, i.look.z), i.clip.xy);
}

@fragment
fn fs_afar_caster(i: AfarOut) {
    if seen(i, false).tones.a < 0.38 { discard; }
}

@fragment
fn fs_afar(i: AfarOut) -> @location(0) vec4<f32> {
    look_around(i.clip);
    let own = seen(i, true);
    let much = 1./max(own.tones.a, 0.02);
    let tones = own.tones.rgb*much;
    let shape = own.shape*much;
    let level = clamp(shape.xy*2., vec2(-0.99), vec2(0.99));
    let flat_ = level*min(1., 0.98/max(length(level), 1e-3));
    let up = sqrt(max(1. - dot(flat_, flat_), 0.));
    let n = vec3(flat_.x*i.look.y + flat_.y*i.look.x, up, flat_.y*i.look.y - flat_.x*i.look.x);
    let world = i.world + i.toward*clamp(shape.z*2., -1., 1.);
    if all(i.leaf == vec3(0.8, 0., 0.8)) { return vec4(i.leaf, 1.); }
    // Leaves of a model shade each other and its trunk, which a card cannot. Little
    // sun gets to what sees little of the sky, so gaps in a crown are dark and firm.
    let gap = smoothstep(0.20, 0.62, shape.w);
    let wood = tones.b*TIMBER*mix(0.45, 1., i.look.z);
    let c = 2.*(tones.r*i.leaf + tones.g*i.petal*PETAL_LIGHT + wood)*mix(0.45, 1.08, gap);
    return vec4(air(foliage(c, n, world, clamp(shape.w, 0., 1.), tones.r), world), 1.);
}
