// Rain and snow. Every drop has a place of its own in a box before the eye. The
// box moves with the eye and the drops do not: one that leaves it on one side
// comes in on the other. No drop is stored or sent.

struct Drop {
    @builtin(position) clip: vec4<f32>,
    @location(0) at: vec2<f32>,
    @location(1) @interpolate(flat) colour: vec4<f32>,
    @location(2) @interpolate(flat) snow: u32,
};

// Snow is drawn with instances from this number on. Matches `render/fall.rs`.
const FLAKES: u32 = 1048576u;

fn thrown(n: u32) -> vec3<f32> {
    let k = vec3(n*1664525u + 1013904223u, n*22695477u + 1u, n*1103515245u + 12345u);
    let m = (k ^ (k >> vec3(15u)))*2246822519u;
    return vec3<f32>((m ^ (m >> vec3(13u))) & vec3(0xffffu))/65536.;
}

@vertex
fn vs_fall(@builtin(vertex_index) i: u32, @builtin(instance_index) n: u32) -> Drop {
    let snow = n >= FLAKES;
    let own = thrown(n);
    let corner = vec2(f32(i & 1u), f32(i >> 1u))*2. - 1.;
    // The box grows as the view does, in steps, or its drops would swim.
    let away = distance(g.eye.xyz, g.focus.xyz);
    let side = 16.*exp2(ceil(clamp(log2(max(away, 1.)/26.), 0., 4.)));
    let t = g.ground.w;
    let wind = vec2(0.83, 0.56)*0.09*g.season.x;
    var way = vec3(wind.x, -0.62, wind.y)*side*(0.85 + 0.3*own.x);
    if snow { way = vec3(wind.x*0.8, -0.075, wind.y*0.8)*side*(0.7 + 0.6*own.y); }
    var p = own*side + way*t;
    if snow {
        // Flakes sway on their way down.
        let turn = t*(0.7 + own.z) + own.x*40.;
        p += vec3(sin(turn), 0.4*sin(turn*1.7), cos(turn*0.8))*side*0.012;
    }
    let ahead = normalize(g.forward.xyz);
    let middle = g.eye.xyz + ahead*side*0.5;
    let at = middle + (fract((p - middle)/side + 0.5) - 0.5)*side;
    let to = at - g.eye.xyz;
    let far = length(to);
    let pixel = far*g.sky.w;
    var along: vec3<f32>;
    var across: vec3<f32>;
    var shown: f32;
    if snow {
        let size = max(side*0.0009*(0.6 + 1.1*own.z*own.z), 0.75*pixel);
        along = normalize(g.up.xyz)*size;
        across = normalize(g.right.xyz)*size;
        shown = 0.85;
    } else {
        along = way*0.021;
        across = normalize(cross(way, to))*max(side*0.00016, 0.5*pixel);
        shown = 0.24;
    }
    // Close to the eye a drop would be a bar across the picture.
    // From high above, it falls below the eye rather than before it.
    shown *= 1. - 0.65*smoothstep(500., 2500., away);
    shown *= smoothstep(0.06, 0.18, far/side)*(1. - smoothstep(0.62, 0.98, far/side));
    // Lamps light what falls past them.
    let lamps = lamp_at(at.xz);
    let ground = lamps.a*100./max(lamps.r + lamps.g + lamps.b, 1e-4) + g.focus.y;
    let near = lamps.rgb*g.lamps.x*(1. - smoothstep(4., 9., at.y - ground));
    let c = g.sky.rgb*select(1.15, 1.35, snow) + g.ground.rgb*0.3 + g.tone.rgb*g.sun.w*0.10 + near*1.6;
    return Drop(g.view_proj*vec4(at + across*corner.x + along*corner.y, 1.), corner, vec4(c, shown), u32(snow));
}

@fragment
fn fs_fall(i: Drop) -> @location(0) vec4<f32> {
    // Round flakes, and streaks that are faint at both ends.
    let r = select(abs(i.at.x)*0.5 + i.at.y*i.at.y*0.5, dot(i.at, i.at), i.snow == 1u);
    return vec4(i.colour.rgb, i.colour.a*smoothstep(1., 0.25, r));
}
