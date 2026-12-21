//! Converts host wall time into a whole number of fixed simulation steps.
//! Wall time decides only how many steps run now, never what a step does.
use std::time::Duration;

const TICK_MICROS: u64 = 1_000_000 / simulation::TICKS_PER_SECOND;
/// A long hitch slows the session instead of replaying a burst of catch-up steps.
pub const MAX_STEPS_PER_FRAME: u32 = 8;

/// Speeds offered to the player: 1×, 2× and 4×.
pub const SPEEDS: [u32; 3] = [1, 2, 4];

#[derive(Clone, Debug)]
pub struct Pacer {
    accumulated_micros: u64,
    paused: bool,
    speed: u32,
}

impl Default for Pacer {
    fn default() -> Self {
        Self {
            accumulated_micros: 0,
            paused: false,
            speed: 1,
        }
    }
}

impl Pacer {
    pub fn speed(&self) -> u32 {
        self.speed
    }

    /// Multiplies wall time. Speed decides how many steps run, never what a step does.
    pub fn set_speed(&mut self, speed: u32) {
        self.speed = speed.clamp(1, SPEEDS[SPEEDS.len() - 1]);
    }

    pub fn paused(&self) -> bool {
        self.paused
    }

    /// Pausing drops partial progress so resuming never bursts.
    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
        self.accumulated_micros = 0;
    }

    /// Steps due after `elapsed` wall time. Excess backlog beyond the cap is dropped.
    pub fn advance(&mut self, elapsed: Duration) -> u32 {
        if self.paused {
            return 0;
        }
        let elapsed = u64::try_from(elapsed.as_micros())
            .unwrap_or(u64::MAX)
            .saturating_mul(u64::from(self.speed));
        self.accumulated_micros = self.accumulated_micros.saturating_add(elapsed);
        let due = self.accumulated_micros / TICK_MICROS;
        if due > u64::from(MAX_STEPS_PER_FRAME) {
            self.accumulated_micros = 0;
            return MAX_STEPS_PER_FRAME;
        }
        self.accumulated_micros -= due * TICK_MICROS;
        due as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn twenty_steps_per_second_at_any_frame_rate() {
        for fps in [24_u64, 30, 60, 144, 240] {
            let mut pacer = Pacer::default();
            let frame = Duration::from_micros(1_000_000 / fps);
            let steps: u32 = (0..fps * 10).map(|_| pacer.advance(frame)).sum();
            // Integer frame durations can lose a fraction of one tick over ten seconds.
            assert!((199..=200).contains(&steps), "{fps} fps gave {steps}");
        }
    }

    #[test]
    fn pause_holds_and_resume_does_not_burst() {
        let mut pacer = Pacer::default();
        assert_eq!(pacer.advance(ms(40)), 0);
        pacer.set_paused(true);
        assert_eq!(pacer.advance(ms(5_000)), 0);
        pacer.set_paused(false);
        assert_eq!(pacer.advance(ms(16)), 0, "partial progress was dropped");
        assert_eq!(pacer.advance(ms(34)), 1);
    }

    #[test]
    fn speed_multiplies_steps_within_the_cap() {
        for speed in SPEEDS {
            let mut pacer = Pacer::default();
            pacer.set_speed(speed);
            let frame = Duration::from_micros(1_000_000 / 60);
            let steps: u32 = (0..600).map(|_| pacer.advance(frame)).sum();
            let expected = 200 * speed;
            assert!(
                (expected - 1..=expected).contains(&steps),
                "{speed}x gave {steps}"
            );
        }
        let mut pacer = Pacer::default();
        pacer.set_speed(99);
        assert_eq!(pacer.speed(), 4);
    }

    #[test]
    fn long_hitch_is_capped() {
        let mut pacer = Pacer::default();
        assert_eq!(pacer.advance(ms(10_000)), MAX_STEPS_PER_FRAME);
        assert_eq!(pacer.advance(ms(50)), 1, "backlog was discarded");
    }
}
