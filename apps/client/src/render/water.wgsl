// The sea, lakes and rivers: how the surface moves and what it looks like.
// Waves are sums of travelling crests, each at the speed that its length has on
// deep water. Whatever is smaller than a pixel turns into roughness.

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

struct Chop {
    slope: vec2<f32>,
    crest: f32,  // about zero in a trough, one where middling waves meet
    top: f32,    // one on the crests of waves some 15 m long
    lost: f32,   // how rough the waves are that no pixel can show
};

// Wind waves from `first`, where wave 0 is 280 m long and each later one is
// shorter by the same factor.
const SHORTER: f32 = 1.62;
const WAVES: i32 = 13;
fn chop(p: vec2<f32>, scale: f32, first: i32, steep: f32) -> Chop {
    var out = Chop(vec2(0.), 0., 0., 0.);
    if steep < 1e-4 { return out; }
    let t = wave_clock();
    // Bend the crests, or they would run across the sea as straight lines.
    var at = p + 46.*(vec2(noise(p*0.0083), noise(p*0.0083 + 57.)) - 0.5)
        + 6.*(vec2(noise(p*0.057), noise(p*0.057 + 31.)) - 0.5);
    var k = 0.02244*pow(SHORTER, f32(first));
    for (var i = first; i < WAVES; i++) {
        let long = 6.2832/k;
        let seen = 1. - smoothstep(0.10, 0.34, scale/long);
        // The longest are low, or they would show as stripes from high up.
        let tall = steep*mix(0.22, 1., clamp(f32(i)/4., 0., 1.));
        out.lost += (1. - seen)*tall*tall*0.32;
        if seen > 0. {
            let turn = 1.25*(2.*fract(f32(i)*0.618 + 0.31) - 1.);
            let s = sin(turn);
            let c = cos(turn);
            let d = vec2(SEA_WIND.x*c - SEA_WIND.y*s, SEA_WIND.x*s + SEA_WIND.y*c);
            let phase = dot(at, d)*k - t*sqrt(9.81*k) + f32(i)*2.4;
            // Narrow crests between broad troughs.
            let peak = exp(1.35*(sin(phase) - 1.));
            // No crest goes on for ever.
            let group = 0.62 + 0.38*sin(dot(at, vec2(-d.y, d.x))*k*0.41 + phase*0.17 + f32(i)*1.7);
            let own = 1.35*cos(phase)*peak*tall*seen*group*1.25;
            out.slope += d*own;
            out.crest += peak*group*seen*select(0., 0.42, i >= first + 2 && i < first + 5);
            if i == 6 { out.top = peak*group*seen; }
            // Short waves crowd onto the crests of longer ones.
            at -= d*own*0.9/k;
        }
        k *= SHORTER;
    }
    return out;
}

// Streaks that lie along a current: noise smeared in its direction. The samples
// lie closer than the noise is coarse, or a slanting streak would get teeth.
fn streaks(p: vec2<f32>, way: vec2<f32>, fine: f32) -> f32 {
    let step_ = way*(0.72/fine);
    var sum = 0.;
    for (var i = 0; i < 6; i++) { sum += noise((p + (f32(i) - 2.5)*step_)*fine); }
    return sum/6.;
}

// Threads of light on a shallow bottom, where two drifting patterns meet.
fn caustics(p: vec2<f32>) -> f32 {
    let t = wave_clock();
    let q = p + 1.1*vec2(noise(p*0.47 + t*0.16), noise(p*0.47 + 9. - t*0.18));
    let a = noise(q*0.74 + vec2(t*0.29, 0.));
    let b = noise(q*0.83 + vec2(11., -t*0.33));
    let c = noise(q*1.31 + vec2(-t*0.24, 5. + t*0.21));
    let thread = max(1. - abs(a - b)*4.2, 0.);
    let other = max(1. - abs(b - c)*4.2, 0.);
    return thread*thread*0.75 + other*other*0.45;
}

// A net of foam. `thick` from zero, none, to one, closed.
fn lace(p: vec2<f32>, thick: f32, scale: f32) -> f32 {
    let t = wave_clock();
    let fine = 1. - smoothstep(0.35, 1.3, scale);
    let broad = noise(p*0.23 + t*0.05);
    let holes = mix(0.5, 1. - abs(2.*noise(p*0.85 + 1.7*broad - t*0.06) - 1.), fine);
    let grain = mix(0.5, noise(p*2.9 + t*0.09), fine);
    let net = 0.42*holes + 0.34*broad + 0.24*grain;
    return smoothstep(1. - thick, 1.22 - thick, net + 0.10)*min(thick*3., 1.);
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
    let gust = smoothstep(0.30, 0.74, 0.62*noise(p*0.0031 - SEA_WIND*t*0.030)
        + 0.38*noise(p*0.0112 - SEA_WIND*t*0.075));
    var slope = vec2(0.);
    var crest = 0.;
    var lost = 0.;
    var foam = 0.;
    if inland < 1. {
        // Waves lie down where it is shallow, but for those that break.
        // From high above they would make a pattern of their own.
        let steep = mix(0.050, 0.108, gust)*mix(1., g.season.x, 0.45)*mix(0.45, 1., smoothstep(0.3, 5., still))
            *(1. - smoothstep(4., 13., scale));
        let own = chop(p, scale, select(0, 2, scale < 1.2), steep);
        slope = own.slope*(1. - inland);
        crest = own.crest*(1. - inland);
        lost = own.lost*(1. - inland);
        // White horses on the open sea.
        let white = smoothstep(0.66, 0.97, own.top)*smoothstep(0.45, 0.95, gust)*smoothstep(4., 12., still)
            *smoothstep(0.64, 0.82, noise(p*0.053 - SEA_WIND*t*0.27));
        foam = 0.55*white*lace(p, 0.52, scale)*(1. - smoothstep(0.7, 1.9, scale));

        // Breakers: lines of surf that come in and fall apart on the way.
        let off = still*SHOALS;
        if off < 130. && scale < 9. && speed > 0.05 && inland < 1. {
            let far = 1. - smoothstep(3., 9., scale);
            let phase = breaking(p, off);
            let id = floor(phase);
            let behind = fract(phase);
            // Only some of a crest breaks at a time.
            let whole = smoothstep(0.34, 0.60, noise(p*0.0145 + id*7.31));
            let rise = smoothstep(120., 62., off)*smoothstep(1., 12., off)*min(speed, 1.)*(1. - inland);
            let broken = whole*smoothstep(74., 44., off)*smoothstep(-3., 9., off)*min(speed, 1.)*(1. - inland);
            // The face of the wave, toward the shore, is steep.
            let face = hump(behind, 0.12, 0.11) - 0.6*hump(behind, 0.40, 0.18);
            slope += w.way*face*0.17*rise*far*(1. - inland);
            crest += 0.75*rise*far*hump(behind, 0.10, 0.11);
            let front = smoothstep(0., 0.035 + 0.02*scale, behind);
            let trail = exp(-behind*mix(3.4, 6.5, smoothstep(20., 70., off)));
            let surf = broken*front*trail;
            foam = max(foam, far*lace(p, clamp(1.05*surf, 0., 1.), scale));
        }
        // The edge that runs up the sand, and the net that it leaves behind.
        let thin = (1. - smoothstep(2.5, 7., scale))*(1. - inland);
        let edge = 1. - smoothstep(0.02, 0.13 + 0.05*scale, depth + 0.09*(noise(p*0.6) - 0.5));
        let left = (1. - smoothstep(0.05, 0.50, depth))*lace(p, 0.44, scale);
        foam = max(foam, thin*max(0.50*edge, 0.62*left));
    }
    if inland > 0. {
        // A pattern that moves with the current would be torn apart by its
        // bends. Two of them take turns, each starting over while unseen.
        let along = w.way/max(speed, 1e-3);
        let near = 1. - smoothstep(0.35, 1.1, scale);
        // Breaths of wind cross a lake as dark patches.
        let paws = smoothstep(0.34, 0.72, 0.6*noise(p*0.017 - SEA_WIND*t*0.11) + 0.4*noise(p*0.051 - SEA_WIND*t*0.23));
        crest += inland*(0.30 - 0.34*paws)*(1. - smoothstep(2., 8., scale));
        for (var j = 0; j < 2; j++) {
            let turn = fract(t/3.6 + f32(j)*0.5);
            let q = p - w.way*(turn - 0.5)*3.6 + f32(j)*vec2(37.3, 11.9);
            let weight = (1. - abs(2.*turn - 1.))*inland;
            let own = chop(q, scale, 5, 0.040 + 0.045*paws);
            slope += own.slope*weight;
            lost += own.lost*weight;
            crest += 0.4*own.crest*weight;
            if speed > 0.2 {
                let coarse = streaks(q, along, 0.16);
                let line = mix(coarse, streaks(q, along, 0.62), 0.55*near);
                // Smooth tongues and rough lines side by side.
                let thread = smoothstep(0.34, 0.66, line);
                slope += vec2(-along.y, along.x)*(thread - 0.5)*0.16*weight;
                crest += 0.85*(thread - 0.35)*weight;
                // Lines of foam drift along, and close up where it falls.
                let fast = smoothstep(5.2, 8.2, speed);
                let drift = smoothstep(0.60 - 0.18*fast, 0.76, line)*mix(0.26, 0.95, fast);
                foam += weight*drift*mix(0.55 + 0.45*own.crest, 1., 1. - near);
            }
        }
        let edge = 1. - smoothstep(0.02, 0.10 + 0.05*scale, depth + 0.10*(noise(p*0.9 - w.way*t*0.2) - 0.5));
        foam = max(foam, 0.20*edge*inland*(1. - smoothstep(1., 3., scale)));
    }

    if inland < 1. {
        let ships = wash(p, scale);
        slope += ships.slope;
        crest += ships.crest;
        foam = max(foam, ships.foam);
    }
    if inland > 0. { slope += rings(p, scale)*inland; }
    let n = normalize(vec3(-slope.x, 1., -slope.y));
    let lit = ambient(up) + sunshine(up, vis);
    // The bottom: sand with darker beds of weed, seen through the water.
    let bent = p - slope*depth*1.4;
    let beds = smoothstep(0.50, 0.66, 0.7*noise(bent*0.021) + 0.3*noise(bent*0.083))
        *smoothstep(0.9, 2.6, still)*(1. - inland);
    var bed = mix(vec3(0.40,0.335,0.225), vec3(0.42,0.36,0.24), noise(bent*0.06));
    bed = mix(bed, vec3(0.095,0.120,0.060), 0.72*beds)*mix(0.72, 1., smoothstep(0., 0.6, depth));
    bed = mix(bed, vec3(0.20,0.185,0.125), 0.65*inland);
    let clear = (1. - smoothstep(0.35, 1.1, scale))*smoothstep(0.05, 0.5, depth);
    if clear > 0. && depth < 6. {
        bed *= 1. + (0.62*caustics(bent) - 0.20)*clear*vis*exp(-depth*0.38)*(1. - 0.6*inland);
    }
    let dim = exp(-depth*1.25*mix(vec3(0.60,0.135,0.105), vec3(0.80,0.34,0.40), inland));
    let broad = noise(p*0.0016 + 0.3*noise(p*0.006));
    var body = mix(vec3(0.005,0.056,0.098), vec3(0.008,0.078,0.120), broad);
    body = mix(body, vec3(0.020,0.080,0.070), inland);
    // Light shines through the tops of the waves.
    let glow = clamp(crest - 0.28, -0.25, 1.)*mix(vec3(0.010,0.060,0.062), vec3(0.018,0.045,0.036), inland);
    body = max(body*(1. - 0.16*gust*(1. - inland)) + glow, vec3(0.002));
    // The side of a wave toward the sun is brighter than the other.
    let side = clamp(1. + 2.1*dot(n.xz, normalize(g.sun.xz)), 0.45, 1.7);
    var c = (bed*dim + body*(1. - dim)*side)*lit;

    // The sky in it. Waves that no pixel can show blur it.
    // So do drops.
    let rough = clamp(sqrt(0.0064 + 2.4*lost + 0.05*g.fall.z), 0.08, 0.42);
    var ray = reflect(-view, n);
    ray = normalize(vec3(ray.x, max(ray.y, 0.03), ray.z));
    let shine = min(sheen(0.02, rough, max(dot(n, view), 0.04)), 0.62);
    let puffs = clouds(ray);
    let heaven = mix(clear_sky(ray), puffs.rgb*0.95, puffs.w*0.7*(1. - rough));
    c = mix(c, heaven, shine);
    c += lamp_streaks(p, ray, scale)*(0.10 + 0.6*shine);
    // The sun in it: a broad path of light with sparks that come and go.
    let path = glint(n, view, max(rough, 0.16), 0.02);
    c += g.tone.rgb*g.sun.w*vis*min(path, 2.4)*0.42;
    let size = exp2(ceil(log2(max(scale*0.9, 0.12))));
    let spot = floor(p/size);
    let beat = t*1.3 + 9.*hash(spot);
    let spark = pow(hash(spot + 17.*floor(beat)), 60.)*sin(3.1416*fract(beat));
    c += g.tone.rgb*g.sun.w*vis*spark*min(glint(n, view, 0.31, 0.02)*24., 5.)*(1. - inland*0.6);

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
    if dir.y < 0. && g.eye.y > 0. {
        let p = g.eye.xyz - dir*(g.eye.y/dir.y);
        c = air(sea(Water(p, OFFSHORE, 0., vec2(0.)), 1.), p);
    }
    return vec4(c, 1.);
}
