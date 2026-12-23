//! Shared layer order for the build-time texture baker and the GLB reader.
//! The names are the materials of `tools/buildings/textures.py`, and `sprigs`
//! and the four from `boughs` to `beds` those of `tools/plants/leaves.py`.
pub const MATERIALS: [&str; 31] = [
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
    "granite",
    "travertine",
    "glazed",
    "ribbed",
];
pub const SIDE: u32 = 512;
pub const LEVELS: u32 = SIDE.ilog2() + 1;
