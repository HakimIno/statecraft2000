//! Map tools. A drag picks a rectangle and becomes one governor command.
//! The simulation validates it; the panel shows the receipt.
pub use game_core::grid::Area;
use game_core::{
    NationId,
    commands::{Command, Service, Zone},
    grid::Cell,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Tool {
    Road,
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
    pub const ALL: [Tool; 7] = [
        Tool::Road,
        Tool::Zone,
        Tool::ZoneShops,
        Tool::ZoneIndustry,
        Tool::Unzone,
        Tool::Clinic,
        Tool::Hospital,
    ];

    /// It takes a rectangle of the map.
    pub fn is_zone(self) -> bool {
        matches!(
            self,
            Tool::Zone | Tool::ZoneShops | Tool::ZoneIndustry | Tool::Unzone
        )
    }

    /// Roads follow the longer side of the drag, one cell wide. Zones take
    /// the whole rectangle.
    pub fn area(self, start: Cell, end: Cell) -> Area {
        let (sx, sz) = start.coordinates();
        let (ex, ez) = end.coordinates();
        let end = match self {
            Tool::Road if sx.abs_diff(ex) >= sz.abs_diff(ez) => Cell::new(ex, sz),
            Tool::Road => Cell::new(sx, ez),
            Tool::Zone | Tool::ZoneShops | Tool::ZoneIndustry | Tool::Unzone => Some(end),
            Tool::Clinic | Tool::Hospital => Some(start),
        };
        Area::spanning(start, end.expect("coordinates come from map cells"))
    }

    pub fn command(self, nation: NationId, area: Area) -> Command {
        let (min, max) = (area.min(), area.max());
        match self {
            Tool::Road => Command::BuildRoad { nation, min, max },
            Tool::Zone => Command::SetZone {
                nation,
                min,
                max,
                zone: Zone::Residential,
            },
            Tool::ZoneShops => Command::SetZone {
                nation,
                min,
                max,
                zone: Zone::Commercial,
            },
            Tool::ZoneIndustry => Command::SetZone {
                nation,
                min,
                max,
                zone: Zone::Industrial,
            },
            Tool::Unzone => Command::SetZone {
                nation,
                min,
                max,
                zone: Zone::Unzoned,
            },
            Tool::Clinic => Command::BuildService {
                nation,
                service: Service::Clinic,
                cell: min,
            },
            Tool::Hospital => Command::BuildService {
                nation,
                service: Service::Hospital,
                cell: min,
            },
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
    fn roads_straighten_along_the_longer_side_and_zones_keep_the_rectangle() {
        let road = Tool::Road.area(c(10, 10), c(20, 13));
        assert_eq!((road.min(), road.max()), (c(10, 10), c(20, 10)));
        let road = Tool::Road.area(c(10, 10), c(8, 30));
        assert_eq!((road.min(), road.max()), (c(10, 10), c(10, 30)));
        let zone = Tool::Zone.area(c(10, 10), c(8, 30));
        assert_eq!((zone.min(), zone.max()), (c(8, 10), c(10, 30)));
        let nation = NationId::new(1).unwrap();
        assert_eq!(
            Tool::Unzone.command(nation, zone),
            Command::SetZone {
                nation,
                min: c(8, 10),
                max: c(10, 30),
                zone: Zone::Unzoned
            }
        );
    }
}
