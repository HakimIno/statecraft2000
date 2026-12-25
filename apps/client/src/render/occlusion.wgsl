// How much of the sky each pixel sees past what stands around it, from the
// depth of the frame alone. Horizons are searched along a few lines through the
// pixel (Jimenez et al. 2016, "Practical Realtime Strategies for Accurate
// Indirect Occlusion"). The lines turn within tiles of 4 by 4 pixels, and a
// blur of the same size averages the turns away.
@group(1) @binding(0) var metres: texture_2d<f32>;
@group(1) @binding(1) var raw: texture_2d<f32>;
@group(1) @binding(2) var depth: texture_depth_multisampled_2d;

const PI: f32 = 3.14159265;
override LINES: u32 = 3u;
override STEPS: u32 = 5u;
// Pixels of the frame along a side of each pixel searched.
override COARSE: i32 = 1;
// The search reaches this share of the distance to the eye, so it finds window
// ledges from close by and the canyons between towers from afar.
const REACH: f32 = 0.062;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return vec4(covering(i), 0., 1.);
}

// Metres ahead of the eye, from the first sample of each pixel. The passes below
// read it about fifty times for a pixel, and one sample is much faster to read
// than one of four.
@fragment
fn fs_measure(@builtin(position) at: vec4<f32>) -> @location(0) f32 {
    return NEAR / max(textureLoad(depth, vec2<i32>(at.xy), 0), 1e-7);
}

fn ahead(px: vec2<i32>) -> f32 {
    let last = vec2<i32>(textureDimensions(metres)) - 1;
    return textureLoad(metres, clamp(px, vec2(0), last), 0).r;
}

// A pixel's point in the eye's own axes: right, up and forward.
fn point(px: vec2<i32>) -> vec3<f32> {
    let size = vec2<f32>(textureDimensions(metres));
    let ndc = (vec2<f32>(px) + 0.5)/size*vec2(2.,-2.) + vec2(-1.,1.);
    let w = ahead(px);
    return vec3((ndc.x - g.right.w)*length(g.right.xyz)*w, ndc.y*length(g.up.xyz)*w, w);
}

// The flatter of the two neighbours, so that a normal never spans an edge.
fn slope(px: vec2<i32>, p: vec3<f32>, way: vec2<i32>) -> vec3<f32> {
    let a = point(px + way) - p;
    let b = p - point(px - way);
    return select(b, a, abs(a.z) < abs(b.z));
}

@fragment
fn fs_search(@builtin(position) at: vec4<f32>) -> @location(0) f32 {
    let cell = vec2<i32>(at.xy);
    let px = cell*COARSE;
    let p = point(px);
    if p.z > g.up.w { return 1.; }
    let v = -normalize(p);
    var n = normalize(cross(slope(px, p, vec2(1,0)), slope(px, p, vec2(0,1))));
    if dot(n, v) < 0. { n = -n; }
    let reach = clamp(p.z*REACH, 0.9, 26.);
    let pixels = min(reach / (p.z*g.sky.w), 96.);
    let tile = cell & vec2(3);
    let turn = f32((tile.x*4 + tile.y*7 + (tile.x ^ tile.y)*2) & 15) / 16.;
    let start = f32((tile.y*4 + tile.x*5 + 3) & 15) / 16.;
    var open = 0.;
    for (var i = 0u; i < LINES; i++) {
        let angle = (f32(i) + turn)*PI/f32(LINES);
        let way = vec2(cos(angle), sin(angle));
        let line = vec3(way, 0.);
        let across = line - v*dot(line, v);
        let axis = normalize(cross(line, v));
        let flat = n - axis*dot(n, axis);
        let size = length(flat);
        let cos_n = clamp(dot(flat, v)/max(size, 1e-4), 0., 1.);
        let tilt = select(-1., 1., dot(across, flat) >= 0.)*acos(cos_n);
        // The surface itself, behind the line and ahead along it.
        let floor_ = vec2(cos(tilt - PI/2.), cos(tilt + PI/2.));
        var high = floor_;
        for (var j = 0u; j < STEPS; j++) {
            let t = (f32(j) + start + 0.1)/f32(STEPS);
            let step = max(t*t*pixels, f32(j) + 1.2)*vec2(way.x, -way.y);
            for (var k = 0; k < 2; k++) {
                let to = point(px + vec2<i32>(round(step*f32(1 - 2*k)))) - p;
                let far = length(to);
                let weight = clamp(2. - 2.*far/reach, 0., 1.);
                let c = mix(floor_[1 - k], dot(to, v)/max(far, 1e-4), weight);
                high[1 - k] = max(high[1 - k], c);
            }
        }
        // high.y lies on the side of `line`, high.x on the other.
        let a = tilt + max(-acos(clamp(high.x, -1., 1.)) - tilt, -PI/2.);
        let b = tilt + min(acos(clamp(high.y, -1., 1.)) - tilt, PI/2.);
        open += size*0.25*((cos_n + 2.*a*sin(tilt) - cos(2.*a - tilt))
                         + (cos_n + 2.*b*sin(tilt) - cos(2.*b - tilt)));
    }
    return clamp(open/f32(LINES), 0., 1.);
}

// The mean over one tile, from pixels on the same surface.
@fragment
fn fs_smooth(@builtin(position) at: vec4<f32>) -> @location(0) f32 {
    let px = vec2<i32>(at.xy);
    let here = ahead(px);
    // The depth that a level step to the next pixel may add or take away.
    let dx = min(abs(ahead(px + vec2(1,0)) - here), abs(here - ahead(px - vec2(1,0))));
    let dy = min(abs(ahead(px + vec2(0,1)) - here), abs(here - ahead(px - vec2(0,1))));
    let last = vec2<i32>(textureDimensions(raw)) - 1;
    let cell = px/COARSE;
    var total = 0.;
    var weights = 1e-4;
    for (var y = -2; y < 2; y++) {
        for (var x = -2; x < 2; x++) {
            let q = clamp(cell + vec2(x, y), vec2(0), last);
            let away = abs(vec2<f32>(q*COARSE - px));
            let allowed = here*0.0015 + away.x*dx + away.y*dy;
            let w = max(1e-3, 1. - abs(ahead(q*COARSE) - here)/(2.*allowed + 1e-4));
            total += textureLoad(raw, q, 0).r*w;
            weights += w;
        }
    }
    return total/weights;
}
