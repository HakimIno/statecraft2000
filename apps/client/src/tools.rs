//! Map tools. The player gives points for a road, squares beside a road for a
//! zone, or one lot for a service, and each becomes one governor command. The
//! simulation validates every command; the panel shows the receipt.
use game_core::{
    commands::{Service, Zone},
    grid::Density,
    road::RoadKind,
};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Tool {
    /// A road of this width, or a wider one where a narrow one is.
    Road(RoadKind),
    RemoveRoad,
    /// What may go up on the lots beside a road, or nothing.
    Zone(Zone),
    /// One lot: the treasury builds it there.
    Service(Service),
}

/// Things to build that belong together: one button of the dock, and the tiles
/// that it opens.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum Section {
    #[default]
    Roads,
    Zones,
    Services,
}

impl Section {
    pub const ALL: [Self; 3] = [Self::Roads, Self::Zones, Self::Services];

    pub fn tools(self) -> Vec<Tool> {
        match self {
            Self::Roads => {
                let kinds = RoadKind::ALL.map(Tool::Road).into_iter();
                kinds.chain([Tool::RemoveRoad]).collect()
            }
            Self::Zones => {
                let homes = Density::ALL.map(Zone::Residential).into_iter();
                let work = [Zone::Commercial, Zone::Offices, Zone::Industrial];
                let all = homes.chain(work).chain([Zone::Unzoned]);
                all.map(Tool::Zone).collect()
            }
            Self::Services => [Service::Clinic, Service::Hospital]
                .map(Tool::Service)
                .to_vec(),
        }
    }
}

impl Tool {
    /// It follows points that the player gives.
    pub fn is_road(self) -> bool {
        matches!(self, Tool::Road(_) | Tool::RemoveRoad)
    }

    pub fn section(self) -> Section {
        match self {
            Tool::Road(_) | Tool::RemoveRoad => Section::Roads,
            Tool::Zone(_) => Section::Zones,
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
