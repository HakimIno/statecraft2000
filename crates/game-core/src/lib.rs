//! Stable values shared by the simulation and its hosts.

use std::num::{NonZeroU32, NonZeroU64};

pub mod calendar;
pub mod commands;
pub mod curve;
pub mod grid;
pub mod lots;
pub mod net;
pub mod plot;
pub mod road;
pub mod squares;
pub mod view;

/// Scenario identity, independent of runtime storage order.
#[derive(
    Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, serde::Serialize, serde::Deserialize,
)]
pub struct NationId(NonZeroU32);

impl NationId {
    pub const fn new(value: u32) -> Option<Self> {
        match NonZeroU32::new(value) {
            Some(id) => Some(Self(id)),
            None => None,
        }
    }

    pub const fn get(self) -> u32 {
        self.0.get()
    }
}

/// A good of the registry. It never changes and is never given to another.
#[derive(
    Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, serde::Serialize, serde::Deserialize,
)]
pub struct ResourceId(std::num::NonZeroU16);

impl ResourceId {
    pub const fn new(value: u16) -> Option<Self> {
        match std::num::NonZeroU16::new(value) {
            Some(id) => Some(Self(id)),
            None => None,
        }
    }

    pub const fn get(self) -> u16 {
        self.0.get()
    }
}

/// Number of completed fixed simulation steps.
#[derive(
    Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, serde::Serialize, serde::Deserialize,
)]
pub struct Tick(u64);

impl Tick {
    pub const ZERO: Self = Self(0);

    pub const fn get(self) -> u64 {
        self.0
    }

    pub fn next(self) -> Option<Self> {
        self.checked_add(1)
    }

    pub fn checked_add(self, ticks: u64) -> Option<Self> {
        self.0.checked_add(ticks).map(Self)
    }

    /// For constants. Panics at compile time on overflow.
    pub const fn checked_add_const(self, ticks: u64) -> Self {
        match self.0.checked_add(ticks) {
            Some(t) => Self(t),
            None => panic!("tick overflow"),
        }
    }

    /// Periodic work starts after initialization, even for an interval of one.
    pub fn is_due(self, interval: NonZeroU64) -> bool {
        self != Self::ZERO && self.0.is_multiple_of(interval.get())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nation_ids_exclude_zero() {
        assert_eq!(NationId::new(0), None);
        assert_eq!(NationId::new(u32::MAX).unwrap().get(), u32::MAX);
    }

    #[test]
    fn tick_never_wraps_back_to_initialization() {
        assert_eq!(Tick::ZERO.next(), Some(Tick(1)));
        assert_eq!(Tick(u64::MAX).next(), None);
    }

    #[test]
    fn periodic_work_starts_on_the_first_positive_multiple() {
        let intervals = [1, 4, 20, 100, 200].map(|n| NonZeroU64::new(n).unwrap());
        for (tick, due_count) in [(0, 0), (1, 1), (4, 2), (19, 1), (20, 3), (100, 4), (200, 5)] {
            for (index, interval) in intervals.iter().enumerate() {
                assert_eq!(
                    Tick(tick).is_due(*interval),
                    index < due_count,
                    "tick {tick}, interval {interval}"
                );
            }
        }
    }
}
