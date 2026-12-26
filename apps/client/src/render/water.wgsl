// The sea, lakes and rivers: how the surface moves and what it looks like.
// `waves.wgsl` raises the waves. Whatever is smaller than a pixel turns into roughness.

struct Water {
    p: vec3<f32>,
    still: f32,      // metres to the bottom without the swell
    level: f32,      // metres above the sea
    way: vec2<f32>,  // toward the shore at sea, and the current in a river: `WAYS`
};

// Where the wind blows to over water. Trees and cloth have `WIND`.
const SEA_WIND: vec2<f32> = vec2(0.83, 0.56);
// Metres to the bottom of the open sea outside the map.
const OFFSHORE: f32 = 60.;
// Metres of beach for each metre that the sea gets deeper. Matches the map.
const SHOALS: f32 = 16./0.7;

// Alpha of water. Waves run on while the view stands still, and the memory between
// frames would wash them out: `moving` in `steady.wgsl` keeps less of it.
const AFLOAT: f32 = 1.17;

fn wave_clock() -> f32 { return g.ground.w; }

fn map_edge(p: vec2<f32>) -> f32 {
    return min(min(p.x, p.y), min(16000. - p.x, 16000. - p.y));
}

// The bottom deepens on the way to the edge of the map, so that none shows.
fn sounding(p: vec2<f32>, depth: f32) -> f32 {
    return mix(depth, OFFSHORE, 1. - smoothstep(0., 250., map_edge(p)));
}

// Metres that long waves lift the sea. The waterline runs up and down the beach
// with them. The sea outside the map is flat, so they end before it.
fn swell(p: vec2<f32>, level: f32) -> f32 {
    let open = (1. - smoothstep(0.02, 0.25, level))*smoothstep(0., 300., map_edge(p));
    if open <= 0. { return 0.; }
    let t = wave_clock();
    let a = sin(dot(p, vec2(0.0372, 0.0251)) - t*0.66);
    let b = sin(dot(p, vec2(-0.0214, 0.0561)) - t*0.77 + 1.9);
    let c = sin(dot(p, vec2(0.0093, -0.0147)) - t*0.41 + 4.1);
    return open*(0.13*a + 0.09*b + 0.10*c);
}

// What `waves.wgsl` works out for each frame: a layer for each range of lengths, on
// squares that repeat. A texel holds how the water leans along x and z, the mean
// square of that, and how far crests crowd together. After them comes a layer with
// two nets of foam and the light that waves gather on the bottom.
@group(2) @binding(11) var waves: texture_2d_array<f32>;
const SPANS = array<f32, 3>(410., 61., 9.);
const TURNS = array<f32, 3>(0.0, 0.63, -0.47);
const PATTERNS: u32 = 3u;

struct Chop {
    slope: vec2<f32>,
    crowd: f32,  // up to 0.2 on most crests, and beyond 0.4 where they break
    lost: f32,   // the mean square of how all waves lean that no pixel can show
};

// One layer, `more` turned and `wider` than it was made.
fn waves_of(p: vec2<f32>, layer: u32, more: f32, wider: f32) -> vec4<f32> {
    let by = TURNS[layer] + more;
    let c = cos(by);
    let s = sin(by);
    let turn = mat2x2<f32>(c, s, -s, c)*(1./(SPANS[layer]*wider));
    let v = textureSampleGrad(waves, material_filter, turn*p, layer, turn*step_x.xz, turn*step_y.xz);
    return vec4(c*v.x + s*v.y, c*v.y - s*v.x, v.z, v.w);
}

fn heaped(sum: Chop, v: vec4<f32>, much: f32) -> Chop {
    return Chop(sum.slope + v.xy*much, sum.crowd + v.w*much,
        sum.lost + max(v.z - dot(v.xy, v.xy), 0.)*much*much);
}

// The waves at a place, by how steep the long, the middling and the short ones are.
fn chop(p: vec2<f32>, steep: vec3<f32>) -> Chop {
    var out = Chop(vec2(0.), 0., 0.);
    if steep.x > 0. {
        // Twice, aslant and at another width, so that no square shows from high up.
        out = heaped(out, waves_of(p, 0u, 0., 1.), 0.80*steep.x);
        out = heaped(out, waves_of(p + 77., 0u, 0.55, 1.53), 0.60*steep.x);
    }
    out = heaped(out, waves_of(p, 1u, 0., 1.), steep.y);
    out = heaped(out, waves_of(p, 2u, 0., 1.), steep.z);
    // Crests are narrow and steep, and troughs broad and flat.
    out.slope *= 1./clamp(1. - 0.9*out.crowd, 0.55, 1.8);
    return out;
}

fn pattern(p: vec2<f32>, span: f32) -> vec4<f32> {
    return textureSampleGrad(waves, material_filter, p/span, PATTERNS, step_x.xz/span, step_y.xz/span);
}

// Streaks that lie along a current, around one half: the filter of the card draws
// the pattern out, as it does on a street that is seen at a slant.
fn streaks(p: vec2<f32>, way: vec2<f32>, span: f32, scale: f32) -> f32 {
    let fine = max(scale, span/220.)/span;
    return textureSampleGrad(waves, material_filter, p/span, PATTERNS, way*fine*8., vec2(-way.y, way.x)*fine).x;
}

// Threads of light on a shallow bottom, around zero.
fn caustics(p: vec2<f32>) -> f32 {
    let t = wave_clock();
    let a = pattern(p + vec2(0.31, 0.17)*t, 8.3).z;
    let b = pattern(vec2(p.y, -p.x) + vec2(-0.22, 0.29)*t, 6.1).z;
    return min(a, b)*1.35 - 0.85;
}

// A net of foam. `thick` from zero, none, to one, closed.
fn lace(p: vec2<f32>, thick: f32, scale: f32) -> f32 {
    if thick <= 0. { return 0.; }
    let t = wave_clock();
    let coarse = pattern(p + 0.35*sin(t*0.31 + p.yx*0.21), 13.).x;
    let fine = pattern(vec2(p.y, -p.x) + 0.12*sin(t*0.53 + p*0.9), 3.7).y;
    let net = mix(coarse, fine, 0.45);
    // A film between thicker threads.
    let sharp = 0.45*smoothstep(1. - thick, 1.10 - thick, net + 0.08)
        + 0.55*smoothstep(1.10 - thick, 1.42 - thick, net + 0.08);
    // From afar only its share is left.
    return mix(sharp, thick*thick, smoothstep(0.25, 1.5, scale))*min(thick*4., 1.);
}

// Counts the lines of surf that have come by, `off` metres from the shore.
fn breaking(p: vec2<f32>, off: f32) -> f32 {
    return off/29. + wave_clock()*0.150 + 1.9*noise(p*0.0105) + 0.35*noise(p*0.047);
}

// Water that each breaker throws up the beach: x how much covers a point that
// lies `above` metres over the sea, y the foam on its rim.
fn swash(p: vec2<f32>, above: f32, way: vec2<f32>, scale: f32) -> vec2<f32> {
    let speed = length(way);
    let open = smoothstep(0.1, 0.6, speed)*(1. - smoothstep(1.1, 1.4, speed))*(1. - smoothstep(1.5, 4., scale));
    if above > 0.95 || open <= 0. { return vec2(0.); }
    let phase = breaking(p, 0.);
    let into = fract(phase);
    let reach = smoothstep(0., 0.20, into)*(1. - smoothstep(0.26, 0.95, into));
    let own = noise(p*0.31);
    // Each breaker reaches elsewhere. Between two of them, where one line of surf
    // gives way to the next, only what they have in common may be left.
    let uneven = 0.6*noise(p*0.085 + 5.*floor(phase)) + 0.4*own;
    let top = swell(p, 0.) + 0.03 + 0.10*own + reach*0.42*uneven;
    let film = 1. - smoothstep(top - 0.012 - 0.03*scale, top + 0.004, above);
    let rim = film*smoothstep(0.02 + 0.13*reach, 0., top - above);
    let net = lace(p, 0.5*reach, scale)*film;
    // It runs out to nothing at the rim, where sand shows through.
    let thick = film*(0.22 + 0.78*smoothstep(0., 0.30, top - above + 0.10*(own - 0.5)));
    return vec2(thick, max(rim*(0.55 + 0.45*noise(p*1.7)), 0.7*net))*open;
}

struct Wash {
    foam: f32,
    slope: vec2<f32>,
    crest: f32,
};

// What ships leave on the water: foam along the hull, the churned lane astern
// and the two arms of waves that spread from the bow.
fn wash(p: vec2<f32>, scale: f32) -> Wash {
    var out = Wash(0., vec2(0.), 0.);
    for (var k = 0u; k < WAKES; k++) {
        let w = g.wakes[k];
        if w.half.x <= 0. { break; }
        let d = p - w.at;
        let ahead = dot(d, w.way);
        let back = w.half.x - ahead;
        if back < -8. || back > 420. { continue; }
        // The lane bends as the way of the ship did.
        let right = vec2(-w.way.y, w.way.x);
        let behind = max(back - 2.*w.half.x, 0.);
        let side = dot(d, right) - 0.5*w.bend*behind*behind;
        let off = abs(side);
        let fast = clamp(w.speed/9.5, 0., 1.);
        let long = 14.*w.speed;
        let arm = w.half.y*0.55 + max(back, 0.)*0.30;
        if off > arm + 14. + w.half.y { continue; }
        let ragged = 1.6*(noise(p*0.31) - 0.5) + 0.8*(noise(p*0.9) - 0.5);

        let hull = w.half.y*smoothstep(-0.1, 0.5, back/w.half.x);
        let along = smoothstep(-5., 3., back)*(1. - smoothstep(w.half.x*2. - 2., w.half.x*2. + 4., back));
        let rim = along*fast*exp(-max(off - hull + 0.5*ragged, 0.)/(0.4 + 0.8*fast));
        let astern = back - 2.*w.half.x + 2.;
        var lane = 0.;
        if astern > 0. {
            let wide = w.half.y*0.72 + astern*0.035;
            lane = (1. - smoothstep(wide*0.45, wide*1.1, off + ragged*(0.5 + 0.012*astern)))
                *smoothstep(0., 3., astern)*exp(-astern/long)*sqrt(fast);
        }
        let old = exp(-max(back, 0.)/(1.3*long + 1.));
        let front = smoothstep(-3., 5., back)*fast*old;
        let crest = hump(off, arm + ragged, 0.9 + 0.022*back)*front;
        out.foam = max(out.foam, max(0.35*rim*rim, lace(p, clamp(0.92*max(lane, rim), 0., 1.), scale)));
        out.foam = max(out.foam, lace(p, clamp(0.72*crest*fast, 0., 1.), scale));

        // Each arm is a row of short waves, and between them long ones follow.
        let outward = normalize(right*sign(side + 1e-4)*0.95 + w.way*0.3);
        let row = (off - arm)/(1.6 + 0.02*back);
        let near = 1. - smoothstep(1., 5., scale);
        out.slope -= outward*front*near*0.24*row*exp(-row*row*0.6);
        let inside = 1. - smoothstep(arm*0.8, arm + 2., off);
        let follow = 9.81/max(w.speed*w.speed, 4.);
        out.slope += w.way*cos(back*follow)*inside*front*0.05;
        out.crest += 0.5*crest + 0.6*lane;
    }
    return out;
}

// Clouds as water shows them. Every ripple looks at another place in the sky, so
// their rims, which `clouds` draws, would break into flakes with sharp edges.
fn clouds_afloat(dir: vec3<f32>) -> vec4<f32> {
    let p = dir.xz/(dir.y + 0.16)*1.25 + vec2(g.ground.w*0.0035, 3.);
    let d = noise(p)*0.54 + noise(p*2.13 + 7.1)*0.29 + 0.085;
    let sheet = g.tone.w;
    let least = mix(0.713 - 0.6*g.puffs.w, 0.02, sheet);
    let cover = smoothstep(least - 0.16, least + 0.34, d)*smoothstep(0.015, 0.16, dir.y);
    return vec4(mix(g.shade.rgb, g.puffs.rgb, mix(0.62, 0.40, sheet))*0.95, cover*mix(0.62, 0.92, sheet));
}

fn sea(w: Water, vis: f32) -> vec3<f32> {
    let p = w.p.xz;
    let t = wave_clock();
    let scale = scale_at(w.p);
    let view = eye_direction(w.p);
    let speed = length(w.way);
    let inland = max(smoothstep(0.08, 0.5, w.level), smoothstep(1.15, 1.9, speed));
    let still = max(sounding(p, w.still), 0.);
    let depth = max(still + w.p.y - w.level, 0.);
    let up = vec3(0.,1.,0.);

    // Gusts roughen the water in patches that wander with the wind.
    let gust = smoothstep(0.28, 0.76, 0.62*noise(p*0.0031 - SEA_WIND*t*0.030)
        + 0.38*noise(p*0.0112 - SEA_WIND*t*0.075));
    let windy = mix(1., g.season.x, 0.7);
    var slope = vec2(0.);
    var crowd = 0.;
    var lost = 0.;
    var foam = 0.;
    if inland < 1. {
        // Waves lie down where it is shallow, but for those that break.
        let steep = windy*(1. - inland)*vec3(
            mix(0.25, 1., smoothstep(0.5, 9., still)),
            mix(0.45, 1., smoothstep(0.2, 4., still))*mix(0.70, 1.15, gust),
            mix(0.70, 1., smoothstep(0., 2., still))*mix(0.55, 1.20, gust));
        let own = chop(p, steep);
        slope = own.slope;
        crowd = own.crowd;
        lost = own.lost;
        // White horses, where crests crowd so much that they fall over. The wave runs
        // on, and what it has left behind closes up again.
        let open = smoothstep(3., 9., still)*(1. - smoothstep(1.2, 4., scale))*(1. - inland);
        if open > 0. {
            var fell = own.crowd;
            for (var k = 1; k < 4; k++) {
                let ahead = p + SEA_WIND*f32(k)*1.9;
                fell = max(fell, 0.80*steep.x*waves_of(ahead, 0u, 0., 1.).w + 0.60*steep.x*waves_of(ahead + 77., 0u, 0.55, 1.53).w
                    + steep.y*waves_of(ahead, 1u, 0., 1.).w - 0.035*f32(k));
            }
            foam = open*0.85*lace(p, 0.85*smoothstep(0.36, 0.62, fell), scale);
        }

        // Breakers: lines of surf that come in and fall apart on the way.
        let off = still*SHOALS;
        if off < 130. && scale < 9. && speed > 0.05 {
            let far = 1. - smoothstep(3., 9., scale);
            let phase = breaking(p, off);
            let id = floor(phase);
            let behind = fract(phase);
            // Only some of a crest breaks at a time.
            let whole = smoothstep(0.30, 0.55, noise(p*0.0145 + id*7.31) + 0.16*(noise(p*0.11 + id*3.7) - 0.5));
            let rise = smoothstep(120., 62., off)*smoothstep(1., 12., off)*min(speed, 1.)*(1. - inland);
            let broken = whole*smoothstep(74., 40., off)*smoothstep(-3., 9., off)*min(speed, 1.)*(1. - inland);
            // The face of the wave, toward the shore, is steep.
            let face = hump(behind, 0.12, 0.11) - 0.6*hump(behind, 0.40, 0.18);
            slope += w.way*face*0.17*rise*far;
            crowd += 0.26*rise*far*hump(behind, 0.10, 0.11);
            // Thick where it falls, then a net that opens on the way out.
            let front = smoothstep(0., 0.03 + 0.02*scale, behind + 0.03*(noise(p*0.55) - 0.5));
            let bore = exp(-behind*mix(9., 15., smoothstep(20., 70., off)));
            let trail = exp(-behind*mix(1.9, 3.6, smoothstep(20., 70., off)));
            let surf = broken*front*max(1.35*bore, 0.66*trail);
            foam = max(foam, far*lace(p, clamp(surf, 0., 1.), scale));
        }
        // The edge that runs up the sand, and the net that it leaves behind.
        let thin = (1. - smoothstep(2.5, 7., scale))*(1. - inland);
        let edge = 1. - smoothstep(0.02, 0.13 + 0.05*scale, depth + 0.09*(noise(p*0.6) - 0.5));
        let left = (1. - smoothstep(0.05, 0.60, depth))*lace(p, 0.46, scale);
        foam = max(foam, thin*max(0.45*edge, 0.66*left));

        let ships = wash(p, scale);
        slope += ships.slope;
        crowd += 0.35*ships.crest;
        foam = max(foam, ships.foam);
    }
    if inland > 0. {
        // A pattern that moves with the current would be torn apart by its
        // bends. Two of them take turns, each starting over while unseen.
        let along = w.way/max(speed, 1e-3);
        let across = vec2(-along.y, along.x);
        let runs = smoothstep(0.2, 2.5, speed);
        let fast = smoothstep(5.0, 8.2, speed);
        // Breaths of wind cross a lake as dark patches.
        let paws = smoothstep(0.34, 0.72, 0.6*noise(p*0.017 - SEA_WIND*t*0.11) + 0.4*noise(p*0.051 - SEA_WIND*t*0.23));
        let steep = inland*windy*vec3(0., 0.16 + 0.12*paws + 0.30*fast, 0.26 + 0.34*paws + 0.35*fast);
        for (var j = 0; j < 2; j++) {
            let turn = fract(t/3.6 + f32(j)*0.5);
            let q = p - w.way*(turn - 0.5)*3.6 + f32(j)*vec2(37.3, 11.9);
            let weight = 1. - abs(2.*turn - 1.);
            let own = chop(q, steep);
            slope += own.slope*weight;
            crowd += own.crowd*weight;
            lost += own.lost*weight;
            if runs > 0. {
                // Smooth tongues and rough lines side by side.
                let broad = streaks(q, along, 90., scale) - 0.5;
                let line = streaks(q, along, 21., scale) - 0.5;
                let much = weight*inland*runs;
                slope += across*(0.10*broad + 0.16*line)*much;
                crowd += (0.30*broad + 0.14*line)*much;
                lost += 0.010*max(broad + line, 0.)*much;
                // It turns white where it falls.
                foam += weight*inland*fast*lace(q, clamp(0.42 + 1.5*broad + 1.1*line, 0., 0.9), scale);
            }
        }
        let edge = 1. - smoothstep(0.02, 0.10 + 0.05*scale, depth + 0.10*(noise(p*0.9 - w.way*t*0.2) - 0.5));
        foam = max(foam, 0.16*edge*inland*(1. - smoothstep(1., 3., scale)));
        slope += rings(p, scale)*inland;
    }
    let n = normalize(vec3(-slope.x, 1., -slope.y));
    let lit = ambient(up) + sunshine(up, vis);

    // The bottom: sand with darker beds of weed, seen through the water.
    let bent = p - slope*depth*0.9;
    let beds = smoothstep(0.46, 0.70, 0.62*noise(bent*0.021) + 0.26*noise(bent*0.083) + 0.12*noise(bent*0.41))
        *smoothstep(0.9, 2.6, still)*(1. - inland);
    var bed = mix(vec3(0.40,0.335,0.225), vec3(0.42,0.36,0.24), noise(bent*0.06));
    bed *= 0.90 + 0.20*noise(bent*0.9)*(1. - smoothstep(0.5, 2., scale));
    bed = mix(bed, vec3(0.095,0.120,0.060), 0.72*beds)*mix(0.72, 1., smoothstep(0., 0.6, depth));
    bed = mix(bed, vec3(0.20,0.185,0.125), 0.65*inland);
    let clear = (1. - smoothstep(0.35, 1.4, scale))*smoothstep(0.05, 0.7, depth);
    if clear > 0. && depth < 7. {
        bed *= max(1. + 0.75*caustics(bent)*clear*vis*exp(-depth*0.30)*(1. - 0.6*inland), 0.4);
    }
    // Light goes down and comes back up, along the way that the eye looks.
    let down = refract(-view, up, 0.75);
    let way = depth*(0.62 + 0.62/max(-down.y, 0.5));
    let dim = exp(-way*mix(vec3(0.60,0.120,0.088), vec3(0.80,0.34,0.40), inland));
    let broad = noise(p*0.0016 + 0.3*noise(p*0.006));
    var body = mix(vec3(0.004,0.036,0.068), vec3(0.006,0.052,0.084), broad);
    body = mix(body, vec3(0.020,0.066,0.056), inland);
    // Light shines through the tops of the waves, most of all toward the sun.
    let through = pow(max(dot(normalize(view.xz + vec2(1e-4)), -normalize(g.sun.xz + vec2(1e-4, 0.))), 0.), 2.)*vis;
    let glow = clamp(crowd, -0.12, 0.5)*(0.55 + 1.1*through)*mix(vec3(0.020,0.150,0.145), vec3(0.030,0.080,0.062), inland);
    body = max(body + glow, body*0.45);
    // The side of a wave toward the sun is brighter than the other.
    let side = clamp(1. + 1.3*dot(n.xz, normalize(g.sun.xz + vec2(1e-4, 0.))), 0.5, 1.6);
    var c = (bed*dim + body*(1. - dim)*side)*lit;

    // What it mirrors. Waves that no pixel can show blur it, and so do drops. Seen
    // at a slant they turn toward the eye, so rough water never is a clear mirror
    // (Bruneton 2010).
    let spread = lost + 0.0005 + 0.010*g.fall.z;
    let sigma = sqrt(spread);
    let facing = max(dot(n, view), 0.02);
    let shine = 0.02 + 0.98*pow(1. - facing, 5.*exp(-2.69*sigma))/(1. + 22.7*pow(sigma, 1.5));
    var ray = reflect(-view, n);
    // Never along the water, where the next wave would stand in the way.
    ray = normalize(vec3(ray.x, sqrt(ray.y*ray.y + 0.006 + 1.6*spread), ray.z));
    let puffs = clouds_afloat(ray);
    var heaven = mix(clear_sky(ray), puffs.rgb, puffs.w);
    let known = bounced_share();
    if BOUNCES && known > 0. && scale < 0.9 && shine > 0.03 {
        // Houses, bridges and trees on the bank. Ripples too small for `waves` spread
        // what one point mirrors, mostly up and down, so rims are never sharp.
        var bank = town_mirror(w.p, up, ray, heaven, scale);
        if shine > 0.05 {
            let wide = 0.9*sqrt(spread + 0.0022);
            for (var k = -1.; k < 2.; k += 2.) {
                let other = normalize(ray + wide*vec3(0.5*k*ray.z, k*(0.5 + ray.y), -0.5*k*ray.x));
                let aside = normalize(vec3(other.x, sqrt(other.y*other.y + 0.006), other.z));
                bank += town_mirror(w.p, up, aside, heaven, scale);
            }
            bank /= 3.;
        }
        heaven = mix(heaven, bank, known*(1. - smoothstep(0.5, 0.9, scale)));
    }
    c = mix(c, heaven, shine);
    c += lamp_streaks(p, ray, scale)*(0.10 + 0.6*shine);
    // The sun in it: sparks on single waves up close, and a broad path of light from afar.
    let path = glint(n, view, pow(spread + 0.0012, 0.25), 0.02);
    c += g.tone.rgb*g.sun.w*vis*min(path, 9.)*0.75;

    return mix(c, vec3(0.84,0.88,0.88)*lit, clamp(foam, 0., 0.94));
}

// The sky, and the sea that goes on outside the map.
struct SkyOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

// Drawn at infinite depth.
@vertex
fn vs_sky(@builtin(vertex_index) i: u32) -> SkyOut {
    let p = covering(i);
    return SkyOut(vec4(p, 0., 1.), p);
}

@fragment
fn fs_sky(i: SkyOut) -> @location(0) vec4<f32> {
    let dir = normalize(g.forward.xyz + g.right.xyz*(i.ndc.x - g.right.w) + g.up.xyz*i.ndc.y);
    var c = sky(dir);
    let p = g.eye.xyz - dir*(g.eye.y/min(dir.y, -1e-4));
    step_x = dpdx(p);
    step_y = dpdy(p);
    if dir.y < 0. && g.eye.y > 0. {
        return vec4(air(sea(Water(p, OFFSHORE, 0., vec2(0.)), under_clouds(p)), p), AFLOAT);
    }
    return vec4(c, 1.);
}
