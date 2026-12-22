//! Text for people: grouped digits, dates instead of ticks and durations in
//! days. Presentation only; nothing here is read back by the simulation.
use game_core::{
    Tick,
    calendar::{Date, TICKS_PER_DAY},
};

/// Digits in groups of three: `5,000,000`.
pub fn grouped(v: u64) -> String {
    let digits = v.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// A change with its sign: `+331,796`, `−12,000` or `0`.
pub fn signed(v: i128) -> String {
    let magnitude = grouped(u64::try_from(v.unsigned_abs()).unwrap_or(u64::MAX));
    match v.signum() {
        1 => format!("+{magnitude}"),
        -1 => format!("−{magnitude}"),
        _ => magnitude,
    }
}

/// The calendar date of a tick, as in the panel header.
pub fn date(tick: Tick) -> String {
    Date::of(tick).to_string()
}

/// The same date spelled out: `30 April 2000`.
pub fn long_date(tick: Tick) -> String {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let d = Date::of(tick);
    format!("{} {} {}", d.day, MONTHS[usize::from(d.month) - 1], d.year)
}

/// A length of time in days, with one decimal only when it is not whole.
pub fn days(ticks: u64) -> String {
    let (whole, tenths) = (ticks / TICKS_PER_DAY, ticks % TICKS_PER_DAY);
    let number = if tenths == 0 {
        grouped(whole)
    } else {
        format!("{}.{}", grouped(whole), tenths * 10 / TICKS_PER_DAY)
    };
    let unit = if ticks == TICKS_PER_DAY {
        "day"
    } else {
        "days"
    };
    format!("{number} {unit}")
}

/// How long until `at`, from `now`: `today` or `in 3 days`.
pub fn until(now: Tick, at: Tick) -> String {
    match at.get().saturating_sub(now.get()) {
        0 => "today".into(),
        left => format!("in {}", days(left)),
    }
}

/// A scenario key such as `construction_material` as words.
pub fn words(key: &str) -> String {
    key.replace('_', " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tick(n: u64) -> Tick {
        Tick::ZERO.checked_add(n).unwrap()
    }

    #[test]
    fn digits_are_grouped_by_thousands() {
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(1_000), "1,000");
        assert_eq!(grouped(50_019_951), "50,019,951");
        assert_eq!(grouped(u64::MAX), "18,446,744,073,709,551,615");
    }

    #[test]
    fn signs_are_explicit() {
        assert_eq!(signed(331_796), "+331,796");
        assert_eq!(signed(-12_000), "−12,000");
        assert_eq!(signed(0), "0");
    }

    #[test]
    fn ticks_read_as_dates_and_days() {
        assert_eq!(date(tick(0)), "2000-01-01");
        assert_eq!(date(tick(36_500)), "2009-12-29");
        assert_eq!(long_date(tick(36_500)), "29 December 2009");
        assert_eq!(days(10), "1 day");
        assert_eq!(days(20), "2 days");
        assert_eq!(days(5), "0.5 days");
        assert_eq!(days(1_800), "180 days");
        assert_eq!(until(tick(100), tick(100)), "today");
        assert_eq!(until(tick(100), tick(400)), "in 30 days");
        assert_eq!(until(tick(500), tick(400)), "today");
        assert_eq!(words("construction_material"), "construction material");
    }
}
