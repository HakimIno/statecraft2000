//! The builders of a site: some nail wood together at a trestle, and others look on or
//! talk about what comes next. Ambient only.
use super::{STOREY, Site, deck, frame_of, rows, standing};
use crate::{
    crowd,
    models::{Country, Model, Pose},
    roads::Plot,
    scene::{Drawing, relief},
    traffic::scramble,
};
use std::f32::consts::PI;

/// The floor of the models of `construction.py`, and in one with a frame that of the
/// next storey.
const GROUND: f32 = 0.05;
const SLAB: f32 = GROUND + 3.27;

/// What builders do together, on level ground.
enum Job {
    /// One at a trestle.
    Bench,
    Watch,
    Talk(u8),
}

/// A job, where on the site it is done from its middle, and the way it turns.
type Task = (Job, [f32; 2], f32);

impl Site<'_> {
    /// Those at one of the models that bring their own ground.
    pub(super) fn yard_crew(&self, part: &mut Drawing, model: Model, pad: Plot, high: f32) {
        if model == self.style.yard {
            let tasks = [
                (Job::Bench, [-2.4, 1.3], 0.3),
                (Job::Talk(3), [0.3, 2.3], 0.8),
                (Job::Watch, [-4.3, 2.4], 2.6),
            ];
            return self.crew(part, pad, high + GROUND, &tasks);
        }
        let tasks = [
            (Job::Bench, [-1.9, 4.1], 0.0),
            (Job::Talk(2), [-4.7, 5.0], 1.2),
            (Job::Watch, [-3.3, 3.5], PI - 0.7),
        ];
        self.crew(part, pad, high + GROUND, &tasks);
        // A floor of concrete stands already, and beams of wood do not carry a trestle.
        let floor = model == self.style.house[1] && model != Model::JapanFrame;
        if floor {
            let tasks = [
                (Job::Bench, [1.0, -3.9], PI + 0.2),
                (Job::Watch, [4.2, -3.5], 0.4),
            ];
            self.crew(part, pad, high + SLAB, &tasks);
        }
    }

    /// Those on the floor that is being built, between the columns and beside what lies
    /// there.
    pub(super) fn floor_crew(&self, part: &mut Drawing) {
        let risen = self.risen();
        let plot = self.plan.walls;
        let size = self.plan.ring();
        let [w, d] = frame_of(size.map(|s| s / 2.0));
        let (Some(near), 1..) = (deck([w, d]), risen) else {
            return;
        };
        let (_, high) = relief(Plot { size, ..plot });
        let top = f32::from(risen) * STOREY;
        let core = self.behind().is_none();
        // The opening that loads come up through, and where they are left: up to the
        // last of the places that a crane may choose, `SHIFTS` in tower.rs.
        let out = self.aside();
        let [opening, load] = match self.country {
            Country::Singapore => [1.7, 1.5],
            _ => [0.85, 0.7],
        };
        let lifts = |x: f32, z: f32, room: f32| {
            let from = x.abs() < 3.45 + room && (z + out).abs() < opening + room;
            let to = (x + out).abs() < load + room && (z + 0.85).abs() < 4.05 + room;
            from || to
        };
        let free = |[x, z]: [f32; 2], room: f32| {
            let on_deck = (x - near[0]).abs() < 3.0 + room && (z - near[1]).abs() < 1.9 + room;
            let column = rows(w).any(|a| (x - a).abs() < 0.3 + room)
                && rows(d).any(|b| (z - b).abs() < 0.3 + room);
            let inside = x.abs() < w - 0.6 - room && z.abs() < d - 0.6 - room;
            inside
                && !on_deck
                && !column
                && !lifts(x, z, room)
                && !(core && x.hypot(z) < 2.0 + room)
        };
        let mut spots: Vec<[f32; 2]> = Vec::new();
        let step = |half: f32| (0..(half * 2.0) as i32).map(move |i| i as f32 + 0.5 - half);
        for z in step(d) {
            spots.extend(step(w).map(|x| [x, z]));
        }
        // Close to what they need, and not on top of each other.
        let far = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
        spots.sort_by(|a, b| far(*a, near).total_cmp(&far(*b, near)));
        let mut tasks: Vec<Task> = Vec::new();
        for (job, room) in [
            (Job::Bench, 1.1),
            (Job::Talk(2), 0.8),
            (Job::Watch, 0.4),
            (Job::Bench, 1.1),
        ] {
            let alone = |at: [f32; 2]| tasks.iter().all(|t| far(t.1, at) > 1.6 + room);
            let Some(&at) = spots.iter().find(|&&at| free(at, room) && alone(at)) else {
                continue;
            };
            let own = scramble((at[0] * 8.0) as i64 as u64 ^ u64::from(self.own()) << 20);
            tasks.push((job, at, (own % 628) as f32 / 100.0));
        }
        self.crew(part, plot, high + top, &tasks);
    }

    fn own(&self) -> u32 {
        let (x, z) = self.works.becomes.cell.coordinates();
        x.wrapping_mul(0x9e37_79b9) ^ z.wrapping_mul(0x85eb_ca6b)
    }

    fn crew(&self, part: &mut Drawing, plot: Plot, y: f32, tasks: &[Task]) {
        let out = &mut part.instances;
        for (k, (job, middle, turn)) in tasks.iter().enumerate() {
            // From the middle of what they do.
            let (s, c) = turn.sin_cos();
            let spot = |[u, v]: [f32; 2]| {
                let [x, z] = plot.place([middle[0] + u * c + v * s, middle[1] - u * s + v * c]);
                [x, y, z]
            };
            let turn = turn + plot.turn;
            let mut put = |pose, at, way| {
                out.push(crowd::stand(pose, spot(at), turn + way, self.country));
            };
            match *job {
                Job::Bench => {
                    // Their hands reach the wood that lies on it.
                    put(Pose::Hammer, [-0.07, 0.57], PI);
                    let mesh = self.catalog.mesh(Model::WorksTrestle, 0);
                    let mut at = spot([0.0; 2]);
                    at[1] += mesh.rise;
                    let trestle = standing(Model::WorksTrestle, 0, 0, at, mesh.half, turn);
                    out.push(trestle);
                }
                Job::Watch => put(Pose::Watch, [0.0; 2], 0.0),
                Job::Talk(of) => {
                    let number =
                        scramble(u64::from(self.own()) << 8 ^ k as u64 ^ y.to_bits() as u64);
                    for (pose, at, way) in crowd::group(number as u16, of, true, 0.0) {
                        put(pose, at, way);
                    }
                }
            }
        }
    }
}
