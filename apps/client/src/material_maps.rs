//! Shared layer order for the texture validator and the GLB reader.
//! The names are the materials of `tools/buildings/textures.py`. `sprigs`, `twigs`,
//! `wild` and the four from `boughs` to `beds` are those of `tools/plants/leaves.py`.
pub const MATERIALS: [&str; 46] = [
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
    "plating",
    "container",
    "yard",
    "girder",
    "plaza",
    "flags",
    "herringbone",
    "setts",
    "washed",
    "clapboard",
    "shingle",
    "facing",
    "ashlar",
    "twigs",
    "wild",
];

/// Core architectural, roof, masonry, timber and yard materials stored at 1024 px.
/// Matches `HI_MATERIALS` in `tools/buildings/textures.py`.
pub const HI_FLAGS: [bool; 46] = [
    false, // 0 smooth
    true,  // 1 plaster
    true,  // 2 brick
    true,  // 3 stone
    true,  // 4 concrete
    true,  // 5 wood
    true,  // 6 tiles
    true,  // 7 slate
    true,  // 8 seam
    false, // 9 corrugated
    true,  // 10 gravel
    true,  // 11 paving
    false, // 12 leaves
    false, // 13 solar
    true,  // 14 rubble
    true,  // 15 ceramic
    true,  // 16 cast
    true,  // 17 grass
    false, // 18 asphalt
    false, // 19 sprigs
    true,  // 20 painted
    true,  // 21 panel
    true,  // 22 felt
    false, // 23 boughs
    false, // 24 strands
    false, // 25 blooms
    false, // 26 beds
    false, // 27 granite
    false, // 28 travertine
    false, // 29 glazed
    false, // 30 ribbed
    false, // 31 plating
    false, // 32 container
    false, // 33 yard
    false, // 34 girder
    false, // 35 plaza
    false, // 36 flags
    false, // 37 herringbone
    false, // 38 setts
    false, // 39 washed
    true,  // 40 clapboard
    true,  // 41 shingle
    true,  // 42 facing
    true,  // 43 ashlar
    false, // 44 twigs
    false, // 45 wild
];

pub const LO_SIDE: u32 = 512;
pub const HI_SIDE: u32 = 1024;
pub const LO_LEVELS: u32 = LO_SIDE.ilog2() + 1;
pub const HI_LEVELS: u32 = HI_SIDE.ilog2() + 1;
#[cfg(test)]
pub const HI_BIT: u8 = 0x80;

pub const fn side_of(index: usize) -> u32 {
    if HI_FLAGS[index] { HI_SIDE } else { LO_SIDE }
}

/// Counts of 1024 px (`HI`) and 512 px (`LO`) layers.
pub const HI_COUNT: usize = {
    let mut n = 0;
    let mut i = 0;
    while i < HI_FLAGS.len() {
        if HI_FLAGS[i] {
            n += 1;
        }
        i += 1;
    }
    n
};

pub const LO_COUNT: usize = MATERIALS.len() - HI_COUNT;

/// Maps each material index in [`MATERIALS`] to its GPU texture array slot:
/// bit 7 (`HI_BIT`) selects the 1024 px array, bits 0..7 are the array layer.
/// Mirrors `MATERIAL_SLOT` in `boxes.wgsl`.
#[cfg(test)]
pub const SLOTS: [u8; 46] = {
    let mut slots = [0u8; 46];
    let mut hi = 0u8;
    let mut lo = 0u8;
    let mut i = 0;
    while i < 46 {
        if HI_FLAGS[i] {
            slots[i] = HI_BIT | hi;
            hi += 1;
        } else {
            slots[i] = lo;
            lo += 1;
        }
        i += 1;
    }
    slots
};
