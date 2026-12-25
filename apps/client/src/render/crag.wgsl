// Walls of rock. The mesh of the land has one point every 16 metres, too few for a
// cliff. Near the eye a skin with a point every metre or so lies over each cell that
// is steep, and stands out as far as the picture of the rock says that it does, so
// ledges and cracks have a shape and break the skyline. Where the ground gets less
// steep the skin sinks into it, so no edge shows. `render/crags.rs` lists the cells.

struct CragIn {
    @location(0) at: vec2<f32>,   // from 0 to 1 across the cell
    @location(1) cell: vec2<u32>,
};

// How steep the ground is where the skin comes out and where it is whole. Rise over
// run, evened out. The first matches `STEEP` in `render/crags.rs`.
const CRAG_FROM: f32 = 0.55;
const CRAG_WHOLE: f32 = 0.95;
// Metres that it hides below the ground, and that it stands out.
const CRAG_SUNK: f32 = 1.4;
// Metres that the land below it gives way.
const CRAG_GIVE: f32 = 7.;
const CRAG_BEDS: f32 = 5.2;
const CRAG_FACE: f32 = 2.3;

fn skin_near(p: vec3<f32>) -> f32 { return 1. - smoothstep(0.8, 1.5, scale_at(p)); }

// How far the land gives way at a corner of a cell, so that the skin over it shows.
fn give(corner: vec2<i32>, h: f32, above: f32) -> f32 {
    let rise = contour_height(vec2<f32>(corner)*16.).yz;
    let steep = smoothstep(CRAG_FROM, CRAG_WHOLE, length(rise));
    if steep <= 0. { return 0.; }
    // The foot of a wall by the sea stays where it is, or water would come in.
    return CRAG_GIVE*steep*smoothstep(3., 16., above)*skin_near(vec3(f32(corner.x)*16., h, f32(corner.y)*16.));
}

// Land on the triangles of the map, as `terrain.rs` has it.
fn drawn_height(p: vec2<f32>) -> f32 {
    let q = clamp(p/16., vec2(0.), vec2(999.999));
    let k = vec2<i32>(q);
    let t = fract(q);
    let b = elevation(k + vec2(1, 0));
    let c = elevation(k + vec2(0, 1));
    if t.x + t.y <= 1. {
        let a = elevation(k);
        return a + t.x*(b - a) + t.y*(c - a);
    }
    let d = elevation(k + vec2(1, 1));
    return d + (1. - t.x)*(c - d) + (1. - t.y)*(b - d);
}

fn rock_height(metres: f32, w: vec2<f32>, p: vec3<f32>, level: f32) -> f32 {
    // The same planes as `cliff`.
    let a = textureSampleLevel(land_colour, material_filter, vec2(p.z, -p.y)/metres, CRAG, level).a;
    let b = textureSampleLevel(land_colour, material_filter, vec2(p.x, -p.y)/metres + vec2(0.37, 0.), CRAG, level).a;
    return a*w.x + b*w.y;
}

fn skin(p: vec2<f32>) -> vec3<f32> {
    let h = contour_height(p);
    let steep = smoothstep(CRAG_FROM, CRAG_WHOLE, length(h.yz));
    // The triangles below make teeth along a wall. `vs_ground` sinks them there.
    let base = vec3(p.x, mix(drawn_height(p), h.x, steep), p.y);
    let near = skin_near(base);
    let much = steep*near;
    // More to the side than up, so that a wall overhangs in places.
    let way = normalize(vec3(-h.y, 0.45, -h.z));
    if much <= 0. { return base - way*CRAG_SUNK; }
    let q = pow(abs(way.xz), vec2(3.));
    let w = q/max(q.x + q.y, 1e-4);
    let metres = LAND_METRES[CRAG];
    let out = CRAG_BEDS*(rock_height(metres*5.3, w, base, 2.) - 0.25)
        + CRAG_FACE*(rock_height(metres, w, base, 4.) - 0.3);
    return base + way*mix(-CRAG_SUNK, 0.5 + max(out, 0.), much);
}

@vertex
fn vs_crag(v: CragIn) -> VertexOut {
    let p = (vec2<f32>(v.cell) + v.at)*16.;
    let pos = skin(p);
    let e = 0.9;
    let along = skin(p + vec2(e, 0.)) - pos;
    let across = skin(p + vec2(0., e)) - pos;
    let n = normalize(cross(across, along));
    let water = levels(vec2<i32>(floor(p/16. + 0.5)));
    let local = vec3(pos.y - water.y, water.zw);
    return VertexOut(g.view_proj * vec4(pos, 1.), n, vec4(0.2, 0.25, 0.1, 1.), pos, local,
                     2u, vec3(1.), 0., 0.);
}

@vertex
fn vs_crag_caster(v: CragIn) -> @builtin(position) vec4<f32> {
    return sun_clip(skin((vec2<f32>(v.cell) + v.at)*16.));
}
