//! What the land is made of: pictures of grass, rock, sand and the like, made by
//! our own [script](../../../../tools/ground/textures.py). `land.wgsl` lays them.

/// Pixels along a side.
pub const SIDE: u32 = 1024;
/// How many layers there are, in the order of `land.wgsl` and of `METRES` in the
/// script.
pub const COUNT: usize = 8;

macro_rules! layers {
    ($($name:literal,)*) => {
        /// Each with its colours and heights, then its normals, roughness and
        /// occlusion.
        pub const LAYERS: [[&[u8]; 2]; COUNT] = [$([
            include_bytes!(concat!("../../../../assets/runtime/ground/", $name, "_color.png")),
            include_bytes!(concat!("../../../../assets/runtime/ground/", $name, "_surface.png")),
        ],)*];
        #[cfg(test)]
        const NAMES: [&str; COUNT] = [$($name,)*];
    };
}

layers! {
    "turf",
    "meadow",
    "litter",
    "crag",
    "scree",
    "sand",
    "canopy",
    "earth",
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The numbers between a word and the bracket that closes the list after it.
    fn numbers(text: &str, from: &str, [open, close]: [char; 2]) -> Vec<f32> {
        let rest = &text[text.find(from).expect(from) + from.len()..];
        let rest = &rest[rest.find(open).unwrap() + 1..];
        let list = &rest[..rest.find(close).unwrap()];
        let words = list.split([',', ':', '\n']);
        words.filter_map(|w| w.trim().parse().ok()).collect()
    }

    #[test]
    fn the_shader_and_the_script_agree_on_the_layers() {
        let shader = include_str!("land.wgsl");
        let script = include_str!("../../../../tools/ground/textures.py");
        for (i, name) in NAMES.iter().enumerate() {
            let line = format!("const {}: u32 = {i}u;", name.to_uppercase());
            assert!(shader.contains(&line), "{line}");
        }
        let metres = numbers(shader, "array<f32, 8>", ['(', ')']);
        assert_eq!(metres.len(), COUNT);
        assert_eq!(metres, numbers(script, "METRES = ", ['{', '}']));
        let own = script.split("METRES = {").nth(1).unwrap();
        let places = NAMES.map(|n| own.find(&format!("\"{n}\"")).expect("in the script"));
        assert!(places.is_sorted());
    }
}
