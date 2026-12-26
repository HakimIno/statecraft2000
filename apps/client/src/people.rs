//! Models of people made by our own [Blender scripts](../../../tools/people). Each GLB
//! holds one person three times: in detail, plainer, and for the distance. A material
//! names a surface class. Corners carry a colour, how open they are to the sky, and up to
//! four bones that move them. Recordings turn the bones, and all of them are worked out
//! once for [the shader](../boxes.wgsl), so someone in the streets is only a place and a
//! moment. [The crowd](crate::crowd) says who walks where, and how.
use crate::vehicles::{Part, corners, find};
use bytemuck::{Pod, Zeroable};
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

/// Bones of a skeleton. Everyone has the same, in this order from the pelvis. On the
/// last hangs what the right hand holds.
pub const BONES: usize = 22;
const HELD: usize = BONES - 1;

/// What someone can do, by the name of its recording.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Move {
    Walk,
    Run,
    /// Looks about.
    Stand,
    /// Puts their weight on the other leg.
    Shift,
    Wait,
    Dance,
    /// Speaks, with both hands.
    Talk,
    /// On a seat, with the hands on the legs or the arms on the knees.
    Sit,
    Lean,
    Sweep,
    Hammer,
    /// From a cup.
    Drink,
}

impl Move {
    pub const ALL: [Self; 12] = [
        Self::Walk,
        Self::Run,
        Self::Stand,
        Self::Shift,
        Self::Wait,
        Self::Dance,
        Self::Talk,
        Self::Sit,
        Self::Lean,
        Self::Sweep,
        Self::Hammer,
        Self::Drink,
    ];

    /// What they need for it.
    pub fn holds(self) -> Option<Thing> {
        match self {
            Self::Sweep => Some(Thing::Broom),
            Self::Hammer => Some(Thing::Hammer),
            Self::Drink => Some(Thing::Cup),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Walk => "walk",
            Self::Run => "run",
            Self::Stand => "stand",
            Self::Shift => "shift",
            Self::Wait => "wait",
            Self::Dance => "dance",
            Self::Talk => "talk",
            Self::Sit => "sit",
            Self::Lean => "lean",
            Self::Sweep => "sweep",
            Self::Hammer => "hammer",
            Self::Drink => "drink",
        }
    }
}

/// What someone has in the right hand.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Thing {
    Broom,
    Hammer,
    Cup,
}

impl Thing {
    pub const ALL: [Self; 3] = [Self::Broom, Self::Hammer, Self::Cup];

    fn name(self) -> &'static str {
        match self {
            Self::Broom => "broom",
            Self::Hammer => "hammer",
            Self::Cup => "cup",
        }
    }
}

/// Where a recording is in the table of poses. It ends as it began, and the moment after
/// its last is there once more.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Recording {
    first: u32,
    moments: u32,
    pub seconds: f32,
    /// Metres that they get on meanwhile.
    pub stride: f32,
}

/// Where a bone takes what hangs on it: the upper three rows of a matrix.
pub type Pose = [[f32; 4]; 3];

#[derive(Clone, Debug)]
pub struct Design {
    /// In detail, plainer, and for the distance.
    pub parts: [Part; 3],
    moves: [Option<Recording>; Move::ALL.len()],
}

impl Design {
    /// Nobody can do everything. Those who cannot dance or run stand or walk.
    pub fn recording(&self, what: Move) -> Recording {
        let own = |m: Move| self.moves[m as usize];
        let instead = match what {
            Move::Run => own(Move::Walk),
            _ => own(Move::Stand),
        };
        own(what).or(instead).unwrap_or(Recording {
            first: 0,
            moments: 0,
            seconds: 1.0,
            stride: 1.0,
        })
    }

    pub fn can(&self, what: Move) -> bool {
        self.moves[what as usize].is_some()
    }

    /// The row in the table of poses after so many rounds of a recording.
    pub fn moment(&self, what: Move, rounds: f32) -> f32 {
        let r = self.recording(what);
        let into = rounds.rem_euclid(1.0) * r.moments as f32;
        // Rounding must not lead into the next recording.
        r.first as f32 + into.min(r.moments as f32 - 0.004).max(0.0)
    }
}

/// Matches `PersonIn` in `boxes.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Corner {
    pub position: [f32; 3],
    /// Signed and normalized, with the surface class in the last byte.
    pub normal: [i8; 4],
    /// Gamma-encoded colour, and how open the corner is to the sky in alpha.
    pub color: [u8; 4],
    pub bones: [u8; 4],
    /// They add up to 255, and the first is the largest.
    pub shares: [u8; 4],
}

/// Everyone, facing +Z with their feet on zero.
#[derive(Debug, Default)]
pub struct People {
    pub vertices: Vec<Corner>,
    pub indices: Vec<u16>,
    /// Each moment of every recording has all [`BONES`].
    pub poses: Vec<Pose>,
    designs: Vec<Design>,
    things: Vec<Part>,
}

impl People {
    pub fn load() -> Result<Self, String> {
        let mut people = Self::default();
        for p in Person::ALL {
            let design = people.read(p.file()).map_err(|e| format!("{p:?}: {e}"))?;
            people.designs.push(design);
        }
        let things = include_bytes!("../../../assets/runtime/people/things.glb");
        let things = gltf::Gltf::from_slice(things).map_err(|e| e.to_string())?;
        let blob = things.blob.as_deref().ok_or("no things")?;
        for thing in Thing::ALL {
            let part = people.part(&things, blob, thing.name())?;
            people.things.push(part);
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
            parts: [part.clone(), part.clone(), part.clone()],
            moves: [None; Move::ALL.len()],
        };
        Self {
            designs: vec![design; Person::ALL.len()],
            things: vec![part; Thing::ALL.len()],
            ..Self::default()
        }
    }

    pub fn design(&self, person: Person) -> &Design {
        &self.designs[person as usize]
    }

    pub fn thing(&self, thing: Thing) -> &Part {
        &self.things[thing as usize]
    }

    fn read(&mut self, bytes: &[u8]) -> Result<Design, String> {
        let gltf = gltf::Gltf::from_slice(bytes).map_err(|e| e.to_string())?;
        let blob = gltf.blob.as_deref().ok_or("no binary chunk")?;
        let parts = [
            self.part(&gltf, blob, "near")?,
            self.part(&gltf, blob, "mid")?,
            self.part(&gltf, blob, "far")?,
        ];
        let skeleton = Skeleton::read(&gltf)?;
        let mut moves = [None; Move::ALL.len()];
        for what in Move::ALL {
            let Some(clip) = gltf.animations().find(|a| a.name() == Some(what.name())) else {
                continue;
            };
            let first = self.poses.len() / BONES;
            let seconds = skeleton.pose(&clip, blob, &mut self.poses)?;
            let node = format!("{} stride", what.name());
            let node = gltf.nodes().find(|n| n.name() == Some(&node));
            moves[what as usize] = Some(Recording {
                first: first as u32,
                moments: (self.poses.len() / BONES - first - 1) as u32,
                seconds,
                stride: node.map_or(0.0, |n| n.transform().decomposed().0[2]),
            });
        }
        use Move::{Shift, Stand, Talk, Wait, Walk};
        for what in [Walk, Stand, Shift, Wait, Talk] {
            if moves[what as usize].is_none() {
                return Err(format!("no recording named {:?}", what.name()));
            }
        }
        Ok(Design { parts, moves })
    }

    fn part(&mut self, gltf: &gltf::Gltf, blob: &[u8], name: &str) -> Result<Part, String> {
        let (base, first) = (self.vertices.len(), self.indices.len());
        for primitive in find(gltf, name)?.primitives() {
            let (own, indices) = corners(&primitive, blob, &CLASSES)?;
            let reader = primitive.reader(|_| Some(blob));
            let bones = reader.read_joints(0).map(|b| b.into_u16());
            let shares = reader.read_weights(0).map(|s| s.into_u8());
            let hung = match (bones, shares) {
                (Some(bones), Some(shares)) => bones.zip(shares).collect(),
                // All of a thing hangs on the hand.
                (None, None) => vec![([HELD as u16, 0, 0, 0], [255, 0, 0, 0]); own.len()],
                _ => return Err("missing bones".into()),
            };
            let start = self.vertices.len() - base;
            for (v, (bones, shares)) in own.into_iter().zip(hung) {
                if bones.iter().any(|&b| usize::from(b) >= BONES) {
                    return Err("a corner hangs on no bone".into());
                }
                let [x, y, z, _] = v.normal;
                self.vertices.push(Corner {
                    position: v.position,
                    normal: [x, y, z, v.finish[0] as i8],
                    color: v.color,
                    bones: bones.map(|b| b as u8),
                    shares,
                });
            }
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
    }
}

/// The bones of someone who stands still.
struct Skeleton {
    /// Nodes of the file.
    nodes: [usize; BONES],
    /// The place in the list of the bone that each hangs on, which comes before it.
    above: [Option<usize>; BONES],
    /// From the bone above, and from the ground.
    apart: [[f32; 3]; BONES],
    at: [[f32; 3]; BONES],
}

impl Skeleton {
    fn read(gltf: &gltf::Gltf) -> Result<Self, String> {
        let skin = gltf.skins().next().ok_or("no skeleton")?;
        let bones: Vec<gltf::Node> = skin.joints().collect();
        let nodes: Vec<usize> = bones.iter().map(gltf::Node::index).collect();
        let mut own = Self {
            nodes: nodes.as_slice().try_into().map_err(|_| "other bones")?,
            above: [None; BONES],
            apart: [[0.0; 3]; BONES],
            at: [[0.0; 3]; BONES],
        };
        for (k, bone) in bones.iter().enumerate() {
            for child in bone.children() {
                let child = nodes.iter().position(|&n| n == child.index());
                own.above[child.ok_or("a bone outside the skeleton")?] = Some(k);
            }
        }
        for (k, bone) in bones.iter().enumerate() {
            own.apart[k] = bone.transform().decomposed().0;
            own.at[k] = own.apart[k];
            if let Some(up) = own.above[k] {
                if up >= k {
                    return Err("bones out of order".into());
                }
                own.at[k] = add(own.at[up], own.apart[k]);
            }
        }
        // What they hold has a zero of its own, in the hand.
        own.at[HELD] = [0.0; 3];
        Ok(own)
    }

    /// Work out every moment of a recording. Returns how many seconds it lasts.
    fn pose(
        &self,
        clip: &gltf::Animation,
        blob: &[u8],
        out: &mut Vec<Pose>,
    ) -> Result<f32, String> {
        use gltf::animation::util::ReadOutputs;
        let mut turns: [Vec<[f32; 4]>; BONES] = std::array::from_fn(|_| Vec::new());
        let (mut hips, mut seconds) = (Vec::new(), 0.0f32);
        for channel in clip.channels() {
            let bone = channel.target().node().index();
            let bone = self.nodes.iter().position(|&n| n == bone);
            let bone = bone.ok_or("a recording of no bone")?;
            let reader = channel.reader(|_| Some(blob));
            let times = reader.read_inputs().ok_or("missing moments")?;
            seconds = times.fold(seconds, f32::max);
            match reader.read_outputs().ok_or("missing turns")? {
                ReadOutputs::Rotations(r) => turns[bone] = r.into_f32().collect(),
                ReadOutputs::Translations(t) if bone == 0 => hips = t.collect(),
                _ => return Err("a bone that grows or slides".into()),
            }
        }
        let moments = hips.len();
        if moments < 2 || turns.iter().any(|t| t.len() != moments) {
            return Err("a recording with gaps".into());
        }
        for (m, &hip) in hips.iter().enumerate() {
            let mut turned = [[[0.0f32; 3]; 3]; BONES];
            let mut at = [[0.0f32; 3]; BONES];
            for k in 0..BONES {
                let own = matrix(turns[k][m]);
                (turned[k], at[k]) = match self.above[k] {
                    None => (own, hip),
                    Some(up) => (
                        times(&turned[up], &own),
                        add(at[up], turn(&turned[up], self.apart[k])),
                    ),
                };
                // Corners are where they are while the bones rest.
                let back = turn(&turned[k], self.at[k]);
                out.push(std::array::from_fn(|r| {
                    let [x, y, z] = turned[k][r];
                    [x, y, z, at[k][r] - back[r]]
                }));
            }
        }
        Ok(seconds)
    }
}

type Turn = [[f32; 3]; 3];

fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + b[i])
}

fn turn(m: &Turn, v: [f32; 3]) -> [f32; 3] {
    m.map(|row| row[0] * v[0] + row[1] * v[1] + row[2] * v[2])
}

fn times(a: &Turn, b: &Turn) -> Turn {
    a.map(|row| std::array::from_fn(|c| (0..3).map(|k| row[k] * b[k][c]).sum()))
}

fn matrix(q: [f32; 4]) -> Turn {
    let long = q.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6);
    let [x, y, z, w] = q.map(|v| v / long);
    [
        [
            1. - 2. * (y * y + z * z),
            2. * (x * y - z * w),
            2. * (x * z + y * w),
        ],
        [
            2. * (x * y + z * w),
            1. - 2. * (x * x + z * z),
            2. * (y * z - x * w),
        ],
        [
            2. * (x * z - y * w),
            2. * (y * z + x * w),
            1. - 2. * (x * x + y * y),
        ],
    ]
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

    impl People {
        /// Where a corner is at a moment, as the shader places it.
        fn moved(&self, moment: usize, at: [f32; 3], bones: [u8; 4], shares: [u8; 4]) -> [f32; 3] {
            let mut out = [0.0; 3];
            for (bone, share) in bones.into_iter().zip(shares) {
                let pose = &self.poses[moment * BONES + usize::from(bone)];
                for (sum, row) in out.iter_mut().zip(pose) {
                    let along = row[0] * at[0] + row[1] * at[1] + row[2] * at[2] + row[3];
                    *sum += along * f32::from(share) / 255.0;
                }
            }
            out
        }

        fn corners(&self, part: &Part) -> Vec<Corner> {
            let own = &self.indices[part.indices.start as usize..part.indices.end as usize];
            own.iter()
                .map(|&i| self.vertices[part.base as usize + usize::from(i)])
                .collect()
        }
    }

    #[test]
    fn everyone_loads_and_stands_on_the_ground() {
        let people = &People::load().unwrap();
        for p in Person::ALL {
            let design = people.design(p);
            let [near, mid, far] = &design.parts;
            assert!(mid.indices.len() * 3 < near.indices.len(), "{p:?}");
            assert!(far.indices.len() * 2 < mid.indices.len(), "{p:?}");
            for part in &design.parts {
                let own = people.corners(part);
                let up = |v: &Corner| v.position[1];
                let low = own.iter().map(up).fold(f32::MAX, f32::min);
                let top = own.iter().map(up).fold(f32::MIN, f32::max);
                assert!((-0.02..0.02).contains(&low), "{p:?} stands at {low}");
                assert!((1.1..1.95).contains(&top), "{p:?} is {top} m tall");
                for v in &own {
                    let all: u32 = v.shares.iter().map(|&s| u32::from(s)).sum();
                    assert_eq!(all, 255, "{p:?}");
                }
                // Skin and clothes can be told apart. From afar a hat hides the hair.
                for class in [1, 2, 3] {
                    let worn = own.iter().any(|v| v.normal[3] == class);
                    let name = CLASSES[class as usize];
                    assert!(worn || class == 2 && part != near, "{p:?} lacks {name}");
                }
            }
        }
    }

    #[test]
    fn feet_stay_on_the_ground_and_do_not_slide() {
        let people = &People::load().unwrap();
        for p in Person::ALL {
            let walk = people.design(p).recording(Move::Walk);
            // All that touches the ground when they stand.
            let mut soles = people.corners(&people.design(p).parts[0]);
            soles.retain(|v| v.position[1] < 0.006);
            assert!(soles.len() > 40, "{p:?}");
            let at = |v: &Corner, m: u32| {
                let moment = (walk.first + m) as usize;
                let [x, y, z] = people.moved(moment, v.position, v.bones, v.shares);
                [x, y, z + m as f32 / walk.moments as f32 * walk.stride]
            };
            for m in 0..walk.moments {
                let (mut held, mut low) = (f32::MAX, f32::MAX);
                for v in &soles {
                    let (a, b) = (at(v, m), at(v, m + 1));
                    assert!(a[1] > -0.03, "{p:?} digs in by {} m", a[1]);
                    low = low.min(a[1]);
                    if a[1].max(b[1]) < 0.02 {
                        held = held.min((a[0] - b[0]).hypot(a[2] - b[2]));
                    }
                }
                assert!(held < 0.008, "{p:?} slides {held} m at {m}");
                assert!(low < 0.006, "{p:?} floats {low} m above the ground at {m}");
            }
        }
    }

    #[test]
    fn no_garment_tears_as_someone_moves() {
        let people = &People::load().unwrap();
        for p in Person::ALL {
            let design = people.design(p);
            for r in Move::ALL.map(|m| design.recording(m)) {
                for (k, part) in design.parts.iter().enumerate() {
                    let own = people.corners(part);
                    for step in 0..6 {
                        let moment = (r.first + r.moments * step / 6) as usize;
                        for three in own.as_chunks::<3>().0 {
                            let now =
                                three.map(|v| people.moved(moment, v.position, v.bones, v.shares));
                            for (i, j) in [(0, 1), (1, 2), (2, 0)] {
                                let long = |a: [f32; 3], b: [f32; 3]| {
                                    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>().sqrt()
                                };
                                let rest = long(three[i].position, three[j].position);
                                let grown = long(now[i], now[j]) - rest;
                                let most = [0.16, 0.22, 0.30][k];
                                assert!(grown < most, "{p:?} tears by {grown} m, level {k}");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn recordings_end_as_they_began() {
        let people = &People::load().unwrap();
        for p in Person::ALL {
            let design = people.design(p);
            for r in Move::ALL.map(|m| design.recording(m)) {
                let of = |m: u32| &people.poses[(r.first + m) as usize * BONES..][..BONES];
                for (a, b) in of(0).iter().zip(of(r.moments)) {
                    let off = a.as_flattened().iter().zip(b.as_flattened());
                    assert!(off.map(|(a, b)| (a - b).abs()).all(|d| d < 0.002), "{p:?}");
                }
                assert!((0.4..8.0).contains(&r.seconds), "{p:?} {}", r.seconds);
            }
            for rounds in [0.0, 0.5, 0.999_999_9, 7.0, 12_345.678, -0.1] {
                for m in Move::ALL {
                    let (r, at) = (design.recording(m), design.moment(m, rounds));
                    let into = at - r.first as f32;
                    assert!(
                        (0.0..r.moments as f32).contains(&into),
                        "{p:?} {m:?} {into}"
                    );
                }
            }
        }
    }

    #[test]
    fn without_files_nobody_is_drawn() {
        let nobody = People::nobody();
        for p in Person::ALL {
            let design = nobody.design(p);
            assert!(design.parts.iter().all(|part| part.indices.is_empty()));
            assert_eq!(design.moment(Move::Dance, 0.7), 0.0);
        }
    }
}
