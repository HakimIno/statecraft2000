//! From a drawing to ground: coasts broken up by noise, valleys that running
//! water cuts, brooks where it gathers, banks, beaches and the bottom of the sea.
//! Every length is in cells of 16 m unless it says metres.
use crate::tools::{
    AROUND, Chance, Grid, N, STEEPEST, V2, curve, drain, ease_slopes, erode, inside, smooth, sweep,
    to_leg,
};

/// Cells from a river or a lake within which its banks shape the ground.
const VALE: f32 = 13.0;
/// Metres that a wall of rock may rise from one point to the next.
pub const SHEER: f32 = 38.0;
/// Points beside water that know its level, so that a beach can fade out.
const REACH: f32 = 6.0;
/// The least half width of a stream. Any less, and it breaks up on the grid.
const THIN: f32 = 0.8;
/// Metres that a bank rises for each cell away from the water.
const BANK: f32 = 1.2;
/// Water lies this far below the ground where there is none, in metres.
const DRY: f32 = 12.0;

/// One coast, drawn as the corners of an outline.
#[derive(Clone, Debug)]
pub struct Land {
    /// Whose it is, from 1 on. 0 where several countries share it.
    pub nation: u8,
    pub outline: Vec<V2>,
    /// How far bays and capes reach.
    pub ragged: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Oval {
    pub at: V2,
    pub radii: V2,
}

/// Mountains along a line.
#[derive(Clone, Debug)]
pub struct Range {
    pub line: Vec<V2>,
    pub wide: f32,
    /// How strongly it is pushed up.
    pub strong: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Volcano {
    pub at: V2,
    pub wide: f32,
    /// Its height in metres.
    pub tall: f32,
}

/// A river from its source to the sea.
#[derive(Clone, Debug)]
pub struct River {
    pub line: Vec<V2>,
    /// Half its width at the mouth.
    pub half: f32,
    /// Metres above the sea at the source.
    pub source: f32,
}

/// What a map is made from.
#[derive(Clone, Debug, Default)]
pub struct Drawing {
    pub seed: u32,
    pub lands: Vec<Land>,
    /// Small round islands, and whose each is.
    pub islets: Vec<(u8, Oval)>,
    pub ranges: Vec<Range>,
    pub volcanoes: Vec<Volcano>,
    pub rivers: Vec<River>,
    pub lakes: Vec<Oval>,
    /// Where lands come close the sea runs between them, half so many cells wide:
    /// between those of one country and between those of two. None lets lands meet.
    pub straits: Option<[f32; 2]>,
}

/// One round of running water, on a grid with so many points along a side.
#[derive(Clone, Copy, Debug)]
pub struct Stage {
    pub side: usize,
    pub steps: u32,
    pub speed: f32,
    /// Steps for which the water keeps its way.
    pub keep: u32,
}

/// Where the sea begins.
pub struct Coasts {
    /// Cells to the coast as it was drawn, positive on land.
    pub shore: Grid,
    pub land: Vec<bool>,
    /// Cells from the land, and from the sea.
    pub sea_off: Grid,
    pub land_in: Grid,
    /// The country of the outline that holds a point.
    pub drawn: Vec<u8>,
}

/// A stretch of water: its middle line with half width and level at each point.
struct Stream(Vec<(V2, f32, f32)>);

/// Ground and water in metres at every point. Where there is no water its level
/// is not a number.
pub struct Ground {
    pub heights: Vec<f32>,
    pub water: Vec<f32>,
    /// Cells to the nearest bank of a river or a lake, negative in the water.
    pub bank: Vec<f32>,
}

fn cell_of(i: usize) -> V2 {
    [(i % N) as f32, (i / N) as f32]
}

/// Break up the coasts of a drawing. Land stays where `kept` is near.
pub fn coasts(drawing: &Drawing, kept: Option<&Grid>) -> Coasts {
    let chance = Chance(drawing.seed);
    // A point asks for the land at a place beside it, so that bays and capes
    // appear. All outlines are bent by the same noise, each as far as it is ragged.
    let field = |wide: f32, octaves: u32, salt: u32| {
        Grid::make(N, move |p| chance.rough(p, wide, octaves, salt)).v
    };
    let bend = [field(88.0, 5, 11), field(88.0, 5, 23), field(34.0, 5, 37)];
    let small = [field(22.0, 4, 41), field(22.0, 4, 43)];
    let nation_at = |p: V2| {
        let i = p[1] as usize * N + p[0] as usize;
        let deep = |land: &Land| {
            let k = land.ragged;
            let bent = [p[0] + k * bend[0][i], p[1] + k * bend[1][i]];
            inside(bent, &land.outline) + 0.62 * k * bend[2][i]
        };
        let mut best = (f32::NEG_INFINITY, 0);
        if let Some(half) = drawing.straits {
            let depths: Vec<f32> = drawing.lands.iter().map(deep).collect();
            for (k, (land, &own)) in drawing.lands.iter().zip(&depths).enumerate() {
                // A strait follows the line that lies as deep in both.
                let others = drawing.lands.iter().zip(&depths).enumerate();
                let cut = others
                    .filter(|(j, _)| *j != k)
                    .map(|(_, (other, &there))| {
                        let half = half[usize::from(other.nation != land.nation)];
                        (own - there) / 2.0 - half
                    })
                    .fold(own, f32::min);
                if cut > best.0 {
                    best = (cut, land.nation);
                }
            }
        }
        let apart = drawing.straits.is_some();
        let lands = drawing.lands.iter().filter(|_| !apart);
        let lands = lands.map(|land| (deep(land), land.nation));
        let islets = drawing.islets.iter().map(|&(nation, oval)| {
            let ([x, z], [a, b]) = (oval.at, oval.radii);
            let bent = [p[0] + 5.0 * small[0][i], p[1] + 5.0 * small[1][i]];
            let (dx, dz) = ((bent[0] - x) / a, (bent[1] - z) / b);
            ((1.0 - dx.hypot(dz)) * a.min(b), nation)
        });
        lands
            .chain(islets)
            .fold(best, |a, b| if b.0 > a.0 { b } else { a })
    };
    let edge = |[x, z]: V2| x.min(z).min((N - 1) as f32 - x).min((N - 1) as f32 - z);
    let mut shore = Grid::make(N, |p| {
        let i = p[1] as usize * N + p[0] as usize;
        // The sea goes all the way round, in wide bays where no town is near.
        let bays = 34.0 * smooth(-0.35, 0.45, chance.rough(p, 120.0, 2, 49));
        let bays = bays * kept.map_or(1.0, |town| smooth(10.0, 55.0, town.v[i]));
        let room = edge(p) - 19.0 - bays - 9.0 * chance.rough(p, 46.0, 4, 47);
        let own = nation_at(p).0;
        kept.map_or(own, |town| own.max(9.0 - town.v[i])).min(room)
    });
    // What the sea does not reach is no sea: outlines that nearly meet leave
    // gaps between them.
    let mut open = vec![false; N * N];
    let mut next = vec![0];
    open[0] = true;
    while let Some(i) = next.pop() {
        let (x, z) = (i % N, i / N);
        let beside = [
            (x > 0).then(|| i - 1),
            (x < N - 1).then(|| i + 1),
            (z > 0).then(|| i - N),
            (z < N - 1).then(|| i + N),
        ];
        for k in beside.into_iter().flatten() {
            if !open[k] && shore.v[k] <= 0.0 {
                open[k] = true;
                next.push(k);
            }
        }
    }
    let gap = Grid::distance(N, |i| shore.v[i] <= 0.0 && !open[i]);
    let sea = Grid::distance(N, |i| open[i]);
    for (i, s) in shore.v.iter_mut().enumerate() {
        if gap.v[i] < 9.0 {
            *s = s.max(sea.v[i].min(9.0));
        }
    }
    let land: Vec<bool> = shore.v.iter().map(|&s| s > 0.0).collect();
    let sea_off = Grid::distance(N, |i| land[i]);
    let land_in = Grid::distance(N, |i| !land[i]);
    let drawn = Grid::make(N, |p| {
        let i = p[1] as usize * N + p[0] as usize;
        if land[i] {
            f32::from(nation_at(p).1)
        } else {
            0.0
        }
    });
    Coasts {
        drawn: drawn.v.iter().map(|&v| v as u8).collect(),
        shore,
        land,
        sea_off,
        land_in,
    }
}

/// Raise mountains, let water run and shape beds, banks and beaches. The ground
/// is level near `town`, and brooks keep away from it. `say` hears of every step
/// and may answer that nobody wants the map any more.
pub fn carve(
    drawing: &Drawing,
    coasts: &Coasts,
    town: &Grid,
    pace: [Stage; 3],
    say: &dyn Fn(&str) -> bool,
) -> Option<Ground> {
    let chance = Chance(drawing.seed);
    let Coasts {
        shore,
        land,
        sea_off,
        land_in,
        ..
    } = coasts;
    // Rivers wind a little, and rise faster the nearer they are to their source.
    let mut streams: Vec<Stream> = Vec::new();
    for (k, river) in drawing.rivers.iter().enumerate() {
        let (wide, source) = (river.half, river.source);
        let line = curve(&river.line);
        let last = (line.len() - 1) as f32;
        let salt = 60 + 3 * k as u32;
        let mut own: Vec<(V2, f32, f32)> = Vec::new();
        for (i, &p) in line.iter().enumerate() {
            let t = i as f32 / last;
            let loose = 5.0 * smooth(0.0, 0.1, t) * smooth(14.0, 30.0, town.at(p));
            let at = [
                p[0] + loose * chance.rough(p, 26.0, 3, salt),
                p[1] + loose * chance.rough(p, 26.0, 3, salt + 1),
            ];
            let half = wide * (0.32 + 0.68 * t.powf(0.8)) * smooth(-0.02, 0.05, t);
            let up = source * (1.0 - smooth(0.0, 0.86, t)).powf(1.6);
            own.push((at, half.max(THIN), up));
        }
        // One that runs into another ends at its level, not at the sea's.
        let end = own[own.len() - 1].0;
        let other = streams.iter().flat_map(|s| &s.0);
        let far = |q: &V2| (q[0] - end[0]).hypot(q[1] - end[1]);
        if let Some(&(q, _, level)) = other.min_by(|a, b| far(&a.0).total_cmp(&far(&b.0)))
            && far(&q) < 9.0
        {
            for (i, (at, _, up)) in own.iter_mut().enumerate() {
                let t = i as f32 / last;
                *up = level + *up * (1.0 - level / source).max(0.1);
                let pull = smooth(0.8, 1.0, t);
                *at = [0, 1].map(|c| at[c] + (q[c] - end[c]) * pull);
            }
        }
        streams.push(Stream(own));
    }

    // How fast the ground rises: ranges, and gentle country between them.
    let rise = |p: V2| {
        let bent = [
            p[0] + 16.0 * chance.rough(p, 60.0, 3, 5),
            p[1] + 16.0 * chance.rough(p, 60.0, 3, 7),
        ];
        let mut up = 0.0_f32;
        for range in &drawing.ranges {
            let (wide, strong) = (range.wide, range.strong);
            let mut near = f32::INFINITY;
            for leg in range.line.windows(2) {
                near = near.min(to_leg(bent, leg[0], leg[1]).0);
            }
            up = up.max(strong * (-(near / wide).powi(2)).exp());
        }
        let hills = 0.016 + 0.11 * smooth(0.0, 0.9, chance.rough(p, 80.0, 4, 83));
        let from_sea = 0.12 + 0.88 * smooth(4.0, 46.0, land_in.at(p));
        let from_town = smooth(5.0, 40.0, town.at(p));
        let broken = (1.0 + 0.9 * chance.rough(p, 26.0, 4, 87)).max(0.12);
        (up + hills) * broken * from_sea * (0.05 + 0.95 * from_town)
    };
    let mut h = Grid::make(251, |p| 30.0 + 40.0 * chance.rough(p, 34.0, 5, 91));
    for Stage {
        side,
        steps,
        speed,
        keep,
    } in pace
    {
        h = h.resize(side);
        let up = Grid::make(side, |p| speed * rise(p));
        let scale = (N - 1) / (side - 1);
        let mut fixed: Vec<bool> = (0..side * side)
            .map(|i| !land[(i / side) * scale * N + (i % side) * scale])
            .collect();
        for (i, f) in fixed.iter().enumerate() {
            if *f {
                h.v[i] = 0.0;
            }
        }
        for Stream(line) in &streams {
            for &([x, z], _, level) in line {
                let at = |v: f32| ((v / scale as f32).round().max(0.0) as usize).min(side - 1);
                let i = at(z) * side + at(x);
                if !fixed[i] {
                    fixed[i] = true;
                    h.v[i] = level;
                }
            }
        }
        erode(&mut h, &up, &fixed, steps, keep);
        if !say(&format!("running water at {side}")) {
            return None;
        }
    }

    // Volcanoes stand on what is there. The slope eases toward the foot.
    for (i, own) in h.v.iter_mut().enumerate() {
        let p = cell_of(i);
        for &Volcano {
            at: [x, z],
            wide,
            tall,
        } in &drawing.volcanoes
        {
            let d = (p[0] - x).hypot(p[1] - z);
            if d < wide && land[i] {
                let gully = 1.0
                    + 0.06
                        * chance.rough([p[0] * 1.0, p[1] * 1.0], 9.0, 3, 131)
                        * smooth(0.05, 0.4, d / wide);
                let t = (1.0 - d / wide).max(0.0);
                let cone = tall * (0.22 * t + 0.78 * t.powf(1.8)) * gully;
                let crater = 0.085 * tall * (1.0 - smooth(0.0, 0.055, d / wide));
                *own = own
                    .max(cone - crater)
                    .max(*own * (1.0 - t) + cone * t.min(1.0) - crater);
            }
        }
    }

    // Plains are almost flat and hills stand out from them.
    let field = |wide: f32, octaves: u32, salt: u32| {
        Grid::make(N, move |p| chance.rough(p, wide, octaves, salt)).v
    };
    let (coarse, fine) = (field(24.0, 4, 151), field(15.0, 4, 157));
    for (i, own) in h.v.iter_mut().enumerate() {
        let p = cell_of(i);
        let grain = 1.2 * coarse[i] + 0.085 * *own * fine[i];
        *own += grain;
        // Towns stand on nearly level ground, well above the water.
        let level = 6.5 + 2.2 * chance.rough(p, 60.0, 2, 163);
        let near = 1.0 - smooth(5.0, 34.0, town.v[i]);
        *own = *own * (1.0 - near) + level * near;
    }

    ease_slopes(&mut h.v);

    // Lakes: how far each point is from the shore, and the level, which the
    // lowest place of the shore gives.
    let lakes: Vec<(Vec<f32>, f32)> = (drawing.lakes.iter())
        .map(
            |&Oval {
                 at: [cx, cz],
                 radii: [a, b],
             }| {
                let off = Grid::make(N, |p| {
                    let bent = [
                        p[0] + 3.0 * chance.rough(p, 14.0, 3, 171),
                        p[1] + 3.0 * chance.rough(p, 14.0, 3, 173),
                    ];
                    (((bent[0] - cx) / a).hypot((bent[1] - cz) / b) - 1.0) * a.min(b)
                });
                let rim = (0..N * N).filter(|&i| (0.0..2.0).contains(&off.v[i]));
                let low = rim.map(|i| h.v[i]).fold(f32::INFINITY, f32::min) - 0.8;
                (off.v, low.max(1.0))
            },
        )
        .collect();
    for (off, low) in &lakes {
        for (i, &d) in off.iter().enumerate() {
            if d < VALE {
                let shore = low + 0.7 + 1.1 * d + 0.55 * d * d;
                h.v[i] = if d < 0.0 { *low } else { h.v[i].min(shore) };
            }
        }
    }
    ease_slopes(&mut h.v);

    // Brooks where enough water gathers, kept out of the towns.
    let mut raised = h.v.clone();
    let noise = field(12.0, 4, 139);
    for (i, r) in raised.iter_mut().enumerate() {
        *r += 40.0 * (1.0 - smooth(4.0, 14.0, town.v[i])) + 2.5 * noise[i];
    }
    let mut fixed: Vec<bool> = land.iter().map(|l| !l).collect();
    for Stream(line) in &streams {
        for &([x, z], ..) in line {
            fixed[z.round().clamp(0.0, 1000.0) as usize * N
                + x.round().clamp(0.0, 1000.0) as usize] = true;
        }
    }
    for (off, low) in &lakes {
        for i in 0..N * N {
            if off[i] < 0.0 {
                fixed[i] = true;
                raised[i] = *low;
            }
        }
    }
    let (to, order) = drain(&raised, N, &fixed);
    let mut area = vec![1.0_f32; N * N];
    for &i in order.iter().rev() {
        let r = to[i as usize];
        if r != i {
            area[r as usize] += area[i as usize];
        }
    }
    const BROOK: f32 = 900.0;
    let mut heads: Vec<usize> = (0..N * N)
        .filter(|&i| area[i] >= BROOK && !fixed[i])
        .filter(|&i| {
            let (x, z) = ((i % N) as i32, (i / N) as i32);
            !AROUND.iter().any(|&(dx, dz, _)| {
                let k = (z + dz) as usize * N + (x + dx) as usize;
                to[k] as usize == i && area[k] >= BROOK
            })
        })
        .collect();
    heads.sort_by(|&a, &b| h.v[b].total_cmp(&h.v[a]));
    let mut seen = vec![false; N * N];
    let mut brooks = 0;
    for head in heads {
        let mut path = vec![head];
        let mut at = head;
        while !fixed[at] && !seen[at] && path.len() < 4000 {
            at = to[at] as usize;
            path.push(at);
        }
        if path.len() < 24 || path.iter().any(|&i| town.v[i] < 7.0) {
            continue;
        }
        // Two streams side by side would share one valley.
        let upper = &path[..path.len() - path.len().min(18)];
        let points = || streams.iter().flat_map(|s: &Stream| &s.0);
        let beside = |&i: &usize| {
            let p = cell_of(i);
            points().any(|q| (q.0[0] - p[0]).hypot(q.0[1] - p[1]) < 15.0)
        };
        if upper.iter().step_by(4).any(beside) {
            continue;
        }
        brooks += 1;
        for &i in &path {
            seen[i] = true;
        }
        let mut line: Vec<V2> = path.iter().map(|&i| cell_of(i)).collect();
        for _ in 0..6 {
            for i in 1..line.len() - 1 {
                line[i] = [0, 1]
                    .map(|q| 0.25 * line[i - 1][q] + 0.5 * line[i][q] + 0.25 * line[i + 1][q]);
            }
        }
        // It ends in the middle of what it runs into, at the level there.
        let end = line[line.len() - 1];
        let far = |q: &V2| (q[0] - end[0]).hypot(q[1] - end[1]);
        let met = points().min_by(|a, b| far(&a.0).total_cmp(&far(&b.0)));
        let met = met.filter(|q| far(&q.0) < 3.0).copied();
        let pool = lakes
            .iter()
            .find(|(off, _)| off[path[path.len() - 1]] < 0.0);
        let floor = met.map_or(pool.map_or(0.0, |l| l.1), |q| q.2);
        let mut level = f32::INFINITY;
        let own = line.iter().zip(&path).map(|(&p, &i)| {
            // Below everything beside it, or it would hang on a slope.
            let around = AROUND.iter().map(|&(dx, dz, _)| {
                h.v[(i as i32 + dz * N as i32 + dx).clamp(0, (N * N - 1) as i32) as usize]
            });
            let low = around.fold(h.v[i], f32::min).max(0.0);
            level = level.min(low - 0.6).max(floor);
            let grown = (area[i].min(30_000.0) / BROOK).powf(0.32) * THIN;
            (p, grown.max(THIN), level)
        });
        let own = own.chain(met.map(|(p, _, level)| (p, THIN, level)));
        let mut own: Vec<_> = own.collect();
        // It runs down no faster than the ground may.
        for k in (1..own.len()).rev() {
            let (a, b): (V2, V2) = (own[k - 1].0, own[k].0);
            let step = (a[0] - b[0]).hypot(a[1] - b[1]);
            own[k - 1].2 = own[k - 1].2.min(own[k].2 + 0.7 * STEEPEST * step);
        }
        streams.push(Stream(own));
    }
    if !say(&format!("{brooks} brooks")) {
        return None;
    }

    // Water of rivers and lakes: how far a point is from it, and its level.
    let mut bank = vec![f32::INFINITY; N * N];
    let mut level = vec![0.0_f32; N * N];
    for Stream(line) in &streams {
        for leg in line.windows(2) {
            let ((a, wide, up), (b, wider, down)) = (leg[0], leg[1]);
            let reach = VALE + wide.max(wider);
            let span = |a: f32, b: f32| {
                let lo = (a.min(b) - reach).max(0.0) as usize;
                lo..=((a.max(b) + reach) as usize).min(N - 1)
            };
            for z in span(a[1], b[1]) {
                for x in span(a[0], b[0]) {
                    let (d, t) = to_leg([x as f32, z as f32], a, b);
                    let d = d - (wide + (wider - wide) * t);
                    let i = z * N + x;
                    if d < bank[i] {
                        bank[i] = d;
                        level[i] = up + (down - up) * t;
                    }
                }
            }
        }
    }
    for (off, low) in &lakes {
        for i in 0..N * N {
            if off[i] < VALE && off[i] < bank[i] {
                bank[i] = off[i];
                level[i] = *low;
            }
        }
    }

    // Beds, banks and the bottom of the sea.
    let mut water = vec![f32::NAN; N * N];
    let depths = field(50.0, 3, 191);
    for i in 0..N * N {
        let own = &mut h.v[i];
        let s = shore.v[i];
        if land[i] {
            // The coast runs smoothly where it was drawn, between grid points.
            let beach = 0.5 + 0.75 * s;
            let up = own
                .max(0.6 + 0.45 * (land_in.v[i] - 1.0).clamp(0.0, 7.0))
                .min(beach + 0.16 * land_in.v[i].powi(2));
            let t = smooth(1.2, 4.0, s);
            *own = (0.7 * s).max(0.02) * (1.0 - t) + up * t;
        } else {
            let t = smooth(1.5, 6.0, sea_off.v[i]);
            let d = -s * (1.0 - t) + sea_off.v[i] * t;
            let shelf = 0.7 * d.min(9.0) + 1.1 * (d - 9.0).max(0.0);
            *own = -shelf.min(60.0 + 8.0 * depths[i]).max(0.02);
        }
        if bank[i] < VALE {
            let d = bank[i];
            // Near its mouth a river lies as low as the sea.
            let up = level[i].max(0.3) * smooth(-2.0, 4.0, s);
            // The ground crosses the water at an even slope, so that the bank
            // runs smoothly between grid points.
            if d < 0.0 {
                *own = own.min(up + BANK * d.max(-3.0));
            } else if land[i] {
                let least = BANK * d.min(1.5) + 0.33 * (d.min(REACH) - 1.5).max(0.0);
                *own = own
                    .max(up + least * (1.0 - smooth(REACH, VALE, d)))
                    .min(up + BANK * d + 0.55 * d * d);
            }
            if d < REACH {
                water[i] = up;
            }
        }
        if s < 7.0 && water[i].is_nan() {
            water[i] = 0.0;
        }
    }
    // Banks hold their water, also where a slope came down. Farther off the
    // ground may lie below it, on the other side of the bank.
    for _ in 0..4 {
        ease_slopes(&mut h.v);
        for i in 0..N * N {
            if land[i] && !water[i].is_nan() {
                if bank[i] < 0.0 {
                    water[i] = water[i].min(h.v[i] + 4.0);
                } else if bank[i] < 1.5 {
                    h.v[i] = h.v[i].max(water[i] + BANK * bank[i]);
                } else if shore.v[i] >= 3.0 && h.v[i] < water[i] + 0.4 {
                    water[i] = f32::NAN;
                }
            }
        }
    }
    // Rock stands steeper than soil. It keeps off towns and off what runs or lies
    // in a bed, and no waterline moves for it.
    let free: Vec<f32> = (0..N * N)
        .map(|i| smooth(16.0, 30.0, town.v[i]) * smooth(5.0, 13.0, bank[i]))
        .collect();
    terraces(
        &mut h.v,
        &free,
        [
            field(46.0, 3, 211),
            field(34.0, 4, 223),
            field(15.0, 3, 233),
        ],
    );
    let level = level_share(&h.v);
    let free: Vec<f32> = (free.iter().zip(&level))
        .map(|(free, level)| free * (1.0 - smooth(0.7, 0.92, *level)))
        .collect();
    let sides = Sides {
        shore: &shore.v,
        off: &sea_off.v,
        free: &free,
    };
    sea_cliffs(
        &mut h.v,
        &sides,
        [field(34.0, 2, 181), field(16.0, 3, 227), field(5.0, 2, 229)],
    );
    sweep(&mut h.v, N, |own, other, step| {
        own.min(other.max(0.0) + SHEER * step)
    });
    Some(Ground {
        heights: h.v,
        water,
        bank,
    })
}

/// Hard beds of rock lie in the mountains. Where they come out, a slope goes down
/// in steps: a wall, then a ledge on which soil and trees hold on.
fn terraces(h: &mut [f32], free: &[f32], [hard, bent, whole]: [Vec<f32>; 3]) {
    /// Metres from one wall to the next, and the share of them that is wall.
    const STEP: f32 = 78.0;
    const WALL: f32 = 0.26;
    /// How much of the climb the ledges leave to the walls.
    const TAKEN: f32 = 0.70;
    for (i, own) in h.iter_mut().enumerate() {
        // A wall breaks off where the bed is cracked.
        let sound = smooth(-0.22, 0.16, whole[i] + 0.4 * hard[i]);
        let much = smooth(-0.05, 0.25, hard[i]) * sound * smooth(34.0, 80.0, *own) * free[i];
        if much > 0.0 {
            // The beds are folded, so that no wall keeps to one height.
            let up = (*own + 85.0 * bent[i]) / STEP;
            let part = up - up.floor();
            let ledge = 1.0 - WALL;
            let shaped = if part < ledge {
                (1.0 - TAKEN) * part / ledge
            } else {
                1.0 - TAKEN * (1.0 - part) / WALL
            };
            *own += much * STEP * (shaped - part);
        }
    }
}

/// The share of the land around each point that lies low and level. A town begins at
/// a harbour, so a coast with room for one stays as it is.
fn level_share(h: &[f32]) -> Vec<f32> {
    /// Cells to each side that count, and the height in metres up to which land is low.
    const AROUND: usize = 11;
    const LOW: f32 = 16.0;
    let mut sums = vec![[0_u32; 2]; (N + 1) * (N + 1)];
    for z in 0..N {
        let mut row = [0_u32; 2];
        for x in 0..N {
            let i = z * N + x;
            let near = [(x > 0).then(|| i - 1), (z > 0).then(|| i - N)];
            let flat = |k: usize| (h[k].max(0.0) - h[i]).abs() < 2.2;
            if h[i] > 0.0 {
                row[0] += 1;
                row[1] += u32::from(h[i] < LOW && near.into_iter().flatten().all(flat));
            }
            let above = sums[z * (N + 1) + x + 1];
            sums[(z + 1) * (N + 1) + x + 1] = [above[0] + row[0], above[1] + row[1]];
        }
    }
    let share = |i: usize| {
        let [x, z] = [i % N, i / N];
        let [x0, z0] = [x, z].map(|v| v.saturating_sub(AROUND));
        let [x1, z1] = [x, z].map(|v| (v + AROUND + 1).min(N));
        let at = |x: usize, z: usize, k: usize| sums[z * (N + 1) + x][k];
        let sum = |k| at(x1, z1, k) + at(x0, z0, k) - at(x0, z1, k) - at(x1, z0, k);
        sum(1) as f32 / sum(0).max(1) as f32
    };
    (0..N * N).map(share).collect()
}

/// Where a point lies: cells inland of the coast and out from it, and how free it
/// is of towns, rivers and level shores.
struct Sides<'a> {
    shore: &'a [f32],
    off: &'a [f32],
    free: &'a [f32],
}

/// Headlands end in a wall above the sea and slope gently to the land behind, on
/// which one can build. They stand most where the hills come down to the coast.
fn sea_cliffs(h: &mut [f32], at: &Sides<'_>, [where_, tall, ragged]: [Vec<f32>; 3]) {
    let mut hills: Vec<f32> = h.iter().map(|v| v.max(0.0)).collect();
    sweep(&mut hills, N, |own, other, step| {
        own.max(other - 3.2 * step)
    });
    for (i, own) in h.iter_mut().enumerate() {
        let near = smooth(18.0, 62.0, hills[i]);
        let much = smooth(-0.15, 0.05, where_[i] + 0.4 * near) * at.free[i];
        if much <= 0.0 {
            continue;
        }
        let s = at.shore[i];
        if s > 0.0 {
            let top = (24.0 + 40.0 * tall[i] + 16.0 * near).max(7.0);
            // The wall goes in and out, with a foot of rock that the sea washes.
            let into = s - 0.55 - 0.8 * (ragged[i] + 0.35).max(0.0);
            let wall = smooth(0.0, 1.7, into);
            let back = 1.0 - smooth(7.0, 44.0, s);
            // What would only lift a beach a little is no cliff, and leaves it alone.
            let over = much * top * wall * (0.12 + 0.88 * back) - *own;
            *own += over.max(0.0) * smooth(2.5, 8.0, over);
        } else {
            // Its foot goes down below the water as well.
            let near = 1.0 - smooth(3.0, 14.0, at.off[i]);
            *own *= 1.0 + 1.8 * much * near;
        }
    }
}

/// Give every point of the sea to the nearest coast. Owners on land stay.
pub fn share_sea(owner: &mut [u8], land: &[bool]) {
    let mut far = vec![0.0; N * N];
    for (f, l) in far.iter_mut().zip(land) {
        *f = if *l { 0.0 } else { 1e9 };
    }
    let n = N as i32;
    for _ in 0..2 {
        for back in [false, true] {
            for i in 0..N * N {
                let i = if back { N * N - 1 - i } else { i };
                let (x, z) = ((i % N) as i32, (i / N) as i32);
                for (dx, dz, step) in AROUND {
                    let (a, b) = (x + dx, z + dz);
                    if (0..n).contains(&a) && (0..n).contains(&b) {
                        let k = (b * n + a) as usize;
                        if far[k] + step < far[i] {
                            far[i] = far[k] + step;
                            owner[i] = owner[k];
                        }
                    }
                }
            }
        }
    }
}

/// The map as the game keeps it: heights and water levels in decimetres, then
/// owners by cell in runs.
pub fn bytes(ground: &Ground, owner: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let tenths = |m: f32| ((m * 10.0).round() as i16).to_le_bytes();
    for &v in &ground.heights {
        out.extend(tenths(v));
    }
    for (&height, &level) in ground.heights.iter().zip(&ground.water) {
        let dry = level.is_nan();
        out.extend(tenths(if dry { height - DRY } else { level }));
    }
    let cells = (0..N - 1).flat_map(|z| (0..N - 1).map(move |x| z * N + x));
    let mut runs: Vec<(u16, u8)> = Vec::new();
    for i in cells {
        match runs.last_mut() {
            Some((count, own)) if *own == owner[i] && *count < u16::MAX => *count += 1,
            _ => runs.push((1, owner[i])),
        }
    }
    for (count, own) in &runs {
        out.extend(count.to_le_bytes());
        out.push(*own);
    }
    out
}
