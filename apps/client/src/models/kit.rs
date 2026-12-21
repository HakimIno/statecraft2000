//! The Downtown kit uses 2 m bays, 3 m storeys and south-facing pieces.
//! Keep each pivot intact and assemble one mesh per design, never per parcel.
use super::{Facing, ModelMesh, Part, centred, read_part};
use crate::camera::{Vec3, add};

macro_rules! part {
    ($path:literal) => {
        read_part(include_bytes!(concat!(
            "../../../../assets/runtime/downtown-city/modules/",
            $path,
            ".glb"
        )))
        .map_err(|e| format!("{}: {e}", $path))?
    };
}

impl Part {
    /// Offset in the face's own coordinates, then rotate around the lot centre.
    fn place(&mut self, part: &Part, side: Facing, offset: Vec3) -> Result<(), String> {
        let start = self.vertices.len();
        if start + part.vertices.len() > u16::MAX as usize + 1 {
            return Err("assembly exceeds index limit".into());
        }
        self.vertices
            .extend(part.vertices.iter().copied().map(|mut v| {
                // These walls already have modelled side windows.
                if v.color[3] == super::WALL {
                    v.color[3] = super::MODULAR_BRICK;
                }
                v.position = side.rotate(add(v.position, offset));
                v.normal = side.rotate(v.normal);
                let [x, y, z, w] = v.tangent;
                let [x, y, z] = side.rotate([x, y, z]);
                v.tangent = [x, y, z, w];
                v
            }));
        self.indices
            .extend(part.indices.iter().map(|&i| i + start as u16));
        Ok(())
    }

    fn finish(self) -> Result<ModelMesh, String> {
        centred(self.vertices, self.indices)
    }

    /// Roof tiles sit 20 cm below their pivots, behind the parapet.
    fn deck(&mut self, width: usize, y: f32) -> Result<(), String> {
        let tile = part!("roof/roof_4x4");
        for x in 0..width {
            for z in 0..width {
                let center = |i| (i as f32 + 0.5 - width as f32 * 0.5) * 4.;
                self.place(&tile, Facing::SOUTH, [center(x), y, center(z)])?;
            }
        }
        Ok(())
    }
}

const BAYS: [f32; 6] = [-5., -3., -1., 1., 3., 5.];

fn air_conditioner() -> Result<Part, String> {
    read_part(include_bytes!(
        "../../../../assets/runtime/downtown-city/props/prop_acunit.glb"
    ))
}

fn street_floor() -> Result<Part, String> {
    let window = part!("metal/metal_firstfloor_window");
    let frame = part!("doorframe/doorframe_trim");
    let door = part!("door/door_2");
    let mut building = Part::default();
    for side in (0..4).map(Facing) {
        for x in BAYS {
            if side == Facing::SOUTH && x == -1. {
                building.place(&frame, side, [x, 0., 6.])?;
                building.place(&door, side, [x + 0.5, 0., 5.86])?;
            } else {
                building.place(&window, side, [x, 0., 6.])?;
            }
        }
    }
    Ok(building)
}

/// Arched windows, deep stone cornice and a slate roof with dormers.
pub(super) fn mansard() -> Result<ModelMesh, String> {
    let mut b = street_floor()?;
    let arch = part!("brick/brick_inset_window_curved");
    let square = part!("brick/brick_inset_window");
    let cornice = part!("cornice/cornice_trim_center");
    let corner = part!("roof/roof_slatecornice_corner");
    let slope = part!("roof/roof_slatecornice_center");
    let dormer = part!("roof/roof_slatecornice_window_1");
    for side in (0..4).map(Facing) {
        for x in [-4., 0., 4.] {
            b.place(&square, side, [x, 3., 6.])?;
            b.place(&arch, side, [x, 6., 6.])?;
        }
        for x in BAYS {
            b.place(&cornice, side, [x, 9., 6.])?;
        }
        // Each corner turns back 2 m to meet the preceding face.
        b.place(&corner, side, [-5., 10., 6.])?;
        for x in [-3., -1., 1., 3.] {
            let panel = if x == -3. || x == 3. { &dormer } else { &slope };
            b.place(panel, side, [x, 10., 6.])?;
        }
    }
    b.deck(2, 13.)?;
    b.finish()
}

/// Converted brick lofts with steel window grids and a recessed top floor.
pub(super) fn lofts() -> Result<ModelMesh, String> {
    let mut b = street_floor()?;
    let grid = part!("metal/metal_window");
    let pier = part!("brick/brick_halfcolumn_center");
    let crown = part!("cornice/cornice_metal_center");
    let guard = part!("trim/trim_wall_guard");
    let ac = air_conditioner()?;
    for side in (0..4).map(Facing) {
        for y in [3., 6., 9., 12.] {
            for x in [-4., 0., 4.] {
                b.place(&grid, side, [x, y, 6.])?;
            }
            for x in [-2., 2.] {
                b.place(&pier, side, [x, y, 6.01])?;
            }
        }
        for x in [-2., 2.] {
            b.place(&ac, side, [x, 15.08, 4.])?;
        }
        for x in BAYS {
            b.place(&guard, side, [x, 15., 6.])?;
        }
        for x in [-2., 2.] {
            b.place(&grid, side, [x, 15., 4.])?;
        }
        for x in [-3., -1., 1., 3.] {
            b.place(&crown, side, [x, 18., 4.])?;
        }
    }
    b.deck(3, 15.2)?;
    b.deck(2, 19.)?;
    b.finish()
}

/// Tall metal bays between continuous columns, topped by a brick service room.
pub(super) fn exchange() -> Result<ModelMesh, String> {
    let mut b = street_floor()?;
    let pane = part!("metal/metal_fullwindow");
    let base = part!("metal/metal_column_bottom");
    let shaft = part!("metal/metal_column_center");
    let cap = part!("metal/metal_column_top");
    let coping = part!("cornice/cornice_trim_center");
    let wall = part!("brick/brick_plain_3");
    let entry = part!("doorframe/doorframe_metal_single");
    let rim = part!("trim/trim_wall_guard");
    let ac = air_conditioner()?;
    let mut service = Part::default();
    for side in (0..4).map(Facing) {
        for x in BAYS {
            for y in [3., 6., 9.] {
                b.place(&pane, side, [x, y, 6.])?;
            }
            b.place(&coping, side, [x, 12., 6.])?;
        }
        for x in [-6., -2., 2.] {
            for (y, part) in [(0., &base), (3., &shaft), (6., &shaft), (9., &cap)] {
                b.place(part, side, [x, y, 6.])?;
            }
        }
        for x in [-1., 1.] {
            if side == Facing::SOUTH && x < 0. {
                service.place(&entry, side, [x, 0., 2.])?;
            } else {
                service.place(&wall, side, [x, 0., 2.])?;
                service.place(&ac, side, [x, 0.45, 2.])?;
            }
            service.place(&rim, side, [x, 3., 2.])?;
        }
    }
    b.deck(3, 13.)?;
    service.deck(1, 3.2)?;
    b.place(&service, Facing::SOUTH, [-2., 12.8, -2.])?;
    for x in [1., 2.4, 3.8] {
        for z in [-3., -2.45] {
            b.place(&ac, Facing::SOUTH, [x, 12.8, z])?;
        }
    }
    b.finish()
}
