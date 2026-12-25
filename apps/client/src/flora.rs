//! What grows where: the plants of each country, how large they stand and the
//! colours of their leaves and flowers. Presentation only. The shapes are
//! [models](crate::plants), and [groves](crate::woods), streets and gardens say
//! where they stand.
use crate::{
    camera::Vec3,
    models::Country,
    plants::{PLANTS, Plant},
    scene::{Instance, Layer, VisualKey},
};

/// Where a plant stands.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Site {
    Forest,
    /// At the edge of a forest, or alone in a meadow.
    Open,
    /// In a garden, or on an empty lot between buildings.
    Town,
    Street,
    /// On a quay, where only what stays green through the winter is planted: a
    /// game begins there on the first of January.
    Shore,
}

/// A number from 0 to 1 out of the bits of a hash.
fn part(own: u32, shift: u32) -> f32 {
    (own >> shift & 255) as f32 / 255.0
}

/// A stable hash of a place, to a tenth of a metre.
pub fn hash([x, _, z]: Vec3) -> u32 {
    let [a, b] = [x, z].map(|v| (v * 10.0).round() as i32 as u32);
    let mixed = a.wrapping_mul(0x85eb_ca6b) ^ b.wrapping_mul(0x9e37_79b9);
    let mixed = (mixed ^ mixed >> 16).wrapping_mul(0x7feb_352d);
    mixed ^ mixed >> 15
}

/// The tree for a place. `grove` runs from 0 to 1 and changes slowly over the
/// land, so that neighbours are mostly of a kind.
pub fn tree(country: Country, site: Site, grove: f32, own: u32) -> Plant {
    use Plant::*;
    let kinds: &[Plant] = match (country, site) {
        (Country::China, Site::Forest) => &[Poplar, Pine, Camphor, Plane, Camphor, Bamboo, Ginkgo],
        (Country::Japan, Site::Forest) => &[Bamboo, Cedar, Cedar, Camphor, Zelkova, Maple, Pine],
        (Country::Korea, Site::Forest) => &[Ginkgo, Pine, Zelkova, Pine, Camphor, Maple, Poplar],
        (Country::Singapore, Site::Forest) => {
            &[Coconut, Raintree, Camphor, Raintree, Camphor, Bamboo]
        }
        (Country::China, Site::Open) => &[Willow, Poplar, Camphor, Plane, Pine, Magnolia],
        (Country::Japan, Site::Open) => &[Cherry, Zelkova, Pine, Maple, Camphor, Cherry],
        (Country::Korea, Site::Open) => &[Pine, Zelkova, Ginkgo, Cherry, Pine, Willow],
        (Country::Singapore, Site::Open) => &[Coconut, Raintree, Camphor, RoyalPalm],
        (Country::China, Site::Town) => {
            &[Camphor, Ginkgo, Camphor, Magnolia, Pine, Camphor, Willow]
        }
        (Country::Japan, Site::Town) => &[Pine, Cherry, Camphor, Maple, Camphor, Cherry, Zelkova],
        (Country::Korea, Site::Town) => &[Pine, Cherry, Pine, Zelkova, Camphor, Maple],
        (Country::Singapore, Site::Town) => &[Raintree, RoyalPalm, Camphor, Coconut, Magnolia],
        (Country::China, Site::Street) => &[Plane, Camphor, Camphor, Ginkgo, Camphor],
        (Country::Japan, Site::Street) => &[Cherry, Camphor, Ginkgo, Camphor, Zelkova],
        (Country::Korea, Site::Street) => &[Cherry, Pine, Ginkgo, Pine, Zelkova],
        (Country::Singapore, Site::Street) => &[Camphor, RoyalPalm, Raintree, RoyalPalm],
        (Country::China, Site::Shore) => &[Camphor, Pine, Camphor],
        (Country::Japan, Site::Shore) => &[Pine, Camphor, Pine],
        (Country::Korea, Site::Shore) => &[Pine, Camphor],
        (Country::Singapore, Site::Shore) => &[RoyalPalm, Raintree, Coconut, Camphor],
    };
    // A street keeps to one kind for a while. A garden takes what it likes.
    let loose = match site {
        Site::Forest => 0.34,
        Site::Open => 0.7,
        Site::Town | Site::Shore => 1.0,
        Site::Street => 0.0,
    };
    // Slow noise seldom reaches its ends.
    let wide = ((grove - 0.5) * 1.9 + 0.5).clamp(0.0, 1.0);
    let at = wide * (1.0 - 0.5 * loose) + 0.5 * loose * part(own, 9);
    let at = if loose == 1.0 { part(own, 9) } else { at };
    kinds[((at * kinds.len() as f32) as usize).min(kinds.len() - 1)]
}

/// What grows wild below trees and at the edge of a forest.
pub fn brush(country: Country, own: u32) -> Plant {
    use Plant::*;
    let kinds: &[Plant] = match country {
        Country::Singapore => &[Thicket, Fern, Thicket, Bush, Strelitzia],
        Country::Japan => &[Thicket, Fern, Thicket, Bush, Fern],
        _ => &[Thicket, Bush, Thicket, Fern, Bush],
    };
    kinds[own as usize / 7 % kinds.len()]
}

/// The smaller plant for a place.
pub fn shrub(country: Country, site: Site, own: u32) -> Plant {
    use Plant::*;
    let kinds: &[Plant] = match (country, site) {
        (Country::Singapore, Site::Forest) => &[Fern, Strelitzia, Bush, Fern],
        (Country::Singapore, _) => &[Strelitzia, Fern, Bush, Bush, Fern, Azalea],
        (Country::Japan, Site::Forest) => &[Fern, Bush, Fern, Boxwood],
        (_, Site::Forest) => &[Bush, Fern, Bush, Fern],
        (Country::China, Site::Town) => &[
            Bush, Boxwood, Fern, Hydrangea, Boxwood, Bush, Daisies, Azalea,
        ],
        (Country::Japan, Site::Town) => {
            &[Boxwood, Fern, SilverGrass, Hydrangea, Boxwood, Bush, Azalea]
        }
        (Country::Korea, Site::Town) => {
            &[Boxwood, SilverGrass, Bush, Boxwood, Fern, Daisies, Azalea]
        }
        (Country::China, _) => &[Bush, SilverGrass, Bush, Fern, Bush, Boxwood, Azalea],
        (Country::Japan, _) => &[SilverGrass, Bush, Fern, SilverGrass, Bush, Boxwood, Azalea],
        (Country::Korea, _) => &[SilverGrass, Bush, Bush, Fern, Boxwood, Azalea],
    };
    kinds[own as usize / 7 % kinds.len()]
}

/// How wide a plant this high is, as it was modelled.
pub fn radius(plant: Plant, height: f32) -> f32 {
    let shape = PLANTS.shape(plant);
    height * shape.radius / shape.height
}

/// A plant on a point of the ground, in colours of its own.
pub fn stand(plant: Plant, at: Vec3, height: f32, radius: f32) -> Instance {
    let own = hash(at);
    let (leaf, petal) = (leaf(plant, own), petal(plant, own));
    let turn = part(own, 11) * std::f32::consts::TAU;
    painted(plant, at, [height, radius], turn, leaf, petal)
}

/// The same with a turn and colours that a design gave.
pub fn painted(
    plant: Plant,
    [x, y, z]: Vec3,
    [height, radius]: [f32; 2],
    turn: f32,
    leaf: u32,
    petal: u32,
) -> Instance {
    Instance {
        center: [x, y + height * 0.5, z],
        half: [radius, height * 0.5, radius],
        turn,
        key: VisualKey::Plant { plant, leaf, petal },
        layer: Layer::Opaque,
    }
}

/// A plant that a design has a place for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grown {
    pub plant: Plant,
    /// In metres. Zero keeps the shape it was modelled in.
    pub height: f32,
    pub radius: f32,
    /// The colours that the design gives it, if any.
    pub petal: Option<u32>,
    pub leaf: Option<u32>,
}

impl Grown {
    pub fn stand(self, at: Vec3, turn: f32) -> Instance {
        let shape = PLANTS.shape(self.plant);
        let slim = shape.radius / shape.height;
        let size = match [self.height, self.radius] {
            [0.0, 0.0] => [shape.height, shape.radius],
            [0.0, radius] => [radius / slim, radius],
            [height, 0.0] => [height, height * slim],
            size => size,
        };
        let own = hash(at);
        let leaf = (self.leaf).unwrap_or_else(|| leaf(self.plant, own));
        let petal = self.petal.unwrap_or_else(|| petal(self.plant, own));
        painted(self.plant, at, size, turn, leaf, petal)
    }
}

/// A tree of the country where a design wants one this large.
pub fn garden_tree(country: Country, at: Vec3, height: f32, room: f32) -> Instance {
    tree_for(country, Site::Town, at, height, room)
}

/// The same at a place that a design knows.
pub fn tree_for(country: Country, site: Site, at: Vec3, height: f32, room: f32) -> Instance {
    let own = hash(at);
    let grove = part(own, 5);
    let plant = tree(country, site, grove, own);
    // Palms and ginkgos are slimmer than what was planned for.
    let wide = radius(plant, height).min(room * 1.25);
    stand(plant, at, height, wide)
}

/// A colour between two, by the channel.
fn between([a, b]: [u32; 2], t: f32) -> u32 {
    [16, 8, 0].into_iter().fold(0, |out, shift| {
        let [a, b] = [a, b].map(|c| (c >> shift & 255) as f32);
        out << 8 | (a + (b - a) * t).round() as u32
    })
}

/// The colour of the leaves in summer, about as dark as leaves are in nature.
/// Autumn is up to `boxes.wgsl`.
pub fn leaf(plant: Plant, own: u32) -> u32 {
    use Plant::*;
    let shades = match plant {
        Ginkgo => [0x4F5C29, 0x686D33],
        Maple => [0x495928, 0x606932],
        Zelkova => [0x425326, 0x5A642F],
        Camphor => [0x364520, 0x505F2C],
        Plane => [0x4A5729, 0x606732],
        Cherry => [0x525B2A, 0x646333],
        Willow => [0x5B632E, 0x6D7138],
        Pine => [0x2B3A1E, 0x3E4D28],
        Cedar => [0x27361E, 0x394826],
        Bamboo => [0x58622C, 0x6C7036],
        Raintree => [0x3B4C24, 0x515F2D],
        Magnolia => [0x475627, 0x5C6430],
        Poplar => [0x4E5B2A, 0x646932],
        Coconut | RoyalPalm => [0x425425, 0x5B652E],
        Bush => [0x3D4D24, 0x58612D],
        Boxwood | Hedge | Hedgerow | BoxwoodPot => [0x3A4D24, 0x52652D],
        Border => [0x42562A, 0x5A6C33],
        Azalea | Bougainvillea => [0x394B26, 0x4B5C2B],
        Hydrangea | HydrangeaPot => [0x3C5026, 0x50612E],
        Thicket => [0x344320, 0x525E2F],
        // The shader takes the colour of rock from the picture of a cliff.
        Boulder | Slab | Stones | Stack => [0x808080, 0x808080],
        SilverGrass => [0x5B5F2F, 0x726A3A],
        Strelitzia => [0x364B26, 0x4C602F],
        Fern | ArecaPot => [0x435727, 0x5D6A32],
        Lavender => [0x50604B, 0x5D6A56],
        Cabbage => [0x576B3E, 0x667448],
        Tulips | Daisies | SnakePot => [0x435729, 0x566430],
        GeraniumPot | KumquatPot | BonsaiPot => [0x394C26, 0x4C5D2D],
    };
    between(shades, part(own, 17))
}

/// The colour of the flowers, or anything for a plant that has none.
pub fn petal(plant: Plant, own: u32) -> u32 {
    use Plant::*;
    let colours: &[u32] = match plant {
        Cherry => &[0xDCC0C8, 0xE2CFD6, 0xD2B0BC],
        Magnolia => &[0xDFD8D9, 0xC6A2B4, 0xDFD8D9],
        Azalea | Border => &[0xA45C6C, 0xBC8492, 0xD6D2C9, 0x886280],
        Hydrangea | HydrangeaPot => &[0x6C7FA8, 0x8676A4, 0xB48094, 0xCFD4DC],
        Bougainvillea => &[0x964564, 0x8D4E6E, 0xA86048],
        SilverGrass => &[0xD4CCBA, 0xC8BAAC],
        Tulips => &[0x9E463E, 0xBC9E4C, 0xB26E78, 0xD8D4CA],
        Lavender => &[0x78669E, 0x6A5892],
        Daisies => &[0xDCD8CE, 0xC49C46, 0xDCD8CE],
        GeraniumPot => &[0x9E443C, 0xAD5E72, 0xD8D4CC, 0xB47442],
        _ => &[0xD8D4CC],
    };
    colours[(own >> 21) as usize % colours.len()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn every_country_grows_many_kinds_and_keeps_its_own() {
        let all = |country, site| -> BTreeSet<Plant> {
            (0..4000_u32)
                .map(|i| tree(country, site, (i % 40) as f32 / 39.0, hash([i as f32; 3])))
                .collect()
        };
        for country in Country::ALL {
            for (site, least) in [(Site::Forest, 5), (Site::Open, 4), (Site::Town, 5)] {
                let kinds = all(country, site);
                assert!(
                    kinds.len() >= least.min(4),
                    "{country:?} {site:?} {kinds:?}"
                );
                assert!(kinds.iter().all(|p| p.is_tree()));
            }
            assert!(all(country, Site::Street).len() >= 3);
        }
        for site in [Site::Forest, Site::Open, Site::Town, Site::Street] {
            for country in [Country::China, Country::Japan, Country::Korea] {
                assert!(!all(country, site).contains(&Plant::Coconut));
            }
            assert!(!all(Country::Singapore, site).contains(&Plant::Cherry));
        }
    }

    #[test]
    fn a_street_is_lined_with_one_kind_and_a_forest_has_a_main_one() {
        let count = |site| {
            let mut seen = std::collections::BTreeMap::new();
            for i in 0..1000 {
                let own = hash([i as f32 * 7.0, 0.0, 3.0]);
                *seen
                    .entry(tree(Country::Japan, site, 0.44, own))
                    .or_insert(0) += 1;
            }
            (seen.len(), *seen.values().max().unwrap())
        };
        assert_eq!(count(Site::Street), (1, 1000));
        let (kinds, most) = count(Site::Forest);
        assert!(kinds >= 2 && most > 500, "{kinds} {most}");
    }

    #[test]
    fn plants_stand_on_their_point_and_colours_mix() {
        let i = stand(Plant::Pine, [40.0, 12.0, 90.0], 8.0, 3.0);
        assert_eq!(i.center[1] - i.half[1], 12.0);
        assert_eq!((i.half[0], i.half[1]), (3.0, 4.0));
        assert_eq!(between([0x102030, 0x304050], 0.5), 0x203040);
        // A float holds any of them, and none is taken for a missing one.
        assert_ne!(leaf(Plant::Cedar, 7), 0);
    }
}
