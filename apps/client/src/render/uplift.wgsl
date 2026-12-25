// Draws the town from straight above for `relief.wgsl`: the ground, the roads on it
// and what stands there. Higher places win.

// The light of each clip on a video wall. Matches `SHOWS` in `render/lamps.rs`.
const GLOWS = array<vec3<f32>, 8>(
    vec3(1.0, 0.35, 0.75), vec3(0.9, 0.55, 0.50), vec3(0.15, 0.55, 1.0), vec3(0.75, 0.25, 1.0),
    vec3(1.0, 0.42, 0.15), vec3(0.45, 0.75, 0.90), vec3(0.20, 0.50, 1.0), vec3(0.65, 0.65, 0.80));

struct Uplift {
    @location(0) height: u32,
    @location(1) front: u32,
    @location(2) roof: u32,
};

fn lifted(height: f32, front: vec4<f32>, roof: vec3<f32>) -> Uplift {
    let kept = vec4(sqrt(clamp(front.rgb, vec3(0.), vec3(1.))), front.a);
    return Uplift(bitcast<u32>(height), pack4x8unorm(kept),
                  pack4x8unorm(vec4(sqrt(clamp(roof, vec3(0.), vec3(1.))), 0.)));
}

fn from_above(world: vec3<f32>) -> vec4<f32> {
    let at = (world.xz - caster.middle)/caster.radius;
    return vec4(at.x, -at.y, clamp((world.y - g.focus.y)/2048. + 0.5, 0.001, 0.999), 1.);
}

struct LiftedModel {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) shade: vec4<f32>,
    @location(2) @interpolate(flat) tint: vec3<f32>,
    @location(3) @interpolate(flat) front: vec4<f32>,
    @location(4) @interpolate(flat) finish: vec4<u32>,
};

@vertex
fn vs_model_uplift(v: ModelIn) -> LiftedModel {
    let world = v.center + turned(v.position, angle(v.kind));
    var tint = vec3(1.);
    if v.finish.y >= 1u && v.finish.y <= 3u { tint = painted(v.color[v.finish.y - 1u]); }
    // The share of glass comes with the number of its clip. All of it is a screen.
    let share = floor(v.color.w/256.)/100.;
    var front = vec4(painted(v.color.x), share);
    if share > 1. { front = vec4(GLOWS[u32(v.color.w) % 8u], 1.); }
    // Sheets of cloth hang too thin to count.
    let clip = select(from_above(world), vec4(0., 0., -1., 1.), v.finish.y == CLOTH);
    return LiftedModel(clip, world, vec4(pow(v.shade.rgb, vec3(2.2)), v.shade.a), tint, front, v.finish);
}

@fragment
fn fs_model_uplift(i: LiftedModel) -> Uplift {
    // The mean of its material.
    let still = vec2(0.6, 0.);
    let base = sample_albedo(vec2(0.5), i.finish.x, still, still.yx);
    let mask = sample_surface(vec2(0.5), i.finish.x, still, still.yx).a;
    var roof = base.rgb*mix(vec3(1.), i.shade.rgb*i.tint*2., mask);
    if i.finish.y == 4u { roof = vec3(0.05, 0.07, 0.08); }
    return lifted(i.world.y, i.front, snowed(roof, 1., i.world.xz, 1.));
}

@vertex
fn vs_box_uplift(v: VertexIn) -> LiftedModel {
    let world = v.center + turned(solid_position(v).pos, angle(v.kind));
    let kind = v.kind & 0xffffu;
    var front = vec4(v.color.rgb, 0.);
    if kind == 5u { front.a = 0.30; }
    if kind == 6u { front.a = 0.45; }
    if kind == SCREEN {
        let show = u32(v.color.r + 0.5);
        front = vec4(GLOWS[show % 8u], 1.);
    }
    var clip = from_above(world);
    // Wires, posts and signs would grow to walls.
    if kind == SLOPING || min(v.half_size.x, v.half_size.z) < 0.6 { clip = vec4(0., 0., -1., 1.); }
    return LiftedModel(clip, world, vec4(front.rgb, 1.), vec3(1.), front, vec4(kind));
}

@fragment
fn fs_box_uplift(i: LiftedModel) -> Uplift {
    var roof = i.shade.rgb;
    if i.finish.x == SCREEN { roof = vec3(0.03); }
    return lifted(i.world.y, i.front, snowed(roof, 1., i.world.xz, 1.));
}

struct LiftedLand {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec2<f32>,
};

@vertex
fn vs_land_uplift(@builtin(vertex_index) i: u32) -> LiftedLand {
    let p = covering(i);
    return LiftedLand(vec4(p, 0., 1.), caster.middle + vec2(p.x, -p.y)*caster.radius);
}

// The ground, in the colours that it has from afar.
@fragment
fn fs_land_uplift(i: LiftedLand) -> Uplift {
    let q = i.at/16.;
    let cell = vec2<i32>(floor(q));
    let f = fract(q);
    let a = levels(cell);
    let b = levels(cell + vec2(1, 0));
    let c = levels(cell + vec2(0, 1));
    let d = levels(cell + vec2(1, 1));
    let level = mix(mix(a.xy, b.xy, f.x), mix(c.xy, d.xy, f.x), f.y);
    let town = town_at(i.at);
    let fact = fact_at(i.at);
    var tone = ripened(MEADOW_MEAN, 0.35 + 0.3*(noise(i.at*0.007) - 0.5) + 0.3*g.season.z);
    tone = mix(tone, vec3(0.040, 0.052, 0.020), smoothstep(0.40, 0.62, fact.woods));
    tone = mix(tone, vec3(0.092, 0.132, 0.050), smoothstep(0.34, 0.62, town.y));
    tone = mix(tone, tone_of(Finish(POURED, 0.6, 0.5, 0u), 0u), smoothstep(0.47, 0.53, town.x));
    tone = snowed(tone, 1., i.at, 1.);
    let dry = level.x - level.y;
    tone = mix(vec3(0.012, 0.050, 0.066), tone, smoothstep(-0.2, 0.3, dry));
    return lifted(max(level.x, level.y), vec4(tone, 0.), tone);
}

@vertex
fn vs_road_uplift(v: VertexIn) -> VertexOut {
    var out = laid_down(v);
    out.clip = from_above(out.world);
    return out;
}

@fragment
fn fs_road_uplift(i: VertexOut) -> Uplift {
    if missing(i.color) { discard; }
    let k = track(i.world.xz, u32(i.color.x + 0.5), u32(i.color.y + 0.5), i.kind == DECK);
    if k.edge > 0. { discard; }
    let c = snowed(select(tone_of(finish_of(k.laid), k.nation), vec3(0.082, 0.083, 0.086), k.tar < 0.), 1., i.world.xz, 0.6);
    return lifted(i.world.y, vec4(c, 0.), c);
}
