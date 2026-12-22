//! Shared layer order for the build-time texture baker and the GLB reader.
//! The names are the materials of `tools/buildings/textures.py`.
pub const MATERIALS: [&str; 23] = [
    "smooth",
    "plaster",
    "brick",
    "stone",
    "concrete",
    "wood",
    "tiles",
    "slate",
    "seam",
    "corrugated",
    "gravel",
    "paving",
    "leaves",
    "solar",
    "rubble",
    "ceramic",
    "cast",
    "grass",
    "asphalt",
    "sprigs",
    "painted",
    "panel",
    "felt",
];
pub const SIDE: u32 = 512;
pub const LEVELS: u32 = SIDE.ilog2() + 1;
