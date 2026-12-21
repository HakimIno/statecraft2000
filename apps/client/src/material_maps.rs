//! Shared layer order for the build-time texture baker and the GLB reader.
//! Each pair names the base colour and the corresponding normal/ORM set.
pub const SETS: [(&str, &str); 7] = [
    ("concrete", "concrete"),
    ("redbrick", "redbrick"),
    ("trim", "trim"),
    ("metalconcrete", "metalconcrete"),
    ("concrete_asphalt", "concrete"),
    ("roofslate", "roofslate"),
    ("ornaments", "ornaments"),
];
pub const SIDE: u32 = 512;
pub const LEVELS: u32 = SIDE.ilog2() + 1;
