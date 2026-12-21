// Instanced unit boxes: one directional sun, hemispheric sky fill and a cheap
// height-based contact darkening on structure faces.

struct Globals {
    view_proj: mat4x4<f32>,
    sun: vec4<f32>,     // xyz toward the sun, w intensity
    sky: vec4<f32>,
    ground: vec4<f32>,
};

@group(0) @binding(0) var<uniform> g: Globals;

struct VertexIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) center: vec3<f32>,
    @location(3) contact: f32,
    @location(4) half_size: vec3<f32>,
    @location(5) color: vec4<f32>,
};

struct VertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) color: vec4<f32>,
    @location(2) height: f32,
    @location(3) contact: f32,
};

@vertex
fn vs_main(v: VertexIn) -> VertexOut {
    let world = v.center + v.position * v.half_size;
    var out: VertexOut;
    out.clip = g.view_proj * vec4<f32>(world, 1.0);
    out.normal = v.normal;
    out.color = v.color;
    out.height = world.y;
    out.contact = v.contact;
    return out;
}

@fragment
fn fs_main(i: VertexOut) -> @location(0) vec4<f32> {
    let n = normalize(i.normal);
    let direct = max(dot(n, normalize(g.sun.xyz)), 0.0) * g.sun.w;
    let fill = mix(g.ground.rgb, g.sky.rgb, n.y * 0.5 + 0.5);
    let light = fill + direct * vec3<f32>(1.0, 0.94, 0.84);
    let occlusion = mix(1.0, clamp(0.6 + i.height * 0.12, 0.6, 1.0), i.contact);
    return vec4<f32>(i.color.rgb * light * occlusion, i.color.a);
}
