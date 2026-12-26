//! Who is out, for as long as they can be seen. The hour decides whether someone is
//! on the street and what they wear, and it moves on while one looks. So whoever has
//! come into view stays who they are until they have left it. Only those in view are
//! remembered, and only here.
use crate::{people::Person, sky::Moment, traffic::smooth};
use std::collections::HashMap;

/// Hours after which someone who is still in view may leave the street, or come to
/// it. Up to twice as many, so that not all go at once.
const PATIENCE: f32 = 2.0;
/// Seconds in which they do.
const FADE: f32 = 1.2;

#[derive(Clone, Copy, Debug)]
struct Face {
    person: Person,
    /// Whether they are out, and the hour that decided it.
    out: bool,
    since: f32,
    size: f32,
}

#[derive(Debug)]
pub struct Faces {
    now: Moment,
    clock: f32,
    /// Seconds since the frame before.
    step: f32,
    before: HashMap<u64, Face>,
    seen: HashMap<u64, Face>,
}

impl Default for Faces {
    fn default() -> Self {
        Self {
            now: Moment::studio(),
            clock: 0.0,
            step: 0.0,
            before: HashMap::new(),
            seen: HashMap::new(),
        }
    }
}

/// Hours between two hours of the day, by the shorter way round.
fn apart(a: f32, b: f32) -> f32 {
    let gap = (a - b).rem_euclid(24.0);
    gap.min(24.0 - gap)
}

impl Faces {
    /// Begin a frame. Whoever nobody met in the last one is forgotten. `clock` are
    /// seconds that go on while the game is paused.
    pub fn begin(&mut self, now: Moment, clock: f32) {
        self.step = (clock - self.clock).clamp(0.0, 0.1);
        (self.now, self.clock) = (now, clock);
        std::mem::swap(&mut self.before, &mut self.seen);
        self.seen.clear();
    }

    /// Forget everyone, before a picture that does not follow the last one.
    pub fn forget(&mut self) {
        self.seen.clear();
    }

    pub fn now(&self) -> Moment {
        self.now
    }

    /// Meet whoever has this number: who they are and how large they show, if they
    /// are out. They are while their `share` is below the `level` of the hour.
    pub fn meet(
        &mut self,
        own: u64,
        (share, level): (f32, f32),
        who: impl Fn() -> Person,
    ) -> Option<(Person, f32)> {
        let hour = self.now.hour;
        let out = share < level;
        let mut face = self.before.get(&own).copied().unwrap_or_else(|| Face {
            person: who(),
            out,
            since: hour,
            size: f32::from(u8::from(out)),
        });
        let patience = PATIENCE * (1.0 + (own >> 56) as f32 / 256.0);
        if apart(face.since, hour) > patience {
            if face.size == 0.0 {
                face.person = who();
            }
            (face.out, face.since) = (out, hour);
        }
        let by = self.step / FADE;
        face.size = (face.size + if face.out { by } else { -by }).clamp(0.0, 1.0);
        self.seen.insert(own, face);
        (face.size > 0.0).then(|| (face.person, smooth(face.size)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(hour: f32) -> Moment {
        Moment {
            hour,
            ..Moment::studio()
        }
    }

    #[test]
    fn whoever_is_in_view_stays_until_they_have_left_it() {
        let mut faces = Faces::default();
        faces.begin(at(18.0), 0.0);
        let clerk = || Person::Clerk;
        assert_eq!(faces.meet(1, (1.5, 2.0), clerk), Some((Person::Clerk, 1.0)));
        assert_eq!(faces.meet(2, (1.5, 1.0), clerk), None);
        // An hour later others would be out, and dressed in another way.
        faces.begin(at(19.0), 0.1);
        let runner = || Person::Runner;
        assert_eq!(
            faces.meet(1, (1.5, 1.0), runner),
            Some((Person::Clerk, 1.0))
        );
        assert_eq!(faces.meet(2, (1.5, 2.0), runner), None);
        // Both were out of view for a frame.
        faces.begin(at(19.0), 0.2);
        faces.begin(at(19.0), 0.3);
        assert_eq!(faces.meet(1, (1.5, 1.0), runner), None);
        assert_eq!(
            faces.meet(2, (1.5, 2.0), runner),
            Some((Person::Runner, 1.0))
        );
        // A picture of its own begins afresh.
        faces.forget();
        faces.begin(at(19.0), 0.3);
        assert_eq!(faces.meet(2, (1.5, 1.0), runner), None);
    }

    #[test]
    fn over_hours_they_come_and_go_softly_even_across_midnight() {
        let mut faces = Faces::default();
        faces.begin(at(22.0), 0.0);
        let own = [3_u64, 3 | 200 << 56];
        let clerk = || Person::Clerk;
        for one in own {
            assert!(faces.meet(one, (0.5, 1.0), clerk).is_some());
        }
        let mut sizes = Vec::new();
        for frame in 1..200 {
            // Two and a half hours later.
            faces.begin(at(0.5), frame as f32 * 0.016);
            let size = |met: Option<(Person, f32)>| met.map_or(0.0, |(_, size)| size);
            sizes.push(size(faces.meet(own[0], (0.5, 0.1), clerk)));
            assert_eq!(size(faces.meet(own[1], (0.5, 0.1), clerk)), 1.0, "patient");
        }
        assert!(sizes[0] > 0.9 && *sizes.last().unwrap() == 0.0);
        assert!(sizes.windows(2).all(|s| s[1] <= s[0] && s[0] - s[1] < 0.05));
    }
}
