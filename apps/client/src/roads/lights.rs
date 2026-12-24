//! Traffic lights: which junctions have them, and what they show when. All follow
//! from the presentation clock, so the [vehicles](crate::traffic), the people and the
//! lamps on the poles agree without telling each other.
use super::{
    Class, Setting, distance,
    net::{Arm, Net, Node},
};
use game_core::road::{RoadKind, Tier};
use std::cmp::Reverse;

/// Seconds after which the lights of a junction begin again. The clock of the town
/// starts anew after a whole number of these.
pub const CYCLE: f64 = 45.0;
/// Seconds of green and amber together. Each of two ways has half of the cycle, and
/// between them everyone waits. Matches `signal` in `boxes.wgsl`.
pub const AMBER: f64 = 19.0;

/// When a way through a junction turns green, in quarters of a second from the
/// beginning of a cycle.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Light(pub u8);

impl Light {
    const STEPS: u32 = (CYCLE * 4.0) as u32;

    fn new(steps: u32) -> Self {
        Self((steps % Self::STEPS) as u8)
    }

    /// The light of whoever crosses this way.
    fn other(self) -> Self {
        Self::new(u32::from(self.0) + Self::STEPS / 2)
    }

    /// Seconds since it last turned green.
    pub fn since(self, clock: f64) -> f64 {
        (clock - f64::from(self.0) * 0.25).rem_euclid(CYCLE)
    }

    /// The first moment from `clock` on at which it has been green for less than
    /// `open` seconds.
    pub fn next(self, clock: f64, open: f64) -> f64 {
        let since = self.since(clock);
        if since <= open {
            clock
        } else {
            clock + CYCLE - since
        }
    }

    /// The last such moment up to `clock`.
    pub fn last(self, clock: f64, open: f64) -> f64 {
        clock - (self.since(clock) - open).max(0.0)
    }
}

/// How a strand meets the junction at one of its ends.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Meeting {
    /// Metres from the end of the strand to the edge of the junction. None where no
    /// more than two roads meet.
    pub mouth: Option<f32>,
    /// For whoever comes to the junction.
    pub light: Option<Light>,
    /// Whoever comes there has to wait for those on the larger road.
    pub yields: bool,
}

/// What painting the roads knows about a strand.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Approach {
    pub ends: [Meeting; 2],
    /// There is room for people to cross at its ends.
    pub room: bool,
    pub ring: bool,
}

/// Metres between two junctions with lights. Whoever waits at one would stand in the
/// other if they were closer. Where only streets meet and one of them ends, a sign is
/// enough unless the next lights are far.
const APART: [f32; 2] = [72.0, 120.0];
/// Metres that vehicles need to wait on.
const QUEUE: f32 = 34.0;

fn class(net: &Net, arm: Arm) -> Class {
    net.road_of(arm).0.class
}

fn lanes(net: &Net, arm: Arm) -> u32 {
    let [a, b] = class(net, arm).kind.spec().lanes;
    u32::from(a) + u32::from(b)
}

/// How much goes on at a junction that may have lights, and whether it is a small one.
fn weight(net: &Net, node: &Node, strands: &[Approach]) -> Option<(bool, u32)> {
    let all = || node.arms.iter().map(|&a| (a, class(net, a)));
    let plain = all().all(|(a, c)| {
        let own = &strands[a.strand as usize];
        !c.is_fast() && c.setting == Setting::Town && !c.bridge && !own.ring
    });
    // Lanes lead into it as they lead into any other place on the way.
    let mut wide = all().filter(|(a, c)| {
        let long = net.strands[a.strand as usize].length();
        let mouth = |m: &Meeting| m.mouth.unwrap_or(0.0);
        let own = &strands[a.strand as usize];
        let free = long - own.ends.iter().map(mouth).sum::<f32>();
        c.has_crossings() && c.kind != RoadKind::Lane && own.room && free > QUEUE
    });
    let count = wide.clone().count();
    let avenue = wide.any(|(_, c)| c.kind.spec().tier == Tier::Avenue);
    // The lorries of a harbour go by their own time.
    let level = node.level <= super::bridges::LIFTED;
    let own = plain && level && count >= 3;
    let all = || node.arms.iter().map(|&a| lanes(net, a)).sum();
    own.then(|| (count == 3 && !avenue, all()))
}

/// Find the junctions with lights, and who waits at the others. Some are `barred` from
/// having any.
pub fn place(net: &Net, strands: &mut [Approach], barred: &[bool]) {
    let mut wanted: Vec<(bool, u32, usize)> = net
        .nodes
        .iter()
        .enumerate()
        .filter(|(i, n)| n.arms.len() > 2 && !barred[*i])
        .filter_map(|(i, n)| weight(net, n, strands).map(|(small, w)| (small, w, i)))
        .collect();
    let key = |&(small, weight, i): &(bool, u32, usize)| {
        let [x, z] = net.nodes[i].at.map(|v| (v * 100.0) as i32);
        (small, Reverse(weight), z, x)
    };
    wanted.sort_by_key(key);
    let mut lit: Vec<usize> = Vec::new();
    for (small, _, i) in wanted {
        let at = net.nodes[i].at;
        let apart = APART[usize::from(small)];
        if lit.iter().all(|&o| distance(net.nodes[o].at, at) > apart) {
            lit.push(i);
        }
    }
    for (i, node) in net.nodes.iter().enumerate() {
        if node.arms.len() < 3 {
            continue;
        }
        // The road with the most lanes goes first.
        let share = |p: &&[u8; 2]| {
            let own = p.map(|k| lanes(net, node.arms[usize::from(k)]));
            (own[0] + own[1], Reverse(p[0]))
        };
        let main = node.through.iter().max_by_key(share);
        let first = |k: usize| match main {
            Some(pair) => pair.contains(&(k as u8)),
            None => k.is_multiple_of(2),
        };
        let light = lit.contains(&i).then(|| {
            // Neighbours do not change at once.
            let [x, z] = node.at.map(|v| (v / 8.0) as u32);
            Light::new((x.wrapping_mul(29) ^ z.wrapping_mul(53)) % 24 * 4)
        });
        for (k, arm) in node.arms.iter().enumerate() {
            let end = &mut strands[arm.strand as usize].ends[usize::from(arm.back)];
            end.light = light.map(|l| if first(k) { l } else { l.other() });
            end.yields = light.is_none() && !first(k);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_ways_are_never_green_at_once() {
        for steps in [0, 7, 100, 179] {
            let (one, two) = (Light::new(steps), Light::new(steps).other());
            assert_eq!(two.other(), one);
            for k in 0..900 {
                let clock = 3_500.0 + f64::from(k) * 0.05;
                let goes = |l: Light| l.since(clock) < AMBER;
                assert!(!(goes(one) && goes(two)), "{clock}");
            }
        }
        assert_eq!(3_600.0 % CYCLE, 0.0, "the clock starts again unnoticed");
    }

    /// The lamps on the poles are drawn by a clock of their own.
    #[test]
    fn the_shader_changes_the_lights_in_the_same_moments() {
        let shader = include_str!("../boxes.wgsl");
        let own = shader.split("fn signal(").nth(1).unwrap();
        let own = own.split("\n}").next().unwrap();
        for part in [
            format!("fract((g.forward.w - green*0.25)/{CYCLE}.)*{CYCLE}."),
            format!("case RED: {{ return select(0., 1., since >= {AMBER}.); }}"),
            format!("since < {AMBER}.); }}"),
        ] {
            assert!(own.contains(&part), "{part}");
        }
    }

    #[test]
    fn the_next_and_the_last_green_lie_on_both_sides_of_a_moment() {
        let light = Light::new(33);
        for k in 0..2_000 {
            let clock = f64::from(k) * 0.11 - 40.0;
            let (next, last) = (light.next(clock, 10.0), light.last(clock, 10.0));
            assert!(last <= clock && clock <= next && next - last < CYCLE);
            for at in [next + 1e-6, last - 1e-6] {
                assert!(light.since(at) <= 10.0 + 1e-3, "{at}");
            }
        }
    }
}
