//! Map tools. A drag picks a rectangle and becomes one governor command; roads
//! follow the points of a [`crate::drafting::Draft`] instead. The simulation
//! validates every command; the panel shows the receipt.
pub use game_core::grid::Area;
use game_core::{
    NationId,
    commands::{Command, Service, Zone},
    grid::Cell,
    road::RoadKind,
};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Tool {
    /// A road of this width, or a wider one where a narrow one is.
    Road(RoadKind),
    RemoveRoad,
    Zone,
    Unzone,
    ZoneShops,
    ZoneIndustry,
    /// One cell: the treasury builds a clinic there.
    Clinic,
    /// One cell, like a clinic, once a milestone unlocks it.
    Hospital,
}

impl Tool {
    #[cfg(test)]
    pub const ALL: [Tool; 10] = [
        Tool::Road(RoadKind::Lane),
        Tool::Road(RoadKind::Street),
        Tool::Road(RoadKind::Avenue),
        Tool::RemoveRoad,
        Tool::Zone,
        Tool::ZoneShops,
        Tool::ZoneIndustry,
        Tool::Unzone,
        Tool::Clinic,
        Tool::Hospital,
    ];

    /// It takes a rectangle of the map.
    pub fn is_zone(self) -> bool {
        self.zone().is_some()
    }

    /// It follows points that the player gives.
    pub fn is_road(self) -> bool {
        matches!(self, Tool::Road(_) | Tool::RemoveRoad)
    }

    fn zone(self) -> Option<Zone> {
        match self {
            Tool::Zone => Some(Zone::Residential),
            Tool::ZoneShops => Some(Zone::Commercial),
            Tool::ZoneIndustry => Some(Zone::Industrial),
            Tool::Unzone => Some(Zone::Unzoned),
            _ => None,
        }
    }

    /// Zones take the whole rectangle, and buildings the cell where a drag
    /// starts.
    pub fn area(self, start: Cell, end: Cell) -> Area {
        Area::spanning(start, if self.is_zone() { end } else { start })
    }

    /// `None` for roads, which take a path.
    pub fn command(self, nation: NationId, area: Area) -> Option<Command> {
        let (min, max) = (area.min(), area.max());
        let service = |service| Command::BuildService {
            nation,
            service,
            cell: min,
        };
        match self {
            Tool::Clinic => Some(service(Service::Clinic)),
            Tool::Hospital => Some(service(Service::Hospital)),
            _ => self.zone().map(|zone| Command::SetZone {
                nation,
                min,
                max,
                zone,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(x: u32, z: u32) -> Cell {
        Cell::new(x, z).unwrap()
    }

    #[test]
    fn zones_keep_the_rectangle_and_buildings_the_first_cell() {
        let nation = NationId::new(1).unwrap();
        let zone = Tool::Zone.area(c(10, 10), c(8, 30));
        assert_eq!((zone.min(), zone.max()), (c(8, 10), c(10, 30)));
        assert_eq!(
            Tool::Unzone.command(nation, zone),
            Some(Command::SetZone {
                nation,
                min: c(8, 10),
                max: c(10, 30),
                zone: Zone::Unzoned
            })
        );
        let clinic = Tool::Clinic.area(c(10, 10), c(8, 30));
        assert_eq!((clinic.min(), clinic.max()), (c(10, 10), c(10, 10)));
        for tool in Tool::ALL {
            assert_eq!(tool.command(nation, zone).is_none(), tool.is_road());
        }
    }
}
