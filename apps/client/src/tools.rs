//! Map tools. The player gives points for a road, squares beside a road for a
//! zone, one lot for a service or a place for a store, and each becomes one governor
//! command. The simulation validates every command; the panel shows the receipt.
use game_core::{
    commands::{Service, Store, Zone},
    grid::Density,
    road::RoadKind,
};

/// How a zone tool paints.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum Brush {
    /// The squares that the pointer passes, one by one.
    Small,
    /// Three or four squares at once.
    #[default]
    Medium,
    /// All six squares beside a road at once.
    Large,
    /// A click fills the block, and a drag everything in its rectangle.
    Block,
}

impl Brush {
    pub const ALL: [Self; 4] = [Self::Small, Self::Medium, Self::Large, Self::Block];

    /// Metres from the pointer to the rim of a brush that paints where it is
    /// drawn. None for the one that fills.
    pub fn reach(self) -> Option<f32> {
        match self {
            Self::Small => Some(0.0),
            Self::Medium => Some(12.0),
            Self::Large => Some(24.0),
            Self::Block => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Tool {
    /// A road of this kind.
    Road(RoadKind),
    /// Takes up roads and pulls down buildings.
    Bulldoze,
    /// What may go up on the squares beside a road, or nothing.
    Zone(Zone),
    /// One lot: the treasury builds it there.
    Service(Service),
    /// A building for trade on free ground beside a road.
    Store(Store),
}

/// Roads that belong together: one tab over the tiles.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum RoadGroup {
    Lanes,
    #[default]
    Streets,
    Avenues,
    Fast,
}

impl RoadGroup {
    pub const ALL: [Self; 4] = [Self::Lanes, Self::Streets, Self::Avenues, Self::Fast];

    pub fn of(kind: RoadKind) -> Self {
        use RoadKind::*;
        match kind {
            Path | Track | Lane => Self::Lanes,
            Street | OneWay | Green | Market => Self::Streets,
            Avenue | OneWayAvenue | BusAvenue | ParkAvenue | Boulevard => Self::Avenues,
            Expressway | Carriageway | Ramp => Self::Fast,
        }
    }
}

/// Things to build that belong together: one button of the dock, and the tiles
/// that it opens.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum Section {
    #[default]
    Roads,
    Zones,
    Stores,
    Services,
}

impl Section {
    pub const ALL: [Self; 4] = [Self::Roads, Self::Zones, Self::Stores, Self::Services];

    pub fn tools(self) -> Vec<Tool> {
        match self {
            Self::Roads => {
                let kinds = RoadKind::ALL.map(Tool::Road).into_iter();
                kinds.chain([Tool::Bulldoze]).collect()
            }
            Self::Zones => {
                let homes = Density::ALL.map(Zone::Residential).into_iter();
                let work = [
                    Zone::Mixed,
                    Zone::Commercial,
                    Zone::Offices,
                    Zone::Industrial,
                ];
                let all = homes.chain(work).chain([Zone::Park, Zone::Unzoned]);
                all.map(Tool::Zone).collect()
            }
            Self::Stores => Store::ALL.map(Tool::Store).to_vec(),
            Self::Services => [Service::Clinic, Service::Hospital]
                .map(Tool::Service)
                .to_vec(),
        }
    }
}

impl Tool {
    /// It follows points that the player gives.
    pub fn is_road(self) -> bool {
        matches!(self, Tool::Road(_) | Tool::Bulldoze)
    }

    pub fn section(self) -> Section {
        match self {
            Tool::Road(_) | Tool::Bulldoze => Section::Roads,
            Tool::Zone(_) => Section::Zones,
            Tool::Store(_) => Section::Stores,
            Tool::Service(_) => Section::Services,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_lies_in_its_own_section() {
        for section in Section::ALL {
            let tools = section.tools();
            assert!(tools.iter().all(|t| t.section() == section));
            assert!(
                tools
                    .iter()
                    .all(|t| t.is_road() == (section == Section::Roads))
            );
        }
    }
}
