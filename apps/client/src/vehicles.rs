//! Vehicle models made by our own [Blender scripts](../../../tools/vehicles).
//! Each GLB holds one vehicle twice: in detail, and as a plain one for the
//! distance. A material names a surface class, and corners carry a colour and
//! how open they are to the sky. [Traffic](crate::traffic) says who drives what.
use std::{ops::Range, sync::LazyLock};

/// List every design once: its key and its file.
macro_rules! designs {
    ($($(#[$note:meta])* $vehicle:ident $file:literal,)*) => {
        /// Visual key of a vehicle. Presentation only.
        #[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, PartialOrd, Ord)]
        pub enum Vehicle {
            $($(#[$note])* $vehicle,)*
        }

        impl Vehicle {
            pub const ALL: [Vehicle; [$($file),*].len()] = [$(Self::$vehicle),*];

            fn file(self) -> &'static [u8] {
                match self {
                    $(Self::$vehicle => include_bytes!(concat!(
                        "../../../assets/runtime/vehicles/",
                        $file,
                        ".glb"
                    )),)*
                }
            }
        }
    };
}

designs! {
    // Private cars, which every country drives.
    Sedan "sedan",
    /// Long and dark, with chrome round its windows.
    Executive "executive",
    Hatch "hatch",
    Wagon "wagon",
    Crossover "crossover",
    /// A square off-roader with its spare wheel on the back.
    Suv "suv",
    Mpv "mpv",
    Coupe "coupe",
    Pickup "pickup",
    // From the nineties, and still about.
    SaloonOld "saloon_old",
    HatchOld "hatch_old",
    /// A long, low saloon of the last years.
    Fastback "fastback",
    /// The smallest car of those who have no [`Vehicle::Kei`].
    CityCar "city_car",
    Hybrid "hybrid",
    FamilySuv "family_suv",
    Electric "electric",
    // Work and service.
    Van "van",
    Minibus "minibus",
    /// With a high roof and a letter on its side.
    PostVan "post_van",
    Coach "coach",
    BoxTruck "box_truck",
    FridgeTruck "fridge_truck",
    /// For fuel.
    Tanker "tanker",
    /// It lifts pipes and bricks off its own deck.
    CraneTruck "crane_truck",
    /// It carries a car that broke down.
    TowTruck "tow_truck",
    Dump "dump",
    Mixer "mixer",
    /// It has a bare frame for a sea container, to a harbour or from there.
    ContainerLorry "container_lorry",
    Garbage "garbage",
    FireEngine "fire_engine",
    Ambulance "ambulance",
    Police "police",
    // Two wheels.
    Scooter "scooter",
    Motorbike "motorbike",
    /// A scooter with a delivery box.
    Courier "courier",
    Bicycle "bicycle",
    // China: bread vans and cargo tricycles.
    Microvan "microvan",
    Trike "trike",
    ChinaTaxi "taxi_china",
    ChinaBus "bus_china",
    // Japan: tiny cars, vans and trucks, square taxis.
    Kei "kei",
    KeiVan "kei_van",
    KeiTruck "kei_truck",
    JapanTaxi "taxi_japan",
    JapanBus "bus_japan",
    // South Korea: the one-ton truck.
    Flatbed "flatbed",
    KoreaTaxi "taxi_korea",
    KoreaBus "bus_korea",
    // Singapore: light lorries with a canopy, two-deck buses.
    Lorry "lorry",
    SingaporeTaxi "taxi_singapore",
    DoubleDecker "double_decker",
    // No vehicles, but what moves among them: the arm of a barrier, a sea container,
    // and of a crane in a harbour the trolley, the frame that takes hold of a
    // container, and a piece of the ropes that this hangs from.
    BarrierArm "barrier_arm",
    Container "container",
    Trolley "crane_trolley",
    Spreader "crane_spreader",
    Ropes "crane_ropes",
    // Of a tower crane the upper part, which turns on its mast: with a peak, flat, or
    // with a boom that rises. What runs along the jib, the hook, four metres of a rope,
    // what hangs from it, and the opening in a floor that it comes up through.
    Saddle "crane_saddle",
    FlatTop "crane_flat",
    Luffer "crane_luffer",
    Boom "crane_boom",
    Runner "crane_runner",
    Hook "crane_hook",
    Rope "crane_line",
    Rebar "load_rebar",
    Skip "load_skip",
    Girder "load_girder",
    Room "load_room",
    Opening "site_hatch",
    WideOpening "site_hatch_wide",
}

impl Vehicle {
    /// Two wheels keep to the edge of the lane.
    pub fn is_narrow(self) -> bool {
        matches!(
            self,
            Self::Scooter | Self::Motorbike | Self::Courier | Self::Bicycle | Self::Trike
        )
    }

    /// It may use the lanes for buses.
    pub fn is_bus(self) -> bool {
        use Vehicle::*;
        matches!(self, ChinaBus | JapanBus | KoreaBus | DoubleDecker)
    }
}

/// How the shader draws a surface, in the order it knows them. The first two
/// are multiplied by the two colours of each vehicle.
const CLASSES: [&str; 6] = ["paint", "band", "matte", "glass", "chrome", "lamp"];

/// A corner of a vehicle, or of [someone](crate::people).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct VehicleVertex {
    pub position: [f32; 3],
    /// Signed and normalized. The last byte is unused.
    pub normal: [i8; 4],
    /// Gamma-encoded colour, and how open the corner is to the sky in alpha.
    pub color: [u8; 4],
    /// Surface class.
    pub finish: [u8; 4],
}

/// One mesh in the buffers that all vehicles share.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub indices: Range<u32>,
    pub base: i32,
}

#[derive(Clone, Debug)]
pub struct Design {
    pub near: Part,
    pub far: Part,
    /// Metres from the middle to the side, the top and the nose.
    pub reach: [f32; 3],
}

/// Every vehicle, noses toward +Z and wheels on zero.
#[derive(Debug, Default)]
pub struct Fleet {
    pub vertices: Vec<VehicleVertex>,
    pub indices: Vec<u16>,
    designs: Vec<Design>,
}

impl Fleet {
    pub fn load() -> Result<Self, String> {
        let mut fleet = Self::default();
        for v in Vehicle::ALL {
            fleet
                .read(v.file())
                .map_err(|e| format!("{v:?}: {e}"))
                .map(|d| fleet.designs.push(d))?;
        }
        Ok(fleet)
    }

    /// A plain box for every vehicle, so traffic never depends on a file.
    fn boxes() -> Self {
        let mut fleet = Self::default();
        let reach = [0.85, 1.45, 2.1];
        let corner = |i: usize| [0, 1, 2].map(|a| if i >> a & 1 == 1 { 1.0_f32 } else { -1.0 });
        for i in 0..8 {
            let [x, y, z] = corner(i);
            let n = |v: f32| (v * 73.0) as i8;
            fleet.vertices.push(VehicleVertex {
                position: [x * reach[0], (y + 1.0) * 0.5 * reach[1], z * reach[2]],
                normal: [n(x), n(y), n(z), 0],
                color: [255; 4],
                finish: [0; 4],
            });
        }
        fleet.indices = vec![
            0, 4, 6, 0, 6, 2, 1, 3, 7, 1, 7, 5, 0, 1, 5, 0, 5, 4, 2, 6, 7, 2, 7, 3, 0, 2, 3, 0, 3,
            1, 4, 5, 7, 4, 7, 6,
        ];
        let part = Part {
            indices: 0..36,
            base: 0,
        };
        let design = Design {
            near: part.clone(),
            far: part,
            reach,
        };
        fleet.designs = vec![design; Vehicle::ALL.len()];
        fleet
    }

    pub fn design(&self, vehicle: Vehicle) -> &Design {
        &self.designs[vehicle as usize]
    }

    fn read(&mut self, bytes: &[u8]) -> Result<Design, String> {
        let gltf = gltf::Gltf::from_slice(bytes).map_err(|e| e.to_string())?;
        let blob = gltf.blob.as_deref().ok_or("no binary chunk")?;
        let mut reach = [0.0_f32; 3];
        let mut part = |name: &str| -> Result<Part, String> {
            let mesh = find(&gltf, name)?;
            let (base, first) = (self.vertices.len(), self.indices.len());
            for primitive in mesh.primitives() {
                self.add(&primitive, blob, base)?;
            }
            for v in &self.vertices[base..] {
                for (r, p) in reach.iter_mut().zip(v.position) {
                    *r = r.max(p.abs());
                }
            }
            Ok(Part {
                indices: first as u32..self.indices.len() as u32,
                base: base as i32,
            })
        };
        let (near, far) = (part("near")?, part("far")?);
        Ok(Design { near, far, reach })
    }

    fn add(&mut self, primitive: &gltf::Primitive, blob: &[u8], base: usize) -> Result<(), String> {
        let start = self.vertices.len() - base;
        let (mut own, indices) = corners(primitive, blob, &CLASSES)?;
        self.vertices.append(&mut own);
        for i in indices {
            self.indices
                .push(u16::try_from(start + i as usize).map_err(|_| "over 65,536 vertices")?);
        }
        Ok(())
    }
}

/// The mesh of a file's node of this name.
pub fn find<'a>(gltf: &'a gltf::Gltf, name: &str) -> Result<gltf::Mesh<'a>, String> {
    let node = gltf.nodes().find(|n| n.name() == Some(name));
    let mesh = node.and_then(|n| n.mesh());
    mesh.ok_or_else(|| format!("no mesh named {name:?}"))
}

/// The corners of a primitive and its indices into them. Its material is one of
/// the `classes`.
pub fn corners(
    primitive: &gltf::Primitive,
    blob: &[u8],
    classes: &[&str],
) -> Result<(Vec<VehicleVertex>, Vec<u32>), String> {
    if primitive.mode() != gltf::mesh::Mode::Triangles {
        return Err("non-triangle primitive".into());
    }
    let name = primitive.material().name().unwrap_or_default().to_owned();
    let class = classes.iter().position(|c| *c == name);
    let class = class.ok_or_else(|| format!("unknown material {name:?}"))? as u8;
    let reader = primitive.reader(|buffer| match buffer.source() {
        gltf::buffer::Source::Bin => Some(blob),
        gltf::buffer::Source::Uri(_) => None,
    });
    let positions = reader.read_positions().ok_or("missing positions")?;
    let normals = reader.read_normals().ok_or("missing normals")?;
    let colors = reader.read_colors(0).ok_or("missing colours")?;
    let byte = |v: f32| (v.clamp(0., 1.) * 255.).round() as u8;
    let vertices: Vec<VehicleVertex> = positions
        .zip(normals)
        .zip(colors.into_rgba_f32())
        .map(|((position, normal), [r, g, b, open])| {
            let [r, g, b] = [r, g, b].map(|v| byte(v.powf(1. / 2.2)));
            let [x, y, z] = normal.map(|v| (v * 127.).round() as i8);
            VehicleVertex {
                position,
                normal: [x, y, z, 0],
                color: [r, g, b, byte(open)],
                finish: [class, 0, 0, 0],
            }
        })
        .collect();
    let indices = reader.read_indices().ok_or("missing indices")?.into_u32();
    let indices: Vec<u32> = indices.collect();
    if indices.iter().any(|&i| i as usize >= vertices.len()) {
        return Err("index out of range".into());
    }
    Ok((vertices, indices))
}

/// Parsed once from the embedded files.
pub static FLEET: LazyLock<Fleet> = LazyLock::new(|| {
    Fleet::load().unwrap_or_else(|e| {
        eprintln!("vehicle models unavailable, drawing boxes: {e}");
        Fleet::boxes()
    })
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_vehicle_loads_and_fits_a_lane() {
        let fleet = Fleet::load().unwrap();
        let arm = fleet.design(Vehicle::BarrierArm).reach;
        assert!((3.0..=4.3).contains(&arm[2]), "it closes one lane: {arm:?}");
        let [side, top, nose] = fleet.design(Vehicle::Container).reach;
        let size = [side - 1.22, top - 2.59, nose - 3.03];
        assert!(size.iter().all(|off| off.abs() < 0.06), "{size:?}");
        for (rope, long) in [(Vehicle::Ropes, 3.0), (Vehicle::Rope, 4.0)] {
            let reach = fleet.design(rope).reach;
            assert!((reach[1] - long).abs() < 0.01, "{rope:?} {reach:?}");
        }
        let drive = |v: &Vehicle| *v < Vehicle::BarrierArm;
        for v in Vehicle::ALL.into_iter().filter(drive) {
            let Design { near, far, reach } = fleet.design(v);
            let [side, top, nose] = *reach;
            // A lane is 3.9 m wide. Mirrors may reach over its line.
            assert!((0.3..=1.5).contains(&side), "{v:?} {side}");
            assert!((1.2..=4.5).contains(&top), "{v:?} {top}");
            assert!((0.8..=6.4).contains(&nose), "{v:?} {nose}");
            assert_eq!(v.is_narrow(), side < 0.7, "{v:?}");
            assert!(far.indices.len() * 2 < near.indices.len(), "{v:?}");
            for part in [near, far] {
                let own = &fleet.indices[part.indices.start as usize..part.indices.end as usize];
                let used = own
                    .iter()
                    .map(|&i| fleet.vertices[part.base as usize + usize::from(i)]);
                let low = used.map(|v| v.position[1]).fold(f32::MAX, f32::min);
                assert!((-0.02..0.05).contains(&low), "{v:?} stands on the road");
            }
        }
    }

    #[test]
    fn vehicles_carry_paint_glass_and_wheels() {
        let fleet = Fleet::load().unwrap();
        for v in Vehicle::ALL.into_iter().filter(|v| *v < Vehicle::Container) {
            let part = &fleet.design(v).near;
            let own = &fleet.indices[part.indices.start as usize..part.indices.end as usize];
            let mut classes = [false; CLASSES.len()];
            for &i in own {
                let vertex = fleet.vertices[part.base as usize + usize::from(i)];
                classes[usize::from(vertex.finish[0])] = true;
            }
            assert!(classes[0] && classes[2] && classes[5], "{v:?} {classes:?}");
        }
    }

    #[test]
    fn boxes_stand_in_for_missing_files() {
        let fleet = Fleet::boxes();
        assert_eq!((fleet.vertices.len(), fleet.indices.len()), (8, 36));
        for v in Vehicle::ALL {
            assert_eq!(fleet.design(v).near, fleet.design(v).far);
        }
    }
}
