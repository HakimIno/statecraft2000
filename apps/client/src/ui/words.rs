//! Facts, requests and names in a player's words.
use crate::{
    format::{date, grouped},
    governor,
    host::{PlayerRequest, Status},
    saves::Slot,
};
use game_core::commands::{Fact, Service, Tax};

pub fn fact_text(fact: &Fact) -> String {
    match *fact {
        Fact::AdministrationPaid { amount_minor } => {
            format!("administration paid {}", grouped(amount_minor))
        }
        Fact::PermitFeeScheduled {
            new_minor,
            effective_at,
            ..
        } => format!(
            "fee {} scheduled from {}",
            grouped(new_minor),
            date(effective_at)
        ),
        Fact::PermitFeeActivated { new_minor, .. } => {
            format!("fee {} active", grouped(new_minor))
        }
        Fact::HousingStarted { cell, workers, .. } => {
            let (x, z) = cell.coordinates();
            format!("housing started at ({x}, {z}), {workers} workers")
        }
        Fact::HousingCompleted {
            cell,
            slots,
            unmet_households,
            ..
        } => {
            let (x, z) = cell.coordinates();
            format!(
                "housing completed at ({x}, {z}), +{slots} slots, unmet {}",
                grouped(u64::from(unmet_households))
            )
        }
        Fact::RoadBuilt { cells, .. } => format!("road built, {cells} cells"),
        Fact::WorkplaceStarted {
            sector, finish_at, ..
        } => format!(
            "{} workplace started, due {}",
            sector_name(sector),
            date(finish_at)
        ),
        Fact::WorkplaceCompleted { sector, jobs, .. } => {
            format!("{} workplace opened, +{jobs} jobs", sector_name(sector))
        }
        Fact::MaterialImported {
            from,
            units,
            amount_minor,
        } => format!(
            "imported {} units from nation {} for {}",
            grouped(u64::from(units)),
            from.get(),
            grouped(amount_minor)
        ),
        Fact::WorksStarted {
            work, finish_at, ..
        } => format!("{} started, due {}", work_name(work), date(finish_at)),
        Fact::WorksCompleted { work, .. } => format!("{} completed", work_name(work)),
        Fact::TaxRateScheduled {
            tax,
            new_ppm,
            effective_at,
            ..
        } => format!(
            "{} tax {} scheduled from {}",
            tax_name(tax),
            percent(new_ppm),
            date(effective_at)
        ),
        Fact::TaxRateActivated { tax, new_ppm, .. } => {
            format!("{} tax {} active", tax_name(tax), percent(new_ppm))
        }
        Fact::RelocationGrantScheduled {
            new_minor,
            effective_at,
            ..
        } => format!(
            "relocation grant {} scheduled from {}",
            grouped(new_minor),
            date(effective_at)
        ),
        Fact::RelocationGrantActivated { new_minor, .. } => {
            format!("relocation grant {} active", grouped(new_minor))
        }
        Fact::Borrowed {
            amount_minor,
            debt_minor,
        } => format!(
            "borrowed {}, debt {}",
            grouped(amount_minor),
            grouped(debt_minor)
        ),
        Fact::Repaid {
            amount_minor,
            debt_minor,
        } => format!(
            "repaid {}, debt {}",
            grouped(amount_minor),
            grouped(debt_minor)
        ),
        Fact::ZoneChanged { zone, cells, .. } => match zone {
            game_core::commands::Zone::Residential => format!("{cells} cells zoned for homes"),
            game_core::commands::Zone::Commercial => format!("{cells} cells zoned for shops"),
            game_core::commands::Zone::Industrial => format!("{cells} cells zoned for industry"),
            game_core::commands::Zone::Unzoned => format!("{cells} cells unzoned"),
        },
    }
}

pub fn sector_name(sector: game_core::commands::Sector) -> &'static str {
    match sector {
        game_core::commands::Sector::Commerce => "commerce",
        game_core::commands::Sector::Industry => "industry",
    }
}

pub fn service_name(service: Service) -> &'static str {
    match service {
        Service::Clinic => "clinic",
        Service::Hospital => "hospital",
    }
}

pub fn tax_name(tax: Tax) -> &'static str {
    match tax {
        Tax::Income => "income",
        Tax::Property => "property",
    }
}

/// Parts per million as a percentage with two decimals.
pub fn percent(ppm: u64) -> String {
    format!("{}.{:02}%", ppm / 10_000, ppm % 10_000 / 100)
}

fn work_name(work: game_core::commands::Work) -> String {
    use game_core::commands::Work;
    match work {
        Work::Road { min, max } => {
            format!(
                "road works {}",
                game_core::grid::Area::spanning(min, max).cells_len()
            ) + " cells"
        }
        Work::Service { service, cell } => {
            let (x, z) = cell.coordinates();
            format!("{} at ({x}, {z})", service_name(service))
        }
    }
}

pub fn paid(paid: u64, due: u64) -> String {
    if paid == due {
        grouped(paid)
    } else {
        format!("{} of {}", grouped(paid), grouped(due))
    }
}

pub fn status_text(r: &PlayerRequest) -> String {
    let resolved = || r.resolved_at.map_or_else(String::new, date);
    match r.status {
        Status::Queued => format!("queued for {}", date(r.execute_at)),
        Status::Applied => format!("accepted {}", resolved()),
        Status::Refused(reason) => format!("refused: {}", governor::rejection_text(reason)),
        Status::Rejected(reason) => format!(
            "rejected {}: {}",
            resolved(),
            governor::rejection_text(reason)
        ),
    }
}

pub fn slot_text(number: usize, slot: &Slot) -> String {
    match slot {
        Slot::Empty => format!("Slot {number}: empty"),
        Slot::Saved { nation, date } => format!("Slot {number}: nation {}, {date}", nation.get()),
        Slot::Unreadable(_) => format!("Slot {number}: unreadable"),
    }
}

pub fn locked_text(name: &str, residents: u64) -> String {
    format!("Locked until {name}: {} residents.", grouped(residents))
}

/// `1st`, `2nd`, `3rd`, `4th`.
pub fn ordinal(n: u32) -> String {
    let suffix = match (n % 100, n % 10) {
        (11..=13, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}

/// The same words with a capital first letter.
pub fn sentence(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |c| {
        c.to_uppercase().collect::<String>() + chars.as_str()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranks_and_sentences_read_naturally() {
        let ranks: Vec<_> = [1, 2, 3, 4, 11, 12, 21].map(ordinal).into();
        assert_eq!(ranks, ["1st", "2nd", "3rd", "4th", "11th", "12th", "21st"]);
        assert_eq!(sentence("road built, 3 cells"), "Road built, 3 cells");
        assert_eq!(sentence(""), "");
    }
}
