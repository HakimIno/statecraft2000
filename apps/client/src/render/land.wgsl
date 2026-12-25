// The land: what grows and lies on it, rock where it is steep, sand by the water
// and snow, and the lines that join places of one height.
//
// The layers are pictures of the ground, made by `tools/ground/textures.py`. Each
// is read at more than one size, so that something shows at every distance, and
// turned against itself, so that no repeat shows. Matches `render/ground.rs`.
@group(2) @binding(7) var land_colour: texture_2d_array<f32>; // height in alpha
@group(2) @binding(8) var land_relief: texture_2d_array<f32>; // normal, roughness, occlusion

const TURF: u32 = 0u;
const MEADOW: u32 = 1u;
const LITTER: u32 = 2u;
const CRAG: u32 = 3u;
const SCREE: u32 = 4u;
const SAND: u32 = 5u;
const CANOPY: u32 = 6u;
const EARTH: u32 = 7u;
// Metres of one repeat, and the mean colour, which a coarser size varies.
const LAND_METRES = array<f32, 8>(4., 56., 5., 26., 9., 7., 110., 6.);
const MEADOW_MEAN: vec3<f32> = vec3(0.096, 0.102, 0.028);
const CRAG_MEAN: vec3<f32> = vec3(0.195, 0.179, 0.154);

struct Cover {
    colour: vec3<f32>,
    height: f32,      // from 0 to 1 within the layer
    lean: vec3<f32>,  // what it adds to the normal of the ground
    open: f32,        // how much sky its hollows see
};

fn over(a: Cover, b: Cover, t: f32) -> Cover {
    return Cover(mix(a.colour, b.colour, t), mix(a.height, b.height, t), mix(a.lean, b.lean, t), mix(a.open, b.open, t));
}

// `b` over `a`: what stands up of either shows first where they meet.
fn settled(a: Cover, b: Cover, share: f32) -> Cover {
    if share <= 0.003 { return a; }
    if share >= 0.997 { return b; }
    let t = smoothstep(0.32, 0.68, share + 0.42*(b.height - a.height)*(1. - abs(2.*share - 1.)));
    return over(a, b, t);
}

// A layer on a plane through the world. `u` and `v` are the ways in which the
// picture runs, to the right and down.
fn on_plane(layer: u32, metres: f32, u: vec3<f32>, v: vec3<f32>, world: vec3<f32>, shift: vec2<f32>) -> Cover {
    let uv = vec2(dot(world, u), dot(world, v))/metres + shift;
    let gx = vec2(dot(step_x, u), dot(step_x, v))/metres*0.8;
    let gy = vec2(dot(step_y, u), dot(step_y, v))/metres*0.8;
    let c = textureSampleGrad(land_colour, material_filter, uv, layer, gx, gy);
    // Bumps smaller than a pixel are lost, and so is the second picture.
    if max(dot(gx, gx), dot(gy, gy)) > 0.0025 { return Cover(c.rgb, c.a, vec3(0.), 0.86); }
    let s = textureSampleGrad(land_relief, material_filter, uv, layer, gx, gy);
    let b = s.rg*2. - 1.;
    return Cover(c.rgb, c.a, u*b.x - v*b.y, s.a);
}

fn on_ground(layer: u32, size: f32, by: f32, world: vec3<f32>) -> Cover {
    let c = cos(by);
    let s = sin(by);
    return on_plane(layer, LAND_METRES[layer]*size, vec3(c, 0., s), vec3(-s, 0., c), world, vec2(by*3.7, by*5.3));
}

// The same twice, turned and of another size, in patches with ragged edges.
fn unrepeated(layer: u32, world: vec3<f32>, patches: f32) -> Cover {
    let a = on_ground(layer, 1., 0.35, world);
    let part = noise(world.xz/(LAND_METRES[layer]*patches) + f32(layer)*3.1);
    if part < 0.36 { return a; }
    let b = on_ground(layer, 1.31, 2.21, world);
    return over(a, b, smoothstep(0.42, 0.58, part + 0.16*(b.height - a.height)));
}

// The colour of wild grass by how dry it stands: dark and lush in a hollow, olive,
// gold where it ripened, and rust where only old stalks are left. `c` tells how
// bright each blade is.
fn ripened(c: vec3<f32>, dry: f32) -> vec3<f32> {
    let bright = dot(c, vec3(0.30,0.60,0.10));
    let lush = mix(c, bright*vec3(0.74,1.10,0.27), 0.55)*0.86;
    let gold = mix(c, bright*vec3(1.80,1.42,0.34), 0.82)*1.10;
    let rust = mix(c, bright*vec3(1.98,1.25,0.36), 0.84)*1.02;
    var out = mix(lush, c, smoothstep(0.04, 0.34, dry));
    out = mix(out, gold, smoothstep(0.36, 0.74, dry));
    return mix(out, rust, smoothstep(0.80, 1.12, dry));
}

fn ripeness(broad: f32, grove: f32, clumps: f32, patches: f32) -> f32 {
    return 0.95*(broad - 0.5) + 0.90*(grove - 0.5) + 0.46*(clumps - 0.5) + 0.30*(patches - 0.5) + 0.31
        + max(0.34*g.season.z, 0.26*g.season.y);
}

// Grass grows in tufts a step wide: each a little drier or greener than the next (x),
// and light where it stands up or dark where one looks between them (y). They are
// those in the picture of the meadow, which have edges, at half their size. Both the
// ground and each blade ask here, so that they match.
fn tufts(p: vec2<f32>, scale: f32) -> vec2<f32> {
    let seen = 1. - smoothstep(0.25, 0.75, scale);
    if seen <= 0. { return vec2(0.); }
    let part = noise(p*0.043 + 21.);
    let a = tuft_at(p, 0.44, 0.93, scale);
    if part < 0.36 { return seen*a; }
    let b = tuft_at(p, 0.57, 2.74, scale);
    return seen*mix(a, b, smoothstep(0.42, 0.58, part + 0.16*(b.y - a.y)));
}

fn tuft_at(p: vec2<f32>, size: f32, by: f32, scale: f32) -> vec2<f32> {
    let metres = LAND_METRES[MEADOW]*size;
    let c = cos(by);
    let s = sin(by);
    let uv = vec2(c*p.x + s*p.y, c*p.y - s*p.x)/metres + by*vec2(3.7, 5.3);
    let t = textureSampleLevel(land_colour, material_filter, uv, MEADOW, max(log2(scale*1024./metres), 0.));
    return vec2(1.5*((t.r - t.g)/(t.r + t.g) + 0.06), 0.7*(t.a - 0.55));
}

// Rock is seen from the side: the picture hangs on the two upright planes.
fn cliff(size: f32, n: vec3<f32>, world: vec3<f32>) -> Cover {
    let metres = LAND_METRES[CRAG]*size;
    let down = vec3(0., -1., 0.);
    let w = pow(abs(n.xz), vec2(3.));
    let t = w.y/max(w.x + w.y, 1e-4);
    var c = Cover(vec3(0.), 0., vec3(0.), 0.);
    if t < 0.98 { c = on_plane(CRAG, metres, vec3(0., 0., 1.), down, world, vec2(0.)); }
    if t > 0.02 {
        let other = on_plane(CRAG, metres, vec3(1., 0., 0.), down, world, vec2(0.37, 0.));
        c = over(c, other, select(smoothstep(0.3, 0.7, t + 0.3*(other.height - c.height)), 1., t >= 0.98));
    }
    return c;
}

// A stone that lies on the ground, in the colours of the cliffs. `shade` holds how
// bright it is and, in its alpha, how much sky it sees.
fn loose_rock(world: vec3<f32>, n: vec3<f32>, shade: vec4<f32>, vis: f32) -> vec3<f32> {
    let side = cliff(0.34, n, world);
    let top = on_plane(CRAG, 8.8, vec3(0.8, 0., 0.6), vec3(-0.6, 0., 0.8), world, vec2(0.2));
    var face = over(side, top, smoothstep(0.62, 0.86, abs(n.y)));
    var c = face.colour*(0.35 + 1.4*shade.r);
    let h = contour_height(world.xz);
    // What lies in the sea is wet and dark up to where the waves reach. Elsewhere
    // moss grows on it.
    let shore = 1. - smoothstep(0.6, 2.6, h.x);
    let wet = shore*(1. - smoothstep(0.5, 1.9 + noise(world.xz*0.4), world.y));
    c *= mix(vec3(1.), vec3(0.40,0.41,0.36), wet);
    let moss = smoothstep(0.50, 0.95, n.y*0.75 + 0.55*noise(world.xz*0.9 + world.y) - 0.15)*(1. - shore)*(1. - smoothstep(190., 300., world.y));
    c = mix(c, vec3(0.066,0.079,0.026), 0.62*moss);
    c *= 1. - 0.26*g.fall.x;
    let snow = smoothstep(0.35, 0.75, n.y)*max(0.9*g.fall.y, smoothstep(290., 340., world.y));
    c = mix(c, vec3(0.80,0.84,0.90), snow);
    open_sky *= shade.a*mix(face.open, 1., 0.5*snow);
    let up = normalize(n + face.lean*0.85);
    c *= ambient(up) + sunshine(up, vis);
    // Wet stone glistens.
    let toward = normalize(g.sun.xyz + eye_direction(world));
    return c + 0.10*wet*vis*g.tone.rgb*g.sun.w*pow(max(dot(up, toward), 0.), 40.);
}

// Heights evened out between the corners of cells, and how they rise east and
// south. Lines through it bend where those through the triangles would break.
fn contour_height(p: vec2<f32>) -> vec3<f32> {
    let at = p/16.;
    let base = floor(at + 0.5);
    let f = at - base;
    let wx = vec3(0.5*(0.5 - f.x)*(0.5 - f.x), 0.75 - f.x*f.x, 0.5*(0.5 + f.x)*(0.5 + f.x));
    let wz = vec3(0.5*(0.5 - f.y)*(0.5 - f.y), 0.75 - f.y*f.y, 0.5*(0.5 + f.y)*(0.5 + f.y));
    let dx = vec3(f.x - 0.5, -2.*f.x, f.x + 0.5);
    let dz = vec3(f.y - 0.5, -2.*f.y, f.y + 0.5);
    var out = vec3(0.);
    let corner = vec2<i32>(base) - 1;
    for (var j = 0; j < 3; j++) {
        for (var i = 0; i < 3; i++) {
            let h = elevation(corner + vec2(i, j));
            out += h*vec3(wx[i]*wz[j], dx[i]*wz[j]/16., wx[i]*dz[j]/16.);
        }
    }
    return out;
}

// Lines every 2, 10 and 50 metres of height. Those too close together for the
// eye give way to the next. `h` with how fast it changes from pixel to pixel.
fn contour_lines(h: f32, steep: f32, scale: f32) -> f32 {
    var line = 0.;
    var every = 2.;
    for (var k = 0; k < 3; k++) {
        let gap = every/max(steep, 1e-5);
        let near = select(1., 1. - smoothstep(0.5, 1.1, scale), k == 0);
        let shown = near*smoothstep(7., 20., gap);
        // Nothing lies on a whole decimetre, or a level place would be all line.
        let off = abs(fract((h + 0.043)/every - 0.5) - 0.5)*every/max(steep, 1e-5);
        let half = 0.55 + 0.28*f32(k);
        let own = shown*(0.42 + 0.26*f32(k))*(1. - smoothstep(half - 0.35, half + 0.75, off));
        line = max(line, own);
        every *= 5.;
    }
    return line;
}

// The colours of a map by height, for the layer that shows it. `palette.rs` writes
// the table.
fn by_height(h: f32) -> vec3<f32> {
    var tones = HEIGHT_TONES;
    var steps = HEIGHT_STEPS;
    var c = tones[0];
    for (var k = 1; k < 8; k++) { c = mix(c, tones[k], smoothstep(steps[k - 1], steps[k], h)); }
    return c;
}

// The lines of height over lit ground, and its colours where they are asked for.
fn contoured(c: vec3<f32>, p: vec3<f32>, scale: f32) -> vec3<f32> {
    let asked = g.chart.w;
    if asked <= 0. { return c; }
    let at = contour_height(p.xz);
    let steep = length(vec2(dot(at.yz, step_x.xz), dot(at.yz, step_y.xz)));
    var out = c;
    let bright = dot(c, vec3(0.30,0.59,0.11));
    if asked > 1. {
        out = mix(out, by_height(at.x)*clamp(0.35 + 4.6*bright, 0.3, 1.7), 0.80*(asked - 1.));
    }
    let chalk = vec3(0.94,0.90,0.74)*clamp(0.34 + 3.2*bright, 0.34, 1.05);
    return mix(out, chalk, min(asked, 1.)*contour_lines(at.x, steep, scale));
}

// Metres from a place to the nearest quay, and less than none on one.
fn beside_quay(p: vec2<f32>) -> f32 {
    var least = 1e3;
    for (var k = 0u; k < QUAYS; k++) {
        let q = g.quays[k];
        if q.half.x <= 0. { break; }
        let d = p - q.at;
        let past = abs(vec2(d.x*q.way.y - d.y*q.way.x, dot(d, q.way))) - q.half;
        least = min(least, length(max(past, vec2(0.))) + min(max(past.x, past.y), 0.));
    }
    return least;
}

// What lies at the foot of a wall: chippings right beside it, where rain drips from
// the coping, then trodden soil that thins out into the grass. No mower gets close, so
// grass stands high there in tufts.
struct Foot {
    grit: f32,
    soil: f32,
    weeds: f32,
};

fn at_foot(p: vec2<f32>) -> Foot {
    let far = beside_quay(p);
    if far > 7. { return Foot(0., 0., 0.); }
    let broad = noise(p*0.19 + 5.) - 0.5;
    let fine = noise(p*1.3 + 2.) - 0.5;
    let ragged = far + 2.6*broad + 0.9*fine;
    let grit = 1. - smoothstep(0.30, 0.85, far + 0.7*broad + 0.6*(noise(p*3.1 + 9.) - 0.5));
    let soil = 1. - smoothstep(0.5, 3.4, ragged);
    let clumps = smoothstep(0.30, 0.52, noise(p*0.52 + 31.) + 0.5*fine);
    let weeds = smoothstep(0.08, 0.30, far)*(1. - smoothstep(0.7, 2.6, ragged))*clumps;
    return Foot(grit, soil, weeds);
}

fn landscape(i: VertexOut, f: Fact) -> vec3<f32> {
    let world = i.world;
    let p = world.xz;
    let scale = scale_at(world);
    let n = normalize(i.normal);
    // Between towers the ground is paved, up to a line of pale stones.
    let town = town_at(p);
    let within = town.x - 0.5 + 0.10*(noise(p*0.031) - 0.5);
    // Metres to that line, near enough.
    let inside = within*70.;
    let paved_ = smoothstep(-0.5, 0.5, inside/max(scale, 0.03))*smoothstep(0.70, 0.78, n.y);
    if paved_ > 0.999 && inside > 0.4 {
        let tile = court_course(p, scale);
        let up = normalize(n + vec3(tile.lean.x, 0., tile.lean.y)*0.75);
        return soaked(tile.colour*light(up, world), world, up, scale);
    }
    let slope = length(n.xz);
    let above = i.local.x;
    let broad = noise(p*0.0019);
    let grove = noise(p*0.007 + 1.8*broad);
    let clumps = mix(noise(p*0.039 + grove), noise(p*0.012 + grove), smoothstep(4., 15., scale));
    let grain = noise(p*0.31) - 0.5;

    // Grassland from the air, and blades up close.
    var land = unrepeated(MEADOW, world, 1.3);
    let far = on_ground(MEADOW, 11.7, 1.13, world);
    let varied = mix(vec3(1.), far.colour/MEADOW_MEAN, 0.45);
    let close = 1. - smoothstep(0.012, 0.045, scale);
    if close > 0. {
        let turf = unrepeated(TURF, world, 2.6);
        // The blades in the picture of the meadow are far larger than real ones.
        let own = Cover(turf.colour*mix(vec3(1.), meadow_patches(p)/MEADOW_MEAN, 0.25), turf.height, turf.lean*0.75, turf.open);
        land = over(land, own, close);
    }
    // Hollows hold water and stay lush. Ridges and sunny slopes ripen first, in
    // patches of every size, and in the cold months nearly all of it does.
    let patches = mix(noise(p*0.075 + 3.*grove), 0.5, smoothstep(5., 16., scale));
    let dry = ripeness(broad, grove, clumps, patches) + 0.9*(slope - 0.10) - 0.20*clamp(1. - above/7., 0., 1.);
    let tuft = tufts(p, scale);
    land.colour = ripened(land.colour*varied, dry + tuft.x)*(1. + tuft.y);

    // Trees stand where the rules know a forest, as `woods.rs` plants them. Below
    // them lie leaves, and from afar their crowns are all there is to see.
    // The first leaves lie under the first trees, well before the crowns close.
    let stand = f.woods + 0.26*(clumps - 0.5) + 0.05*grain;
    let forest = smoothstep(0.40, 0.62, stand);
    let crowns = smoothstep(1.1, 2.7, scale);
    let under = mix(0.90*smoothstep(0.30, 0.48, stand), forest, crowns);
    if under > 0. {
        var floor_ = land;
        if crowns < 1. {
            floor_ = unrepeated(LITTER, world, 2.3);
            floor_.colour *= mix(vec3(0.62,0.66,0.60), vec3(0.92,0.90,0.86), clumps)*mix(vec3(1.), varied, 0.4);
            // Moss and grass grow between the trees, more of it where they thin out.
            // From some way up it is all one dark green.
            let green = smoothstep(0.40, 0.70, noise(p*0.10 + 5.) + 0.34*grain + 0.40*(1. - smoothstep(0.46, 0.66, f.woods)) + 0.20*smoothstep(0.05, 0.5, scale));
            floor_ = over(floor_, Cover(land.colour*vec3(0.40,0.50,0.38), land.height, land.lean, land.open), 0.62*green);
            // Little of the sky is left between the crowns.
            floor_.open *= 0.62;
        }
        if crowns > 0. {
            var top = unrepeated(CANOPY, world, 1.7);
            top.colour *= mix(vec3(0.78,0.86,0.94), vec3(1.34,1.22,0.96), noise(p*0.0061 + 9.))*mix(vec3(1.), varied, 0.5);
            top.lean *= 1.5;
            floor_ = over(floor_, top, crowns);
        }
        land = settled(land, floor_, under);
    }

    // Soil breaks through on slopes, then loose stones, then the rock itself.
    // Above the trees it is too cold for more than patches of grass.
    let bleak = 0.17*smoothstep(190., 330., world.y);
    let uneven = 0.09*(grove - 0.5) + 0.08*(clumps - 0.5) + 0.05*grain*(1. - smoothstep(0.9, 5., scale));
    let worn = slope + bleak + uneven;
    let bare = smoothstep(0.30, 0.44, worn)*(1. - 0.75*forest)*smoothstep(0.42, 0.62, noise(p*0.021 + 2.*grove) + 0.6*(worn - 0.36));
    if bare > 0. {
        var soil = unrepeated(EARTH, world, 2.7);
        soil.colour *= mix(vec3(1.), varied, 0.5);
        land = settled(land, soil, 0.52*bare);
    }
    // Stones gather in chutes. Between them grass holds the slope.
    let chutes = 0.24*(noise(p*0.016 + 11. + grove) - 0.62) + 0.07*(noise(p*0.07 + 3.) - 0.5);
    let loose = smoothstep(0.385, 0.47, worn + chutes*(1. - smoothstep(0.50, 0.60, slope)));
    var rock = 0.;
    if loose > 0. {
        var stones = unrepeated(SCREE, world, 2.1);
        stones.colour *= mix(vec3(1.), varied, 0.35);
        land = settled(land, stones, loose*(1. - 0.55*forest));
        rock = smoothstep(0.455, 0.545, worn + 0.03*(noise(p*0.09) - 0.5));
        if rock > 0. {
            var face = cliff(1., n, world);
            // Whole beds of it are darker or paler, which shows from afar.
            let beds = cliff(5.3, n, world);
            face.colour *= mix(vec3(1.), beds.colour/CRAG_MEAN, 0.68);
            face.lean = face.lean*1.25 + beds.lean*0.55;
            face.open = min(face.open, mix(1., beds.open, 0.6));
            // The sea keeps the foot of a cliff wet and dark, with weed on it.
            let washed = (1. - smoothstep(0.6, 3.4 + 1.6*clumps, above))*(1. - smoothstep(2., 9., world.y));
            face.colour *= mix(vec3(1.), vec3(0.42,0.44,0.40), washed);
            // Grass holds on to the ledges.
            let ledge = smoothstep(0.60, 0.92, face.height + 0.6*(n.y - 0.62) + 0.3*(clumps - 0.5))*(1. - washed);
            face.colour = mix(face.colour, land.colour*0.85, 0.5*ledge*(1. - smoothstep(200., 330., world.y)));
            land = settled(land, face, rock);
        }
    }

    // From farther up the strip is no wider than a few pixels.
    var foot = Foot(0., 0., 0.);
    if scale < 0.9 && g.quays[0].half.x > 0. { foot = at_foot(p); }
    if foot.soil > 0. {
        var trodden = unrepeated(EARTH, world, 2.1);
        trodden.colour *= mix(vec3(1.), varied, 0.4)*(0.86 + 0.24*clumps);
        land = settled(land, trodden, 0.86*foot.soil*(1. - 0.55*foot.weeds));
        if foot.grit > 0. {
            var chips = unrepeated(SCREE, world*3.4, 1.7);
            chips.colour *= vec3(0.92, 0.90, 0.86);
            land = settled(land, chips, 0.92*foot.grit*(1. - 0.4*foot.weeds));
        }
    }

    // The ground is darker in the rain.
    var c = land.colour;
    c *= 1. - 0.26*g.fall.x;

    // Sand by the water, dark where it is wet. The beach ends in tongues and bays,
    // and grass stands in it in tufts before it closes.
    var sandy = 0.;
    let ashore = above + 1.6*smoothstep(4., 14., world.y) - 1.75;
    if ashore < 2.6 {
        let tongues = 1.5*(noise(p*0.017 + 2.*grove) - 0.5) + 0.8*(noise(mat2x2<f32>(0.8,0.6,-0.6,0.8)*p*0.052) - 0.5);
        let tufts = grain*(1. - smoothstep(2., 7., scale))
            + 0.7*(noise(mat2x2<f32>(0.6,0.8,-0.8,0.6)*p*0.83) - 0.5)*(1. - smoothstep(0.5, 1.8, scale));
        let into = ashore + tongues;
        sandy = (1. - smoothstep(-0.26, 0.30, into + 0.75*tufts))*(1. - max(0.9*rock, 0.6*loose));
        // Behind the beach the grass is thin and pale, and sand shows through it.
        let thin = 1. - smoothstep(0.1, 1.5, into + 0.4*tufts);
        let pale = vec3(dot(c, vec3(0.30,0.60,0.10)))*vec3(1.34,1.18,0.70);
        c = mix(c, mix(pale, vec3(0.34,0.285,0.180), 0.30), 0.55*thin*(1. - rock)*(1. - 0.7*forest));
    }
    if sandy > 0. {
        let beach = unrepeated(SAND, world, 2.2);
        var sand = beach.colour*(0.84 + 0.22*noise(p*0.06))*mix(vec3(1.), varied, 0.25);
        // The last tide left a dark line of weed and driftwood.
        let tide = exp(-pow((above - 0.95 - 0.35*(noise(p*0.045) - 0.5))/0.10, 2.))*smoothstep(0.35, 0.7, noise(p*0.6) + 0.3*grain);
        sand *= 1. - 0.42*tide*(1. - smoothstep(0.6, 2.5, scale));
        sand *= mix(0.66, 1., smoothstep(-0.15, 0.95, above + 0.5*(clumps - 0.5) + 0.35*grain));
        c = mix(c, sand, sandy);
        land.lean = mix(land.lean, beach.lean*smoothstep(0.3, 0.8, above), sandy);
        land.open = mix(land.open, 1., sandy);
    }
    // Snow lies on the tops, less where they are steep.
    // In winter it comes down into the valleys, and woods show through it.
    let line = mix(285., -120., smoothstep(0.02, 0.9, g.fall.y));
    let deep = 1. - g.fall.y*(0.42*forest*smoothstep(0.7, 3., scale) + 0.10*(1. - clumps));
    let snow = smoothstep(line, line + 65., world.y + 70.*(clumps - 0.5) + 14.*grain + 16.*(0.5 - land.height))
        *(1. - 0.90*smoothstep(0.36, 0.56, slope))*deep;
    c = mix(c, vec3(0.80,0.84,0.90), snow);

    // Somebody mows the grass around houses, keeping fine turf blade micro-relief.
    let mown = smoothstep(0.34, 0.62, town.y + 0.22*(clumps - 0.5))*(1. - max(max(rock, loose), sandy))*(1. - 0.6*forest)
        *(1. - max(foot.soil, foot.weeds));
    if mown > 0. {
        let turf = lawn_course(p);
        c = mix(c, turf.colour, mown);
        let fade = 1. - smoothstep(0.18, 0.75, scale);
        land.lean = mix(land.lean, vec3(turf.lean.x, 0., turf.lean.y)*0.72*fade, mown);
    }
    // Long grass keeps light from the ground.
    let long = long_grass(slope, stand, town, clumps, above, scale, foot);
    c *= 1. - mix(0.30, 0.08, smoothstep(0.03, 0.09, scale))*long;
    if paved_ > 0. {
        let rim = 1. - smoothstep(0.22, 0.22 + max(scale, 0.02), inside);
        let tile = court_course(p, scale);
        c = mix(c, mix(tile.colour, vec3(0.41, 0.405, 0.382), rim), paved_);
        land.lean = mix(land.lean, vec3(tile.lean.x, 0., tile.lean.y)*0.75*(1. - rim), paved_);
        land.open = mix(land.open, 1., paved_);
    }

    // Light brings out the shape of the land more, the farther one looks.
    let hilly = mix(mix(1.25, 2.0, smoothstep(0.6, 6., scale)), 1., paved_);
    let up = normalize(vec3(n.x*hilly, n.y, n.z*hilly) + land.lean*(1. - 0.8*snow));
    let vis = visibility(world, n);
    // The blades over it are no walls, and it is darker already.
    open_sky = mix(open_sky, 1., 0.7*long);
    open_sky *= mix(land.open, 1., 0.7*snow);
    c *= ambient(up) + sunshine(up, vis)*mix(1., land.open, 0.35);
    let strategic = smoothstep(1.1, 9., scale);
    c *= mix(vec3(1.), 0.18 + i.color.rgb*3.4, strategic*0.10*(1. - 0.7*max(snow, sandy)));
    if i.kind == 2u { c *= vec3(0.87,0.97,0.94); }
    if above < 0.95 && world.y < 1.2 {
        let wash = swash(p, above, i.local.yz, scale);
        let ray = reflect(-eye_direction(world), n);
        let mirror = clear_sky(normalize(vec3(ray.x, max(ray.y, 0.05), ray.z)));
        c = mix(c, c*0.70 + mirror*0.095, wash.x);
        c = mix(c, vec3(0.84,0.88,0.88)*light(n, world), 0.92*wash.y);
    }
    return c;
}
