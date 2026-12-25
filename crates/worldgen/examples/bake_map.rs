//! Makes the drawn map of the game: relief, water and borders.
//!
//! ```sh
//! cargo run --release -p worldgen --example bake_map -- [MAP.bin] [PREVIEW.ppm]
//! ```
//!
//! It writes `content/maps/four_seas.bin`, which the game embeds, or the file that
//! is given. Coasts and mountain ranges are drawn here by hand; `worldgen` breaks
//! them up and lets water carve the valleys. Every length is in cells of 16 m
//! unless it says metres. See `docs/adr/0038-a-world-with-seas.md`.
use std::path::Path;
use worldgen::{
    carve::{self, Drawing, Land, Oval, Range, River, Stage, Volcano},
    picture,
    tools::{Grid, N, V2, curve},
};

const SEED: u32 = 2000;

// ---------------------------------------------------------------- the design

/// One coast: its nation, the corners of its outline and how far bays reach.
struct Coast {
    nation: u8,
    outline: &'static [V2],
    ragged: f32,
}

const LANDS: &[Coast] = &[
    // The mainland, by far the largest.
    Coast {
        nation: 1,
        ragged: 21.0,
        outline: &[
            [30.0, 58.0],
            [62.0, 24.0],
            [118.0, 34.0],
            [160.0, 14.0],
            [214.0, 34.0],
            [262.0, 16.0],
            [330.0, 28.0],
            [372.0, 56.0],
            [430.0, 70.0],
            [452.0, 118.0],
            [420.0, 160.0],
            [440.0, 204.0],
            [480.0, 238.0],
            [492.0, 292.0],
            [470.0, 348.0],
            [478.0, 392.0],
            [438.0, 424.0],
            [432.0, 470.0],
            [384.0, 498.0],
            [352.0, 536.0],
            [300.0, 530.0],
            [272.0, 508.0],
            [240.0, 500.0],
            [130.0, 500.0],
            [40.0, 500.0],
            [34.0, 470.0],
            [52.0, 440.0],
            [96.0, 424.0],
            [118.0, 398.0],
            [92.0, 372.0],
            [48.0, 356.0],
            [16.0, 318.0],
            [26.0, 268.0],
            [54.0, 232.0],
            [58.0, 200.0],
            [26.0, 178.0],
            [16.0, 140.0],
            [36.0, 104.0],
        ],
    },
    // A peninsula south of it.
    Coast {
        nation: 3,
        ragged: 20.0,
        outline: &[
            [36.0, 492.0],
            [130.0, 488.0],
            [282.0, 500.0],
            [304.0, 530.0],
            [276.0, 580.0],
            [250.0, 640.0],
            [270.0, 700.0],
            [284.0, 760.0],
            [262.0, 826.0],
            [212.0, 862.0],
            [190.0, 900.0],
            [140.0, 884.0],
            [100.0, 912.0],
            [62.0, 884.0],
            [70.0, 838.0],
            [40.0, 806.0],
            [78.0, 768.0],
            [44.0, 730.0],
            [24.0, 690.0],
            [56.0, 668.0],
            [30.0, 640.0],
            [12.0, 600.0],
            [20.0, 548.0],
            [44.0, 520.0],
        ],
    },
    // The islands of an arc in the east, from north to south.
    Coast {
        nation: 2,
        ragged: 17.0,
        outline: &[
            [514.0, 44.0],
            [560.0, 20.0],
            [612.0, 30.0],
            [656.0, 52.0],
            [700.0, 86.0],
            [694.0, 146.0],
            [736.0, 186.0],
            [792.0, 222.0],
            [830.0, 276.0],
            [866.0, 320.0],
            [896.0, 384.0],
            [884.0, 446.0],
            [836.0, 452.0],
            [802.0, 404.0],
            [760.0, 392.0],
            [716.0, 372.0],
            [690.0, 336.0],
            [640.0, 318.0],
            [612.0, 262.0],
            [596.0, 208.0],
            [548.0, 180.0],
            [500.0, 140.0],
            [496.0, 84.0],
        ],
    },
    Coast {
        nation: 2,
        ragged: 15.0,
        outline: &[
            [742.0, 62.0],
            [796.0, 26.0],
            [868.0, 38.0],
            [924.0, 74.0],
            [946.0, 128.0],
            [902.0, 158.0],
            [846.0, 150.0],
            [806.0, 184.0],
            [764.0, 160.0],
            [738.0, 112.0],
        ],
    },
    Coast {
        nation: 2,
        ragged: 12.0,
        outline: &[
            [854.0, 498.0],
            [906.0, 484.0],
            [944.0, 524.0],
            [940.0, 584.0],
            [912.0, 636.0],
            [872.0, 640.0],
            [846.0, 592.0],
            [838.0, 540.0],
        ],
    },
    Coast {
        nation: 2,
        ragged: 12.0,
        outline: &[
            [752.0, 432.0],
            [796.0, 452.0],
            [812.0, 490.0],
            [780.0, 512.0],
            [738.0, 494.0],
            [724.0, 456.0],
        ],
    },
    // A city on an island of its own, the smallest.
    Coast {
        nation: 4,
        ragged: 12.0,
        outline: &[
            [484.0, 604.0],
            [512.0, 574.0],
            [540.0, 548.0],
            [576.0, 538.0],
            [614.0, 528.0],
            [648.0, 546.0],
            [690.0, 560.0],
            [702.0, 592.0],
            [676.0, 622.0],
            [640.0, 652.0],
            [596.0, 664.0],
            [548.0, 654.0],
            [508.0, 636.0],
        ],
    },
];

/// Small round islands: nation, middle, radii.
const ISLETS: &[(u8, V2, V2)] = &[
    (1, [480.0, 196.0], [10.0, 14.0]),
    (1, [22.0, 22.0], [9.0, 7.0]),
    (1, [430.0, 520.0], [30.0, 22.0]),
    (1, [470.0, 470.0], [8.0, 10.0]),
    (3, [112.0, 950.0], [30.0, 17.0]),
    (3, [38.0, 900.0], [9.0, 12.0]),
    (3, [22.0, 862.0], [6.0, 9.0]),
    (3, [18.0, 806.0], [8.0, 7.0]),
    (3, [208.0, 922.0], [11.0, 8.0]),
    (3, [300.0, 640.0], [7.0, 6.0]),
    (2, [700.0, 30.0], [10.0, 8.0]),
    (2, [706.0, 408.0], [9.0, 7.0]),
    (2, [890.0, 690.0], [12.0, 18.0]),
    (2, [862.0, 744.0], [9.0, 14.0]),
    (2, [838.0, 800.0], [13.0, 19.0]),
    (2, [800.0, 862.0], [16.0, 11.0]),
    (2, [750.0, 902.0], [12.0, 9.0]),
    (2, [698.0, 934.0], [15.0, 9.0]),
    (4, [574.0, 684.0], [12.0, 7.0]),
    (4, [620.0, 694.0], [7.0, 5.0]),
    (4, [686.0, 640.0], [9.0, 7.0]),
    (4, [498.0, 652.0], [6.0, 8.0]),
];

/// Mountains: a line, its width, and how strongly it is pushed up.
const RANGES: &[(&[V2], f32, f32)] = &[
    // The spine of the mainland, and its arms.
    (
        &[
            [150.0, 236.0],
            [214.0, 214.0],
            [286.0, 226.0],
            [338.0, 278.0],
            [352.0, 344.0],
        ],
        42.0,
        1.0,
    ),
    (
        &[[286.0, 226.0], [324.0, 160.0], [346.0, 104.0]],
        32.0,
        0.62,
    ),
    (&[[352.0, 344.0], [318.0, 410.0], [286.0, 462.0]], 34.0, 0.6),
    (
        &[[120.0, 336.0], [160.0, 362.0], [212.0, 376.0]],
        26.0,
        0.42,
    ),
    (&[[196.0, 74.0], [236.0, 104.0]], 24.0, 0.34),
    // The east side of the peninsula.
    (
        &[
            [236.0, 520.0],
            [222.0, 596.0],
            [212.0, 662.0],
            [226.0, 730.0],
            [204.0, 800.0],
        ],
        30.0,
        0.72,
    ),
    (
        &[[212.0, 662.0], [166.0, 714.0], [122.0, 760.0]],
        24.0,
        0.40,
    ),
    (&[[136.0, 846.0], [168.0, 850.0]], 18.0, 0.36),
    // The arc.
    (
        &[
            [636.0, 84.0],
            [654.0, 160.0],
            [690.0, 226.0],
            [742.0, 286.0],
            [800.0, 334.0],
            [838.0, 392.0],
        ],
        26.0,
        0.74,
    ),
    (&[[800.0, 78.0], [848.0, 98.0], [888.0, 100.0]], 32.0, 0.62),
    (&[[880.0, 536.0], [898.0, 590.0]], 26.0, 0.58),
    (&[[752.0, 470.0], [786.0, 480.0]], 20.0, 0.5),
    // Low hills on the city island.
    (&[[664.0, 574.0], [660.0, 606.0]], 9.0, 0.09),
];

/// Volcanoes: middle, radius, height in metres.
const VOLCANOES: &[(V2, f32, f32)] = &[
    ([728.0, 284.0], 84.0, 540.0),
    ([904.0, 612.0], 34.0, 260.0),
    ([112.0, 950.0], 27.0, 250.0),
    ([804.0, 146.0], 34.0, 300.0),
];

/// Rivers from the mountains to the sea: points, half width at the mouth, and
/// metres above the sea at the source.
const RIVERS: &[(&[V2], f32, f32)] = &[
    // West, past the first town.
    (
        &[
            [236.0, 176.0],
            [206.0, 150.0],
            [176.0, 166.0],
            [142.0, 152.0],
            [108.0, 160.0],
            [74.0, 150.0],
            [44.0, 162.0],
            [8.0, 158.0],
        ],
        3.6,
        26.0,
    ),
    // The great river to the eastern sea.
    (
        &[
            [214.0, 282.0],
            [246.0, 300.0],
            [262.0, 336.0],
            [300.0, 330.0],
            [326.0, 306.0],
            [372.0, 318.0],
            [400.0, 292.0],
            [436.0, 300.0],
            [500.0, 290.0],
        ],
        5.2,
        30.0,
    ),
    (&[[250.0, 402.0], [236.0, 366.0], [258.0, 336.0]], 2.0, 34.0),
    // North.
    (
        &[
            [272.0, 150.0],
            [280.0, 112.0],
            [262.0, 78.0],
            [274.0, 44.0],
            [270.0, 6.0],
        ],
        3.0,
        24.0,
    ),
    // West, from the southern hills.
    (
        &[
            [226.0, 330.0],
            [190.0, 306.0],
            [148.0, 300.0],
            [104.0, 284.0],
            [66.0, 292.0],
            [6.0, 286.0],
        ],
        3.4,
        26.0,
    ),
    // The border of the mainland and the peninsula, both ways from a pass.
    (
        &[
            [240.0, 474.0],
            [206.0, 486.0],
            [168.0, 480.0],
            [132.0, 497.0],
            [98.0, 496.0],
            [60.0, 496.0],
            [30.0, 497.0],
            [2.0, 500.0],
        ],
        3.4,
        22.0,
    ),
    (
        &[
            [252.0, 480.0],
            [270.0, 500.0],
            [286.0, 512.0],
            [314.0, 536.0],
            [330.0, 562.0],
        ],
        1.8,
        16.0,
    ),
    // The peninsula.
    (
        &[
            [196.0, 610.0],
            [184.0, 646.0],
            [150.0, 664.0],
            [116.0, 656.0],
            [82.0, 668.0],
            [50.0, 660.0],
            [4.0, 664.0],
        ],
        3.8,
        22.0,
    ),
    (
        &[
            [184.0, 740.0],
            [168.0, 780.0],
            [138.0, 800.0],
            [150.0, 838.0],
            [116.0, 868.0],
            [112.0, 920.0],
        ],
        2.8,
        22.0,
    ),
    // The arc.
    (
        &[
            [666.0, 236.0],
            [640.0, 222.0],
            [622.0, 196.0],
            [600.0, 188.0],
            [584.0, 204.0],
            [552.0, 232.0],
        ],
        2.4,
        18.0,
    ),
    (
        &[
            [776.0, 346.0],
            [768.0, 376.0],
            [782.0, 408.0],
            [776.0, 440.0],
        ],
        2.0,
        14.0,
    ),
    (
        &[
            [846.0, 112.0],
            [836.0, 134.0],
            [852.0, 158.0],
            [848.0, 190.0],
        ],
        2.2,
        14.0,
    ),
];

/// Lakes: middle, radii.
const LAKES: &[(V2, V2)] = &[
    ([164.0, 262.0], [15.0, 9.0]),
    ([304.0, 372.0], [10.0, 16.0]),
    ([690.0, 318.0], [9.0, 5.0]),
    ([646.0, 592.0], [5.0, 8.0]),
    ([186.0, 696.0], [7.0, 10.0]),
];

/// Cells that streets, zones and the block towns of the scenarios use.
fn town_cells() -> Vec<bool> {
    let mut used = vec![false; N * N];
    let mut mark = |x0: i64, z0: i64, x1: i64, z1: i64| {
        for z in z0.min(z1)..=z0.max(z1) {
            for x in x0.min(x1)..=x0.max(x1) {
                used[z as usize * N + x as usize] = true;
            }
        }
    };
    let pair = |v: &toml::Value| {
        let at = |i: usize| v[i].as_integer().expect("a cell");
        (at(0), at(1))
    };
    for text in [
        include_str!("../../../content/scenarios/term_2000.toml"),
        include_str!("../../../content/scenarios/term_grid.toml"),
        include_str!("../../../content/scenarios/riverside.toml"),
    ] {
        let all: toml::Table = text.parse().expect("a scenario");
        let list =
            |v: Option<&toml::Value>| v.and_then(|v| v.as_array()).cloned().unwrap_or_default();
        for plan in list(all["town"].get("plans")) {
            for street in plan["streets"].as_array().expect("streets") {
                for leg in street.as_array().expect("corners").windows(2) {
                    let ((a, b), (c, d)) = (pair(&leg[0]), pair(&leg[1]));
                    // A slanting leg stays in the box of its ends.
                    mark(a, b, c, d);
                }
            }
        }
        for d in list(all["town"].get("districts")) {
            let ((a, b), (c, e)) = (pair(&d["min"]), pair(&d["end"]));
            mark(a, b, c, e);
        }
        for kind in ["residential", "commercial", "industrial"] {
            for d in list(all["zoning"].get(kind)) {
                let ((a, b), (c, e)) = (pair(&d["min"]), pair(&d["end"]));
                mark(a, b, c, e);
            }
        }
    }
    used
}

fn drawing() -> Drawing {
    let oval = |at, radii| Oval { at, radii };
    let lands = LANDS.iter().map(|l| Land {
        nation: l.nation,
        outline: l.outline.to_vec(),
        ragged: l.ragged,
    });
    let ranges = RANGES.iter().map(|&(line, wide, strong)| Range {
        line: line.to_vec(),
        wide,
        strong,
    });
    let rivers = RIVERS.iter().map(|&(line, half, source)| River {
        line: line.to_vec(),
        half,
        source,
    });
    let volcanoes = VOLCANOES.iter();
    Drawing {
        seed: SEED,
        lands: lands.collect(),
        islets: ISLETS.iter().map(|&(n, at, r)| (n, oval(at, r))).collect(),
        ranges: ranges.collect(),
        volcanoes: volcanoes
            .map(|&(at, wide, tall)| Volcano { at, wide, tall })
            .collect(),
        rivers: rivers.collect(),
        lakes: LAKES.iter().map(|&(at, r)| oval(at, r)).collect(),
        straits: None,
    }
}

fn main() {
    let start = std::time::Instant::now();
    let say = |what: &str| {
        eprintln!("{:5.1} s  {what}", start.elapsed().as_secs_f32());
        true
    };
    let cell_of = |i: usize| [(i % N) as f32, (i / N) as f32];

    let used = town_cells();
    let town = Grid::distance(N, |i| used[i]);
    let drawing = drawing();
    let coasts = carve::coasts(&drawing, Some(&town));
    say("coasts");
    let stage = |side, steps, speed| Stage {
        side,
        steps,
        speed,
        keep: 1,
    };
    let pace = [
        stage(251, 150, 10.0),
        stage(501, 60, 7.0),
        stage(N, 34, 4.5),
    ];
    let ground = carve::carve(&drawing, &coasts, &town, pace, &say).expect("nobody stops it");

    let mut owner = coasts.drawn.clone();
    // The border river is the border.
    let border: Vec<V2> = RIVERS[5]
        .0
        .iter()
        .rev()
        .chain(RIVERS[6].0)
        .copied()
        .collect();
    let border = curve(&border);
    for (i, own) in owner.iter_mut().enumerate() {
        let [x, z] = cell_of(i);
        if coasts.land[i] && x < 332.0 && (450.0..590.0).contains(&z) {
            let near = border.iter().min_by(|a, b| {
                let far = |q: &V2| (q[0] - x).hypot(q[1] - z);
                far(a).total_cmp(&far(b))
            });
            if let Some(q) = near
                && *own != 0
                && ((q[0] - x).hypot(q[1] - z) < 70.0 || *own == 0)
            {
                *own = if z < q[1] { 1 } else { 3 };
            }
        }
    }
    carve::share_sea(&mut owner, &coasts.land);
    say("borders");

    let out = carve::bytes(&ground, &owner);
    let own = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/maps/four_seas.bin");
    let path = std::env::args().nth(1).map_or(own, |p| p.into());
    std::fs::write(&path, &out).expect("the map is written");
    say(&format!("{} bytes", out.len()));

    let mut size = [0_u32; 5];
    let mut open = [0_u32; 5];
    for z in 0..N - 1 {
        for x in 0..N - 1 {
            let i = z * N + x;
            let ends = [i, i + 1, i + N, i + N + 1];
            let dry = ends
                .iter()
                .all(|&k| ground.water[k].is_nan() || ground.heights[k] > ground.water[k] + 0.3);
            let high = ends
                .iter()
                .map(|&k| ground.heights[k])
                .fold(f32::NEG_INFINITY, f32::max);
            let low = ends
                .iter()
                .map(|&k| ground.heights[k])
                .fold(f32::INFINITY, f32::min);
            if dry {
                size[owner[i] as usize] += 1;
                open[owner[i] as usize] += u32::from(high - low <= 3.2);
            }
        }
    }
    let surface = |i: usize| {
        if ground.water[i].is_nan() {
            ground.heights[i]
        } else {
            ground.heights[i].max(ground.water[i])
        }
    };
    let steep = |i: usize| {
        let near = [(!i.is_multiple_of(N)).then(|| i - 1), i.checked_sub(N)];
        near.into_iter()
            .flatten()
            .map(|k| (surface(i) - surface(k)).abs())
            .fold(0.0, f32::max)
    };
    let mut worst: Vec<(f32, usize)> = (0..N * N)
        .map(|i| (steep(i), i))
        .filter(|w| w.0 > carve::SHEER + 2.0)
        .collect();
    worst.sort_by(|a, b| b.0.total_cmp(&a.0));
    for &(up, i) in worst.iter().take(6) {
        eprintln!(
            "{} too steep: {up:.1} m at {:?}, bank {:.1}, water {}",
            worst.len(),
            cell_of(i),
            ground.bank[i],
            ground.water[i]
        );
    }
    let top = ground.heights.iter().copied().fold(0.0, f32::max);
    eprintln!("highest {top:.0} m");
    for n in 1..5 {
        let km = |c: u32| c as f32 * 0.000_256;
        eprintln!(
            "nation {n}: {:.1} km2 of land, {:.1} level enough to build",
            km(size[n]),
            km(open[n])
        );
    }
    if let Some(path) = std::env::args().nth(2) {
        let map = simulation::Relief::read(&out).expect("a map");
        std::fs::write(path, picture::ppm(&map)).expect("the preview is written");
    }
}
