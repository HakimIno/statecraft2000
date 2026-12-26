//! Validate shared material PNGs and generate embedded byte tables.
//! Keeping PNGs compressed until startup avoids bloating the client binary with
//! hundreds of megabytes of uncompressed RGBA mip chains.
#[allow(dead_code)]
#[path = "src/material_maps.rs"]
mod material_maps;
use material_maps::{MATERIALS, side_of};
use std::{env, fs, path::PathBuf};

/// Check the 29-byte PNG IHDR header without decoding the image.
fn check_png_rect(path: &str, expected_width: u32, expected_height: u32) {
    println!("cargo:rerun-if-changed={path}");
    let head = fs::read(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    assert!(
        head.len() >= 33 && &head[..8] == b"\x89PNG\r\n\x1a\n" && &head[12..16] == b"IHDR",
        "{path}: not a valid PNG"
    );
    let width = u32::from_be_bytes(head[16..20].try_into().unwrap());
    let height = u32::from_be_bytes(head[20..24].try_into().unwrap());
    let bit_depth = head[24];
    let color_type = head[25];
    assert_eq!(
        (width, height, bit_depth, color_type),
        (expected_width, expected_height, 8, 6),
        "{path}: expected {expected_width}x{expected_height} 8-bit RGBA"
    );
}

fn check_png(path: &str, expected_side: u32) {
    check_png_rect(path, expected_side, expected_side);
}

fn textures() -> String {
    let mut out = String::from("const TEXTURES: &[(&[u8], &[u8])] = &[\n");
    for (i, name) in MATERIALS.iter().enumerate() {
        let side = side_of(i);
        let color = format!("../../assets/runtime/buildings/textures/{name}_color.png");
        let surface = format!("../../assets/runtime/buildings/textures/{name}_surface.png");
        check_png(&color, side);
        check_png(&surface, side);
        let color = fs::canonicalize(&color).expect("color png");
        let surface = fs::canonicalize(&surface).expect("surface png");
        out.push_str(&format!(
            "    (include_bytes!({color:?}), include_bytes!({surface:?})),\n"
        ));
    }
    out.push_str("];\n");
    out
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
    check_png_rect("../../assets/runtime/icons/icons.png", 1024, 1152);
    check_png_rect("../../assets/runtime/ui/menu_bg.png", 1672, 941);
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(dir.join("textures.rs"), textures()).unwrap();
    fs::write(dir.join("reels.rs"), reels()).unwrap();
}
