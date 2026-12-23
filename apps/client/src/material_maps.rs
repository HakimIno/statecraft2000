//! Shared layer order for the build-time texture baker and the GLB reader.
//! The names are the materials of `tools/buildings/textures.py`, and `sprigs`
//! and the last four those of `tools/plants/leaves.py`.
pub const MATERIALS: [&str; 27] = [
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
    "boughs",
    "strands",
    "blooms",
    "beds",
];
pub const SIDE: u32 = 512;
pub const LEVELS: u32 = SIDE.ilog2() + 1;
