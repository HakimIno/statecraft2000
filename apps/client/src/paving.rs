//! What the ground that people walk and drive on is made of, street by street and yard
//! by yard. In most places somebody just poured concrete, some time ago. No rule of the
//! game follows from it.
use crate::{flora, models::Country, roads::V2};
use game_core::road::RoadKind;

/// The shader knows them by their numbers.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum Finish {
    /// Concrete without a pattern.
    #[default]
    Poured,
    Tar,
    /// The blocks or slabs that the country lays.
    Blocks,
    /// Loose stones.
    Gravel,
}

/// How it is used, which shows in how it wears.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum Wear {
    /// A sidewalk or a whole lot.
    #[default]
    Even,
    /// A strip that grass creeps over from both sides.
    Strip,
    /// The same with wheels on it.
    Drive,
    /// Wheels run on it, through a yard that is paved as well.
    Tracks,
}

/// Ground that was paved in one go.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct Paving {
    pub finish: Finish,
    /// From 0, which is new, to 3.
    pub age: u8,
    /// A number below 16 that tells it from the next.
    pub own: u8,
    pub wear: Wear,
    /// Which sides end on land that is not paved with it, where soil and grass come
    /// over them: a sum of [`Self::EAST`], [`Self::WEST`] and [`Self::BEHIND`].
    pub open: u8,
}

/// The ground within the walls of a garden: a lawn that somebody keeps, and beds of soil
/// along the walls.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct Garden {
    /// Plain, good or fine, from 1 to 3.
    pub care: u8,
    /// Mown along the street instead of toward it.
    pub along: bool,
    /// Which sides have a bed: a sum of [`Paving::EAST`], [`Paving::WEST`],
    /// [`Paving::BEHIND`] and [`Self::FRONT`].
    pub beds: u8,
}

impl Garden {
    pub const FRONT: u8 = 8;

    /// Metres from the edge of the lot to the end of the beds, by how well the garden is
    /// kept. Matches `BEDS` in `boxes.wgsl`.
    pub fn bed(care: u8) -> f32 {
        [0.75, 1.05, 1.30][usize::from(care.clamp(1, 3) - 1)]
    }

    /// All of it in one number, as the shader has it.
    pub fn code(self) -> u16 {
        u16::from(self.care) | u16::from(self.along) << 2 | u16::from(self.beds) << 3
    }
}

/// Metres of a quarter, where streets of a kind were paved in the same years.
const QUARTER: f32 = 200.0;

/// Of a hundred streets of a kind, how many have sidewalks of plain concrete and how
/// many of tar. The others have blocks.
fn shares(kind: RoadKind, country: Country) -> [u32; 2] {
    use RoadKind::*;
    let [poured, tar] = match kind {
        Market => return [0, 0],
        Path | Track | Lane => [72, 28],
        Street | OneWay => [74, 18],
        Avenue | OneWayAvenue | BusAvenue => [50, 10],
        Green | ParkAvenue | Boulevard => [36, 4],
        Expressway | Carriageway | Ramp => [100, 0],
    };
    match country {
        // Heat and rain are hard on tar.
        Country::Singapore => [(poured + tar + 100) / 2, 0],
        Country::Japan => [poured - poured / 3, tar + poured / 3],
        Country::China | Country::Korea => [poured, tar],
    }
}

impl Paving {
    pub const EAST: u8 = 1;
    pub const WEST: u8 = 2;
    pub const BEHIND: u8 = 4;

    /// From a stable number, whose lowest bits choose the finish.
    fn new(toss: u32, [poured, tar, blocks]: [u32; 3]) -> Self {
        let finish = match toss % 100 {
            n if n < poured => Finish::Poured,
            n if n < poured + tar => Finish::Tar,
            n if n < poured + tar + blocks => Finish::Blocks,
            _ => Finish::Gravel,
        };
        Self {
            finish,
            // Little of a town is new.
            age: [0, 1, 1, 2, 2, 2, 3, 3][(toss >> 12) as usize % 8],
            own: (toss >> 16) as u8 % 16,
            wear: Wear::Even,
            open: 0,
        }
    }

    /// The sidewalks of a street with its middle `at` some place, which runs `way`.
    pub fn street(kind: RoadKind, country: Country, at: V2, way: V2) -> Self {
        let [x, z] = at.map(|v| (v / QUARTER).floor());
        // Streets that cross differ.
        let across = f32::from(u8::from(way[0].abs() > way[1].abs()));
        let toss = flora::hash([x + 100.0 * f32::from(kind as u8), 0.0, z + 100.0 * across]);
        let [poured, tar] = shares(kind, country);
        Self::new(toss, [poured, tar, 100 - poured - tar])
    }

    /// A lot around a building that has no garden.
    pub fn lot(at: V2) -> Self {
        Self::new(flora::hash([at[0], 0.0, at[1]]), [70, 18, 12])
    }

    /// Where the cars of a house stand and drive.
    pub fn drive(country: Country, [x, z]: V2) -> Self {
        let [tar, gravel] = match country {
            Country::China | Country::Korea => [8, 6],
            Country::Japan => [12, 16],
            Country::Singapore => [0, 4],
        };
        Self::new(flora::hash([z, 0.0, x]), [100 - tar - gravel, tar, 0])
    }

    /// The way to a door through a garden.
    pub fn path(at: V2) -> Self {
        Self::new(flora::hash([at[0], 0.0, at[1]]), [100, 0, 0]).worn(Wear::Strip)
    }

    /// The strip along the walls of a house that keeps rain off them: stones or
    /// concrete, never lawn.
    pub fn foot(country: Country, [x, z]: V2) -> Self {
        let poured = match country {
            Country::China => 85,
            Country::Japan => 40,
            Country::Korea => 65,
            Country::Singapore => 100,
        };
        let own = Self::new(flora::hash([x, 1.0, z]), [poured, 0, 0]).worn(Wear::Strip);
        // It runs around the house, so it is one that the shader draws no joints on.
        let plain = [0, 1, 6, 7, 11, 12][usize::from(own.own) % 6];
        Self { own: plain, ..own }
    }

    pub fn worn(self, wear: Wear) -> Self {
        Self { wear, ..self }
    }

    /// All of it in one number below 8192, as the shader has it.
    pub fn code(self) -> u16 {
        let own = u16::from(self.age) << 2 | u16::from(self.own) << 4;
        self.finish as u16 | own | (self.wear as u16) << 8 | u16::from(self.open) << 10
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn places() -> impl Iterator<Item = V2> {
        (0..1600).map(|i| [(i % 40) as f32 * 210.0, (i / 40) as f32 * 230.0])
    }

    /// Of a hundred, how many have each finish.
    fn count(all: impl Iterator<Item = Paving>) -> [usize; 4] {
        let mut out = [0; 4];
        let mut sum = 0;
        for own in all {
            assert!(own.age < 4 && own.own < 16);
            out[own.finish as usize] += 1;
            sum += 1;
        }
        out.map(|n| (n * 100 + sum / 2) / sum)
    }

    #[test]
    fn most_streets_have_plain_ground_and_none_is_all_blocks() {
        for country in Country::ALL {
            let all =
                |kind| count(places().map(|at| Paving::street(kind, country, at, [1.0, 0.0])));
            let [poured, tar, blocks, gravel] = all(RoadKind::Street);
            assert!(poured + tar >= 85, "{country:?} {blocks}");
            assert!((2..=15).contains(&blocks), "{country:?} {blocks}");
            assert_eq!(gravel, 0);
            assert_eq!(tar == 0, country == Country::Singapore);
            assert_eq!(all(RoadKind::Lane)[2], 0, "{country:?}");
            assert!(all(RoadKind::Boulevard)[2] > blocks, "{country:?}");
            assert_eq!(all(RoadKind::Market), [0, 0, 100, 0]);
        }
    }

    #[test]
    fn no_house_has_a_pattern_before_its_door() {
        for country in Country::ALL {
            let drives = || places().map(|at| Paving::drive(country, at));
            let [poured, _, blocks, gravel] = count(drives());
            assert_eq!(blocks, 0);
            assert!(poured >= 65 && gravel > 0, "{country:?} {poured} {gravel}");
            assert_eq!(count(places().map(Paving::path)), [100, 0, 0, 0]);
            // Neighbours differ.
            let mut looks = BTreeMap::new();
            for drive in drives() {
                *looks.entry(drive.code()).or_insert(0) += 1;
            }
            assert!(
                looks.len() > 60 && looks.values().all(|&n| n < 80),
                "{looks:?}"
            );
        }
    }

    #[test]
    fn a_street_keeps_its_ground_when_it_is_cut() {
        let look = |x| Paving::street(RoadKind::Street, Country::Japan, [x, 910.0], [1.0, 0.1]);
        assert_eq!(look(1010.0), look(1150.0));
        let crossing = Paving::street(
            RoadKind::Street,
            Country::Japan,
            [1010.0, 910.0],
            [0.1, 1.0],
        );
        assert_ne!(look(1010.0), crossing);
    }

    #[test]
    fn the_shader_reads_the_same_numbers() {
        let wgsl = include_str!("boxes.wgsl");
        let number = |name: &str| {
            let rest = wgsl.split(&format!("const {name}: u32 = ")).nth(1).unwrap();
            rest.split("u;").next().unwrap().parse::<u16>().unwrap()
        };
        for (name, finish) in [
            ("POURED", Finish::Poured),
            ("TAR", Finish::Tar),
            ("BLOCKS", Finish::Blocks),
            ("LOOSE", Finish::Gravel),
        ] {
            assert_eq!(number(name), finish as u16);
        }
        for (name, wear) in [
            ("STRIP", Wear::Strip),
            ("DRIVE", Wear::Drive),
            ("TRACKS", Wear::Tracks),
        ] {
            assert_eq!(number(name), wear as u16);
        }
        for (name, side) in [
            ("EAST", Paving::EAST),
            ("WEST", Paving::WEST),
            ("BEHIND", Paving::BEHIND),
            ("AHEAD", Garden::FRONT),
        ] {
            assert_eq!(number(name), u16::from(side));
        }
        let beds = [1, 2, 3]
            .map(|care| format!("{:.2}", Garden::bed(care)))
            .join(", ");
        assert!(wgsl.contains(&format!("const BEDS: vec3<f32> = vec3({beds});")));
        let most = Paving {
            finish: Finish::Gravel,
            age: 3,
            own: 15,
            wear: Wear::Tracks,
            open: Paving::EAST | Paving::WEST | Paving::BEHIND,
        };
        assert_eq!(most.code(), 8191);
        assert_eq!(Paving::default().code(), 0);
    }
}
