//! Presentation calendar. Ten ticks are one day and day zero is 1 January 2000.
//! No gameplay rule branches on the date.
use crate::Tick;

pub const TICKS_PER_DAY: u64 = 10;
/// First tick of 1 January 2021, the end of the 20-year term.
pub const TERM_END: Tick = Tick::ZERO.checked_add_const(days_before_year(2021) * TICKS_PER_DAY);

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Date {
    pub year: u64,
    pub month: u8,
    pub day: u8,
}

const fn leap(year: u64) -> bool {
    (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400)
}

const fn year_days(year: u64) -> u64 {
    if leap(year) { 366 } else { 365 }
}

/// Days from 1 January 2000 to 1 January of `year`.
const fn days_before_year(year: u64) -> u64 {
    let mut days = 0;
    let mut y = 2000;
    while y < year {
        days += year_days(y);
        y += 1;
    }
    days
}

fn month_days(year: u64, month: u8) -> u64 {
    match month {
        2 if leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

impl Date {
    pub fn of(tick: Tick) -> Self {
        let mut days = tick.get() / TICKS_PER_DAY;
        // Whole 400-year cycles keep this bounded for any tick.
        let cycles = days / 146_097;
        days %= 146_097;
        let mut year = 2000 + cycles * 400;
        while days >= year_days(year) {
            days -= year_days(year);
            year += 1;
        }
        let mut month = 1;
        while days >= month_days(year, month) {
            days -= month_days(year, month);
            month += 1;
        }
        Self {
            year,
            month,
            day: days as u8 + 1,
        }
    }
}

impl std::fmt::Display for Date {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(tick: u64) -> String {
        Date::of(Tick::ZERO.checked_add(tick).unwrap()).to_string()
    }

    #[test]
    fn days_follow_the_gregorian_calendar() {
        assert_eq!(date(0), "2000-01-01");
        assert_eq!(date(9), "2000-01-01");
        assert_eq!(date(10), "2000-01-02");
        assert_eq!(date(59 * 10), "2000-02-29", "2000 is a leap year");
        assert_eq!(date(366 * 10), "2001-01-01");
        assert_eq!(date((366 + 59) * 10), "2001-03-01", "2001 is not");
        assert_eq!(TERM_END.get(), 7_671 * TICKS_PER_DAY);
        assert_eq!(Date::of(TERM_END).to_string(), "2021-01-01");
        assert_eq!(date(146_097 * 10), "2400-01-01");
        assert!(Date::of(Tick::ZERO.checked_add(u64::MAX).unwrap()).month <= 12);
    }
}
