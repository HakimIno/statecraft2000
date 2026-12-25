//! The ground and its water in metres, from the map that the session plays on. Both picking and drawing use the same southwest-to-northeast diagonal
//! in each cell.
use crate::camera::Vec3;
use game_core::grid::{CELL_METRES, CELLS_PER_SIDE, CHUNK_SIDE, CHUNKS_PER_SIDE, Cell};
use simulation::Relief;
use std::{
    cell::RefCell,
    collections::VecDeque,
    sync::{
        Arc, LazyLock, Mutex, OnceLock, RwLock,
        atomic::{AtomicU32, Ordering},
    },
};

const SIDE: usize = CELLS_PER_SIDE as usize + 1;
const CELL: f32 = CELL_METRES as f32;

/// Real ground as the picture needs it.
struct Terrain {
    relief: Arc<Relief>,
    /// At each corner of a cell the ground, and the level at which water stands or
    /// would stand. The ground is the bottom where it is lower than the water. Away
    /// from the water its level sinks into the ground, as [`inland`] tells.
    grid: Vec<[f32; 2]>,
    ways: OnceLock<Vec<[f32; 2]>>,
    ranges: OnceLock<Vec<Range>>,
    steepest: OnceLock<f32>,
}

impl Terrain {
    fn of(relief: &Arc<Relief>) -> Arc<Self> {
        Arc::new(Self {
            relief: relief.clone(),
            grid: inland(&known(relief)),
            ways: OnceLock::new(),
            ranges: OnceLock::new(),
            steepest: OnceLock::new(),
        })
    }

    fn ways(&self) -> &[[f32; 2]] {
        self.ways.get_or_init(|| ways(&known(&self.relief)))
    }

    fn steepest(&self) -> f32 {
        *self.steepest.get_or_init(|| steepest(&self.grid))
    }

    fn ranges(&self) -> &[Range] {
        self.ranges.get_or_init(|| ranges(&self.grid))
    }
}

/// The ground and the water at each corner of a cell, as the map has them.
fn known(relief: &Relief) -> Vec<[f32; 2]> {
    let both = relief.heights().iter().zip(relief.water());
    both.map(|(&h, &w)| [h, w].map(|v| f32::from(v) * 0.1))
        .collect()
}

/// The map knows the level of the water only close to it. A few cells away it ends
/// all at once, and so would the sand of a flat beach, along the lines of the grid.
/// Here the ground gains on the water with each step away from it instead, first
/// slowly and then faster, until no water is near. Nothing changes at the waterline.
fn inland(known: &[[f32; 2]]) -> Vec<[f32; 2]> {
    /// Metres above the water at which the map says that there is none.
    const DRY: f32 = 12.0;
    /// Cells from the waterline in which the map alone counts.
    const BEACH: f32 = 1.5;
    let gain = |far: f32| {
        let past = (far - BEACH).max(0.0);
        0.3 * past + 0.06 * past * past
    };
    // Cells to the waterline, and the level of the water there. Beside the water it
    // is where the ground between two points comes out of it.
    let mut near = vec![(f32::INFINITY, 0.0_f32); known.len()];
    let beside = |i: usize| {
        let (x, z) = (i % SIDE, i / SIDE);
        let sides = [
            (x > 0).then(|| i - 1),
            (x + 1 < SIDE).then(|| i + 1),
            (z > 0).then(|| i - SIDE),
            (z + 1 < SIDE).then(|| i + SIDE),
        ];
        sides.into_iter().flatten()
    };
    for (i, &[ground, water]) in known.iter().enumerate() {
        if water > ground {
            near[i] = (0.0, water);
            continue;
        }
        for [bottom, level] in beside(i).map(|k| known[k]) {
            if level > bottom {
                let (up, down) = ((ground - level).max(0.0), level - bottom);
                let far = up / (up + down);
                if far < near[i].0 {
                    near[i] = (far, level);
                }
            }
        }
    }
    // Twice over the map, from one corner and from the other.
    let slant = std::f32::consts::SQRT_2;
    let last = SIDE - 1;
    for z in 0..SIDE {
        for x in 0..SIDE {
            let i = z * SIDE + x;
            let from = [
                (x > 0).then(|| (i - 1, 1.0)),
                (z > 0).then(|| (i - SIDE, 1.0)),
                (x > 0 && z > 0).then(|| (i - SIDE - 1, slant)),
                (x < last && z > 0).then(|| (i - SIDE + 1, slant)),
            ];
            nearer(&mut near, i, from);
        }
    }
    for z in (0..SIDE).rev() {
        for x in (0..SIDE).rev() {
            let i = z * SIDE + x;
            let from = [
                (x < last).then(|| (i + 1, 1.0)),
                (z < last).then(|| (i + SIDE, 1.0)),
                (x < last && z < last).then(|| (i + SIDE + 1, slant)),
                (x > 0 && z < last).then(|| (i + SIDE - 1, slant)),
            ];
            nearer(&mut near, i, from);
        }
    }
    let level = |(&[ground, water], &(far, level)): (&[f32; 2], &(f32, f32))| {
        if water > ground {
            return [ground, water];
        }
        let own = ground - water;
        // Beyond its bank a river may lie higher than the ground.
        let above = if own < DRY - 0.05 {
            own
        } else {
            (ground - level).max(1.0)
        };
        [ground, ground - (above + gain(far)).min(DRY.max(own))]
    };
    known.iter().zip(&near).map(level).collect()
}

/// Take over from the points around `i` where that is a shorter way to the water.
fn nearer(near: &mut [(f32, f32)], i: usize, from: [Option<(usize, f32)>; 4]) {
    for (k, step) in from.into_iter().flatten() {
        let (far, level) = near[k];
        if far + step < near[i].0 {
            near[i] = (far + step, level);
        }
    }
}

/// The map in play. All threads read it, thousands of times for a chunk, so each
/// keeps it at hand and looks again when the turn has changed.
static NOW: LazyLock<RwLock<Arc<Terrain>>> =
    LazyLock::new(|| RwLock::new(Terrain::of(&simulation::FOUR_SEAS)));
static TURN: AtomicU32 = AtomicU32::new(1);
/// A map that a new game may play on, worked out ahead.
static NEXT: Mutex<Option<Arc<Terrain>>> = Mutex::new(None);

thread_local! {
    static OWN: RefCell<(u32, Option<Arc<Terrain>>)> = const { RefCell::new((0, None)) };
}

fn on<R>(read: impl FnOnce(&Terrain) -> R) -> R {
    OWN.with(|own| {
        let turn = TURN.load(Ordering::Acquire);
        if own.borrow().0 != turn {
            let now = NOW.read().expect("no panic while it changes").clone();
            *own.borrow_mut() = (turn, Some(now));
        }
        read(own.borrow().1.as_ref().expect("read above"))
    })
}

/// Changes with the map in play, and only then.
pub fn turn() -> u32 {
    TURN.load(Ordering::Acquire)
}

/// Work out what the picture needs of a map before it comes into play.
pub fn prepare(relief: &Arc<Relief>) {
    let next = Terrain::of(relief);
    next.ways();
    next.ranges();
    next.steepest();
    *NEXT.lock().expect("no panic while it changes") = Some(next);
}

/// Draw another map from now on. Whatever was built on the old one must go.
/// Returns whether it is another.
pub fn play_on(relief: &Arc<Relief>) -> bool {
    if on(|now| Arc::ptr_eq(&now.relief, relief)) {
        return false;
    }
    let ready = NEXT.lock().expect("no panic while it changes").take();
    let next = ready
        .filter(|t| Arc::ptr_eq(&t.relief, relief))
        .unwrap_or_else(|| Terrain::of(relief));
    *NOW.write().expect("no panic while it changes") = next;
    TURN.fetch_add(1, Ordering::Release);
    true
}

/// The middle of the nearest cell with dry and level ground around it, or the place
/// itself on a map without any.
pub fn level_near(place: [f32; 2]) -> [f32; 2] {
    /// Cells on each side that count, how much they may rise in metres, and how far
    /// from the edge of the map it stays.
    const AROUND: usize = 2;
    const RISE: f32 = 1.0;
    const EDGE: usize = 48;
    on(|t| {
        let [cx, cz] = place.map(|v| (v / CELL) as usize);
        let level = |x: usize, z: usize| {
            let mut span = [f32::MAX, f32::MIN];
            for k in z - AROUND..=z + 1 + AROUND {
                for &[ground, water] in &t.grid[k * SIDE + x - AROUND..=k * SIDE + x + 1 + AROUND] {
                    if ground < water + 0.5 {
                        return false;
                    }
                    span = [span[0].min(ground), span[1].max(ground)];
                }
            }
            span[1] - span[0] < RISE
        };
        let range = EDGE..SIDE - 1 - EDGE;
        let found = (0..SIDE).find_map(|far| {
            let lines = [cz.saturating_sub(far), cz + far];
            let rows = cz.saturating_sub(far)..=cz + far;
            rows.filter(|z| range.contains(z)).find_map(|z| {
                let whole = lines.contains(&z);
                let step = if whole { 1 } else { (2 * far).max(1) };
                (cx.saturating_sub(far)..=cx + far)
                    .step_by(step)
                    .filter(|x| range.contains(x))
                    .find(|&x| level(x, z))
                    .map(|x| [x, z])
            })
        });
        found.map_or(place, |at| at.map(|v| (v as f32 + 0.5) * CELL))
    })
}

/// Read the ground and the water at every corner of a cell, row by row.
pub fn soundings<R>(read: impl FnOnce(&[[f32; 2]]) -> R) -> R {
    on(|t| read(&t.grid))
}

/// Ground, water and the way that the water moves at each corner of a cell.
pub fn waters() -> Vec<[f32; 4]> {
    on(|t| {
        let both = t.grid.iter().zip(t.ways());
        both.map(|(&[ground, water], &[x, z])| [ground, water, x, z])
            .collect()
    })
}

/// Which way the water moves at each corner of a cell. By the open sea it is the
/// direction toward a shore nearby, no longer than one. In a river it is the
/// current in metres a second: over three, and more where it falls. Lakes hardly
/// move. The client works this out for its picture alone.
fn ways(grid: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let wet = |i: usize| grid[i][1] > grid[i][0];
    // Low ground that the sea could wash, and the way up the beach there. From a
    // river mouth, the way out ends at the other bank.
    let shoreward = |i: usize| -> Option<[f32; 2]> {
        let (x, z) = (i % SIDE, i / SIDE);
        let inside = (2..SIDE - 2).contains(&x) && (2..SIDE - 2).contains(&z);
        if !inside || grid[i][1] >= 0.1 || !(-14.0..6.0).contains(&grid[i][0]) {
            return None;
        }
        let dx = grid[i + 2][0] - grid[i - 2][0];
        let dz = grid[i + 2 * SIDE][0] - grid[i - 2 * SIDE][0];
        let long = dx.hypot(dz).max(0.4);
        let way = [dx / long, dz / long];
        let mut afloat = wet(i);
        for step in 0..16 {
            let at = |v: usize, way: f32| (v as f32 - way * step as f32).round() as usize;
            let (a, b) = (at(x, way[0]), at(z, way[1]));
            if a >= SIDE || b >= SIDE {
                return Some(way);
            }
            let k = b * SIDE + a;
            if grid[k][0] < -5.0 {
                return Some(way);
            }
            if afloat && !wet(k) {
                return None;
            }
            afloat |= wet(k);
        }
        None
    };
    let shores: Vec<_> = (0..grid.len()).map(shoreward).collect();
    let at_sea = |i: usize| grid[i][1] < 0.1 && (shores[i].is_some() || grid[i][0] < -5.0);
    let beside = |i: usize| {
        let (x, z) = ((i % SIDE) as i32, (i / SIDE) as i32);
        (-1..=1)
            .flat_map(move |dz| (-1..=1).map(move |dx| (x + dx, z + dz)))
            .filter(|&(a, b)| (0..SIDE as i32).contains(&a) && (0..SIDE as i32).contains(&b))
            .map(|(a, b)| b as usize * SIDE + a as usize)
            .filter(move |&k| k != i)
    };
    // From the sea up every river. Each point learns which one it drains to.
    let mut down: Vec<u32> = vec![u32::MAX; grid.len()];
    let mut next: VecDeque<usize> = VecDeque::new();
    for i in (0..grid.len()).filter(|&i| wet(i) && at_sea(i)) {
        down[i] = i as u32;
        if beside(i).any(|k| wet(k) && !at_sea(k)) {
            next.push_back(i);
        }
    }
    let mut upstream = Vec::new();
    while let Some(i) = next.pop_front() {
        for k in beside(i) {
            if wet(k) && down[k] == u32::MAX {
                down[k] = i as u32;
                next.push_back(k);
                upstream.push(k);
            }
        }
    }
    // How far it is to the sea. Evened out within the banks, it falls along them:
    // the shortest way alone would cut across the river.
    let apart = |i: usize, k: usize| {
        let x = (k % SIDE) as f32 - (i % SIDE) as f32;
        [x, (k / SIDE) as f32 - (i / SIDE) as f32]
    };
    let mut far = vec![0.0_f32; grid.len()];
    for &i in &upstream {
        let [x, z] = apart(i, down[i] as usize);
        far[i] = far[down[i] as usize] + x.hypot(z);
    }
    let linked = |i: usize| beside(i).filter(|&k| down[k] != u32::MAX);
    for _ in 0..60 {
        let even = |&i: &usize| {
            let (sum, count) = linked(i).fold((far[i], 1.0), |(s, n), k| (s + far[k], n + 1.0));
            sum / count
        };
        let next: Vec<f32> = upstream.iter().map(even).collect();
        for (&i, next) in upstream.iter().zip(next) {
            far[i] = next;
        }
    }
    // The steepest way down, fitted to the water around a point.
    let along = |i: usize| {
        let (mut xx, mut xz, mut zz, mut a, mut b) = (0.1, 0.0, 0.1, 0.0, 0.0);
        for k in linked(i) {
            let [x, z] = apart(i, k);
            let fall = far[i] - far[k];
            (xx, xz, zz) = (xx + x * x, xz + x * z, zz + z * z);
            (a, b) = (a + x * fall, b + z * fall);
        }
        let whole = xx * zz - xz * xz;
        [(a * zz - b * xz) / whole, (b * xx - a * xz) / whole]
    };
    let mut ways = vec![[0.0_f32; 2]; grid.len()];
    for &i in &upstream {
        // The fall over the next few points.
        let end = (0..5).fold(i, |k, _| down[k] as usize);
        let ahead = apart(i, end);
        let long = ahead[0].hypot(ahead[1]).max(1.0);
        let fall = (grid[i][1] - grid[end][1]).max(0.0) / (long * CELL);
        // Wide water is slow. Its middle lies far from any bank.
        let (x, z) = (i % SIDE, i / SIDE);
        let open = [(5, 0), (-5, 0), (0, 5), (0, -5)].iter().all(|&(dx, dz)| {
            let (a, b) = (x as i32 + dx, z as i32 + dz);
            let side = 0..SIDE as i32;
            !side.contains(&a) || !side.contains(&b) || wet(b as usize * SIDE + a as usize)
        });
        let speed = if open {
            0.7
        } else {
            3.4 + (16.0 * fall.sqrt()).min(5.0)
        };
        let [mut dx, mut dz] = along(i);
        if dx.hypot(dz) < 0.02 {
            [dx, dz] = ahead;
        }
        let long = dx.hypot(dz).max(1e-3);
        ways[i] = [dx / long * speed, dz / long * speed];
    }
    // Banks take it from the water beside them, since a cell may hold both.
    // Points between two branches settle on what lies around them.
    for _ in 0..2 {
        let before = ways.clone();
        let mut seen = vec![false; grid.len()];
        for &i in &upstream {
            for k in beside(i).filter(|&k| !(wet(k) && at_sea(k))) {
                if std::mem::replace(&mut seen[k], true) {
                    continue;
                }
                let near = beside(k).chain([k]).map(|j| before[j]);
                let near: Vec<_> = near.filter(|w| *w != [0.0; 2]).collect();
                let count = near.len().max(1) as f32;
                ways[k] = [0, 1].map(|c| near.iter().map(|w| w[c]).sum::<f32>() / count);
            }
        }
    }
    for (way, shore) in ways.iter_mut().zip(shores) {
        if let Some(shore) = shore {
            *way = shore;
        }
    }
    ways
}

fn axis(v: f32) -> (usize, f32) {
    let t = (v / CELL).clamp(0.0, CELLS_PER_SIDE as f32);
    let k = (t as usize).min(SIDE - 2);
    (k, t - k as f32)
}

fn corners(x: usize, z: usize) -> [[f32; 2]; 4] {
    let i = z * SIDE + x;
    on(|t| [i, i + 1, i + SIDE, i + SIDE + 1].map(|k| t.grid[k]))
}

/// The ground and the water at a point.
fn levels(x: f32, z: f32) -> [f32; 2] {
    let (i, u) = axis(x);
    let (j, v) = axis(z);
    let [a, b, c, d] = corners(i, j);
    [0, 1].map(|k| {
        if u + v <= 1.0 {
            a[k] + u * (b[k] - a[k]) + v * (c[k] - a[k])
        } else {
            d[k] + (1.0 - u) * (c[k] - d[k]) + (1.0 - v) * (b[k] - d[k])
        }
    })
}

/// What the eye meets from above: the ground, or the water over it.
pub fn height(x: f32, z: f32) -> f32 {
    let [ground, water] = levels(x, z);
    ground.max(water)
}

/// Metres that the ground stands above the water near it, negative below it.
/// Large where there is no water.
pub fn freeboard(x: f32, z: f32) -> f32 {
    let [ground, water] = levels(x, z);
    ground - water
}

/// Whether water hides the ground of a whole cell, with a margin.
pub fn sunk(cell: Cell) -> bool {
    let (x, z) = cell.coordinates();
    let corners = corners(x as usize, z as usize);
    corners.iter().all(|[ground, water]| water - ground > 1.0)
}

/// Metres that the ground of a cell rises from its lowest corner to its highest.
pub fn relief(cell: Cell) -> f32 {
    let (x, z) = cell.coordinates();
    let ends = corners(x as usize, z as usize).map(|[ground, _]| ground);
    let high = ends.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    high - ends.iter().copied().fold(f32::INFINITY, f32::min)
}

/// What each chunk holds, row-major.
struct Range {
    /// The lowest and the highest that the eye can meet. Used for culling.
    low: f32,
    high: f32,
    /// Whether any water stands in it.
    wet: bool,
}

fn ranges(grid: &[[f32; 2]]) -> Vec<Range> {
    let (per_side, side) = (CHUNKS_PER_SIDE as usize, CHUNK_SIDE as usize);
    (0..per_side * per_side)
        .map(|chunk| {
            let (cx, cz) = ((chunk % per_side) * side, (chunk / per_side) * side);
            let mut range = Range {
                low: f32::INFINITY,
                high: f32::NEG_INFINITY,
                wet: false,
            };
            for z in cz..=cz + side {
                for &[ground, water] in &grid[z * SIDE + cx..=z * SIDE + cx + side] {
                    let top = ground.max(water);
                    range.low = range.low.min(top);
                    range.high = range.high.max(top);
                    range.wet |= water > ground;
                }
            }
            range
        })
        .collect()
}

/// The steepest rise over run of any triangle that the eye can meet.
fn steepest(grid: &[[f32; 2]]) -> f32 {
    let top = |i: usize| grid[i][0].max(grid[i][1]);
    let mut most = 0.0_f32;
    for z in 0..SIDE - 1 {
        for i in z * SIDE..z * SIDE + SIDE - 1 {
            let [a, b, c, d] = [i, i + 1, i + SIDE, i + SIDE + 1].map(top);
            let of = |x: f32, z: f32| (x * x + z * z) / (CELL * CELL);
            most = most.max(of(b - a, c - a)).max(of(d - c, d - b));
        }
    }
    most.sqrt()
}

/// How steep the ground of the map in play gets at most, as rise over run.
pub fn grade() -> f32 {
    on(Terrain::steepest)
}

pub fn chunk_range(chunk: usize) -> (f32, f32) {
    on(|t| (t.ranges()[chunk].low, t.ranges()[chunk].high))
}

/// Whether any water stands in a chunk.
pub fn wet(chunk: usize) -> bool {
    on(|t| t.ranges()[chunk].wet)
}

pub fn point(x: f32, z: f32) -> Vec3 {
    [x, height(x, z), z]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The map that the game ships with.
    static MAP: LazyLock<Arc<Terrain>> = LazyLock::new(|| Terrain::of(&simulation::FOUR_SEAS));

    #[test]
    fn ground_and_water_are_continuous_and_agree_with_the_rules() {
        use simulation::{FOUR_SEAS, Ground};
        for (i, [ground, water]) in MAP.grid.iter().enumerate() {
            let top = ground.max(*water);
            assert!((0.0..700.0).contains(&top), "{i} {top}");
            for k in [(i % SIDE != 0).then(|| i - 1), i.checked_sub(SIDE)] {
                let Some([g, w]) = k.map(|k| MAP.grid[k]) else {
                    continue;
                };
                // No higher than a wall of rock may be.
                assert!((g.max(w) - top).abs() < CELL * 2.5, "{i}");
            }
        }
        // What can be built on is dry all over, and what is sunk is water.
        for z in (0..CELLS_PER_SIDE).step_by(3) {
            for x in 0..CELLS_PER_SIDE {
                let cell = Cell::new(x, z).unwrap();
                let at = |u: f32, v: f32| freeboard((x as f32 + u) * CELL, (z as f32 + v) * CELL);
                if FOUR_SEAS.ground(cell) == Ground::Open {
                    let dry = [0.0, 0.5, 1.0]
                        .iter()
                        .all(|&u| at(u, 0.3) > 0.2 && at(0.6, u) > 0.2);
                    assert!(dry && !sunk(cell), "{cell:?}");
                }
                if sunk(cell) {
                    assert_eq!(FOUR_SEAS.ground(cell), Ground::Water);
                    assert!(at(0.4, 0.4) < -0.9);
                }
            }
        }
        // The sea lies at zero all the way to the edge.
        assert_eq!(height(16_000.0, 16_000.0), 0.0);
        assert_eq!(height(-50.0, 8000.0), 0.0);
        assert!(freeboard(13_000.0, 15_000.0) < -20.0);
        assert!(wet(624) && !MAP.ranges().iter().all(|r| r.wet));
    }

    #[test]
    fn a_beach_rises_evenly_until_no_water_is_near() {
        let raw = known(&MAP.relief);
        let above = |[ground, water]: [f32; 2]| ground - water;
        let (mut jumps, mut edges) = (0, 0);
        for (i, own) in MAP.grid.iter().enumerate() {
            // The land and the waterline are where the map has them.
            assert_eq!(own[0], raw[i][0], "{i}");
            assert_eq!(above(*own) < 0.0, above(raw[i]) < 0.0, "{i}");
            for k in [(i % SIDE != 0).then(|| i - 1), i.checked_sub(SIDE)] {
                let Some(k) = k else { continue };
                let flat = (own[0] - MAP.grid[k][0]).abs() < 1.0;
                if !flat || above(raw[i]) <= 0.0 || above(raw[k]) <= 0.0 {
                    continue;
                }
                let step = |grid: &[[f32; 2]]| (above(grid[i]) - above(grid[k])).abs();
                edges += usize::from(step(&raw) > 5.0);
                // Higher up nothing shows how far the water is.
                let low = above(*own).min(above(MAP.grid[k])) < 4.0;
                jumps += usize::from(low && step(&MAP.grid) > 3.0);
            }
        }
        assert!(edges > 1000, "the map has {edges} edges to even out");
        // A few are left where two waters of different heights are close together.
        assert!(jumps < 20, "{jumps} of {edges}");
    }

    #[test]
    fn rivers_run_down_to_the_sea_and_surf_runs_up_the_beach() {
        let level = |i: usize| MAP.grid[i][1];
        let wet = |i: usize| MAP.grid[i][1] > MAP.grid[i][0];
        let near = |x: f32, z: f32| z.round() as usize * SIDE + x.round() as usize;
        let (mut rivers, mut wrong) = (0, 0);
        let (mut banks, mut across) = (0.0_f32, 0.0_f32);
        for i in (0..MAP.grid.len()).filter(|&i| wet(i) && level(i) > 0.35) {
            let way = MAP.ways()[i];
            let speed = way[0].hypot(way[1]);
            assert!(speed < 8.5, "{i} {speed}");
            // Lakes without a river to the sea lie still.
            if speed == 0.0 {
                continue;
            }
            rivers += 1;
            // Water that is no higher lies ahead, and none that is much lower behind.
            let (x, z) = ((i % SIDE) as i32, (i / SIDE) as i32);
            let (mut ahead, mut behind) = (f32::INFINITY, f32::INFINITY);
            for (dx, dz) in (-3..=3).flat_map(|dz| (-3..=3).map(move |dx| (dx, dz))) {
                let k = (z + dz) as usize * SIDE + (x + dx) as usize;
                let along = (dx as f32 * way[0] + dz as f32 * way[1]) / speed;
                if wet(k) && along > 0.5 {
                    ahead = ahead.min(level(k));
                } else if wet(k) && along < -0.5 {
                    behind = behind.min(level(k));
                }
            }
            wrong += usize::from(ahead > level(i) + 0.05 || behind < ahead - 0.5);
            // By a bank, how squarely the current runs at it or away from it.
            let (mut nx, mut nz) = (0.0, 0.0);
            for (dx, dz) in (-2..=2).flat_map(|dz| (-2..=2).map(move |dx| (dx, dz))) {
                if !wet((z + dz) as usize * SIDE + (x + dx) as usize) {
                    (nx, nz) = (nx + dx as f32, nz + dz as f32);
                }
            }
            let bank = f32::hypot(nx, nz);
            if bank > 6.0 {
                banks += 1.0;
                across += ((nx * way[0] + nz * way[1]) / (bank * speed)).abs();
            }
        }
        assert!(rivers > 3_000, "{rivers}");
        // A few points lie where two branches meet.
        assert!(wrong * 50 < rivers, "{wrong} of {rivers}");
        // The current follows the banks. The shortest way to the sea scores 0.35.
        assert!(
            banks > 3_000.0 && across / banks < 0.2,
            "{across} of {banks}"
        );
        // By the open sea the way points up the beach.
        let (mut shores, mut wrong) = (0, 0);
        for i in (0..MAP.grid.len()).filter(|&i| wet(i) && level(i) == 0.0 && MAP.grid[i][0] > -4.0)
        {
            let [dx, dz] = MAP.ways()[i];
            if (0.6..=1.001).contains(&dx.hypot(dz)) {
                let (x, z) = ((i % SIDE) as f32, (i / SIDE) as f32);
                shores += 1;
                let up = MAP.grid[near(x + 2.0 * dx, z + 2.0 * dz)][0];
                wrong += usize::from(up < MAP.grid[i][0]);
            }
        }
        // But for spits, where the beach falls off again.
        assert!(wrong * 50 < shores, "{wrong} of {shores}");
        assert!(shores > 5_000, "{shores}");
    }

    #[test]
    fn chunk_ranges_bound_the_ground() {
        let side = (CHUNK_SIDE * CELL_METRES) as f32;
        for (chunk, x, z) in [
            (0, 10.0, 10.0),
            (52, 1608.0, 1608.0),
            (624, 15_990.0, 15_990.0),
        ] {
            let (low, high) = chunk_range(chunk);
            let h = height(x, z);
            assert!(low <= h && h <= high, "{chunk}: {low} {h} {high}");
            assert!(x < side * 25.0);
        }
        assert!(MAP.ranges().iter().any(|r| r.high - r.low > 100.0));
    }
}
