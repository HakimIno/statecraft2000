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

    pub fn label(self) -> &'static str {
        match self {
            Tool::Road => "Road",
            Tool::Zone => "Zone homes",
            Tool::ZoneShops => "Zone shops",
            Tool::ZoneIndustry => "Zone industry",
            Tool::Unzone => "Unzone",
            Tool::Clinic => "Clinic",
            Tool::Hospital => "Hospital",
        }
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

/// One line for the request list.
pub fn command_text(command: &Command) -> String {
    let span = |min: Cell, max: Cell| {
        let (a, b) = (min.coordinates(), max.coordinates());
        let cells = Area::spanning(min, max).cells_len();
        format!("({}, {})–({}, {}), {cells} cells", a.0, a.1, b.0, b.1)
    };
    match *command {
        Command::SetPermitFee { fee_minor, .. } => format!("fee {fee_minor}"),
        Command::ProposeHousing { cell, .. } => {
            let (x, z) = cell.coordinates();
            format!("housing at ({x}, {z})")
        }
        Command::BuildRoad { min, max, .. } => format!("road {}", span(min, max)),
        Command::SetTaxRate { tax, rate_ppm, .. } => format!(
            "{} tax {}",
            crate::ui::tax_name(tax),
            crate::ui::percent(rate_ppm)
        ),
        Command::Borrow { amount_minor, .. } => format!("borrow {amount_minor}"),
        Command::Repay { amount_minor, .. } => format!("repay {amount_minor}"),
        Command::ProposeWorkplace { cell, sector, .. } => {
            let (x, z) = cell.coordinates();
            format!("{} workplace at ({x}, {z})", crate::ui::sector_name(sector))
        }
        Command::BuildService { service, cell, .. } => {
            let (x, z) = cell.coordinates();
            format!("{} at ({x}, {z})", crate::ui::service_name(service))
        }
        Command::SetRelocationGrant { grant_minor, .. } => {
            format!("relocation grant {grant_minor}")
        }
        Command::SetZone { min, max, zone, .. } => match zone {
            Zone::Residential => format!("zone homes {}", span(min, max)),
            Zone::Commercial => format!("zone shops {}", span(min, max)),
            Zone::Industrial => format!("zone industry {}", span(min, max)),
            Zone::Unzoned => format!("unzone {}", span(min, max)),
        },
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
        assert_eq!(
            command_text(&Tool::Road.command(nation, road)),
            "road (10, 10)–(10, 30), 21 cells"
        );
    }
}
