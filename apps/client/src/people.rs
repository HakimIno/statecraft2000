//! Models of people made by our own [Blender scripts](../../../tools/people).
//! Each GLB holds one person twice: in detail, and as a plain one for the
//! distance. A material names a surface class. Corners carry a colour, how open
//! they are to the sky, and the limb they belong to with their place along it.
//! [The crowd](crate::crowd) says who walks where, and how.
use crate::vehicles::{Part, VehicleVertex, corners, find};
use std::sync::LazyLock;

/// List every design once: its key and its file.
macro_rules! designs {
    ($($(#[$note:meta])* $person:ident $file:literal,)*) => {
        /// Visual key of a person. Presentation only.
        #[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, PartialOrd, Ord)]
        pub enum Person {
            $($(#[$note])* $person,)*
        }

        impl Person {
            pub const ALL: [Person; [$($file),*].len()] = [$(Self::$person),*];

            fn file(self) -> &'static [u8] {
                match self {
                    $(Self::$person => include_bytes!(concat!(
                        "../../../assets/runtime/people/",
                        $file,
                        ".glb"
                    )),)*
                }
            }
        }
    };
}

designs! {
    /// In a hooded jumper, with a backpack.
    Student "student",
    /// In a suit, with a briefcase.
    Clerk "clerk",
    Casual "casual",
    /// Reads a phone.
    Engineer "engineer",
    /// In a quilted jacket and a cap.
    Puffer "puffer",
    /// In a helmet and a bright vest.
    Builder "builder",
    Grandfather "grandfather",
    Dress "dress",
    /// In a blazer, with a handbag.
    Manager "manager",
    /// In a long coat.
    Trench "trench",
    /// In a wide jumper and a pleated skirt, with a cloth bag.
    Jumper "jumper",
    Runner "runner",
    /// In wide trousers and a straw hat.
    Gardener "gardener",
    Grandmother "grandmother",
    Schoolgirl "schoolgirl",
    Schoolboy "schoolboy",
}

/// How the shader paints a surface, in the order it knows them. The first keeps
/// its own colour and the others take one from each person.
const CLASSES: [&str; 5] = ["own", "skin", "hair", "top", "bottom"];

/// Heights in metres at which the limbs turn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Joints {
    pub hip: f32,
    pub knee: f32,
    pub ankle: f32,
    pub shoulder: f32,
    pub elbow: f32,
}

#[derive(Clone, Debug)]
pub struct Design {
    pub near: Part,
    pub far: Part,
    pub joints: Joints,
}

/// Everyone, facing +Z with their feet on zero. The second and third byte of a
/// corner's finish are its limb and, in 85ths, how far down the joints of it the
/// corner hangs: up to 1 with the first joint, then the second, then the last.
#[derive(Debug, Default)]
pub struct People {
    pub vertices: Vec<VehicleVertex>,
    pub indices: Vec<u16>,
    designs: Vec<Design>,
}

impl People {
    pub fn load() -> Result<Self, String> {
        let mut people = Self::default();
        for p in Person::ALL {
            let design = people.read(p.file()).map_err(|e| format!("{p:?}: {e}"))?;
            people.designs.push(design);
        }
        Ok(people)
    }

    /// Nobody to see, so the streets never depend on a file.
    fn nobody() -> Self {
        let part = Part {
            indices: 0..0,
            base: 0,
        };
        let design = Design {
            near: part.clone(),
            far: part,
            joints: Joints {
                hip: 0.9,
                knee: 0.5,
                ankle: 0.1,
                shoulder: 1.4,
                elbow: 1.1,
            },
        };
        Self {
            designs: vec![design; Person::ALL.len()],
            ..Self::default()
        }
    }

    pub fn design(&self, person: Person) -> &Design {
        &self.designs[person as usize]
    }

    fn read(&mut self, bytes: &[u8]) -> Result<Design, String> {
        let gltf = gltf::Gltf::from_slice(bytes).map_err(|e| e.to_string())?;
        let blob = gltf.blob.as_deref().ok_or("no binary chunk")?;
        let mut part = |name: &str| -> Result<Part, String> {
            let (base, first) = (self.vertices.len(), self.indices.len());
            for primitive in find(&gltf, name)?.primitives() {
                let (mut own, indices) = corners(&primitive, blob, &CLASSES)?;
                let reader = primitive.reader(|_| Some(blob));
                let limbs = reader.read_tex_coords(0).ok_or("missing limbs")?.into_f32();
                for (v, [limb, along]) in own.iter_mut().zip(limbs) {
                    v.finish[1] = (limb * 8.0).round() as u8;
                    v.finish[2] = (along * 4.0 * 85.0).round() as u8;
                }
                let start = self.vertices.len() - base;
                self.vertices.append(&mut own);
                for i in indices {
                    let index = u16::try_from(start + i as usize);
                    self.indices
                        .push(index.map_err(|_| "over 65,536 vertices")?);
                }
            }
            Ok(Part {
                indices: first as u32..self.indices.len() as u32,
                base: base as i32,
            })
        };
        let (near, far) = (part("near")?, part("far")?);
        let height = |name: &str| {
            let node = gltf.nodes().find(|n| n.name() == Some(name));
            let node = node.ok_or_else(|| format!("no joint named {name:?}"))?;
            Ok::<f32, String>(node.transform().decomposed().0[1])
        };
        Ok(Design {
            near,
            far,
            joints: Joints {
                hip: height("hip")?,
                knee: height("knee")?,
                ankle: height("ankle")?,
                shoulder: height("shoulder")?,
                elbow: height("elbow")?,
            },
        })
    }
}

/// Parsed once from the embedded files.
pub static PEOPLE: LazyLock<People> = LazyLock::new(|| {
    People::load().unwrap_or_else(|e| {
        eprintln!("models of people unavailable, the streets stay empty: {e}");
        People::nobody()
    })
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everyone_loads_and_stands_on_the_ground() {
        let people = People::load().unwrap();
        for p in Person::ALL {
            let Design { near, far, joints } = people.design(p);
            assert!(far.indices.len() * 3 < near.indices.len(), "{p:?}");
            let j = joints;
            assert!(0.0 < j.ankle && j.ankle < j.knee && j.knee < j.hip);
            assert!(j.hip < j.elbow && j.elbow < j.shoulder, "{p:?} {j:?}");
            for part in [near, far] {
                let own = &people.indices[part.indices.start as usize..part.indices.end as usize];
                let own: Vec<_> = own
                    .iter()
                    .map(|&i| people.vertices[part.base as usize + usize::from(i)])
                    .collect();
                let up = |v: &VehicleVertex| v.position[1];
                let low = own.iter().map(up).fold(f32::MAX, f32::min);
                let top = own.iter().map(up).fold(f32::MIN, f32::max);
                assert!((-0.02..0.02).contains(&low), "{p:?} stands at {low}");
                assert!((1.1..1.95).contains(&top), "{p:?} is {top} m tall");
                assert!(j.shoulder < top - 0.2);
                // Both arms and legs move, and every joint has corners to bend.
                for limb in 1..=4 {
                    let hangs = own.iter().filter(|v| v.finish[1] == limb);
                    let most = hangs.map(|v| v.finish[2]).max();
                    assert!(
                        most >= Some(if limb < 3 { 255 } else { 170 }),
                        "{p:?} {limb}"
                    );
                }
                assert!(own.iter().all(|v| v.finish[1] <= 4));
                // Skin and clothes can be told apart. From afar a hat hides the hair.
                for class in [1, 2, 3] {
                    let worn = own.iter().any(|v| v.finish[0] == class);
                    let name = CLASSES[usize::from(class)];
                    assert!(worn || class == 2 && part == far, "{p:?} lacks {name}");
                }
                // A sleeve that is sewn to the body would tear when the arm
                // lifts. Plain models are too coarse to tell.
                for corners in own.as_chunks::<3>().0.iter().filter(|_| part == near) {
                    let forearm = |v: &VehicleVertex| v.finish[1] > 2 && v.finish[2] > 128;
                    let some = corners.iter().any(forearm);
                    assert!(!some || corners.iter().all(|v| v.finish[1] > 2), "{p:?}");
                }
            }
        }
    }

    #[test]
    fn without_files_nobody_is_drawn() {
        let nobody = People::nobody();
        for p in Person::ALL {
            assert!(nobody.design(p).near.indices.is_empty());
        }
    }
}
