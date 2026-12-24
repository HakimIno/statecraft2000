//! Lines on the ground that vehicles follow, and how fast they go along them.
type V2 = [f32; 2];

/// The most metres between two points of a line.
const STEP: f32 = 0.25;

fn sub(a: V2, b: V2) -> V2 {
    [a[0] - b[0], a[1] - b[1]]
}

fn go(from: V2, way: V2, far: f32) -> V2 {
    [from[0] + way[0] * far, from[1] + way[1] * far]
}

fn long(a: V2) -> f32 {
    a[0].hypot(a[1])
}

fn unit(a: V2) -> V2 {
    let far = long(a).max(1e-6);
    a.map(|v| v / far)
}

/// Where a way turns, and the radius with which it does. The first and the last
/// are its ends.
pub type Corner = (f32, f32, f32);

/// Points that lie evenly along a way.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    points: Vec<V2>,
    step: f32,
}

impl Line {
    pub fn through(corners: &[Corner]) -> Self {
        let place = |c: Corner| [c.0, c.1];
        let mut points = vec![place(corners[0])];
        // Metres that the arc before this one takes up on the way between them.
        let mut taken = 0.0;
        for three in corners.windows(3) {
            let [a, b, c] = [three[0], three[1], three[2]].map(place);
            let (come, leave) = (unit(sub(b, a)), unit(sub(c, b)));
            let cross = come[0] * leave[1] - come[1] * leave[0];
            let turn = cross.atan2(come[0] * leave[0] + come[1] * leave[1]);
            if turn.abs() < 1e-3 {
                taken = 0.0;
                continue;
            }
            // Metres from the corner to where the arc begins and ends.
            // Two arcs never overlap, or the way would lead back between them.
            let half = (turn.abs() / 2.0).tan();
            let room = (long(sub(b, a)) - taken).max(0.01);
            let radius = three[1].2.min(room / half);
            let cut = radius * half;
            taken = cut;
            let from = go(b, come, -cut);
            let side = [-come[1] * turn.signum(), come[0] * turn.signum()];
            let middle = go(from, side, radius);
            let count = (radius * turn.abs() / STEP).ceil() as u32;
            points.extend((0..=count).map(|k| {
                let (s, c) = (turn.abs() * k as f32 / count as f32).sin_cos();
                go(go(middle, side, -radius * c), come, radius * s)
            }));
        }
        points.push(place(corners[corners.len() - 1]));
        Self::even(&points)
    }

    fn even(rough: &[V2]) -> Self {
        let whole: f32 = rough.windows(2).map(|p| long(sub(p[1], p[0]))).sum();
        let count = (whole / STEP).ceil().max(1.0);
        let step = whole / count;
        let mut points = vec![rough[0]];
        let mut left = step;
        for pair in rough.windows(2) {
            let (far, way) = (long(sub(pair[1], pair[0])), unit(sub(pair[1], pair[0])));
            let mut from = 0.0;
            while far - from >= left {
                from += left;
                points.push(go(pair[0], way, from));
                left = step;
            }
            left -= far - from;
        }
        // The last one may be lost by rounding.
        points.truncate(count as usize);
        points.push(rough[rough.len() - 1]);
        Self { points, step }
    }

    /// A line that leads on into another.
    pub fn then(mut self, next: &Self) -> Self {
        self.points.extend_from_slice(&next.points);
        Self::even(&self.points)
    }

    pub fn part(&self, from: f32, to: f32) -> Self {
        let inner = |k: &usize| (from..to).contains(&(*k as f32 * self.step));
        let inner = (0..self.points.len()).filter(inner).map(|k| self.points[k]);
        let ends = [from, to].map(|s| self.point(s));
        let all: Vec<V2> = [ends[0]]
            .into_iter()
            .chain(inner)
            .chain([ends[1]])
            .collect();
        Self::even(&all)
    }

    pub fn long(&self) -> f32 {
        (self.points.len() - 1) as f32 * self.step
    }

    /// A point so many metres along. The line goes on straight at both ends.
    pub fn point(&self, along: f32) -> V2 {
        let at = along / self.step;
        let k = (at.max(0.0) as usize).min(self.points.len() - 2);
        let (a, b) = (self.points[k], self.points[k + 1]);
        go(a, sub(b, a), at - k as f32)
    }

    /// The middle of a vehicle and the way it looks, when both its axles stand on
    /// the line, `reach` metres before and behind this place.
    #[cfg(test)]
    pub fn stand(&self, along: f32, reach: f32) -> (V2, V2) {
        let (front, back) = (self.point(along + reach), self.point(along - reach));
        let middle = [0, 1].map(|k| (front[k] + back[k]) / 2.0);
        (middle, unit(sub(front, back)))
    }

    /// The first place from `from` on for which something holds.
    pub fn find(&self, from: f32, holds: impl Fn(V2) -> bool) -> Option<f32> {
        let first = (from / self.step).ceil().max(0.0) as usize;
        let mut all = first..self.points.len();
        all.find(|&k| holds(self.points[k]))
            .map(|k| k as f32 * self.step)
    }

    /// How sharp it bends, as one over the radius in metres.
    fn bend(&self, along: f32) -> f32 {
        const AROUND: f32 = 1.5;
        let [a, b, c] = [-AROUND, 0.0, AROUND].map(|by| self.point(along + by));
        let (u, v) = (unit(sub(b, a)), unit(sub(c, b)));
        (u[0] * v[1] - u[1] * v[0]).abs().min(1.0).asin() / AROUND
    }
}

/// How someone drives: metres per second at most, metres per second gained and
/// lost each second, and how much of that a bend may ask for.
#[derive(Clone, Copy, Debug)]
pub struct Pace {
    pub cruise: f32,
    pub push: f32,
    pub brake: f32,
    pub side: f32,
}

/// A drive along a part of a line without a stop, forward or back.
#[derive(Clone, Debug, PartialEq)]
pub struct Leg {
    from: f32,
    /// Metres from one entry to the next, negative on the way back.
    step: f32,
    speeds: Vec<f32>,
    times: Vec<f32>,
}

impl Leg {
    /// `ends` is how fast it begins and how fast it should end.
    pub fn new(line: &Line, [from, to]: V2, ends: V2, pace: Pace) -> Self {
        let count = ((to - from).abs() / 0.5).ceil().max(2.0) as usize;
        let step = (to - from) / count as f32;
        let slow = |k: usize| {
            let bend = line.bend(from + step * k as f32).max(1e-4);
            (pace.side / bend).sqrt().min(pace.cruise)
        };
        let mut speeds: Vec<f32> = (0..=count).map(slow).collect();
        (speeds[0], speeds[count]) = (ends[0], ends[1]);
        let gain = |v: f32, by: f32| (v * v + 2.0 * by * step.abs()).sqrt();
        for k in 1..=count {
            speeds[k] = speeds[k].min(gain(speeds[k - 1], pace.push));
        }
        for k in (0..count).rev() {
            speeds[k] = speeds[k].min(gain(speeds[k + 1], pace.brake));
        }
        speeds[0] = ends[0];
        let mut times = vec![0.0];
        for k in 1..=count {
            let both = speeds[k] + speeds[k - 1];
            times.push(times[k - 1] + 2.0 * step.abs() / both);
        }
        Self {
            from,
            step,
            speeds,
            times,
        }
    }

    pub fn seconds(&self) -> f32 {
        self.times[self.times.len() - 1]
    }

    /// How far along the line someone is after so many seconds.
    pub fn at(&self, seconds: f32) -> f32 {
        let seconds = seconds.clamp(0.0, self.seconds());
        let next = self.times.partition_point(|&t| t <= seconds);
        let k = next.clamp(1, self.times.len() - 1) - 1;
        let (long, into) = (self.times[k + 1] - self.times[k], seconds - self.times[k]);
        let gain = (self.speeds[k + 1] - self.speeds[k]) / long;
        let far = self.speeds[k] * into + gain * into * into / 2.0;
        self.from + self.step * (k as f32 + far / self.step.abs())
    }

    /// The seconds until someone has gone so many metres.
    pub fn after(&self, metres: f32) -> f32 {
        let k = (metres / self.step.abs()).ceil() as usize;
        self.times[k.min(self.times.len() - 1)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_as_long_as_its_ways_and_arcs_and_never_jumps() {
        let line = Line::through(&[(0.0, 0.0, 0.0), (20.0, 0.0, 5.0), (20.0, 30.0, 0.0)]);
        let long = 15.0 + 25.0 + 5.0 * std::f32::consts::FRAC_PI_2;
        assert!((line.long() - long).abs() < 0.02, "{}", line.long());
        for k in 0..470 {
            let [a, b] = [0.1, 0.2].map(|by| line.point(k as f32 * 0.1 + by));
            let far = super::long(sub(b, a));
            assert!((far - 0.1).abs() < 0.002, "{k}: {far}");
        }
        assert_eq!(line.point(-2.0), [-2.0, 0.0]);
        let (at, way) = line.stand(line.long(), 1.0);
        assert!((at[1] - 30.0).abs() < 0.01 && way[1] > 0.999);
        let there = line.find(0.0, |at| at[1] > 10.0).unwrap();
        let cut = line.part(0.0, there).then(&line.part(there, line.long()));
        assert!((cut.long() - line.long()).abs() < 0.02);
    }

    #[test]
    fn who_drives_slows_down_in_bends_and_stops_where_it_should() {
        let line = Line::through(&[(0.0, 0.0, 0.0), (40.0, 0.0, 4.0), (40.0, 40.0, 0.0)]);
        let pace = Pace {
            cruise: 5.0,
            push: 1.5,
            brake: 2.0,
            side: 1.6,
        };
        let leg = Leg::new(&line, [0.0, line.long()], [5.0, 0.0], pace);
        let (mut last, mut speed) = (0.0, 5.0);
        let mut slowest = f32::MAX;
        for k in 1..(leg.seconds() * 60.0) as u32 {
            let at = leg.at(k as f32 / 60.0);
            let now = (at - last) * 60.0;
            assert!((now - speed).abs() < 0.12, "{k}: {speed} to {now}");
            if (30.0..50.0).contains(&at) {
                slowest = slowest.min(now);
            }
            (last, speed) = (at, now);
        }
        assert!((2.3..2.8).contains(&slowest), "{slowest}");
        assert!(speed < 0.1 && (leg.at(1e3) - line.long()).abs() < 0.01);
        let back = Leg::new(&line, [30.0, 20.0], [0.0, 0.0], pace);
        assert!((back.at(back.seconds()) - 20.0).abs() < 0.01);
        assert!(back.at(1.0) < 30.0 && back.after(10.0) == back.seconds());
    }
}
