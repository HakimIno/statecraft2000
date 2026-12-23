// Unpacks one frame of a clip into its layer, at one size. See `screens.rs`.
struct Job {
    first: u32, // block of the clip's first frame
    width: u32, // pixels at full size
    level: u32, // how often the picture is halved
    layer: u32,
    clip: u32,
}

// Pixels of one frame in blocks of 4 by 4. Both shapes have as many.
const BLOCKS: u32 = 2304u;

// BC1: two colours of 16 bits, then two bits for each pixel.
@group(0) @binding(0) var<storage, read> blocks: array<vec2<u32>>;
@group(0) @binding(1) var<storage, read> frames: array<u32>;
@group(0) @binding(2) var<uniform> job: Job;
@group(0) @binding(3) var picture: texture_storage_2d_array<rgba8unorm, write>;

fn colour(c: u32) -> vec3<f32> {
    return vec3(f32(c >> 11u & 31u)/31., f32(c >> 5u & 63u)/63., f32(c & 31u)/31.);
}

fn pixel(first: u32, at: vec2<u32>) -> vec3<f32> {
    let block = blocks[first + at.y/4u*(job.width/4u) + at.x/4u];
    let pick = block.y >> (2u*(at.y%4u*4u + at.x%4u)) & 3u;
    var share = array(1., 0., 2./3., 1./3.);
    return mix(colour(block.x >> 16u), colour(block.x & 0xffffu), share[pick]);
}

@compute @workgroup_size(8, 8)
fn unpack(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= textureDimensions(picture)) { return; }
    let first = job.first + frames[job.clip]*BLOCKS;
    let side = 1u << job.level;
    var sum = vec3(0.);
    for (var y = 0u; y < side; y++) {
        for (var x = 0u; x < side; x++) {
            sum += pixel(first, id.xy*side + vec2(x, y));
        }
    }
    textureStore(picture, id.xy, job.layer, vec4(sum/f32(side*side), 1.));
}
