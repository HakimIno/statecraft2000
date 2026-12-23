//! Bake shared, layer-major mip chains. The client never decodes a PNG at runtime.
#[path = "src/material_maps.rs"]
mod material_maps;
use material_maps::{LEVELS, MATERIALS, SIDE};
use std::{env, fs, io::BufReader, path::PathBuf};

fn read(name: &str, kind: &str) -> Vec<[u8; 4]> {
    let path = format!("../../assets/runtime/buildings/textures/{name}_{kind}.png");
    println!("cargo:rerun-if-changed={path}");
    let file = fs::File::open(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut reader = png::Decoder::new(BufReader::new(file)).read_info().unwrap();
    let mut bytes = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut bytes).unwrap();
    assert_eq!(
        (info.width, info.height, info.color_type, info.bit_depth),
        (SIDE, SIDE, png::ColorType::Rgba, png::BitDepth::Eight),
        "{path}"
    );
    bytes.as_chunks().0.to_vec()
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
    let mut side = SIDE as usize;
    for level in 0..LEVELS {
        out.extend_from_slice(data.as_flattened());
        if level + 1 < LEVELS {
            data = half(&data, side, color);
            side /= 2;
        }
    }
}

/// A list of every clip for the video walls, so that a new file needs no code.
fn reels() -> String {
    let folder = fs::canonicalize("../../assets/runtime/screens").expect("a folder of clips");
    println!("cargo:rerun-if-changed={}", folder.display());
    let files = fs::read_dir(&folder).expect("a folder of clips");
    let mut files: Vec<_> = files
        .map(|f| f.unwrap().path())
        .filter(|f| f.extension().is_some_and(|e| e == "reel"))
        .collect();
    files.sort();
    let each = files.iter().map(|f| {
        println!("cargo:rerun-if-changed={}", f.display());
        let name = f.file_stem().unwrap().to_str().expect("a plain name");
        format!("({name:?}, include_bytes!({f:?})),")
    });
    let list: String = each.collect();
    format!("const REELS: &[(&str, &[u8])] = &[{list}];")
}

fn main() {
    println!("cargo:rerun-if-changed=src/material_maps.rs");
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut color = Vec::new();
    let mut surface = Vec::new();
    for name in MATERIALS {
        chain(&mut color, read(name, "color"), true);
        chain(&mut surface, read(name, "surface"), false);
    }
    fs::write(dir.join("color.bin"), color).unwrap();
    fs::write(dir.join("surface.bin"), surface).unwrap();
    fs::write(dir.join("reels.rs"), reels()).unwrap();
}
