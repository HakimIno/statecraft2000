//! Bake shared, layer-major mip chains. The client never decodes a PNG at runtime.
#[path = "src/material_maps.rs"]
mod material_maps;
use material_maps::{LEVELS, SETS, SIDE};
use std::{env, fs, io::BufReader, path::PathBuf};

fn read(name: &str, kind: &str) -> Vec<u8> {
    let path = format!("../../assets/runtime/downtown-city/textures/t_{name}_{kind}.png");
    println!("cargo:rerun-if-changed={path}");
    let file = fs::File::open(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut reader = png::Decoder::new(BufReader::new(file)).read_info().unwrap();
    let mut bytes = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut bytes).unwrap();
    assert_eq!(
        (info.width, info.height, info.bit_depth),
        (2048, 2048, png::BitDepth::Eight),
        "{path}"
    );
    assert!(matches!(
        info.color_type,
        png::ColorType::Rgb | png::ColorType::Rgba
    ));
    bytes
}

// Filter colour approximately in linear light (gamma 2), other channels linearly.
fn half(data: &[[u8; 4]], side: usize, color: bool) -> Vec<[u8; 4]> {
    let mut out = Vec::with_capacity(side * side / 4);
    for rows in data.chunks_exact(2 * side) {
        for x in (0..side).step_by(2) {
            let [a, b, c, d] = [x, x + 1, x + side, x + side + 1].map(|i| rows[i]);
            out.push(std::array::from_fn(|j| {
                let [a, b, c, d] = [a[j], b[j], c[j], d[j]].map(u32::from);
                if color && j < 3 {
                    (((a * a + b * b + c * c + d * d) as f32 * 0.25).sqrt() + 0.5) as u8
                } else {
                    ((a + b + c + d + 2) / 4) as u8
                }
            }));
        }
    }
    out
}

fn chain(out: &mut Vec<u8>, mut data: Vec<[u8; 4]>, color: bool) {
    let mut side = 2048;
    while side > SIDE as usize {
        data = half(&data, side, color);
        side /= 2;
    }
    for level in 0..LEVELS {
        out.extend_from_slice(data.as_flattened());
        if level + 1 < LEVELS {
            data = half(&data, side, color);
            side /= 2;
        }
    }
}

fn main() {
    println!("cargo:rerun-if-changed=src/material_maps.rs");
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut color = Vec::new();
    let mut surface = Vec::new();
    for (base, maps) in SETS {
        let rgb = read(base, "basecolor");
        let normal = read(maps, "normal");
        let orm = read(maps, "orm");
        let pixels = 2048 * 2048;
        let triples = |bytes: &[u8]| bytes.len() / pixels;
        let channels = orm.chunks_exact(triples(&orm));
        let albedo = rgb
            .chunks_exact(triples(&rgb))
            .zip(channels.clone())
            .map(|(c, o)| [c[0], c[1], c[2], o[0]])
            .collect();
        chain(&mut color, albedo, true);
        let detail = normal
            .chunks_exact(triples(&normal))
            .zip(channels)
            .map(|(n, o)| [n[0], n[1], o[1], o[2]])
            .collect();
        chain(&mut surface, detail, false);
    }
    fs::write(dir.join("albedo-ao.bin"), color).unwrap();
    fs::write(dir.join("normal-rm.bin"), surface).unwrap();
}
