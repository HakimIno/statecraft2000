//! The registry of goods, from `content/resources.toml`. It tells what a good
//! is, and never how much of it anyone has.
use game_core::{ResourceId, grid::CELL_METRES};
use serde::Deserialize;
use std::sync::LazyLock;

/// The goods of the game.
pub static RESOURCES: LazyLock<Registry> = LazyLock::new(|| {
    Registry::read(include_str!("../../../content/resources.toml")).expect("a bundled registry")
});

/// Metres along a side of the map.
const MAP_METRES: u32 = game_core::grid::CELLS_PER_SIDE * CELL_METRES;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    /// As the land gives it.
    Raw,
    Fuel,
    /// Made to build with.
    Material,
    /// What people need every day.
    Provision,
    /// What they buy besides.
    Goods,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Unit {
    CubicMetre,
    Tonne,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Resource {
    #[serde(deserialize_with = "resource_id")]
    pub id: ResourceId,
    /// Its name in content files and in the texts of the client.
    pub key: String,
    pub category: Category,
    pub unit: Unit,
    /// What a unit is worth where nothing else sets a price.
    pub value_minor: u64,
    pub renewable: bool,
}

/// How the land is surveyed for what it holds.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SurveyRules {
    pub cell_metres: u32,
    pub minerals: Vec<Mineral>,
}

/// Where a mineral lies.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Mineral {
    /// The key of the good.
    pub resource: String,
    /// How much the ground around rises and falls, in metres: none below the
    /// first, best between the second and the third, none beyond the fourth.
    pub relief_m: [u32; 4],
    pub count: usize,
    pub apart_m: u32,
    pub radius_m: [u32; 2],
    /// What a square of the survey holds where the deposit is richest.
    pub units_per_cell: u64,
}

#[derive(Debug, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Registry {
    schema_version: u32,
    resources: Vec<Resource>,
    pub survey: SurveyRules,
}

fn resource_id<'de, D: serde::Deserializer<'de>>(input: D) -> Result<ResourceId, D::Error> {
    ResourceId::new(u16::deserialize(input)?)
        .ok_or_else(|| serde::de::Error::custom("resources.id must be positive"))
}

impl Registry {
    pub fn read(input: &str) -> Result<Self, String> {
        let own: Self = toml::from_str(input).map_err(|err| err.to_string())?;
        if own.schema_version != 1 {
            return Err(format!("unsupported schema_version {}", own.schema_version));
        }
        for (i, r) in own.resources.iter().enumerate() {
            if r.key.trim().is_empty() || r.value_minor == 0 {
                return Err(format!("resources[{i}]: expected a key and a value"));
            }
            let before = &own.resources[..i];
            if before.iter().any(|b| b.id == r.id || b.key == r.key) {
                return Err(format!("resources[{i}]: {} is there already", r.key));
            }
        }
        let side = own.survey.cell_metres;
        if side == 0 || !side.is_multiple_of(CELL_METRES) || !MAP_METRES.is_multiple_of(side) {
            return Err(format!("survey.cell_metres: {side} does not fit the map"));
        }
        for m in &own.survey.minerals {
            let name = &m.resource;
            let known = own.named(name);
            if known.is_none_or(|r| r.renewable || r.category == Category::Material) {
                return Err(format!(
                    "survey.minerals: {name} does not lie in the ground"
                ));
            }
            if !m.relief_m.is_sorted() || m.radius_m[0] == 0 || !m.radius_m.is_sorted() {
                return Err(format!("survey.minerals: {name} has numbers out of order"));
            }
            if m.units_per_cell == 0 || m.count == 0 {
                return Err(format!("survey.minerals: {name} would hold nothing"));
            }
        }
        Ok(own)
    }

    pub fn all(&self) -> &[Resource] {
        &self.resources
    }

    pub fn get(&self, id: ResourceId) -> Option<&Resource> {
        self.resources.iter().find(|r| r.id == id)
    }

    pub fn named(&self, key: &str) -> Option<&Resource> {
        self.resources.iter().find(|r| r.key == key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = include_str!("../../../content/resources.toml");

    #[test]
    fn goods_are_found_by_number_and_by_key() {
        let all = &*RESOURCES;
        assert_eq!(all.all().len(), 10);
        for r in all.all() {
            assert_eq!(all.get(r.id), Some(r));
            assert_eq!(all.named(&r.key), Some(r));
        }
        // Saves will name them so. These never change.
        let number = |key| all.named(key).unwrap().id.get();
        assert_eq!(
            ["wood", "stone", "iron_ore", "coal"].map(number),
            [1, 2, 3, 4]
        );
        assert!(all.named("unobtainium").is_none());
        assert!(all.get(ResourceId::new(999).unwrap()).is_none());
    }

    #[test]
    fn a_registry_that_contradicts_itself_is_refused() {
        let refuse = |from: &str, to: &str, why: &str| {
            assert!(TEXT.contains(from), "{from}");
            let err = Registry::read(&TEXT.replacen(from, to, 1)).unwrap_err();
            assert!(err.contains(why), "{err}");
        };
        refuse("id = 2", "id = 1", "is there already");
        refuse("id = 2", "id = 0", "must be positive");
        refuse("key = \"stone\"", "key = \"wood\"", "is there already");
        refuse(
            "value_minor = 400",
            "value_minor = 0",
            "expected a key and a value",
        );
        refuse("cell_metres = 64", "cell_metres = 60", "does not fit");
        refuse("cell_metres = 64", "cell_metres = 0", "does not fit");
        // What is made or grows never lies in a deposit.
        let mineral = "resource = \"stone\"";
        refuse(
            mineral,
            "resource = \"steel\"",
            "does not lie in the ground",
        );
        refuse(mineral, "resource = \"wood\"", "does not lie in the ground");
        refuse(
            mineral,
            "resource = \"mithril\"",
            "does not lie in the ground",
        );
        refuse("[180, 380]", "[380, 180]", "out of order");
        refuse("count = 26", "count = 0", "would hold nothing");
    }
}
